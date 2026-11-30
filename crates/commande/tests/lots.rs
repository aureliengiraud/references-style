//! C255 : une chaîne YouTube par lots. Au plus « max » vidéos par passage ; ce qui est déjà là n'est pas refait, donc relancer
//! la même commande reprend où le lot s'est arrêté. Une vidéo en panne est notée et le lot continue ; une plateforme qui
//! bloque arrête le lot. yt-dlp est joué par un faux (un script sh, sans réseau) : ces essais tournent sous Linux.
#![cfg(unix)]
mod banc;
use banc::{Banc, FauxYtDlp};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const CHAINE: &str = "https://www.youtube.com/@carto";
/// Ce que la chaîne montre : une ligne « identifiant<tab>titre » par vidéo. Une fois ajoutée, chacune s'appelle « Tuto <identifiant> ».
const LISTE: (&str, &str) = ("FAUX_LISTE", "carte000001\tHow to Fly a Camera Over a Map\nmontage0002\tEditing Tips for Beginners\ncarte000003\tGEOlayers 3: Every Button Explained");
const SERIE: &str = "Tutoriel · explication · GEOlayers";
const BLOQUEE: &str = "GEOlayers 3: Every Button Explained : La plateforme bloque le téléchargement : elle demande une connexion ou limite les robots. \
    Réessaie dans une heure. En attendant, l'extension « Transcript YouTube en un clic » copie le transcript sans rien télécharger.";

/// Un passage sur la chaîne, sans pause entre deux vidéos.
fn lot(e: &FauxYtDlp, faux: &[(&str, &str)], args: &[&str]) -> Value {
    e.json(&[&[LISTE], faux].concat(), &[&["lot", CHAINE, "--pause", "0"], args].concat())
}

fn bilan(trouvees: u32, deja: u32, ajoutees: &[&str], restent: u32) -> Value {
    json!({ "trouvees": trouvees, "deja": deja, "ajoutees": ajoutees, "erreurs": [], "restent": restent, "arret": null })
}

#[test]
fn lot_en_textes_seulement_les_premieres_videos_puis_la_suite_en_relancant_rien_n_est_refait() {
    let Some(e) = FauxYtDlp::nouveau() else { return };
    let textes = |max: &'static str| ["--textes", "--serie", SERIE, "--max", max];

    assert_eq!(lot(&e, &[], &textes("0")), bilan(3, 0, &[], 3));
    assert_eq!(e.appels(), [format!("liste {CHAINE}/videos")], "compter ne télécharge rien");

    assert_eq!(lot(&e, &[], &textes("2")), bilan(3, 0, &["tuto-carte000001", "tuto-montage0002"], 1));
    assert_eq!(e.b.json("references/tuto-carte000001/reference.json")["serie"], SERIE);
    assert!(e.b.lire("references/tuto-carte000001/transcript.md").contains("hello everyone"));
    assert!(!e.b.videos.join("tuto-carte000001/video.mkv").exists());

    assert_eq!(lot(&e, &[], &textes("2")), bilan(3, 2, &["tuto-carte000003"], 0));
    assert_eq!(lot(&e, &[], &textes("2")), bilan(3, 3, &[], 0));
    assert_eq!(e.appels().iter().filter(|a| a.starts_with("textes ")).count(), 3, "une seule demande par vidéo");
}

#[test]
fn lot_lit_l_onglet_videos_d_une_chaine_et_garde_les_titres_qui_portent_un_des_mots() {
    let Some(e) = FauxYtDlp::nouveau() else { return };
    let trouvees = |lien: &str, plus: &[&str]| e.json(&[LISTE], &[&["lot", lien, "--max", "0"], plus].concat())["trouvees"].clone();

    assert_eq!(trouvees(CHAINE, &[]), 3);
    // Les majuscules et les accents ne comptent pas.
    assert_eq!(trouvees(&format!("{CHAINE}/"), &["--mots", "MAP,géolayers"]), 2);
    assert_eq!(trouvees(CHAINE, &["--mots", "montagne"]), 0);
    trouvees("https://www.youtube.com/channel/UCabc", &[]);
    trouvees("https://www.youtube.com/playlist?list=PL123", &[]);
    trouvees(&format!("{CHAINE}/streams"), &[]);
    trouvees(&format!("{CHAINE}?si=partage"), &[]);
    trouvees("https://www.youtube.com/c/carto", &[]);
    trouvees("https://www.youtube.com/user/carto/", &[]);
    // L'onglet « Vidéos » d'une chaîne : sans les Shorts ni les directs. Une liste de lecture ou un onglet choisi restent tels quels.
    assert_eq!(e.appels(), [
        format!("liste {CHAINE}/videos"), format!("liste {CHAINE}/videos"), format!("liste {CHAINE}/videos"), "liste https://www.youtube.com/channel/UCabc/videos".into(),
        "liste https://www.youtube.com/playlist?list=PL123".into(), format!("liste {CHAINE}/streams"), format!("liste {CHAINE}/videos?si=partage"),
        "liste https://www.youtube.com/c/carto/videos".into(), "liste https://www.youtube.com/user/carto/videos".into(),
    ]);
}

#[test]
fn lot_refuse_un_lien_hors_youtube_et_dit_quand_la_chaine_est_vide_ou_introuvable() {
    let Some(e) = FauxYtDlp::nouveau() else { return };
    let erreur = |faux: &[(&str, &str)], lien: &str| e.commande(faux, &["lot", lien, "--textes"]).erreur;

    for lien in ["https://exemple.fr/chaine", "https://www.instagram.com/carto/", "http://www.youtube.com/@carto", "https://www.youtube.com.exemple.fr/@carto", ""] {
        assert_eq!(erreur(&[LISTE], lien), format!("Lien refusé : {lien}\nDonne le lien d'une chaîne ou d'une liste de lecture YouTube.\n"), "{lien}");
    }
    assert_eq!(e.appels(), [] as [&str; 0], "yt-dlp n'a jamais été lancé");
    assert_eq!(erreur(&[("FAUX_LISTE", "pas une ligne de vidéo")], CHAINE), "Aucune vidéo trouvée à cette adresse.\nVérifie le lien de la chaîne dans le navigateur.\n");
    let introuvable = erreur(&[("FAUX_ERREUR", "ERROR: [youtube:tab] @carto: HTTP Error 404: Not Found")], CHAINE);
    assert!(introuvable.ends_with("Vidéo introuvable ou retirée par son auteur.\nVérifie le lien dans le navigateur.\n"), "{introuvable}");
    let sans = e.b.commande_avec(("YT_DLP", "yt-dlp-absent"), &["lot", CHAINE]).erreur;
    assert!(sans.starts_with("yt-dlp introuvable (yt-dlp-absent).\n"), "{sans}");
    assert_eq!(Banc::noms(&e.b.depot.join("references")), ["_modele"]);
}

#[test]
fn lot_refuse_un_nombre_de_videos_qui_n_en_est_pas_un() {
    let Some(e) = FauxYtDlp::nouveau() else { return };
    let erreur = |max: &str| e.commande(&[LISTE], &["lot", CHAINE, "--textes", "--max", max]).erreur;

    assert_eq!(erreur("-1"), "Nombre refusé : -1\nDonne le nombre de vidéos à prendre dans ce passage, par exemple 20 ; 0 compte sans rien prendre.\n");
    assert_eq!(erreur("deux"), "L'argument « max » de « batch » doit être un nombre entier.\n");
    assert_eq!(erreur("2.5"), "L'argument « max » de « batch » doit être un nombre entier.\n");
    assert_eq!(e.appels(), [] as [&str; 0], "yt-dlp n'a jamais été lancé");
}

#[test]
fn une_video_retiree_est_notee_et_le_lot_continue_un_blocage_arrete_le_lot_qui_reprend_au_passage_suivant() {
    let Some(e) = FauxYtDlp::nouveau() else { return };
    let retiree = json!([{ "lien": "https://www.youtube.com/watch?v=carte000001", "titre": "How to Fly a Camera Over a Map", "raison": "Vidéo introuvable ou retirée par son auteur." }]);

    let r = e.commande(&[LISTE, ("FAUX_RETIREE", "carte000001"), ("FAUX_BLOQUE", "carte000003")], &["lot", CHAINE, "--pause", "0", "--textes", "--json"]);

    assert!(!r.reussie, "un arrêt se voit au code de sortie de la commande");
    let bilan: Value = serde_json::from_str(&r.sortie).unwrap_or_else(|e| panic!("{e} : {}", r.sortie));
    assert_eq!(bilan, json!({ "trouvees": 3, "deja": 0, "ajoutees": ["tuto-montage0002"], "erreurs": retiree, "restent": 1, "arret": BLOQUEE }));
    // L'avancement se dit à côté de la réponse, une ligne par vidéo.
    for ligne in ["1/3 en panne : How to Fly a Camera Over a Map (Vidéo introuvable ou retirée par son auteur.)\n", "2/3 tuto-montage0002\n"] {
        assert!(r.erreur.contains(ligne), "il manque « {ligne} » dans : {}", r.erreur);
    }
    assert_eq!(Banc::noms(&e.b.depot.join("references")), ["_modele", "tuto-montage0002"], "la vidéo bloquée n'a rien laissé");
    assert_eq!(Banc::noms(&e.b.videos), ["tuto-montage0002"]);

    // Plus tard, la plateforme ne bloque plus : le passage suivant prend ce qui restait.
    let suite = lot(&e, &[("FAUX_RETIREE", "carte000001")], &["--textes"]);
    assert_eq!(suite, json!({ "trouvees": 3, "deja": 1, "ajoutees": ["tuto-carte000003"], "erreurs": retiree, "restent": 0, "arret": null }));
}

#[test]
fn un_lot_en_videos_apres_un_lot_en_textes_complete_les_memes_references() {
    let Some(e) = FauxYtDlp::nouveau() else { return };
    lot(&e, &[], &["--mots", "map", "--textes"]);

    assert_eq!(lot(&e, &[], &["--mots", "map"]), bilan(1, 0, &["tuto-carte000001"], 0));

    assert!(e.b.videos.join("tuto-carte000001/video.mkv").is_file());
    assert_eq!(Banc::noms(&e.b.depot.join("references/tuto-carte000001/images")), ["000m00s.jpg", "000m02s.jpg", "000m04s.jpg"]);
    assert_eq!(Banc::noms(&e.b.depot.join("references")), ["_modele", "tuto-carte000001"]);
    assert_eq!(lot(&e, &[], &["--mots", "map"]), bilan(1, 1, &[], 0));
}

#[test]
fn lot_se_lit_en_une_ligne_de_bilan_plus_les_pannes_et_l_arret() {
    let Some(e) = FauxYtDlp::nouveau() else { return };
    let passage = |faux: &[(&str, &str)], plus: &[&str]| e.commande(&[&[LISTE], faux].concat(), &[&["lot", CHAINE, "--textes", "--mots", "map,geolayers", "--serie", SERIE, "--pause", "0"], plus].concat());

    let un = passage(&[], &["--max", "1"]);
    assert!(un.reussie, "{}", un.erreur);
    assert_eq!(un.sortie, "2 vidéos trouvées, 1 ajoutée, 0 déjà là, 1 reste à prendre : relance la même commande.\n");
    assert!(e.b.commande(&["liste"]).sortie.contains(&format!("tuto-carte000001\tTuto carte000001\tCarto\thttps://www.youtube.com/watch?v=carte000001\t{SERIE}\n")));

    let bloque = passage(&[("FAUX_BLOQUE", "carte000003")], &[]);
    assert!(!bloque.reussie);
    assert_eq!(bloque.sortie, format!("2 vidéos trouvées, 0 ajoutée, 1 déjà là, 1 reste à prendre : relance la même commande.\nArrêt : {BLOQUEE}\n"));

    let en_panne = passage(&[("FAUX_RETIREE", "carte000003")], &[]);
    assert!(en_panne.reussie, "une vidéo en panne n'est pas un arrêt");
    assert_eq!(en_panne.sortie, "2 vidéos trouvées, 0 ajoutée, 1 déjà là, 0 reste à prendre.\nEn panne : GEOlayers 3: Every Button Explained (Vidéo introuvable ou retirée par son auteur.)\n");

    assert_eq!(passage(&[], &[]).sortie, "2 vidéos trouvées, 1 ajoutée, 1 déjà là, 0 reste à prendre.\n");
}

#[test]
fn la_plateforme_souffle_entre_deux_videos_pas_avant_la_premiere_ni_apres_la_derniere() {
    let Some(e) = FauxYtDlp::nouveau() else { return };

    let debut = Instant::now();
    e.json(&[LISTE], &["lot", CHAINE, "--textes", "--max", "1", "--pause", "30"]);
    assert!(debut.elapsed() < Duration::from_secs(20), "une seule vidéo : pas de pause");

    let debut = Instant::now();
    e.json(&[LISTE], &["lot", CHAINE, "--textes", "--max", "2", "--pause", "1"]);
    assert!(debut.elapsed() >= Duration::from_secs(1), "une seconde entre les deux vidéos");
}

#[test]
fn le_lot_se_lit_en_anglais() {
    let Some(e) = FauxYtDlp::nouveau() else { return };
    let passage = |faux: &[(&str, &str)], plus: &[&str]| e.commande(&[&[banc::ANGLAIS, LISTE], faux].concat(), &[&["batch", CHAINE, "--text-only", "--words", "map,geolayers", "--pause", "0"], plus].concat());

    assert_eq!(passage(&[], &["--max", "1"]).sortie, "2 videos found, 1 added, 0 already there, 1 left to take: run the same command again.\n");

    let bloque = passage(&[("FAUX_BLOQUE", "carte000003")], &[]);
    assert_eq!(bloque.sortie, "2 videos found, 0 added, 1 already there, 1 left to take: run the same command again.\n\
        Stop: GEOlayers 3: Every Button Explained: The platform blocks the download: it asks for a sign-in or limits robots. \
        Try again in an hour. Meanwhile, the “Transcript YouTube en un clic” extension copies the transcript without downloading anything.\n");

    let en_panne = passage(&[("FAUX_RETIREE", "carte000003")], &[]);
    assert_eq!(en_panne.sortie, "2 videos found, 0 added, 1 already there, 0 left to take.\nFailed: GEOlayers 3: Every Button Explained (Video not found or removed by its author.)\n");
    assert!(en_panne.erreur.contains("1/1 failed: GEOlayers 3: Every Button Explained (Video not found or removed by its author.)\n"), "{}", en_panne.erreur);

    assert_eq!(passage(&[], &["--max", "-1"]).erreur, "Number refused: -1\nGive the number of videos to take in this pass, for example 20; 0 counts without taking anything.\n");
    assert_eq!(e.commande(&[banc::ANGLAIS], &["batch", "https://example.org/x"]).erreur, "Link refused: https://example.org/x\nGive the link of a YouTube channel or playlist.\n");
}
