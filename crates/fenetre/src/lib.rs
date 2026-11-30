//! La fenêtre : le même écran Angular (web/), rangé dans le programme. Elle n'ouvre aucun port et ne lance aucun serveur :
//! l'écran appelle le cœur par le canal interne de la fenêtre, et prend ses images à une adresse qu'elle seule comprend.

use coeur::Lieux;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tauri::http::{Response, StatusCode, header};
use tauri::{Manager, RunEvent, Runtime, State};

/// Ce que l'écran demande au cœur : une commande, ses arguments, sa langue. Un refus revient avec sa phrase et son geste.
/// Hors du fil de la fenêtre : un long travail ne la fige pas.
#[tauri::command(async)]
fn appeler(lieux: State<'_, Lieux>, commande: String, arguments: Value, langue: String) -> Result<Value, Value> {
    coeur::appeler_de_l_ecran(&lieux, &commande, &arguments, langue == "fr").map_err(|souci| json!({ "erreur": souci.message, "geste": souci.geste }))
}

/// Le fichier d'une image, par le chemin de son adresse (« /reference/image.jpg », encodé ou non). Rien hors des images du dépôt.
pub fn image_demandee(depot: &Path, chemin: &str) -> Option<PathBuf> {
    let id = percent_encoding::percent_decode_str(chemin.strip_prefix('/')?).decode_utf8().ok()?;
    coeur::chemin_d_image(depot, &id)
}

/// Ce que la fenêtre répond à l'adresse d'une image : l'image, jamais gardée en cache, ou « introuvable ».
// ponytail: l'image est lue en entier avant de partir ; par morceaux le jour où la fenêtre montrera les vidéos (C254).
fn servir_image(depot: &Path, chemin: &str) -> Response<Vec<u8>> {
    let reponse = match image_demandee(depot, chemin).and_then(|fichier| std::fs::read(fichier).ok()) {
        Some(image) => Response::builder().header(header::CONTENT_TYPE, "image/jpeg").header(header::CACHE_CONTROL, "no-store").body(image),
        None => Response::builder().status(StatusCode::NOT_FOUND).body(Vec::new()),
    };
    reponse.expect("une réponse sans en-tête tordu")
}

/// Où mène un lien de l'écran.
#[derive(Debug, PartialEq)]
pub enum Lien {
    /// L'écran lui-même : la fenêtre y va.
    Ecran,
    /// Une page du web (l'ancienne page, la vidéo d'origine) : c'est le navigateur de la personne qui l'ouvre.
    Dehors,
    /// Tout le reste : ni fichier de ce PC, ni autre programme, ni adresse interne de la fenêtre.
    Nulle,
}

pub fn lien(adresse: &tauri::Url) -> Lien {
    match (adresse.scheme(), adresse.host_str().unwrap_or("")) {
        // L'écran est à « tauri://localhost », et sous Windows à « http://tauri.localhost ». La page vide du démarrage ne mène à rien.
        ("tauri", _) | ("http" | "https", "tauri.localhost") | ("about", _) => Lien::Ecran,
        ("http" | "https", hote) if !hote.ends_with(".localhost") => Lien::Dehors,
        _ => Lien::Nulle,
    }
}

/// Ouvre une adresse du web dans le navigateur de la personne (REFERENCES_NAVIGATEUR : un autre programme, pour les essais).
fn dans_le_navigateur(adresse: &str) {
    let mut navigateur = match std::env::var_os("REFERENCES_NAVIGATEUR") {
        Some(programme) => Command::new(programme),
        // Sous Windows, ce que fait un double-clic sur un lien : sans console, sans rien d'autre que l'adresse.
        None if cfg!(windows) => {
            let mut par_windows = Command::new("rundll32");
            par_windows.arg("url.dll,FileProtocolHandler");
            par_windows
        }
        None => Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }),
    };
    let _ = navigateur.arg(adresse).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// Ce que la fenêtre fait d'un lien : elle ne suit que son écran. Un lien vers dehors part chez « dehors », le reste ne mène nulle part.
fn suit(adresse: &tauri::Url, dehors: impl FnOnce(&str)) -> bool {
    match lien(adresse) {
        Lien::Ecran => true,
        Lien::Dehors => {
            dehors(adresse.as_str());
            false
        }
        Lien::Nulle => false,
    }
}

/// La fenêtre ne quitte jamais l'écran : un lien vers dehors s'ouvre dans le navigateur de la personne.
fn liens<R: Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("liens").on_navigation(|_fenetre, adresse| suit(adresse, dans_le_navigateur)).build()
}

/// Ce que la fenêtre ajoute à Tauri : la bibliothèque, le canal de l'écran vers le cœur, l'adresse des images, la garde des liens,
/// et ce qu'elle dit au lanceur de la suite à son ouverture.
pub fn monter<R: Runtime>(tauri: tauri::Builder<R>, lieux: Lieux) -> tauri::Builder<R> {
    tauri
        .plugin(liens())
        .manage(lieux)
        .invoke_handler(tauri::generate_handler![appeler])
        .register_uri_scheme_protocol("image", |fenetre, demande| servir_image(&fenetre.app_handle().state::<Lieux>().depot, demande.uri().path()))
        .setup(|appli| {
            // Pour le lanceur de la suite : ce que l'outil publie, et « je tourne ».
            let lieux = appli.state::<Lieux>();
            coeur::suite::publier(&lieux);
            coeur::suite::vivant(&lieux);
            Ok(())
        })
}

/// Fait vivre la fenêtre jusqu'à sa fermeture. Fermée, elle retire ce qu'elle a dit au lanceur.
pub fn tourner<R: Runtime>(appli: tauri::App<R>) {
    appli.run(|appli, evenement| {
        if let RunEvent::Exit = evenement {
            coeur::suite::eteint(&appli.state::<Lieux>());
        }
    });
}

/// Ouvre la fenêtre et y reste jusqu'à sa fermeture. Une seule à la fois : relancée (par le lanceur de la suite, par l'adresse
/// « references-style: », par « reference open »), elle ramène devant celle qui est ouverte. Rien n'est pris de ce qui la relance.
pub fn ouvrir() {
    let lieux = Lieux::de_l_environnement();
    let devant = |appli: &tauri::AppHandle, _mots: Vec<String>, _dossier: String| {
        if let Some(fenetre) = appli.get_webview_window("main") {
            let _ = fenetre.unminimize();
            let _ = fenetre.show();
            let _ = fenetre.set_focus();
        }
    };
    // Le module « une seule fenêtre » d'abord : une seconde fenêtre s'arrête là, avant d'avoir rien écrit.
    let appli = monter(tauri::Builder::default().plugin(tauri_plugin_single_instance::init(devant)), lieux.clone())
        .build(tauri::generate_context!())
        .expect("la fenêtre n'a pas pu s'ouvrir");
    // L'adresse d'appli mène à cette fenêtre : inscrite pour le compte Windows de la personne, puis publiée (C284).
    coeur::suite::inscrire(&lieux);
    tourner(appli);
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::fs;
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets};

    /// Une petite bibliothèque jetable, avec des exemples inventés : une catégorie, une référence et son image.
    fn bibliotheque(nom: &str) -> Lieux {
        let racine = std::env::temp_dir().join(format!("reference-fenetre-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&racine);
        let lieux = Lieux { depot: racine.join("depot"), videos: racine.join("videos"), journal: racine.join("journal"), suite: racine.join("suite") };
        let reference = lieux.depot.join("references/un-trajet-anime");
        fs::create_dir_all(reference.join("images")).unwrap();
        fs::write(lieux.depot.join("categories.json"), r#"[{ "nom": "maps", "titre": "Maps" }]"#).unwrap();
        fs::write(reference.join("reference.json"), r#"{ "plateforme": "youtube", "titre": "Un trajet animé", "categorie": "maps" }"#).unwrap();
        fs::write(reference.join("images/000m04s.jpg"), "image").unwrap();
        lieux
    }

    /// Ce que l'écran envoie par le canal de la fenêtre (web/src/app/coeur.ts), et ce qu'il reçoit : la réponse, ou le refus.
    fn demander(fenetre: &tauri::WebviewWindow<MockRuntime>, envoi: Value) -> Result<Value, Value> {
        get_ipc_response(fenetre, tauri::webview::InvokeRequest {
            cmd: "appeler".into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: InvokeBody::Json(envoi),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        })
        .map(|reponse| reponse.deserialize::<Value>().unwrap())
    }

    #[test]
    fn l_ecran_appelle_le_coeur_par_le_canal_de_la_fenetre_dans_sa_langue() {
        let lieux = bibliotheque("canal");
        let appli = monter(mock_builder(), lieux.clone()).build(mock_context(noop_assets())).unwrap();
        let fenetre = tauri::WebviewWindowBuilder::new(&appli, "main", Default::default()).build().unwrap();

        // Une commande, ses arguments, la langue de l'écran : la réponse du cœur, telle quelle.
        let reponse = demander(&fenetre, json!({ "commande": "categories", "arguments": {}, "langue": "fr" })).unwrap();
        assert_eq!(reponse["categories"][0]["titre"], "Maps");
        // Un geste de l'écran qui écrit passe aussi, sous les mots anglais.
        demander(&fenetre, json!({ "commande": "sort", "arguments": { "names": ["un-trajet-anime"], "in": "" }, "langue": "en" })).unwrap();
        assert_eq!(demander(&fenetre, json!({ "commande": "categories", "arguments": {}, "langue": "en" })).unwrap()["a_ranger"], 1);

        // Un refus arrive comme sur l'ancienne page : la phrase et le geste, dans la langue que l'écran dit à cet appel.
        let refus = |langue: &str| demander(&fenetre, json!({ "commande": "show", "arguments": { "name": "nulle-part" }, "langue": langue })).unwrap_err();
        let (anglais, francais) = (refus("en"), refus("fr"));
        assert!(anglais["erreur"].as_str().is_some_and(|phrase| phrase.contains("nulle-part")) && anglais["geste"].is_string(), "{anglais}");
        assert_ne!(anglais["erreur"], francais["erreur"]);
        // Aucun chemin de ce PC ne vient de l'écran, dans la fenêtre non plus.
        let refus = demander(&fenetre, json!({ "commande": "import", "arguments": { "paths": ["/tmp/x.jpg"], "name": "Brume" }, "langue": "en" })).unwrap_err();
        assert_eq!(refus["erreur"], "“paths” cannot be given from the page: no path of this PC comes from the browser.");
        // Les gestes de la personne dans sa fenêtre ne sont pas notés au journal des appels.
        assert!(!lieux.journal.join("appels.jsonl").exists());
    }

    #[test]
    fn la_fenetre_dit_au_lanceur_qu_elle_tourne_et_le_retire_quand_on_la_ferme() {
        let lieux = bibliotheque("vivant");
        let appli = monter(mock_builder(), lieux.clone()).build(mock_context(noop_assets())).unwrap();
        let fenetre = tauri::WebviewWindowBuilder::new(&appli, "main", Default::default()).build().unwrap();
        let (vivant, pid) = (lieux.suite.join("vivant.json"), std::process::id());
        let (dit, entendu) = std::sync::mpsc::channel();
        let temoin = vivant.clone();
        std::thread::spawn(move || {
            // Ouverte, elle dit qu'elle tourne, avec son numéro de processus et ce que l'outil publie. Puis la personne la ferme.
            let debut = std::time::Instant::now();
            while !temoin.is_file() && debut.elapsed() < std::time::Duration::from_secs(5) {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            dit.send(fs::read_to_string(&temoin).ok().and_then(|texte| serde_json::from_str::<Value>(&texte).ok())).unwrap();
            fenetre.close().unwrap();
        });

        tourner(appli);

        assert_eq!(entendu.recv().unwrap().map(|dit| dit["pid"].clone()), Some(json!(pid)), "ouverte, elle dit qu'elle tourne");
        assert!(lieux.suite.join("fiche.json").is_file() && lieux.suite.join("projets.json").is_file());
        assert!(!vivant.exists(), "fermée, elle retire ce qu'elle a dit");
    }

    #[test]
    fn un_lien_vers_dehors_s_ouvre_dans_le_navigateur_la_fenetre_reste_sur_l_ecran() {
        let lien = |adresse: &str| super::lien(&adresse.parse().unwrap());
        // L'écran lui-même, sous Linux et macOS puis sous Windows : la fenêtre y va.
        assert_eq!(lien("tauri://localhost/index.html"), Lien::Ecran);
        assert_eq!(lien("http://tauri.localhost/#/code-mode"), Lien::Ecran);
        // L'ancienne page, la vidéo d'origine : dehors, par le navigateur de la personne.
        assert_eq!(lien("http://127.0.0.1:5199/#un-trajet-anime"), Lien::Dehors);
        assert_eq!(lien("https://www.youtube.com/watch?v=exemple"), Lien::Dehors);
        // Tout le reste ne mène nulle part : ni fichier de ce PC, ni autre programme.
        for adresse in ["file:///C:/Users/secret.txt", "javascript:alert(1)", "data:text/html,x", "ms-settings:privacy", "image://localhost/a/b.jpg", "http://image.localhost/a/b.jpg"] {
            assert_eq!(lien(adresse), Lien::Nulle, "{adresse}");
        }

        // Ce que la fenêtre en fait : elle ne suit que son écran. Dehors, c'est le navigateur qui reçoit l'adresse, telle quelle, une fois.
        let mut ouverts = Vec::new();
        let mut suit = |adresse: &str| super::suit(&adresse.parse().unwrap(), |dehors| ouverts.push(dehors.to_string()));
        assert!(suit("tauri://localhost/index.html"));
        assert!(!suit("http://127.0.0.1:5199/#un-trajet-anime"));
        assert!(!suit("file:///C:/Users/secret.txt"));
        assert!(!suit("http://image.localhost/a/b.jpg"));
        assert_eq!(ouverts, ["http://127.0.0.1:5199/#un-trajet-anime"]);
    }

    #[test]
    fn la_fenetre_ne_sert_que_les_images_de_la_bibliotheque() {
        let lieux = bibliotheque("images");
        let image = lieux.depot.join("references/un-trajet-anime/images/000m04s.jpg");

        // L'adresse telle que l'écran l'écrit, puis telle qu'un navigateur peut l'encoder.
        assert_eq!(image_demandee(&lieux.depot, "/un-trajet-anime/000m04s.jpg"), Some(image.clone()));
        assert_eq!(image_demandee(&lieux.depot, "/un%2Dtrajet%2Danime/000m04s%2Ejpg"), Some(image));
        // Une image absente, un nom tordu, un chemin qui sort du dépôt, même encodé : rien.
        fs::write(lieux.depot.join("secret.jpg"), "secret").unwrap();
        for tordu in ["/un-trajet-anime/absente.jpg", "/un-trajet-anime", "/", "", "/../secret.jpg", "/un-trajet-anime/../../secret.jpg", "/%2E%2E/secret.jpg", "/un-trajet-anime/%2E%2E%2F%2E%2E%2Fsecret.jpg", "/un-trajet-anime/images/000m04s.jpg", "/un-trajet-anime/%FF.jpg"] {
            assert_eq!(image_demandee(&lieux.depot, tordu), None, "{tordu}");
        }

        // Ce que la fenêtre répond à l'écran : l'image, dite JPEG et jamais gardée ; sinon « introuvable », sans rien dedans.
        let servie = servir_image(&lieux.depot, "/un-trajet-anime/000m04s.jpg");
        assert_eq!(servie.status(), StatusCode::OK);
        assert_eq!((servie.headers()[header::CONTENT_TYPE].to_str().unwrap(), servie.headers()[header::CACHE_CONTROL].to_str().unwrap()), ("image/jpeg", "no-store"));
        assert_eq!(servie.body(), b"image");
        let refusee = servir_image(&lieux.depot, "/../secret.jpg");
        assert_eq!((refusee.status(), refusee.body().len()), (StatusCode::NOT_FOUND, 0));
    }
}
