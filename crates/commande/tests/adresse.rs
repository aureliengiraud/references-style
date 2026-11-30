//! C291 et C292 : la fenêtre à la place de la page, et plus aucun port. Décision d'Aurelien du 30 novembre 2026 : un outil n'ouvre
//! aucun port et ne lance aucun serveur. « reference open » ouvre la fenêtre de l'appli, le programme posé à côté de « reference ».
//! C'est la fenêtre qui inscrit l'adresse « references-style: » et qui dit « je tourne » : ses essais sont dans crates/fenetre.
//! Ce qui suit « open » peut venir de n'importe quel programme ou page web : rien n'en est pris.
#![cfg(unix)]
mod banc;
use banc::{Banc, faux_note};
use std::fs;
use std::process::Command;
use std::time::{Duration, Instant};

/// Là où la fausse fenêtre note ses appels.
fn carnet(b: &Banc) -> String {
    b.suite.parent().unwrap().join("vu.txt").display().to_string()
}

/// Ce que la fausse fenêtre a noté, une ligne par lancement. Elle part seule, sans que « open » l'attende : on lui laisse un instant.
fn vu(b: &Banc, attendus: usize) -> Vec<String> {
    let debut = Instant::now();
    loop {
        let lignes: Vec<String> = fs::read_to_string(carnet(b)).unwrap_or_default().lines().map(String::from).collect();
        if lignes.len() >= attendus || debut.elapsed() > Duration::from_secs(3) {
            return lignes;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn open_ouvre_la_fenetre_et_ne_prend_rien_de_ce_qu_on_lui_envoie() {
    let b = Banc::nouveau();
    // Ce que le lanceur envoie, une adresse tordue, un autre site, et de quoi se faire passer pour des options.
    let envoyees: [&[&str]; 5] = [&["references-style:"], &["references-style:../../ailleurs"], &["references-style://evil.example/x?y=1&calc"], &["https://evil.example/", "--port", "1"], &[]];
    for envoyee in envoyees {
        let r = b.commande_reglee(&[("REFERENCES_FENETRE", &faux_note()), ("FAUX_VU", &carnet(&b))], &[&["open"], envoyee].concat());
        assert!(r.reussie, "{envoyee:?} : {}", r.erreur);
        assert_eq!(r.sortie, "");
    }
    // La fenêtre est lancée sans un mot de plus, à chaque fois : c'est elle qui sait n'en ouvrir qu'une.
    assert_eq!(vu(&b, 5), vec![""; 5]);
}

#[test]
fn open_trouve_la_fenetre_posee_a_cote_du_programme() {
    // Le programme et la fenêtre voyagent ensemble, dans le même dossier : « references-style », avec « .exe » sous Windows.
    let b = Banc::nouveau();
    let ensemble = b.suite.parent().unwrap().join("ensemble");
    fs::create_dir_all(&ensemble).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_reference"), ensemble.join("reference")).unwrap();
    fs::copy(faux_note(), ensemble.join("references-style")).unwrap();

    let r = Command::new(ensemble.join("reference")).arg("open").env_remove("REFERENCES_FENETRE").env("FAUX_VU", carnet(&b))
        .env("REFERENCES_DEPOT", &b.depot).env("REFERENCES_VIDEOS", &b.videos).env("SUITE_DOSSIER", &b.suite).output().unwrap();

    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    assert_eq!(vu(&b, 1), [""]);
}

#[test]
fn sans_fenetre_open_le_dit_avec_le_geste() {
    let b = Banc::nouveau();
    let r = b.commande_reglee(&[("REFERENCES_FENETRE", "/nulle/part/references-style")], &["open"]);
    assert!(!r.reussie);
    assert_eq!(r.erreur, "La fenêtre n'est pas construite : /nulle/part/references-style\nÀ la racine du dépôt : npm run build dans le dossier web, puis cargo build --release -p fenetre.\n");
    let r = b.commande_reglee(&[banc::ANGLAIS, ("REFERENCES_FENETRE", "/nulle/part/references-style")], &["open"]);
    assert_eq!(r.erreur, "The window is not built: /nulle/part/references-style\nAt the root of the repository: npm run build in the web folder, then cargo build --release -p fenetre.\n");
}

#[test]
fn le_programme_n_a_plus_de_page_ni_de_quoi_servir_sur_un_port() {
    let b = Banc::nouveau();
    // « ui » n'est plus une commande : comme tout mot inconnu, il montre le mode d'emploi, qui ne parle plus ni de page ni de port.
    let r = b.commande(&["ui", "--port", "0"]);
    assert!(r.reussie, "{}", r.erreur);
    assert!(r.sortie.contains("reference open") && !r.sortie.contains("reference ui") && !r.sortie.contains("5200"), "{}", r.sortie);

    // Les bibliothèques qui servaient la page ne sont plus dans ce qui est livré. La commande n'a plus aucun moteur de réseau à
    // l'écoute ; la fenêtre non plus (Tauri garde tokio pour ses tâches, sans serveur).
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let livre = |paquet: &str| {
        let arbre = Command::new(&cargo).args(["tree", "--offline", "-p", paquet, "-e", "normal", "--prefix", "none"]).current_dir(env!("CARGO_MANIFEST_DIR")).output().unwrap();
        assert!(arbre.status.success(), "{}", String::from_utf8_lossy(&arbre.stderr));
        String::from_utf8(arbre.stdout).unwrap().lines().filter_map(|ligne| ligne.split_whitespace().next().map(String::from)).collect::<Vec<_>>()
    };
    let (commande, fenetre) = (livre("commande"), livre("fenetre"));
    assert!(commande.iter().any(|paquet| paquet == "coeur") && fenetre.iter().any(|paquet| paquet == "tauri"));
    for serveur in ["axum", "hyper", "tokio", "tiny_http"] {
        assert!(!commande.iter().any(|paquet| paquet == serveur), "la commande embarque encore {serveur}");
    }
    for serveur in ["axum", "hyper", "tiny_http"] {
        assert!(!fenetre.iter().any(|paquet| paquet == serveur), "la fenêtre embarque {serveur}");
    }
}
