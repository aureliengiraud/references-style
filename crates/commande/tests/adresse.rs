//! C284 et C285 : l'adresse d'appli de l'outil, pour le bouton du Lanceur Studio. Choix d'Aurelien du 30 novembre 2026 : chaque outil
//! inscrit son adresse dès maintenant, pour le compte Windows de la personne seulement (HKCU\Software\Classes), et la publie dans
//! sa fiche (« lancer »). La page inscrit « references-style: » à son démarrage, avec le reg.exe de Windows : aucune bibliothèque de plus.
//! « reference open » ouvre la page dans le navigateur et la démarre si elle ne tourne pas : jamais deux pages.
//! L'adresse reçue peut venir de n'importe quel programme ou page web : « open » ne prend rien de sa ligne de commande.
//! Le port de la page est le 5200, ou celui de REFERENCES_PORT (une page web ne règle pas l'environnement d'un programme).
#![cfg(unix)]
mod banc;
use banc::{Banc, faux_note};
use serde_json::Value;
use std::fs;
use std::net::{TcpListener, TcpStream};
use std::process::Command;

fn bibliotheque() -> Banc {
    let b = Banc::nouveau();
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=b", "plateforme": "youtube", "titre": "Une balade" }"#);
    b.ecrire_page("index.html", "<!doctype html>");
    b
}

fn publie(b: &Banc, fichier: &str) -> Value {
    serde_json::from_slice(&fs::read(b.suite.join("RS").join(fichier)).unwrap_or_else(|e| panic!("{fichier} : {e}"))).unwrap()
}

/// Là où le faux programme note ses appels.
fn carnet(b: &Banc) -> String {
    b.suite.parent().unwrap().join("vu.txt").display().to_string()
}

fn vu(b: &Banc) -> Vec<String> {
    fs::read_to_string(carnet(b)).unwrap_or_default().lines().map(String::from).collect()
}

fn port_libre() -> String {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port().to_string()
}

/// « reference open … », avec un faux navigateur qui note l'adresse qu'on lui donne, pour la page de ce port.
fn open(b: &Banc, port: &str, args: &[&str]) -> banc::Rendu {
    b.commande_reglee(&[("REFERENCES_NAVIGATEUR", &faux_note()), ("FAUX_VU", &carnet(b)), ("REFERENCES_PORT", port)], &[&["open"], args].concat())
}

/// Arrête à la fin de l'essai la page que « open » a démarrée.
struct Arret(u64);

impl Drop for Arret {
    fn drop(&mut self) {
        let _ = Command::new("kill").arg(self.0.to_string()).status();
    }
}

#[test]
fn la_page_inscrit_son_adresse_pour_le_compte_de_la_personne_et_la_publie() {
    let b = bibliotheque();
    assert!(b.commande(&["liste"]).reussie);
    assert_eq!(publie(&b, "fiche.json").get("lancer"), None, "pas d'adresse publiée tant qu'elle n'est pas inscrite");

    let page = b.page_reglee(&[("REFERENCES_REG", &faux_note()), ("FAUX_VU", &carnet(&b))]);
    // Trois écritures, sous HKCU seulement : le nom, la marque d'un protocole, et la commande que Windows lance.
    assert_eq!(vu(&b), [
        r"add|HKCU\Software\Classes\references-style|/ve|/d|URL:Références de style|/f".to_string(),
        r"add|HKCU\Software\Classes\references-style|/v|URL Protocol|/d||/f".to_string(),
        format!(r#"add|HKCU\Software\Classes\references-style\shell\open\command|/ve|/d|"{}" open "%1"|/f"#, env!("CARGO_BIN_EXE_reference")),
    ]);
    let fiche = publie(&b, "fiche.json");
    assert_eq!(fiche["lancer"], "references-style:");
    assert_eq!(fiche.as_object().unwrap().keys().collect::<Vec<_>>(), ["v", "code", "nom", "quoi", "version", "region", "commande", "mcp", "lancer"]);

    // La page arrêtée, l'adresse reste inscrite : la fiche la garde, et le bouton du lanceur peut démarrer l'outil.
    drop(page);
    assert!(b.commande(&["liste"]).reussie);
    assert_eq!(publie(&b, "fiche.json")["lancer"], "references-style:");
}

#[test]
fn sans_inscription_la_page_tourne_et_ne_publie_pas_d_adresse() {
    // Hors de Windows, il n'y a rien où inscrire une adresse.
    let b = bibliotheque();
    let page = b.page();
    assert_eq!(page.lire("/").statut, 200);
    assert_eq!(publie(&b, "fiche.json").get("lancer"), None);
    drop(page);

    // Une inscription que Windows refuse : la page tourne quand même, et le lanceur ne reçoit pas une adresse qui ne mène nulle part.
    let page = b.page_reglee(&[("REFERENCES_REG", &faux_note()), ("FAUX_VU", &carnet(&b)), ("FAUX_CODE", "1")]);
    assert_eq!(page.lire("/").statut, 200);
    assert_eq!(vu(&b).len(), 1, "après un refus, elle n'insiste pas");
    assert_eq!(publie(&b, "fiche.json").get("lancer"), None);
}

#[test]
fn open_montre_la_page_qui_tourne_sans_en_demarrer_une_deuxieme() {
    let b = bibliotheque();
    let page = b.page();
    let port = page.port.to_string();

    // Ce que Windows lance quand le lanceur ouvre « references-style: ».
    let r = open(&b, &port, &["references-style:"]);
    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(vu(&b), [format!("http://127.0.0.1:{port}/")]);
    assert_eq!(publie(&b, "vivant.json")["pid"], page.pid(), "c'est toujours la même page qui tourne");

    // Un navigateur qui ne s'ouvre pas : la commande le dit, avec l'adresse à ouvrir à la main.
    let r = b.commande_reglee(&[("REFERENCES_NAVIGATEUR", &faux_note()), ("FAUX_VU", &carnet(&b)), ("FAUX_CODE", "1"), ("REFERENCES_PORT", &port)], &["open"]);
    assert!(!r.reussie);
    assert!(r.erreur.contains(&format!("http://127.0.0.1:{port}/")), "{}", r.erreur);
}

#[test]
fn open_demarre_la_page_quand_elle_ne_tourne_pas_puis_l_ouvre() {
    let b = bibliotheque();
    let port = port_libre();

    let r = open(&b, &port, &["references-style:"]);
    let _arret = Arret(publie(&b, "vivant.json")["pid"].as_u64().unwrap());
    assert!(r.reussie, "{}", r.erreur);
    // La page tourne encore, « open » fini : elle ne dépend pas de lui.
    assert!(TcpStream::connect(format!("127.0.0.1:{port}")).is_ok());
    assert_eq!(vu(&b), [format!("http://127.0.0.1:{port}/")]);
}

#[test]
fn open_ne_prend_rien_de_l_adresse_qu_on_lui_envoie() {
    let b = bibliotheque();
    let page = b.page();
    let port = page.port.to_string();

    // Une adresse tordue, un autre site, et de quoi se faire passer pour des options si les guillemets de Windows sautaient.
    let envoyees: [&[&str]; 5] = [&["references-style:../../ailleurs"], &["references-style://evil.example/x?y=1&calc"], &["https://evil.example/"], &["references-style:", "--port", "1"], &[]];
    for envoyee in envoyees {
        let r = open(&b, &port, envoyee);
        assert!(r.reussie, "{envoyee:?} : {}", r.erreur);
    }
    assert_eq!(vu(&b), vec![format!("http://127.0.0.1:{port}/"); 5], "toujours l'accueil de la page de cette machine");
}

#[test]
fn open_dit_que_la_page_n_a_pas_demarre_et_n_ouvre_rien() {
    // La page n'est pas construite : elle ne peut pas démarrer.
    let b = Banc::nouveau();
    let r = open(&b, &port_libre(), &["references-style:"]);
    assert!(!r.reussie);
    // Elle le sait tout de suite, sans attendre dix secondes une page qui s'est déjà arrêtée.
    assert!(r.erreur.contains("La page n'a pas démarré : elle s'est arrêtée aussitôt"), "{}", r.erreur);
    assert!(vu(&b).is_empty());
}
