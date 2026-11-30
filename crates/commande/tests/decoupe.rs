//! C254 : les images d'une vidéo. « decouper » la redécoupe en images sur le PC et en garde dix au plus, réparties, dans le dépôt ;
//! « capturer » ajoute l'image d'une seconde précise. Les deux lancent ffmpeg : sur un vrai petit film, fabriqué pour l'essai.
//! Sans ffmpeg sur la machine, ces essais sautent.
mod banc;
use banc::Banc;
use serde_json::{Value, json};
use std::path::PathBuf;

const TROIS_PLANS: [&str; 3] = ["color=black:s=320x240:r=10:d=2", "color=white:s=320x240:r=10:d=2", "smptebars=s=320x240:r=10:d=2"];

/// Une vidéo de trois plans, déjà découpée une première fois : une image d'alors est gardée, à côté d'une photo ajoutée.
fn balade(plans: &[&str]) -> Option<Banc> {
    if !banc::ffmpeg() {
        return None;
    }
    let b = Banc::nouveau();
    b.fiche("une-balade", r#"{ "plateforme": "youtube", "titre": "Une balade", "photos": { "pont.jpg": "pinterest" } }"#);
    b.ecrire("references/une-balade/images/pont.jpg", "photo");
    b.ecrire("references/une-balade/images/009m59s.jpg", "gardée avant");
    b.film("une-balade", plans);
    std::fs::create_dir_all(b.videos.join("une-balade/plans")).unwrap();
    std::fs::write(b.videos.join("une-balade/plans/009m59s.jpg"), "découpée avant").unwrap();
    Some(b)
}

fn sur_le_pc(b: &Banc) -> PathBuf {
    b.videos.join("une-balade/plans")
}

fn gardees(b: &Banc) -> PathBuf {
    b.depot.join("references/une-balade/images")
}

fn json_de(b: &Banc, args: &[&str]) -> Value {
    let r = b.commande(args);
    assert!(r.reussie, "{}", r.erreur);
    serde_json::from_str(&r.sortie).unwrap_or_else(|e| panic!("{e} : {}", r.sortie))
}

#[test]
fn decouper_sort_une_image_par_plan_nommee_par_sa_seconde() {
    let Some(b) = balade(&TROIS_PLANS) else { return };

    let r = b.commande(&["decouper", "une-balade"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, "3 images découpées, 3 gardées dans le dépôt\n");
    // Les images d'avant laissent la place aux nouvelles, sur le PC comme dans le dépôt ; la photo ajoutée reste.
    assert_eq!(Banc::noms(&sur_le_pc(&b)), ["000m00s.jpg", "000m02s.jpg", "000m04s.jpg"]);
    assert_eq!(Banc::noms(&gardees(&b)), ["000m00s.jpg", "000m02s.jpg", "000m04s.jpg", "pont.jpg"]);
    for dossier in [sur_le_pc(&b), gardees(&b)] {
        assert_eq!(std::fs::read(dossier.join("000m02s.jpg")).unwrap()[..2], [0xff, 0xd8], "un vrai JPEG");
    }
}

#[test]
fn decouper_repond_en_json_et_un_autre_seuil_change_le_nombre_d_images() {
    let Some(b) = balade(&TROIS_PLANS) else { return };

    assert_eq!(json_de(&b, &["decouper", "une-balade", "--json"]), json!({ "decoupees": 3, "images": ["000m00s.jpg", "000m02s.jpg", "000m04s.jpg"] }));
    // Un seuil qu'aucun changement de plan n'atteint : seule la première image reste.
    assert_eq!(json_de(&b, &["decouper", "une-balade", "--seuil", "1.1", "--json"]), json!({ "decoupees": 1, "images": ["000m00s.jpg"] }));
    assert_eq!(b.commande(&["decouper", "une-balade", "--seuil=1.1"]).sortie, "1 image découpée, 1 gardée dans le dépôt\n");
    assert_eq!(Banc::noms(&gardees(&b)), ["000m00s.jpg", "pont.jpg"]);
}

#[test]
fn un_plan_fixe_tres_long_donne_quand_meme_une_image_toutes_les_30_secondes() {
    let Some(b) = balade(&["color=gray:s=160x120:r=2:d=70"]) else { return };

    assert_eq!(json_de(&b, &["decouper", "une-balade", "--json"])["images"], json!(["000m00s.jpg", "000m30s.jpg", "001m00s.jpg"]));
}

#[test]
fn decouper_garde_dix_images_au_plus_reparties_comme_l_outil_node() {
    // Douze plans : noir, blanc, noir, blanc…
    let douze: Vec<String> = (0..12).map(|n| format!("color={}:s=160x120:r=10:d=1.2", if n % 2 == 0 { "black" } else { "white" })).collect();
    let douze: Vec<&str> = douze.iter().map(String::as_str).collect();
    let Some(b) = balade(&douze) else { return };

    let r = json_de(&b, &["decouper", "une-balade", "--json"]);

    let images: Vec<&str> = r["images"].as_array().unwrap().iter().map(|i| i.as_str().unwrap()).collect();
    let plans = Banc::noms(&sur_le_pc(&b));
    assert_eq!((r["decoupees"].clone(), plans.len(), images.len()), (json!(12), 12, 10));
    assert_eq!((images[0], images[9]), (plans[0].as_str(), plans[11].as_str()), "la première et la dernière sont gardées");
    let Some(node) = banc::node() else { return };
    let script = "import(require('node:url').pathToFileURL(process.argv[2]).href).then((m) => console.log(m.repartir(JSON.parse(process.argv[1]), 10).join(',')))";
    let outil = format!("{}/../../outil/reference.mjs", env!("CARGO_MANIFEST_DIR"));
    let par_node = std::process::Command::new(&node).args(["-e", script, &json!(plans).to_string(), &outil]).output().unwrap();
    assert_eq!(images.join(","), String::from_utf8(par_node.stdout).unwrap().trim());
}

#[test]
fn decouper_refuse_ce_qui_ne_se_decoupe_pas() {
    let Some(b) = balade(&TROIS_PLANS) else { return };
    b.fiche("peintres", r#"{ "plateforme": "images", "titre": "Peintres" }"#);
    b.fiche("sans-video", r#"{ "plateforme": "youtube", "titre": "Sans vidéo" }"#);
    const SEUIL: &str = "Donne un nombre entre 0.05 et 1 ; 0.3 convient à la plupart des vidéos.\n";

    assert_eq!(b.commande(&["decouper", "une-balade", "--seuil", "0"]).erreur, format!("Seuil refusé : 0\n{SEUIL}"));
    assert_eq!(b.commande(&["decouper", "une-balade", "--seuil=-1"]).erreur, format!("Seuil refusé : -1\n{SEUIL}"));
    // Le seuil entre dans une expression de ffmpeg : un nombre, rien d'autre.
    assert_eq!(b.commande(&["decouper", "une-balade", "--seuil", "0.3)+1"]).erreur, "L'argument « threshold » de « cut » doit être un nombre.\n");
    assert_eq!(b.commande(&["decouper", "peintres"]).erreur, "Peintres est une collection d'images : elle n'a pas de vidéo.\n");
    assert_eq!(b.commande(&["decouper", "sans-video"]).erreur, "La vidéo de sans-video n'est pas sur ce PC.\nFais-la d'abord venir ici : commande « add », avec son lien.\n");
    assert_eq!(b.commande(&["decouper", "nulle-part"]).erreur, "Référence inconnue : nulle-part\nLes noms sont ceux de la commande « list ».\n");
    // Rien n'a bougé.
    assert_eq!(Banc::noms(&sur_le_pc(&b)), ["009m59s.jpg"]);
    assert_eq!(Banc::noms(&gardees(&b)), ["009m59s.jpg", "pont.jpg"]);
}

#[test]
fn un_decoupage_rate_laisse_les_images_d_avant() {
    let Some(b) = balade(&TROIS_PLANS) else { return };

    let sans_ffmpeg = b.commande_avec(("FFMPEG", "ffmpeg-absent"), &["decouper", "une-balade"]);

    assert_eq!(sans_ffmpeg.erreur, "ffmpeg introuvable (ffmpeg-absent).\nInstalle-le : winget install Gyan.FFmpeg, puis rouvre le terminal.\n");
    // Une vidéo abîmée : ffmpeg échoue, et dit pourquoi dans sa dernière ligne.
    std::fs::write(b.videos.join("une-balade/video.mkv"), "ceci n'est pas une vidéo").unwrap();
    let abimee = b.commande(&["decouper", "une-balade"]);
    assert!(!abimee.reussie);
    assert!(abimee.erreur.starts_with("ffmpeg n'a pas pu découper la vidéo de une-balade : "), "{}", abimee.erreur);
    assert!(abimee.erreur.ends_with("\nVérifie que la vidéo se lit, puis relance.\n"), "{}", abimee.erreur);
    assert_eq!(std::fs::read_to_string(sur_le_pc(&b).join("009m59s.jpg")).unwrap(), "découpée avant");
    assert_eq!(Banc::noms(&b.videos.join("une-balade")), ["plans", "video.mkv"], "aucun dossier de travail ne traîne");
    assert_eq!(Banc::noms(&gardees(&b)), ["009m59s.jpg", "pont.jpg"]);
}

#[test]
fn capturer_ajoute_l_image_d_une_seconde_sur_le_pc() {
    let Some(b) = balade(&TROIS_PLANS) else { return };

    let r = b.commande(&["capturer", "une-balade", "--seconde", "3.4"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, "Image capturée : 000m03s.jpg\n");
    assert_eq!(Banc::noms(&sur_le_pc(&b)), ["000m03s.jpg", "009m59s.jpg"]);
    assert_eq!(std::fs::read(sur_le_pc(&b).join("000m03s.jpg")).unwrap()[..2], [0xff, 0xd8], "un vrai JPEG");
    // Elle attend sur le PC : c'est « fiche --images » qui la garde.
    assert_eq!(Banc::noms(&gardees(&b)), ["009m59s.jpg", "pont.jpg"]);
    assert_eq!(json_de(&b, &["capturer", "une-balade", "--seconde", "5", "--json"]), json!({ "image": "000m05s.jpg" }));
    assert_eq!(json_de(&b, &["fiche", "une-balade", "--images", "000m03s.jpg,000m05s.jpg", "--json"])["images"], json!(["000m03s.jpg", "000m05s.jpg"]));
}

#[test]
fn capturer_refuse_une_seconde_qui_n_en_est_pas_une() {
    let Some(b) = balade(&TROIS_PLANS) else { return };
    b.fiche("sans-video", r#"{ "plateforme": "youtube", "titre": "Sans vidéo" }"#);

    assert_eq!(b.commande(&["capturer", "une-balade"]).erreur, "Il manque la seconde à capturer.\nPar exemple : reference capture une-balade --second 134.5.\n");
    assert_eq!(b.commande(&["capturer", "une-balade", "--seconde=-1"]).erreur, "Seconde refusée : -1\nDonne un nombre de secondes, zéro ou plus.\n");
    assert_eq!(b.commande(&["capturer", "une-balade", "--seconde", "bientôt"]).erreur, "L'argument « second » de « capture » doit être un nombre.\n");
    assert_eq!(b.commande(&["capturer", "sans-video", "--seconde", "1"]).erreur, "La vidéo de sans-video n'est pas sur ce PC.\nFais-la d'abord venir ici : commande « add », avec son lien.\n");
    // Après la fin du film, ffmpeg ne rend aucune image.
    let apres = b.commande(&["capturer", "une-balade", "--seconde", "600"]);
    assert_eq!(apres.erreur, "Aucune image à la seconde 600 : la vidéo est plus courte, ou ne se lit pas.\nChoisis une seconde dans la vidéo.\n");
    assert_eq!(Banc::noms(&sur_le_pc(&b)), ["009m59s.jpg"]);
}

/// C283 : les refus de « cut » et de « capture », en anglais.
#[test]
fn decouper_et_capturer_refusent_en_anglais() {
    let b = Banc::nouveau();
    b.fiche("peintres", r#"{ "plateforme": "images", "titre": "Peintres" }"#);
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=c", "plateforme": "youtube", "titre": "Une balade" }"#);
    assert_eq!(b.anglais(&["cut", "peintres"]).erreur, "Peintres is an image collection: it has no video.\n");
    assert_eq!(b.anglais(&["cut", "une-balade"]).erreur, "The video of une-balade is not on this PC.\nBring it here first: the “add” command, with its link.\n");
    std::fs::create_dir_all(b.videos.join("une-balade")).unwrap();
    std::fs::write(b.videos.join("une-balade/video.mkv"), "vidéo").unwrap();
    assert_eq!(b.anglais(&["cut", "une-balade", "--threshold", "0"]).erreur, "Threshold refused: 0\nGive a number between 0.05 and 1; 0.3 suits most videos.\n");
    assert_eq!(b.anglais(&["capture", "une-balade"]).erreur, "The second to capture is missing.\nFor example: reference capture une-balade --second 134.5.\n");
    assert_eq!(b.anglais(&["capture", "une-balade", "--second=-1"]).erreur, "Second refused: -1\nGive a number of seconds, zero or more.\n");
}
