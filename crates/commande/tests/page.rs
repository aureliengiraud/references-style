//! Le banc d'essai de l'écran (examples/banc_page.rs) : ce qui sert l'écran aux essais du navigateur, contre le vrai cœur.
//! Depuis C292 ce n'est plus l'outil, qui n'ouvre aucun port : son écran vit dans la fenêtre (crates/fenetre). Ces essais lancent
//! le banc et lui parlent en HTTP, y compris comme le ferait un autre site, pour voir qu'il refuse.

mod banc;
use banc::Banc;
use serde_json::{Value, json};
use std::net::{IpAddr, TcpStream, UdpSocket};
use std::time::Duration;

const IMAGE: &[u8] = b"\xFF\xD8\xFF\xE0une image de la bibliotheque\xFF\xD9";
const ACCUEIL: &str = "<!doctype html><title>Références de style</title><app-root></app-root>";

fn bibliotheque() -> Banc {
    let b = Banc::nouveau();
    b.fiche("carte-animee", r#"{ "titre": "Carte animée", "plateforme": "youtube", "categorie": "maps" }"#);
    std::fs::create_dir_all(b.depot.join("references/carte-animee/images")).unwrap();
    std::fs::write(b.depot.join("references/carte-animee/images/plan-001.jpg"), IMAGE).unwrap();
    b.ecrire("categories.json", r#"[{ "nom": "maps", "titre": "Maps" }]"#);
    b.ecrire_page("index.html", ACCUEIL);
    b.ecrire_page("main-ABC123.js", "console.log('la page')");
    b
}

#[test]
fn la_page_dit_son_adresse_et_sert_l_accueil() {
    let b = bibliotheque();
    let page = b.page();

    let r = page.lire("/");

    assert_eq!(r.statut, 200);
    assert_eq!(r.entete("content-type"), "text/html; charset=utf-8");
    assert_eq!(r.entete("cache-control"), "no-store");
    assert_eq!(r.texte(), ACCUEIL);
}

#[test]
fn le_navigateur_recoit_ses_consignes() {
    let b = bibliotheque();
    let page = b.page();

    let r = page.lire("/");

    // La page ne charge que ses propres fichiers, et un autre site ne peut pas l'afficher dans un cadre pour faire cliquer.
    let regles = r.entete("content-security-policy");
    assert!(regles.contains("default-src 'self'") && regles.contains("frame-ancestors 'none'"), "{regles}");
    assert_eq!(r.entete("x-content-type-options"), "nosniff");
    assert_eq!(page.demander("GET", "/", &[("Host", "site-inconnu.example")], b"").entete("content-security-policy"), regles, "même sur un refus");
}

#[test]
fn un_fichier_de_la_page_est_servi_avec_son_type() {
    let b = bibliotheque();
    let page = b.page();

    let r = page.lire("/main-ABC123.js");

    assert_eq!(r.statut, 200);
    assert_eq!(r.entete("content-type"), "text/javascript; charset=utf-8");
    assert_eq!(r.texte(), "console.log('la page')");
}

#[test]
fn un_chemin_tordu_ne_sort_pas_du_dossier_de_la_page() {
    let b = bibliotheque();
    let page = b.page();

    for chemin in ["/../depot/categories.json", "/..%2Fdepot%2Fcategories.json", "/%2e%2e/depot/categories.json", "/absent.js"] {
        let r = page.lire(chemin);
        assert_eq!(r.statut, 404, "{chemin}");
        assert!(!r.texte().contains("Maps"), "{chemin} a rendu un fichier du dépôt");
    }
}

#[test]
fn un_autre_nom_d_hote_est_refuse() {
    let b = bibliotheque();
    let page = b.page();

    // Un autre site peut faire pointer son nom vers 127.0.0.1 : le navigateur envoie alors ce nom-là.
    for hote in ["site-inconnu.example", &format!("127.0.0.1.site-inconnu.example:{}", page.port), ""] {
        assert_eq!(page.demander("GET", "/", &[("Host", hote)], b"").statut, 403, "Host: {hote}");
    }
    assert_eq!(page.demander("GET", "/", &[("Host", &format!("localhost:{}", page.port))], b"").statut, 200);
}

#[test]
fn une_ecriture_venue_d_un_autre_site_est_refusee() {
    let b = bibliotheque();
    let page = b.page();
    let json = ("Content-Type", "application/json");
    let ranger = json!({ "noms": ["carte-animee"], "dans": "Ailleurs" }).to_string();

    let r = page.demander("POST", "/api/ranger", &[json, ("Origin", "http://site-inconnu.example")], ranger.as_bytes());

    assert_eq!(r.statut, 403);
    assert_eq!(b.json("references/carte-animee/reference.json")["categorie"], "maps", "rien n'a été écrit");
    assert_eq!(page.demander("POST", "/api/categories", &[json], b"{}").statut, 200, "sans origine : un outil de cette machine");
}

#[test]
fn une_ecriture_qui_n_est_pas_du_json_est_refusee() {
    let b = bibliotheque();
    let page = b.page();
    let ranger = json!({ "noms": ["carte-animee"], "dans": "Ailleurs" }).to_string();

    // Le formulaire d'un autre site ne peut envoyer que du texte ou un formulaire, jamais du JSON.
    for type_ in ["text/plain", "application/x-www-form-urlencoded", ""] {
        let r = page.demander("POST", "/api/ranger", &[("Content-Type", type_)], ranger.as_bytes());
        assert_eq!(r.statut, 415, "Content-Type: {type_}");
    }
    assert_eq!(b.json("references/carte-animee/reference.json")["categorie"], "maps", "rien n'a été écrit");
}

#[test]
fn l_api_rend_la_reponse_de_la_commande() {
    let b = bibliotheque();
    let page = b.page();

    let r = page.appeler("categories", json!({}));

    assert_eq!(r.statut, 200);
    assert_eq!(r.entete("content-type"), "application/json; charset=utf-8");
    let commande: Value = serde_json::from_str(&b.commande(&["categories", "--json"]).sortie).unwrap();
    assert_eq!(r.json(), commande);
    assert_eq!(r.json()["categories"][0]["titre"], "Maps");
}

#[test]
fn l_api_ecrit_comme_la_commande() {
    let b = bibliotheque();
    let page = b.page();

    let r = page.appeler("ranger", json!({ "noms": ["carte-animee"], "dans": "Vidéo/Canal de l'Ourcq" }));

    assert_eq!(r.statut, 200, "{}", r.texte());
    assert_eq!(r.json()["nombre"], 1);
    let fiche = b.json("references/carte-animee/reference.json");
    assert_eq!((fiche["categorie"].as_str(), fiche["dossier"].as_str()), (Some("video"), Some("canal-de-l-ourcq")));
}

#[test]
fn un_souci_garde_son_statut_et_son_geste() {
    let b = bibliotheque();
    let page = b.page();

    let inconnue = page.appeler("categorie", json!({ "chemin": "Inconnue", "titre": "Autre" }));
    assert_eq!(inconnue.statut, 404);
    assert!(inconnue.json()["erreur"].as_str().unwrap().starts_with("Catégorie inconnue"), "{}", inconnue.texte());
    assert!(inconnue.json()["geste"].is_string());

    let pas_une_commande = page.appeler("effacer-tout", json!({}));
    assert_eq!(pas_une_commande.statut, 404);
    assert_eq!(pas_une_commande.json()["erreur"], "Commande inconnue : effacer-tout");

    let mal_dit = page.appeler("liste", json!({ "dan": "Maps" }));
    assert_eq!(mal_dit.statut, 400);
    assert_eq!(mal_dit.json()["erreur"], "Argument inconnu pour « list » : dan");

    let pas_du_json = page.demander("POST", "/api/liste", &[("Content-Type", "application/json")], b"{ pas du json");
    assert_eq!(pas_du_json.statut, 400);
    assert!(pas_du_json.json()["erreur"].is_string());
}

#[test]
fn un_corps_trop_gros_est_refuse() {
    let b = bibliotheque();
    let page = b.page();
    let gros = json!({ "dans": "x".repeat(70_000) }).to_string();

    let r = page.demander("POST", "/api/liste", &[("Content-Type", "application/json")], gros.as_bytes());

    assert_eq!(r.statut, 413);
}

#[test]
fn une_image_du_depot_est_servie() {
    let b = bibliotheque();
    let page = b.page();

    let r = page.lire("/image/carte-animee/plan-001.jpg");

    assert_eq!(r.statut, 200);
    assert_eq!(r.entete("content-type"), "image/jpeg");
    assert_eq!(r.corps, IMAGE);
}

#[test]
fn une_image_demandee_de_travers_n_est_pas_servie() {
    let b = bibliotheque();
    let page = b.page();

    for chemin in ["/image/carte-animee/absente.jpg", "/image/carte-animee/..%2Freference.json", "/image/..%2F..%2Fcategories.json/x.jpg", "/image/carte-animee/reference.json"] {
        let r = page.lire(chemin);
        assert_eq!(r.statut, 404, "{chemin}");
        assert!(!r.texte().contains("Carte animée") && !r.texte().contains("Maps"), "{chemin} a rendu un fichier du dépôt");
    }
}

/// Une adresse de cette machine qui n'est pas 127.0.0.1, si elle en a une (aucun paquet ne part).
fn autre_adresse() -> Option<IpAddr> {
    let prise = UdpSocket::bind("0.0.0.0:0").ok()?;
    prise.connect("192.0.2.1:9").ok()?;
    let ip = prise.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

#[test]
fn la_page_n_ecoute_que_cette_machine() {
    let b = bibliotheque();
    let page = b.page();
    assert_eq!(page.lire("/").statut, 200);

    let Some(ip) = autre_adresse() else { return };
    let par_le_reseau = TcpStream::connect_timeout(&(ip, page.port).into(), Duration::from_secs(2));

    assert!(par_le_reseau.is_err(), "la page répond sur {ip} : elle doit n'écouter que 127.0.0.1");
}

#[test]
fn sans_page_construite_le_banc_le_dit() {
    let b = Banc::nouveau();

    let r = std::process::Command::new(banc::banc_page()).args(["--fr", "--port", "0"]).env("REFERENCES_DEPOT", &b.depot).env("REFERENCES_VIDEOS", &b.videos)
        .env("REFERENCES_PAGE", &b.page).env("SUITE_DOSSIER", &b.suite).output().unwrap();

    assert!(!r.status.success());
    let erreur = String::from_utf8_lossy(&r.stderr);
    assert!(erreur.starts_with("La page n'est pas construite") && erreur.contains("npm run build"), "{erreur}");
}

#[test]
fn la_page_fait_entrer_le_dossier_a_trier_jamais_un_chemin_venu_du_navigateur() {
    if !banc::ffmpeg() {
        return;
    }
    let b = bibliotheque();
    let ailleurs = b.videos.parent().unwrap().join("ailleurs");
    let photo = banc::fabriquer_image(&ailleurs, "photo.png", "320x200");
    banc::fabriquer_image(&b.videos.join("_a-trier"), "brume.png", "320x200");
    let page = b.page();

    let refus = page.appeler("importer", json!({ "nom": "Brume", "chemins": [photo] }));

    assert_eq!(refus.statut, 400);
    assert_eq!(refus.json(), json!({
        "erreur": "« paths » ne se donne pas depuis la page : aucun chemin de ce PC ne vient du navigateur.",
        "geste": "Pose les images dans le dossier à trier, ou passe par la commande.",
    }));
    assert!(!b.depot.join("references/brume").exists(), "rien n'est entré");
    assert_eq!(page.appeler("importer", json!({ "nom": "Brume", "chemins": [] })).statut, 400, "même vide");
    // Sans chemin, l'outil prend le dossier à trier, qu'il connaît lui-même.
    let r = page.appeler("importer", json!({ "nom": "Brume", "source": "midjourney" }));
    assert_eq!((r.statut, r.json()), (200, json!({ "nom": "brume", "images": ["brume.jpg"], "refusees": [] })));
}
