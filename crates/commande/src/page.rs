//! La page : « reference ui ». Le programme sert la page construite (web/dist), les images du dépôt, et une adresse par
//! commande du cœur : POST /api/<commande>, les arguments en JSON, la réponse du cœur telle quelle.
//!
//! Elle n'écoute que 127.0.0.1 et refuse ce qui vient d'un autre site : un autre nom d'hôte (un site qui ferait pointer
//! son nom vers cette machine), une autre origine, ou une écriture qui n'est pas du JSON (le formulaire d'un autre site
//! ne peut pas en envoyer). Ce sont les règles de la page Node, reprises telles quelles.

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path as Morceaux, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use coeur::{Lieux, Rendu, Souci, dire, mot};
use serde_json::{Value, json};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Pendant le passage de Node à Rust, l'ancienne page garde le 5199 et la nouvelle prend le suivant.
pub const PORT: u16 = 5200;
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
    // L'écran dit sa langue à chaque appel (X-Langue : fr ou en) ; sans elle, c'est celle du lancement. Posée pour cet appel seulement :
    // la page n'a qu'un fil, et rien n'attend entre ici et la réponse.
    coeur::langue::parler(entetes.get("x-langue").map_or(etat.francais, |langue| langue == "fr"));
    let arguments = if corps.iter().all(u8::is_ascii_whitespace) { Ok(json!({})) } else { serde_json::from_slice(&corps) };
    let reponse = arguments.map_err(|e| Souci::new(dire!("This is not JSON: {e}", "Ce n'est pas du JSON : {e}"), "")).and_then(|a| {
        // Aucun chemin de ce PC ne vient du navigateur : la page ne fait entrer que ce que l'outil trouve lui-même.
        // Sous l'ancien mot comme sous le mot anglais : on regarde les arguments tels que le programme les entend.
        let a = coeur::mots::entendus(&a);
        let chemin = coeur::commande(&commande).ok().and_then(|c| c.chemins.iter().find(|cle| a.get(**cle).is_some()).copied());
        match chemin {
            // L'argument se montre sous son mot officiel, comme partout.
            Some(cle) => Err(Souci::new(
                dire!("“{cle}” cannot be given from the page: no path of this PC comes from the browser.", "« {cle} » ne se donne pas depuis la page : aucun chemin de ce PC ne vient du navigateur.", cle = coeur::mots::officiel(coeur::mots::OPTIONS, cle)),
                mot!("Put the images in the folder to sort, or use the command.", "Pose les images dans le dossier à trier, ou passe par la commande."),
            )),
            None => coeur::appeler(&etat.lieux, &commande, &a),
        }
    });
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

/// Sert la page jusqu'à ce qu'on arrête le programme. Sa première ligne dit son adresse (le port 0 en prend un libre).
pub fn servir(lieux: &Lieux, port: u16) -> Rendu<()> {
    // ponytail: la page est lue dans web/dist ; elle sera rangée dans le programme quand il partira sur le PC (C247).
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
    // ponytail: un seul fil, des lectures de fichiers sans attente ; assez pour une personne sur sa machine.
    tokio::runtime::Builder::new_current_thread().enable_io().build()
        .and_then(|moteur| moteur.block_on(async {
            let ecoute = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
            // Pour le lanceur de la suite : la page tourne. Ctrl+C l'arrête proprement, et elle retire ce qu'elle a dit.
            // Le guet de Ctrl+C se pose avant qu'elle dise son adresse (il se pose à sa première lecture) : un arrêt demandé aussitôt est entendu.
            let mut arret = Box::pin(tokio::signal::ctrl_c());
            let deja = std::future::poll_fn(|cx| std::task::Poll::Ready(arret.as_mut().poll(cx).is_ready())).await;
            coeur::suite::inscrire(lieux);
            coeur::suite::vivant(lieux);
            println!("http://127.0.0.1:{}", ecoute.local_addr()?.port());
            let servie = axum::serve(ecoute, routes).with_graceful_shutdown(async move { if !deja { let _ = arret.await; } }).await;
            coeur::suite::eteint(lieux);
            servie
        }))
        .map_err(|e| Souci::new(dire!("The page could not open on port {port}: {e}", "La page n'a pas pu s'ouvrir sur le port {port} : {e}"), mot!("Another program may hold this port: try --port with another number.", "Un autre programme tient peut-être ce port : essaie --port avec un autre numéro.")))
}

/// Ouvre la page dans le navigateur de la personne, et la démarre d'abord si elle ne tourne pas : jamais deux pages.
/// C'est ce que Windows lance pour l'adresse « references-style: », que le lanceur de la suite ouvre.
/// Toujours l'accueil de la page de cette machine : rien ne vient de l'adresse reçue.
pub fn ouvrir(port: u16) -> Rendu<()> {
    let ici = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    // ponytail: ce qui répond sur ce port est pris pour la page ; lui demander son nom si un autre programme prend un jour ce port.
    let repond = || TcpStream::connect_timeout(&ici, Duration::from_millis(300)).is_ok();
    if !repond() {
        let pas_demarree = |pourquoi: &dyn std::fmt::Display| Souci::new(dire!("The page did not start: {pourquoi}", "La page n'a pas démarré : {pourquoi}"), mot!("Run “reference ui” in a terminal to read what it says.", "Lance « reference ui » dans un terminal pour lire ce qu'elle dit."));
        let moi = std::env::current_exe().map_err(|e| pas_demarree(&e))?;
        let page = ["ui".to_string(), "--port".into(), port.to_string()];
        // Sous Windows, elle a sa fenêtre noire, comme avec ouvrir-la-nouvelle-page.cmd : la fermer arrête la page.
        let mut demarrage = if cfg!(windows) { par_l_explorateur(&moi.display().to_string(), &page) } else { avec(moi.into(), &page) };
        // Elle ne tient ni l'entrée ni la sortie de « open » : qui lit ce que « open » écrit n'attend pas la fin de la page.
        let mut lancee = demarrage.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| pas_demarree(&e))?;
        let debut = Instant::now();
        while !repond() {
            // Sous Windows c'est PowerShell qui finit, tout de suite : seul le délai dit que la page n'est pas venue.
            if !cfg!(windows) && lancee.try_wait().is_ok_and(|fin| fin.is_some()) {
                return Err(pas_demarree(&mot!("it stopped at once", "elle s'est arrêtée aussitôt")));
            }
            if debut.elapsed() > Duration::from_secs(10) {
                return Err(pas_demarree(&mot!("it does not answer after ten seconds", "elle ne répond pas après dix secondes")));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let adresse = format!("http://127.0.0.1:{port}/");
    let mut navigateur = match std::env::var_os("REFERENCES_NAVIGATEUR") {
        Some(programme) => avec(programme, std::slice::from_ref(&adresse)),
        None if cfg!(windows) => par_l_explorateur(&adresse, &[]),
        None => avec(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }.into(), std::slice::from_ref(&adresse)),
    };
    let ouvert = navigateur.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|fin| fin.success());
    if ouvert { Ok(()) } else { Err(Souci::new(mot!("The browser did not open.", "Le navigateur ne s'est pas ouvert."), dire!("The page is here: {adresse}", "La page est là : {adresse}"))) }
}

fn avec(programme: std::ffi::OsString, arguments: &[String]) -> Command {
    let mut commande = Command::new(programme);
    commande.args(arguments);
    commande
}

/// Sous Windows, lance un programme ou ouvre une adresse comme le fait l'Explorateur (« Start-Process » de PowerShell).
/// Ce qui est lancé ainsi n'hérite d'aucune poignée de ce programme : « cmd /c start » transmettait sa sortie à la page, et qui lisait
/// la sortie de « open » attendait alors la fin de la page (vu sur le PC le 30 novembre 2026).
// ponytail: PowerShell met une demi-seconde à démarrer ; l'appli Windows (C263 à C265) aura sa propre fenêtre et n'en aura plus besoin.
fn par_l_explorateur(quoi: &str, arguments: &[String]) -> Command {
    let entre_apostrophes = |texte: &str| format!("'{}'", texte.replace('\'', "''"));
    let mut ligne = format!("Start-Process -FilePath {}", entre_apostrophes(quoi));
    if !arguments.is_empty() {
        ligne += &format!(" -ArgumentList {}", arguments.iter().map(|a| entre_apostrophes(a)).collect::<Vec<_>>().join(","));
    }
    let mut powershell = Command::new("powershell");
    powershell.args(["-NoProfile", "-NonInteractive", "-Command", &ligne]);
    powershell
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn sous_windows_le_programme_et_ses_arguments_partent_entre_apostrophes() {
        let ligne = |quoi: &str, arguments: &[&str]| {
            let commande = par_l_explorateur(quoi, &arguments.iter().map(|a| a.to_string()).collect::<Vec<_>>());
            assert_eq!(commande.get_program(), "powershell");
            commande.get_args().map(|a| a.to_str().unwrap().to_string()).collect::<Vec<_>>()
        };
        assert_eq!(ligne(r"C:\Mes outils\reference.exe", &["ui", "--port", "5200"]),
            ["-NoProfile", "-NonInteractive", "-Command", r"Start-Process -FilePath 'C:\Mes outils\reference.exe' -ArgumentList 'ui','--port','5200'"]);
        // Une apostrophe dans un chemin ne ferme pas le texte : elle est doublée. Sans argument, pas de liste.
        assert_eq!(ligne(r"C:\Chez l'ami\reference.exe", &[])[3], r"Start-Process -FilePath 'C:\Chez l''ami\reference.exe'");
        assert_eq!(ligne("http://127.0.0.1:5200/", &[])[3], "Start-Process -FilePath 'http://127.0.0.1:5200/'");
    }
}
