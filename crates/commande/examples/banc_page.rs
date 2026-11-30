//! Le banc d'essai de l'écran : il sert l'écran construit (web/dist), les images du dépôt, et une adresse par commande du cœur
//! (POST /api/<commande>, les arguments en JSON), pour que les essais passent dans un vrai navigateur contre le vrai cœur.
//! Ce n'est pas l'outil : l'outil livré n'ouvre aucun port (décision d'Aurelien du 30 novembre 2026), son écran vit dans la
//! fenêtre (crates/fenetre) et appelle le cœur par la même porte, coeur::appeler_de_l_ecran. C'est un « exemple » de cargo :
//! il n'est construit que pour les essais, avec des bibliothèques (axum, tokio) qui ne sont pas dans le programme.
//!
//!     cargo run -p commande --example banc_page -- [--fr] [--port 0]
//!
//! Il n'écoute que 127.0.0.1 et refuse ce qui vient d'un autre site : un autre nom d'hôte, une autre origine, ou une écriture
//! qui n'est pas du JSON. Ce sont les règles de l'ancienne page, gardées telles quelles.

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path as Morceaux, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use coeur::{Lieux, Rendu, Souci, dire, mot};
use serde_json::{Value, json};
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

const CORPS_MAX: usize = 65536;
/// La page ne charge que ses propres fichiers et ne se laisse pas afficher dans le cadre d'un autre site.
const REGLES_DU_NAVIGATEUR: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; object-src 'none'; base-uri 'self'; frame-ancestors 'none'";

struct Etat {
    lieux: Lieux,
    page: PathBuf,
    /// La langue des phrases quand l'écran ne dit pas la sienne : celle du lancement (« ui --fr »).
    francais: bool,
}

fn hote_permis(hote: &str) -> bool {
    ["127.0.0.1", "localhost"].iter().filter_map(|nom| hote.strip_prefix(nom))
        .any(|reste| reste.is_empty() || reste.strip_prefix(':').is_some_and(|port| !port.is_empty() && port.bytes().all(|c| c.is_ascii_digit())))
}

/// Pourquoi une demande est refusée, ou rien si elle peut passer.
fn refus(demande: &Request) -> Option<StatusCode> {
    let entete = |nom: HeaderName| demande.headers().get(nom).and_then(|v| v.to_str().ok()).unwrap_or("");
    let hote = entete(header::HOST);
    if !hote_permis(hote) {
        return Some(StatusCode::FORBIDDEN);
    }
    if demande.method() == Method::GET {
        return None;
    }
    let type_ = entete(header::CONTENT_TYPE).split(';').next().unwrap_or("").trim();
    if !type_.eq_ignore_ascii_case("application/json") {
        return Some(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    let origine = entete(header::ORIGIN);
    (!origine.is_empty() && origine != format!("http://{hote}")).then_some(StatusCode::FORBIDDEN)
}

async fn garde(demande: Request, suite: Next) -> Response {
    let mut reponse = match refus(&demande) {
        Some(statut) => statut.into_response(),
        None => suite.run(demande).await,
    };
    let entetes = reponse.headers_mut();
    entetes.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    entetes.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    entetes.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(REGLES_DU_NAVIGATEUR));
    reponse
}

fn en_json(statut: StatusCode, valeur: &Value) -> Response {
    (statut, [(header::CONTENT_TYPE, "application/json; charset=utf-8")], valeur.to_string()).into_response()
}

fn en_souci(souci: &Souci) -> Response {
    en_json(StatusCode::from_u16(souci.statut).unwrap_or(StatusCode::BAD_REQUEST), &json!({ "erreur": souci.message, "geste": souci.geste }))
}

async fn api(State(etat): State<Arc<Etat>>, Morceaux(commande): Morceaux<String>, entetes: HeaderMap, corps: Bytes) -> Response {
    // L'écran dit sa langue à chaque appel (X-Langue : fr ou en) ; sans elle, c'est celle du lancement.
    // La page n'a qu'un fil, et rien n'attend entre ici et la réponse.
    let francais = entetes.get("x-langue").map_or(etat.francais, |langue| langue == "fr");
    coeur::langue::parler(francais);
    let arguments = if corps.iter().all(u8::is_ascii_whitespace) { Ok(json!({})) } else { serde_json::from_slice(&corps) };
    let reponse = arguments.map_err(|e| Souci::new(dire!("This is not JSON: {e}", "Ce n'est pas du JSON : {e}"), "")).and_then(|a| coeur::appeler_de_l_ecran(&etat.lieux, &commande, &a, francais));
    match reponse {
        Ok(valeur) => en_json(StatusCode::OK, &valeur),
        Err(souci) => en_souci(&souci),
    }
}

fn fichier(chemin: PathBuf, type_: &'static str) -> Response {
    // ponytail: le fichier est lu en entier avant de partir ; par morceaux le jour où la page servira les vidéos (C254).
    match std::fs::read(chemin) {
        Ok(contenu) => ([(header::CONTENT_TYPE, type_)], contenu).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn image(State(etat): State<Arc<Etat>>, Morceaux((reference, image)): Morceaux<(String, String)>) -> Response {
    match coeur::chemin_d_image(&etat.lieux.depot, &format!("{reference}/{image}")) {
        Some(chemin) => fichier(chemin, "image/jpeg"),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

fn type_de(nom: &str) -> &'static str {
    match nom.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "png" => "image/png",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        _ => "application/octet-stream",
    }
}

/// Un fichier de la page construite. Le chemin est pris tel qu'il arrive, sans décodage : des noms simples seulement,
/// donc ni « .. », ni « % », ni barre à l'envers. Rien ne sort du dossier de la page.
async fn de_la_page(State(etat): State<Arc<Etat>>, adresse: Uri) -> Response {
    let chemin = match adresse.path().trim_start_matches('/') { "" => "index.html", autre => autre };
    let simple = |morceau: &str| !morceau.is_empty() && !morceau.starts_with('.') && morceau.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'));
    if !chemin.split('/').all(simple) {
        return StatusCode::NOT_FOUND.into_response();
    }
    fichier(etat.page.join(chemin), type_de(chemin))
}

/// Sert l'écran jusqu'à ce qu'on arrête le banc. Sa première ligne dit son adresse (le port 0 en prend un libre).
fn servir(lieux: &Lieux, port: u16) -> Rendu<()> {
    let page = std::env::var_os("REFERENCES_PAGE").map(PathBuf::from).unwrap_or_else(|| lieux.depot.join("web").join("dist"));
    if !page.join("index.html").is_file() {
        return Err(Souci::new(dire!("The page is not built: {}", "La page n'est pas construite : {}", page.display()), mot!("In the web folder: npm install, then npm run build.", "Dans le dossier web : npm install, puis npm run build.")));
    }
    let routes = Router::new()
        .route("/api/{commande}", post(api))
        .route("/image/{reference}/{image}", get(image))
        .fallback(get(de_la_page))
        .layer(DefaultBodyLimit::max(CORPS_MAX))
        .layer(middleware::from_fn(garde))
        .with_state(Arc::new(Etat { lieux: lieux.clone(), page, francais: coeur::langue::francais() }));
    tokio::runtime::Builder::new_current_thread().enable_io().build()
        .and_then(|moteur| moteur.block_on(async {
            let ecoute = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
            println!("http://127.0.0.1:{}", ecoute.local_addr()?.port());
            axum::serve(ecoute, routes).with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; }).await
        }))
        .map_err(|e| Souci::new(dire!("The page could not open on port {port}: {e}", "La page n'a pas pu s'ouvrir sur le port {port} : {e}"), ""))
}

fn main() -> ExitCode {
    let mots: Vec<String> = std::env::args().skip(1).collect();
    coeur::langue::parler(mots.iter().any(|mot| mot == "--fr"));
    let port = mots.iter().position(|mot| mot == "--port").and_then(|rang| mots.get(rang + 1)?.parse().ok()).unwrap_or(0);
    let lieux = Lieux::de_l_environnement();
    // Comme la fenêtre à son ouverture : ce que l'outil publie pour le lanceur de la suite.
    coeur::suite::publier(&lieux);
    match servir(&lieux, port) {
        Ok(()) => ExitCode::SUCCESS,
        Err(souci) => {
            eprintln!("{souci}");
            ExitCode::FAILURE
        }
    }
}
