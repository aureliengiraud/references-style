//! C260 : la preuve. Sur une copie de la bibliothèque, l'ancien outil (Node) et la commande Rust répondent la même chose aux
//! commandes qui lisent, et rien n'est écrit. La preuve est un programme Node (preuve.mjs, à la racine) : elle s'éteindra avec
//! l'ancien outil. Les faux programmes sont des scripts sh : ces essais tournent sous Linux, pas sous Windows.
#![cfg(unix)]
mod banc;
use banc::{Banc, Rendu};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{fs, process::Command};

const NOUVEAU: &str = env!("CARGO_BIN_EXE_reference");

/// Une petite bibliothèque : une vidéo avec un extrait animé, une collection avec un texte, un groupe, une planche.
fn bibliotheque() -> Option<(Banc, PathBuf)> {
    let node = banc::node()?;
    if !banc::ffmpeg() {
        return None;
    }
    let b = Banc::nouveau();
    b.fiche("les-moulins", r#"{ "url": "https://www.youtube.com/watch?v=moulins", "plateforme": "youtube", "titre": "Les moulins de Valombre", "auteur": "Ana Lune" }"#);
    b.film("les-moulins", &["color=black:s=320x240:r=12:d=1", "color=white:s=320x240:r=12:d=1"]);
    b.fiche("essai", r#"{ "plateforme": "images", "titre": "Essai", "source": "web" }"#);
    b.ecrire("references/essai/images/digue.jpg", "image");
    for args in [
        vec!["decrire", "essai/digue.jpg", "--sujet", "Un cycliste sur la digue", "--categories", "style", "--pour", "parallaxe"],
        vec!["grouper", "Brume", "--images", "essai/digue.jpg", "--categorie", "style"],
        vec!["planche", "Port de Brume", "--elements", "Le phare"],
        vec!["extraire", "les-moulins", "--element", "Le fondu", "--debut", "0", "--fin", "2"],
    ] {
        let r = b.commande(&args);
        assert!(r.reussie, "{args:?} : {}", r.erreur);
    }
    Some((b, node))
}

/// Là où la preuve pose sa copie, le temps de comparer.
fn provisoire(b: &Banc) -> PathBuf {
    b.videos.parent().unwrap().join("provisoire")
}

/// Le dossier de la personne, le temps de la preuve : c'est là que serait le dossier commun de la suite Studio.
fn maison(b: &Banc) -> PathBuf {
    b.videos.parent().unwrap().join("maison")
}

/// La preuve, lancée sur cette bibliothèque avec ce programme Rust.
fn preuve(b: &Banc, node: &Path, programme: &str) -> Rendu {
    preuve_depuis(b, node, Path::new(env!("CARGO_MANIFEST_DIR")), programme)
}

/// La preuve, lancée depuis ce dossier : un chemin relatif du programme part de là.
fn preuve_depuis(b: &Banc, node: &Path, dossier: &Path, programme: &str) -> Rendu {
    fs::create_dir_all(provisoire(b)).unwrap();
    let r = Command::new(node).args([concat!(env!("CARGO_MANIFEST_DIR"), "/../../preuve.mjs"), "--programme", programme]).current_dir(dossier)
        .env("REFERENCES_DEPOT", &b.depot).env("REFERENCES_VIDEOS", &b.videos).env("TMPDIR", provisoire(b))
        .env("HOME", maison(b)).env_remove("SUITE_DOSSIER").env_remove("LOCALAPPDATA").output().unwrap();
    Rendu { reussie: r.status.success(), sortie: String::from_utf8(r.stdout).unwrap(), erreur: String::from_utf8(r.stderr).unwrap() }
}

/// Un faux programme Rust : il fait autre chose pour une commande, et passe les autres au vrai.
fn truque(b: &Banc, commande: &str, a_la_place: &str) -> String {
    let chemin = b.videos.parent().unwrap().join(format!("truque-{commande}"));
    fs::write(&chemin, format!("#!/bin/sh\nif [ \"$1\" = \"{commande}\" ]; then {a_la_place}; fi\nexec \"{NOUVEAU}\" \"$@\"\n")).unwrap();
    fs::set_permissions(&chemin, fs::Permissions::from_mode(0o755)).unwrap();
    chemin.display().to_string()
}

/// Tous les fichiers d'un dossier : leur chemin, leur taille, leur date.
fn empreinte(dossier: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    let mut vus = Vec::new();
    let mut a_voir = vec![dossier.to_path_buf()];
    while let Some(d) = a_voir.pop() {
        for f in fs::read_dir(&d).unwrap().map(|f| f.unwrap()) {
            let m = f.metadata().unwrap();
            if m.is_dir() { a_voir.push(f.path()) } else { vus.push((f.path(), m.len(), m.modified().unwrap())) }
        }
    }
    vus.sort();
    vus
}

#[test]
fn la_preuve_compare_les_deux_outils_sur_une_copie_et_ne_touche_a_rien() {
    let Some((b, node)) = bibliotheque() else { return };
    let avant = (empreinte(&b.depot), empreinte(&b.videos));

    let r = preuve(&b, &node, NOUVEAU);

    assert_eq!(r.sortie, "\
identique  liste (3 lignes)
identique  groupes (1 ligne)
identique  chercher (12 recherches)
identique  extraits (1 vidéo, 1 extrait)
identique  credits (1 planche)
identique  etat
lues       3 fiches sur 3 par la nouvelle commande
Rien n'a été écrit pendant la preuve.
Preuve faite : l'ancien outil et le nouveau disent la même chose.
", "{}", r.erreur);
    assert!(r.reussie);
    assert_eq!((empreinte(&b.depot), empreinte(&b.videos)), avant, "la bibliothèque est telle qu'avant");
    assert_eq!(Banc::noms(&provisoire(&b)), [] as [&str; 0], "la copie est retirée");
    // Ce que le programme publie pour le lanceur de la suite part avec la copie : le vrai dossier commun ne reçoit rien de la preuve.
    assert!(!maison(&b).join("Suite Studio").exists());
}

#[test]
fn la_preuve_montre_la_premiere_ligne_qui_differe_et_finit_en_echec() {
    let Some((b, node)) = bibliotheque() else { return };

    let r = preuve(&b, &node, &truque(&b, "liste", "printf 'essai\\tEssai\\t\\t\\nautre\\n'; exit 0"));

    assert!(!r.reussie);
    assert!(r.sortie.starts_with("DIFFÉRENT  liste\n  ligne 2\n  ancien  : les-moulins\tLes moulins de Valombre\tAna Lune\thttps://www.youtube.com/watch?v=moulins\n  nouveau : autre\n"), "{}", r.sortie);
    assert!(r.sortie.contains("\nidentique  groupes (1 ligne)\n"), "le reste est comparé quand même : {}", r.sortie);
    assert!(r.sortie.ends_with("\nPreuve non faite : 1 différence.\n"), "{}", r.sortie);

    // Une recherche qui diffère est nommée ; une commande qui finit autrement aussi, même si elle dit la même chose.
    let r = preuve(&b, &node, &truque(&b, "chercher", r#"case "$*" in *parallaxe*) echo "Rien trouvé."; exit 0 ;; esac"#));
    assert!(r.sortie.contains("DIFFÉRENT  chercher --pour parallaxe\n  ligne 1\n  ancien  : image\tessai/digue.jpg\tUn cycliste sur la digue\n  nouveau : Rien trouvé.\n"), "{}", r.sortie);
    assert!(!r.sortie.contains("identique  chercher"), "{}", r.sortie);
    let r = preuve(&b, &node, &truque(&b, "groupes", &format!("\"{NOUVEAU}\" \"$@\"; exit 3")));
    assert!(r.sortie.contains("DIFFÉRENT  groupes\n  même texte, mais l'ancien finit par 0 et le nouveau par 3\n"), "{}", r.sortie);
    assert!(!r.reussie);
}

#[test]
fn la_preuve_dit_ce_qui_a_ete_ecrit_et_les_fiches_que_la_nouvelle_commande_ne_lit_pas() {
    let Some((b, node)) = bibliotheque() else { return };

    // Un programme qui écrirait dans la bibliothèque : c'est la copie qui le reçoit, et la preuve le dit.
    let r = preuve(&b, &node, &truque(&b, "groupes", "echo intrus > \"$REFERENCES_DEPOT/groupes/intrus.json\""));
    assert!(r.sortie.contains("\nÉcrit pendant la preuve : groupes/intrus.json\n"), "{}", r.sortie);
    assert!(!r.sortie.contains("Rien n'a été écrit"), "{}", r.sortie);
    assert!(!r.reussie);
    assert!(!b.depot.join("groupes/intrus.json").exists(), "la vraie bibliothèque n'a rien reçu");
    assert_eq!(Banc::noms(&provisoire(&b)), [] as [&str; 0], "la copie est retirée, même après un échec");

    // Les vidéos ne sont pas copiées : ce qui s'y écrirait est dit aussi.
    let r = preuve(&b, &node, &truque(&b, "liste", "echo intrus > \"$REFERENCES_VIDEOS/les-moulins/intrus.txt\""));
    assert!(r.sortie.contains("\nÉcrit pendant la preuve : les-moulins/intrus.txt\n"), "{}", r.sortie);
    assert!(!r.reussie);
    fs::remove_file(b.videos.join("les-moulins/intrus.txt")).unwrap();

    let r = preuve(&b, &node, &truque(&b, "fiche", r#"case "$*" in *essai*) echo "La fiche de essai est illisible." >&2; exit 1 ;; esac"#));
    assert!(r.sortie.contains("\nNON LUE    fiche essai : La fiche de essai est illisible.\nlues       2 fiches sur 3 par la nouvelle commande\n"), "{}", r.sortie);
    assert!(r.sortie.ends_with("\nPreuve non faite : 1 différence.\n"), "{}", r.sortie);
}

#[test]
fn la_preuve_prend_un_chemin_relatif_et_s_arrete_si_le_programme_ne_se_lance_pas() {
    let Some((b, node)) = bibliotheque() else { return };
    let dossier = b.videos.parent().unwrap();
    std::os::unix::fs::symlink(NOUVEAU, dossier.join("reference-ici")).unwrap();

    let r = preuve_depuis(&b, &node, dossier, "reference-ici");
    assert!(r.reussie, "{}{}", r.sortie, r.erreur);
    assert!(r.sortie.ends_with("\nPreuve faite : l'ancien outil et le nouveau disent la même chose.\n"), "{}", r.sortie);

    // Un fichier qui n'est pas un programme : la preuve s'arrête et le dit, elle ne compte pas quinze différences.
    fs::write(dossier.join("pas-un-programme"), "du texte").unwrap();
    let r = preuve_depuis(&b, &node, dossier, "pas-un-programme");
    assert!(!r.reussie);
    assert_eq!(r.sortie, "");
    assert!(r.erreur.starts_with(&format!("Le programme Rust ne se lance pas : {}\n", dossier.join("pas-un-programme").display())), "{}", r.erreur);
    assert_eq!(Banc::noms(&provisoire(&b)), [] as [&str; 0], "la copie est retirée");
}

#[test]
fn la_preuve_demande_le_programme_rust_quand_il_manque() {
    let Some((b, node)) = bibliotheque() else { return };

    let r = preuve(&b, &node, "/nulle/part/reference");

    assert!(!r.reussie);
    assert_eq!(r.sortie, "");
    assert_eq!(r.erreur, "Le programme Rust est introuvable : /nulle/part/reference\nFabrique-le (cargo build --release -p commande), ou donne son chemin : node preuve.mjs --programme <chemin>.\n");
}
