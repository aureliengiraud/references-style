//! C254 : des images entrent dans la bibliothèque. Des fichiers du PC deviennent une collection (un artiste, un thème) ou
//! les photos ajoutées à la fiche d'une vidéo : une copie légère dans le dépôt, l'original sur le PC.
//! Une image choisie sur le web entre par son adresse. Le vrai ffmpeg allège les images ; rien ne sort de cette machine :
//! le « web » est un petit site d'essai lancé ici.
mod banc;
use banc::{Banc, Site, fabriquer_image};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Une bibliothèque vide, et un dossier « ailleurs » sur le PC d'où viennent les images. Rien sans ffmpeg.
fn essai() -> Option<(Banc, PathBuf)> {
    banc::ffmpeg().then(|| {
        let b = Banc::nouveau();
        let ailleurs = b.videos.parent().unwrap().join("ailleurs");
        (b, ailleurs)
    })
}

fn importer(b: &Banc, args: &[&str]) -> Value {
    let r = b.commande(&[&["importer"], args, &["--json"]].concat());
    assert!(r.reussie, "{}", r.erreur);
    serde_json::from_str(&r.sortie).unwrap_or_else(|e| panic!("{e} : {}", r.sortie))
}

fn hauteur(fichier: &Path) -> u32 {
    let r = Command::new("ffprobe").args(["-v", "error", "-show_entries", "stream=height", "-of", "csv=p=0"]).arg(fichier).output().unwrap();
    String::from_utf8_lossy(&r.stdout).trim().parse().unwrap_or_else(|_| panic!("ffprobe n'a pas lu {} : {}", fichier.display(), String::from_utf8_lossy(&r.stderr)))
}

/// Une vidéo de la bibliothèque, avec une image de plan gardée.
fn video(b: &Banc) {
    b.fiche("cartes-qui-mentent", r#"{ "url": "https://www.youtube.com/watch?v=abc", "plateforme": "youtube", "titre": "Cartes qui mentent" }"#);
    b.ecrire("references/cartes-qui-mentent/images/000m03s.jpg", "image");
}

#[test]
fn des_images_deviennent_une_collection_legeres_dans_le_depot_les_originaux_sur_le_pc() {
    let Some((b, ailleurs)) = essai() else { return };
    let halo = fabriquer_image(&ailleurs, "Halo Concept 01.png", "640x1080");

    let r = importer(&b, &[&halo, &fabriquer_image(&ailleurs, "désert.png", "320x200"), "--nom", " Jamie Jones ", "--source", "web", "--auteur", "Jamie Jones"]);

    assert_eq!(r, json!({ "nom": "jamie-jones", "images": ["desert.jpg", "halo-concept-01.jpg"], "refusees": [] }));
    let fiche = b.json("references/jamie-jones/reference.json");
    let jour = fiche["ajoute_le"].as_str().unwrap();
    assert!(jour.len() == 10 && jour.split('-').all(|n| n.parse::<u32>().is_ok()), "{jour}");
    assert_eq!(fiche, json!({ "plateforme": "images", "titre": "Jamie Jones", "auteur": "Jamie Jones", "source": "web", "ajoute_le": jour, "pourquoi": "" }));
    let images = b.depot.join("references/jamie-jones/images");
    assert_eq!(Banc::noms(&images), ["desert.jpg", "halo-concept-01.jpg"]);
    assert_eq!(std::fs::read(images.join("desert.jpg")).unwrap()[..2], [0xff, 0xd8], "un JPEG");
    assert_eq!(hauteur(&images.join("halo-concept-01.jpg")), 720, "720 de haut au plus");
    assert_eq!(hauteur(&images.join("desert.jpg")), 200, "une petite image n'est pas agrandie");
    assert_eq!(Banc::noms(&b.videos.join("jamie-jones/originaux")), ["Halo Concept 01.png", "désert.png"]);
    assert!(Path::new(&halo).is_file(), "un fichier désigné est copié : il reste où il était");
}

#[test]
fn importer_se_lit_en_une_ligne_plus_une_par_image_refusee() {
    let Some((b, ailleurs)) = essai() else { return };
    std::fs::create_dir_all(&ailleurs).unwrap();
    std::fs::write(ailleurs.join("notes.txt"), "x").unwrap();

    let r = b.commande(&["importer", &fabriquer_image(&ailleurs, "digue.png", "320x200"), &fabriquer_image(&ailleurs, "canal.webp", "320x200"), &ailleurs.join("notes.txt").display().to_string(), "--nom", "Essai"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, "essai : 2 images ajoutées (canal.jpg, digue.jpg)\nrefusée : notes.txt (ce n'est pas une image jpg, png ou webp)\n");
}

#[test]
fn une_deuxieme_fois_les_images_s_ajoutent_un_nom_deja_pris_recoit_un_numero_la_fiche_ne_bouge_pas() {
    let Some((b, ailleurs)) = essai() else { return };
    importer(&b, &[&fabriquer_image(&ailleurs.join("un"), "halo.png", "320x200"), "--nom", "Jamie Jones", "--source", "web"]);
    b.fiche("jamie-jones", r#"{"plateforme":"images","titre":"Jamie Jones","source":"web","pourquoi":"Ses grandes formes"}"#);

    let r = importer(&b, &[&fabriquer_image(&ailleurs.join("deux"), "halo.png", "200x320"), "--nom", "jamie jones", "--source", "pinterest"]);

    assert_eq!(r["images"], json!(["halo-2.jpg"]));
    assert_eq!(Banc::noms(&b.depot.join("references/jamie-jones/images")), ["halo-2.jpg", "halo.jpg"]);
    assert_eq!(Banc::noms(&b.videos.join("jamie-jones/originaux")), ["halo-2.png", "halo.png"]);
    assert_eq!(b.lire("references/jamie-jones/reference.json"), r#"{"plateforme":"images","titre":"Jamie Jones","source":"web","pourquoi":"Ses grandes formes"}"#, "la fiche n'est pas réécrite");
}

#[test]
fn un_original_deja_la_sous_le_meme_nom_n_est_jamais_ecrase() {
    let Some((b, ailleurs)) = essai() else { return };
    // Un original resté sur le PC après que son image a quitté la collection.
    b.fiche("essai", r#"{ "plateforme": "images", "titre": "Essai" }"#);
    std::fs::create_dir_all(b.videos.join("essai/originaux")).unwrap();
    std::fs::write(b.videos.join("essai/originaux/halo.png"), "le premier halo").unwrap();
    std::fs::write(b.videos.join("essai/originaux/halo-2.png"), "le deuxième halo").unwrap();

    let r = importer(&b, &[&fabriquer_image(&ailleurs, "halo.png", "320x200"), "--nom", "Essai"]);

    assert_eq!(r["images"], json!(["halo.jpg"]));
    assert_eq!(Banc::noms(&b.videos.join("essai/originaux")), ["halo-2.png", "halo-3.png", "halo.png"]);
    assert_eq!(std::fs::read_to_string(b.videos.join("essai/originaux/halo.png")).unwrap(), "le premier halo");
    assert_eq!(std::fs::read_to_string(b.videos.join("essai/originaux/halo-2.png")).unwrap(), "le deuxième halo");
}

#[test]
fn sans_ffmpeg_rien_n_entre_et_le_message_dit_comment_l_installer() {
    let Some((b, ailleurs)) = essai() else { return };

    let r = b.commande_avec(("FFMPEG", "ffmpeg-absent"), &["importer", &fabriquer_image(&ailleurs, "a.png", "320x200"), "--nom", "Essai"]);

    assert_eq!(r.erreur, "ffmpeg introuvable (ffmpeg-absent).\nInstalle-le : winget install Gyan.FFmpeg, puis rouvre le terminal.\n");
    assert!(!b.depot.join("references/essai").exists() && !b.videos.join("essai").exists(), "pas de collection vide");
}

/// Le faux ffmpeg est un script sh : cet essai tourne sous Linux (le cloud, la CI), pas sous Windows.
#[cfg(unix)]
#[test]
fn une_copie_legere_ratee_ne_reste_pas_dans_le_depot() {
    use std::os::unix::fs::PermissionsExt;
    let Some((b, ailleurs)) = essai() else { return };
    b.fiche("essai", r#"{ "plateforme": "images", "titre": "Essai" }"#);
    // Un ffmpeg qui commence à écrire, puis casse (une image abîmée, un disque plein).
    let image = fabriquer_image(&ailleurs, "a.png", "320x200");
    let faux = ailleurs.join("ffmpeg-qui-casse");
    std::fs::write(&faux, "#!/bin/sh\nfor dernier; do :; done\necho morceau > \"$dernier\"\nexit 1\n").unwrap();
    std::fs::set_permissions(&faux, std::fs::Permissions::from_mode(0o755)).unwrap();

    let r = b.commande_avec(("FFMPEG", &faux.display().to_string()), &["importer", &image, "--nom", "Essai"]);

    assert_eq!(r.erreur, "Aucune image importée (a.png : ffmpeg n'a pas pu la lire).\nDonne des fichiers jpg, png ou webp, ou un dossier qui en contient.\n");
    assert_eq!(Banc::noms(&b.depot.join("references/essai/images")), [] as [&str; 0], "pas de morceau d'image dans la collection");
}

#[test]
fn sans_chemin_les_images_du_dossier_a_trier_passent_dans_la_collection_et_le_dossier_se_vide() {
    let Some((b, _)) = essai() else { return };
    let a_trier = b.videos.join("_a-trier");
    fabriquer_image(&a_trier, "brume 1.png", "320x200");
    fabriquer_image(&a_trier, "brume 2.jpg", "320x200");
    std::fs::write(a_trier.join("notes.txt"), "pas une image").unwrap();

    let r = importer(&b, &["--nom", "Brume", "--source", "midjourney"]);

    assert_eq!(r, json!({ "nom": "brume", "images": ["brume-1.jpg", "brume-2.jpg"], "refusees": [] }));
    assert_eq!(Banc::noms(&a_trier), ["notes.txt"]);
    assert_eq!(Banc::noms(&b.videos.join("brume/originaux")), ["brume 1.png", "brume 2.jpg"]);
}

#[test]
fn un_dossier_donne_ses_images_entrent_et_il_reste_entier() {
    let Some((b, ailleurs)) = essai() else { return };
    fabriquer_image(&ailleurs, "b.JPG", "320x200");
    fabriquer_image(&ailleurs, "a.png", "320x200");
    std::fs::write(ailleurs.join("notes.txt"), "pas une image").unwrap();

    let r = importer(&b, &[&ailleurs.display().to_string(), "--nom", "Essai"]);

    // Dans un dossier, seules les images comptent : le reste n'est pas un refus.
    assert_eq!(r, json!({ "nom": "essai", "images": ["a.jpg", "b.jpg"], "refusees": [] }));
    assert_eq!(Banc::noms(&ailleurs), ["a.png", "b.JPG", "notes.txt"]);
}

#[test]
fn ce_qui_n_est_pas_une_image_est_refuse_sans_arreter_les_autres_rien_d_importable_ne_cree_rien() {
    let Some((b, ailleurs)) = essai() else { return };
    std::fs::create_dir_all(&ailleurs).unwrap();
    let chemin = |nom: &str| ailleurs.join(nom).display().to_string();
    std::fs::write(chemin("faux.png"), "du texte déguisé en image").unwrap();
    std::fs::write(chemin("notes.txt"), "x").unwrap();

    let r = importer(&b, &[&chemin("faux.png"), &chemin("notes.txt"), &chemin("pas-la.png"), &fabriquer_image(&ailleurs, "vraie.png", "320x200"), "--nom", "Essai"]);

    assert_eq!(r, json!({ "nom": "essai", "images": ["vraie.jpg"], "refusees": [
        { "fichier": "faux.png", "raison": "ffmpeg n'a pas pu la lire" },
        { "fichier": "notes.txt", "raison": "ce n'est pas une image jpg, png ou webp" },
        { "fichier": "pas-la.png", "raison": "fichier introuvable" },
    ] }));
    assert_eq!(Banc::noms(&b.depot.join("references/essai/images")), ["vraie.jpg"], "rien ne reste d'une image refusée");
    assert_eq!(Banc::noms(&b.videos.join("essai/originaux")), ["vraie.png"]);
    assert_eq!(b.json("references/essai/reference.json")["source"], "fichier");

    let rien = b.commande(&["importer", &chemin("faux.png"), "--nom", "Vide"]);
    assert_eq!(rien.erreur, "Aucune image importée (faux.png : ffmpeg n'a pas pu la lire).\nDonne des fichiers jpg, png ou webp, ou un dossier qui en contient.\n");
    assert!(!b.depot.join("references/vide").exists() && !b.videos.join("vide").exists(), "pas de collection vide");
    let rien_a_trier = b.commande(&["importer", "--nom", "Vide"]);
    assert_eq!(rien_a_trier.erreur, format!("Aucune image importée.\nPose des images (jpg, png, webp) dans {}, puis relance.\n", b.videos.join("_a-trier").display()));
    assert!(!b.depot.join("references/vide").exists() && !b.videos.join("vide").exists());
}

#[test]
fn il_faut_un_nom_et_une_provenance_connue() {
    let Some((b, ailleurs)) = essai() else { return };
    let f = fabriquer_image(&ailleurs, "a.png", "320x200");

    assert_eq!(b.commande(&["importer", &f]).erreur, "Il manque le nom de la collection.\nAjoute --name \"Jamie Jones\" (un artiste ou un thème).\n");
    assert_eq!(b.commande(&["importer", &f, "--nom", "  "]).erreur, "Il manque le nom de la collection.\nAjoute --name \"Jamie Jones\" (un artiste ou un thème).\n");
    assert_eq!(b.commande(&["importer", &f, "--nom", "Essai", "--source", "ailleurs"]).erreur, "Provenance inconnue : ailleurs\nChoisis parmi : pinterest, midjourney, web, fichier, moi.\n");
    assert_eq!(b.commande(&["importer", &f, "--nom", &"a".repeat(201)]).erreur, "Ce nom fait 201 caractères : c'est 200 au plus.\nRaccourcis-le.\n");
    assert_eq!(Banc::noms(&b.depot.join("references")), [] as [&str; 0], "rien n'est créé");
    // « moi » : ses propres photos.
    assert_eq!(importer(&b, &[&f, "--nom", "Mon parcours", "--source", "moi"])["nom"], "mon-parcours");
    assert_eq!(b.json("references/mon-parcours/reference.json")["source"], "moi");
}

#[test]
fn des_photos_choisies_entrent_dans_la_fiche_d_une_video_a_cote_de_ses_images_de_plan() {
    let Some((b, ailleurs)) = essai() else { return };
    video(&b);

    let r = importer(&b, &[&fabriquer_image(&ailleurs, "Affiche gare.png", "320x200"), &fabriquer_image(&ailleurs, "000m07s.png", "320x200"), "--nom", "cartes-qui-mentent", "--source", "pinterest"]);

    // Dans une vidéo, un nom de plan (000m07s) est réservé aux plans : la photo ne se confond pas avec eux.
    assert_eq!(r, json!({ "nom": "cartes-qui-mentent", "images": ["affiche-gare.jpg", "photo-000m07s.jpg"], "refusees": [] }));
    let fiche = b.json("references/cartes-qui-mentent/reference.json");
    assert_eq!((fiche["plateforme"].clone(), fiche["titre"].clone()), (json!("youtube"), json!("Cartes qui mentent")), "la fiche reste celle de la vidéo");
    assert_eq!(fiche["photos"], json!({ "affiche-gare.jpg": "pinterest", "photo-000m07s.jpg": "pinterest" }), "et note d'où vient chaque photo");
    assert_eq!(Banc::noms(&b.videos.join("cartes-qui-mentent/originaux")), ["000m07s.png", "Affiche gare.png"]);
    // La commande « fiche » les montre comme des photos ajoutées, à côté de l'image de plan.
    let montree = importer_fiche(&b);
    assert_eq!(montree["images"], json!(["000m03s.jpg"]));
    assert_eq!(montree["photos"], json!([{ "fichier": "affiche-gare.jpg", "source": "pinterest" }, { "fichier": "photo-000m07s.jpg", "source": "pinterest" }]));

    // Une autre fois, par le titre de la vidéo, avec une autre provenance : la liste des photos s'allonge.
    importer(&b, &[&fabriquer_image(&ailleurs, "Quai.png", "320x200"), "--nom", "Cartes qui mentent", "--source", "moi"]);
    assert_eq!(b.json("references/cartes-qui-mentent/reference.json")["photos"], json!({ "affiche-gare.jpg": "pinterest", "photo-000m07s.jpg": "pinterest", "quai.jpg": "moi" }));
}

fn importer_fiche(b: &Banc) -> Value {
    serde_json::from_str(&b.commande(&["fiche", "cartes-qui-mentent", "--json"]).sortie).unwrap()
}

#[test]
fn une_fiche_illisible_ne_recoit_rien() {
    let Some((b, ailleurs)) = essai() else { return };
    b.fiche("essai", "{ pas du json");

    let r = b.commande(&["importer", &fabriquer_image(&ailleurs, "a.png", "320x200"), "--nom", "Essai"]);

    // Sans lire la fiche, on ne sait pas si c'est une vidéo ou une collection : rien n'entre.
    assert_eq!(r.erreur, "La fiche de essai est illisible.\nOuvre references/essai/reference.json et répare-la.\n");
    assert_eq!(Banc::noms(&b.depot.join("references/essai")), ["reference.json"]);
    assert_eq!(b.lire("references/essai/reference.json"), "{ pas du json");
    assert!(!b.videos.join("essai").exists());
}

#[test]
fn la_copie_legere_du_depot_ne_garde_pas_les_donnees_cachees_de_la_photo() {
    let Some((b, ailleurs)) = essai() else { return };
    // Une photo de téléphone porte des données cachées (EXIF) : l'appareil, l'heure, parfois le lieu. On en glisse dans l'image d'essai.
    let photo = fabriquer_image(&ailleurs, "photo.jpg", "320x200");
    let texte = b"APPAREILSECRET\0";
    let mut tiff = b"II*\0\x08\0\0\0\x01\0\x0f\x01\x02\0".to_vec(); // en-tête, puis une seule entrée : le nom de l'appareil, en texte
    tiff.extend((texte.len() as u32).to_le_bytes());
    tiff.extend(26u32.to_le_bytes()); // où le texte commence
    tiff.extend([0, 0, 0, 0]);
    tiff.extend(texte);
    let exif = [b"Exif\0\0".as_slice(), &tiff].concat();
    let jpeg = std::fs::read(&photo).unwrap();
    let cachees = [&jpeg[..2], &[0xff, 0xe1], &((exif.len() + 2) as u16).to_be_bytes(), &exif, &jpeg[2..]].concat();
    std::fs::write(&photo, &cachees).unwrap();
    let contient = |octets: &[u8]| octets.windows(14).any(|w| w == b"APPAREILSECRET");

    importer(&b, &[&photo, "--nom", "Mon parcours", "--source", "moi"]);

    // Le dépôt peut partir sur GitHub : sa copie légère ne dit ni l'appareil ni le lieu. L'original, sur le PC, reste entier.
    assert!(!contient(&std::fs::read(b.depot.join("references/mon-parcours/images/photo.jpg")).unwrap()));
    assert!(contient(&std::fs::read(b.videos.join("mon-parcours/originaux/photo.jpg")).unwrap()));
}

/// Le petit site d'essai, qui sert une vraie image.
fn site(ailleurs: &Path) -> Site {
    Site::nouveau(std::fs::read(fabriquer_image(ailleurs, "source.png", "320x200")).unwrap())
}

#[test]
fn l_adresse_d_une_image_choisie_sur_le_web_est_telechargee_et_rangee_elle_devient_son_lien_d_origine() {
    let Some((b, ailleurs)) = essai() else { return };
    video(&b);
    let web = site(&ailleurs).adresse;
    let adresse = format!("{web}/images/Affiche%20gare.png?taille=grande");

    let r = importer(&b, &[&adresse, &format!("{web}/page.html"), &format!("{web}/lourde.png"), &format!("{web}/sans-taille.png"), &format!("{web}/perdue.png"),
        "http://127.0.0.1:1/absente.png", &format!("{web}/images/Affiche%20gare.png"), "ftp://127.0.0.1/x.png", "--nom", "cartes-qui-mentent", "--source", "web"]);

    assert_eq!(r, json!({ "nom": "cartes-qui-mentent", "images": ["affiche-gare-2.jpg", "affiche-gare.jpg"], "refusees": [
        { "fichier": format!("{web}/page.html"), "raison": "ce n'est pas une image jpg, png ou webp" },
        { "fichier": format!("{web}/lourde.png"), "raison": "elle pèse plus de 30 Mo" },
        { "fichier": format!("{web}/sans-taille.png"), "raison": "elle pèse plus de 30 Mo" },
        { "fichier": format!("{web}/perdue.png"), "raison": "ce n'est pas une image jpg, png ou webp" },
        { "fichier": "http://127.0.0.1:1/absente.png", "raison": "l'adresse ne répond pas" },
        // Ni http ni fichier du PC : jamais confié à ffmpeg, qui sait ouvrir des adresses.
        { "fichier": "x.png", "raison": "fichier introuvable" },
    ] }));
    let textes = b.json("references/cartes-qui-mentent/textes.json");
    assert_eq!(textes["affiche-gare.jpg"]["lien"], adresse, "l'adresse d'où elle vient");
    assert_eq!(textes["affiche-gare-2.jpg"]["lien"], format!("{web}/images/Affiche%20gare.png"));
    assert_eq!(textes["affiche-gare.jpg"]["relu"], false);
    assert_eq!(b.json("references/cartes-qui-mentent/reference.json")["photos"], json!({ "affiche-gare.jpg": "web", "affiche-gare-2.jpg": "web" }));
    assert_eq!(std::fs::read(b.depot.join("references/cartes-qui-mentent/images/affiche-gare.jpg")).unwrap()[..2], [0xff, 0xd8], "un JPEG");
    assert_eq!(Banc::noms(&b.videos.join("cartes-qui-mentent")), ["originaux"], "rien ne traîne de ce qui a été reçu");
    assert_eq!(Banc::noms(&b.videos.join("cartes-qui-mentent/originaux")), ["affiche-gare-2.png", "affiche-gare.png"], "l'original garde le format reçu");
}

#[test]
fn quand_aucune_adresse_ne_donne_d_image_rien_n_est_cree_et_chaque_refus_est_dit() {
    let Some((b, ailleurs)) = essai() else { return };
    let web = site(&ailleurs).adresse;

    let r = b.commande(&["importer", &format!("{web}/page.html"), "--nom", "Affiches"]);

    assert!(!r.reussie);
    assert_eq!(r.erreur, format!("Aucune image importée ({web}/page.html : ce n'est pas une image jpg, png ou webp).\nDonne des fichiers jpg, png ou webp, ou un dossier qui en contient.\n"));
    assert!(!b.depot.join("references/affiches").exists());
    assert!(!b.videos.join("affiches").exists());
}

#[test]
fn importer_ecrit_les_memes_fichiers_que_l_outil_node() {
    let (Some((b, ailleurs)), Some(node)) = (essai(), banc::node()) else { return };
    let autre = Banc::nouveau();
    let images = [fabriquer_image(&ailleurs, "Halo Concept 01.png", "640x1080"), fabriquer_image(&ailleurs, "000m07s.png", "320x200")];
    let outil = format!("{}/../../outil/reference.mjs", env!("CARGO_MANIFEST_DIR"));
    let par_node = |args: &[&str]| {
        let r = Command::new(&node).arg(&outil).arg("importer").args(&images).args(args)
            .env("REFERENCES_DEPOT", &autre.depot).env("REFERENCES_VIDEOS", &autre.videos).env("TZ", "UTC").output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    };
    let memes = |chemin: &str| assert_eq!(std::fs::read(b.depot.join(chemin)).unwrap(), std::fs::read(autre.depot.join(chemin)).unwrap(), "{chemin}");

    // Une collection neuve.
    par_node(&["--nom", "Jamie Jones", "--source", "web", "--auteur", "Jamie Jones"]);
    importer(&b, &[&images[0], &images[1], "--nom", "Jamie Jones", "--source", "web", "--auteur", "Jamie Jones"]);
    for fichier in ["reference.json", "images/halo-concept-01.jpg", "images/000m07s.jpg"] {
        memes(&format!("references/jamie-jones/{fichier}"));
    }
    assert_eq!(Banc::noms(&b.videos.join("jamie-jones/originaux")), Banc::noms(&autre.videos.join("jamie-jones/originaux")));

    // Des photos dans la fiche d'une vidéo.
    video(&b);
    video(&autre);
    par_node(&["--nom", "cartes-qui-mentent", "--source", "pinterest"]);
    importer(&b, &[&images[0], &images[1], "--nom", "cartes-qui-mentent", "--source", "pinterest"]);
    for fichier in ["reference.json", "images/halo-concept-01.jpg", "images/photo-000m07s.jpg"] {
        memes(&format!("references/cartes-qui-mentent/{fichier}"));
    }

    // Deux images choisies sur le web : leurs adresses deviennent leurs liens, dans le même ordre.
    let web = site(&ailleurs).adresse;
    let adresses = [format!("{web}/images/Quai%20de%20Seine.png?v=2"), format!("{web}/images/affiche.png")];
    let r = Command::new(&node).arg(&outil).arg("importer").args(&adresses).args(["--nom", "cartes-qui-mentent", "--source", "web"])
        .env("REFERENCES_DEPOT", &autre.depot).env("REFERENCES_VIDEOS", &autre.videos).env("TZ", "UTC").output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    importer(&b, &[&adresses[0], &adresses[1], "--nom", "cartes-qui-mentent", "--source", "web"]);
    for fichier in ["reference.json", "textes.json", "images/quai-de-seine.jpg", "images/affiche.jpg"] {
        memes(&format!("references/cartes-qui-mentent/{fichier}"));
    }
    assert_eq!(Banc::noms(&b.videos.join("cartes-qui-mentent/originaux")), Banc::noms(&autre.videos.join("cartes-qui-mentent/originaux")));
}

/// C283 : la ligne d'un import et celle d'une image refusée, en anglais.
#[test]
fn importer_repond_en_anglais() {
    let Some((b, ailleurs)) = essai() else { return };
    std::fs::create_dir_all(&ailleurs).unwrap();
    std::fs::write(ailleurs.join("notes.txt"), "x").unwrap();
    let notes = ailleurs.join("notes.txt").display().to_string();

    assert_eq!(b.anglais(&["import", &fabriquer_image(&ailleurs, "digue.png", "320x200"), &notes, "--name", "Essai"]).sortie,
        "essai: 1 image added (digue.jpg)\nrefused: notes.txt (it is not a jpg, png or webp image)\n");
    assert_eq!(b.anglais(&["import", &notes, "--name", "Essai"]).erreur, "No image imported (notes.txt: it is not a jpg, png or webp image).\nGive jpg, png or webp files, or a folder that holds some.\n");
}
