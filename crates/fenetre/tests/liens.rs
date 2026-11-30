//! La garde des liens, dans la vraie fenêtre : un lien vers dehors part au navigateur de la personne, la fenêtre reste sur son écran.
//! Il lui faut un écran ; sur une machine sans écran : xvfb-run -a cargo test -p fenetre --test liens -- --ignored
//! Seul essai de ce fichier, exprès : il règle l'environnement du programme d'essai, que rien d'autre ne doit lire en même temps.
#![cfg(target_os = "linux")]

use coeur::Lieux;
use std::fs;
use std::time::{Duration, Instant};
use tauri::Manager;

const ANCIENNE_PAGE: &str = "http://127.0.0.1:5199/#/bibliotheque";

#[test]
#[ignore = "il faut un écran : xvfb-run -a cargo test -p fenetre --test liens -- --ignored"]
fn un_lien_vers_dehors_part_au_navigateur_et_la_vraie_fenetre_reste_sur_son_ecran() {
    let racine = std::env::temp_dir().join(format!("reference-liens-{}", std::process::id()));
    let _ = fs::remove_dir_all(&racine);
    let lieux = Lieux { depot: racine.join("depot"), videos: racine.join("videos"), journal: racine.join("journal"), suite: racine.join("suite") };
    fs::create_dir_all(lieux.depot.join("references")).unwrap();
    // Le navigateur de l'essai : un faux, qui note l'adresse qu'on lui donne.
    let carnet = racine.join("navigateur.txt");
    // SAFETY : aucun autre fil ne tourne encore, et cet essai est le seul du fichier.
    unsafe {
        std::env::set_var("REFERENCES_NAVIGATEUR", concat!(env!("CARGO_MANIFEST_DIR"), "/../../test/faux/note"));
        std::env::set_var("FAUX_VU", &carnet);
    }

    let appli = fenetre::monter(tauri::Builder::default().any_thread(), lieux).build(tauri::generate_context!()).unwrap();
    let (dit, entendu) = std::sync::mpsc::channel();
    let (poignee, notes) = (appli.handle().clone(), carnet.clone());
    std::thread::spawn(move || {
        // La fenêtre naît quand l'appli démarre.
        let debut = Instant::now();
        let fenetre = loop {
            match poignee.get_webview_window("main") {
                Some(fenetre) => break fenetre,
                None if debut.elapsed() > Duration::from_secs(30) => std::process::exit(1),
                None => std::thread::sleep(Duration::from_millis(100)),
            }
        };
        let chez_elle = |fenetre: &tauri::WebviewWindow| fenetre.url().is_ok_and(|adresse| adresse.scheme() == "tauri" && adresse.host_str() == Some("localhost"));
        // L'écran clique un lien vers l'ancienne page ; on redemande tant que l'écran n'a pas fini de se charger.
        let debut = Instant::now();
        while !notes.is_file() && debut.elapsed() < Duration::from_secs(30) {
            let _ = fenetre.eval(format!("location.href = '{ANCIENNE_PAGE}'"));
            std::thread::sleep(Duration::from_millis(500));
        }
        // Puis un fichier de ce PC : il ne mène nulle part, et n'appelle pas le navigateur.
        let avant = fs::read_to_string(&notes).unwrap_or_default();
        let _ = fenetre.eval("location.href = 'file:///etc/hostname'");
        std::thread::sleep(Duration::from_secs(1));
        dit.send((avant.clone(), fs::read_to_string(&notes).unwrap_or_default() == avant, chez_elle(&fenetre))).unwrap();
        fenetre.close().unwrap();
    });
    appli.run_return(|_, _| {});

    let (au_navigateur, rien_de_plus, chez_elle) = entendu.recv().unwrap();
    assert!(!au_navigateur.is_empty() && au_navigateur.lines().all(|adresse| adresse == ANCIENNE_PAGE), "le navigateur reçoit l'adresse, telle quelle : {au_navigateur:?}");
    assert!(rien_de_plus, "un fichier de ce PC n'appelle pas le navigateur");
    assert!(chez_elle, "la fenêtre est restée sur son écran");
    let _ = fs::remove_dir_all(&racine);
}
