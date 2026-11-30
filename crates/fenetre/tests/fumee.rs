//! La vraie fenêtre, lancée pour de bon sur une bibliothèque jetable. Il lui faut un écran et un bus de session ; sur une machine
//! sans écran : dbus-run-session -- xvfb-run -a cargo test -p fenetre -- --ignored
//! Sous Linux seulement : c'est là que tournent les essais (GitHub, le cloud). Sous Windows, l'essai se fait à la main (README).
#![cfg(target_os = "linux")]

use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const FENETRE: &str = env!("CARGO_BIN_EXE_references-style");

fn attendre<T>(secondes: u64, mut quoi: impl FnMut() -> Option<T>) -> Option<T> {
    let debut = Instant::now();
    loop {
        if let Some(trouve) = quoi() {
            return Some(trouve);
        }
        if debut.elapsed() > Duration::from_secs(secondes) {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Un processus et tout ce qu'il a lancé : le moteur d'affichage de la fenêtre a ses propres processus.
fn famille(pid: u32) -> BTreeSet<u32> {
    let parent_de = |pid: u32| -> Option<u32> {
        // « pid (nom) état parent … » : le nom peut contenir des espaces et des parenthèses, on lit après la dernière.
        let etat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        etat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
    };
    let tous: Vec<u32> = fs::read_dir("/proc").unwrap().filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok()).collect();
    let mut famille = BTreeSet::from([pid]);
    // Un parent a toujours un numéro plus ancien que son enfant, sauf quand les numéros ont fait le tour : on repasse tant que ça grandit.
    while tous.iter().any(|p| parent_de(*p).is_some_and(|parent| famille.contains(&parent)) && famille.insert(*p)) {}
    famille
}

/// Les prises réseau à l'écoute sur cette machine (TCP, v4 et v6) : leur numéro, tel que le noyau le donne.
fn a_l_ecoute() -> BTreeSet<String> {
    ["/proc/net/tcp", "/proc/net/tcp6"].iter().flat_map(|table| fs::read_to_string(table).unwrap_or_default().lines().skip(1).map(str::to_string).collect::<Vec<_>>())
        .filter_map(|ligne| {
            let champs: Vec<&str> = ligne.split_whitespace().collect();
            // L'état 0A : à l'écoute. Le dixième champ : le numéro de la prise.
            (champs.get(3) == Some(&"0A")).then(|| champs[9].to_string())
        })
        .collect()
}

/// Les prises que ces processus tiennent ouvertes.
fn prises(pids: &BTreeSet<u32>) -> BTreeSet<String> {
    pids.iter().filter_map(|pid| fs::read_dir(format!("/proc/{pid}/fd")).ok()).flatten()
        .filter_map(|e| fs::read_link(e.ok()?.path()).ok())
        .filter_map(|lien| Some(lien.to_str()?.strip_prefix("socket:[")?.strip_suffix(']')?.to_string()))
        .collect()
}

fn lancer(racine: &Path) -> Child {
    Command::new(FENETRE)
        // Comme Windows la lance pour son adresse : rien n'en est pris.
        .args(["open", "references-style:n-importe-quoi"])
        .env("REFERENCES_DEPOT", racine.join("depot")).env("REFERENCES_VIDEOS", racine.join("videos")).env("SUITE_DOSSIER", racine.join("suite"))
        // Un faux reg.exe, qui note ce qu'on lui demande d'écrire : l'essai ne touche à aucun réglage de la machine.
        .env("REFERENCES_REG", concat!(env!("CARGO_MANIFEST_DIR"), "/../../test/faux/note")).env("FAUX_VU", racine.join("vu.txt"))
        .env_remove("REFERENCES_JOURNAL").env_remove("FAUX_CODE")
        .stdin(Stdio::null()).spawn().expect("la fenêtre ne se lance pas")
}

#[test]
#[ignore = "il faut un écran et un bus de session : dbus-run-session -- xvfb-run -a cargo test -p fenetre --test fumee -- --ignored"]
fn la_vraie_fenetre_n_ouvre_aucun_port_dit_qu_elle_tourne_et_reste_seule() {
    let racine = std::env::temp_dir().join(format!("reference-fumee-{}", std::process::id()));
    let _ = fs::remove_dir_all(&racine);
    fs::create_dir_all(racine.join("depot/references/un-trajet-anime/images")).unwrap();
    fs::create_dir_all(racine.join("videos")).unwrap();
    fs::write(racine.join("depot/references/un-trajet-anime/reference.json"), r#"{ "plateforme": "youtube", "titre": "Un trajet animé" }"#).unwrap();
    let vivant = || fs::read_to_string(racine.join("suite/RS/vivant.json")).ok().and_then(|texte| serde_json::from_str::<Value>(&texte).ok());

    let mut premiere = lancer(&racine);
    // Elle dit au lanceur qu'elle tourne, avec son numéro de processus, et ce qu'elle est.
    let dit = attendre(30, vivant).expect("la fenêtre n'a pas dit qu'elle tourne");
    assert_eq!(dit["pid"], premiere.id());
    // Son adresse d'appli mène à elle : trois écritures pour le compte de la personne seulement, puis l'adresse publiée dans sa fiche.
    let ecrit = fs::read_to_string(racine.join("vu.txt")).unwrap_or_default();
    assert_eq!(ecrit.lines().collect::<Vec<_>>(), [
        r"add|HKCU\Software\Classes\references-style|/ve|/d|URL:Références de style|/f".to_string(),
        r"add|HKCU\Software\Classes\references-style|/v|URL Protocol|/d||/f".to_string(),
        format!(r#"add|HKCU\Software\Classes\references-style\shell\open\command|/ve|/d|"{FENETRE}" open "%1"|/f"#),
    ]);
    let fiche: Value = serde_json::from_str(&fs::read_to_string(racine.join("suite/RS/fiche.json")).unwrap()).unwrap();
    assert_eq!(fiche["lancer"], "references-style:");
    // Le moteur d'affichage démarre : on lui laisse le temps de charger l'écran, puis on regarde toute la famille.
    attendre(20, || (famille(premiere.id()).len() > 1).then_some(())).expect("le moteur d'affichage n'a pas démarré");
    std::thread::sleep(Duration::from_secs(3));
    let siens = famille(premiere.id());
    let ouvertes: Vec<String> = a_l_ecoute().intersection(&prises(&siens)).cloned().collect();
    assert!(ouvertes.is_empty(), "la fenêtre tient {} port(s) à l'écoute (processus {siens:?})", ouvertes.len());

    // Relancée, elle ne s'ouvre pas deux fois : la seconde rend la main, la première reste, et c'est toujours elle qui tourne.
    let mut seconde = lancer(&racine);
    let fin = attendre(20, || seconde.try_wait().unwrap());
    let reste = premiere.try_wait().unwrap();
    let _ = (seconde.kill(), premiere.kill(), seconde.wait(), premiere.wait());
    assert!(fin.is_some_and(|fin| fin.success()), "la seconde fenêtre est restée ouverte, ou a fini en panne : {fin:?}");
    assert!(reste.is_none(), "la première fenêtre s'est fermée : {reste:?}");
    assert_eq!(vivant().map(|dit| dit["pid"].clone()), Some(dit["pid"].clone()));
    // La seconde s'est arrêtée avant d'avoir rien écrit : l'adresse n'a été inscrite qu'une fois.
    assert_eq!(fs::read_to_string(racine.join("vu.txt")).unwrap_or_default().lines().count(), 3);
    let _ = fs::remove_dir_all(&racine);
}
