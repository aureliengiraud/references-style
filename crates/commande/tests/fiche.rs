//! C254 : la fiche d'une référence. Une seule commande dit tout ce qu'il faut pour la montrer (ses images gardées,
//! ses photos ajoutées, les images de la vidéo sur ce PC, son texte) et applique ce qu'on y change : son titre, son « pourquoi »,
//! ses images gardées.
mod banc;
use banc::Banc;
use serde_json::{Value, json};

fn balade() -> Banc {
    let b = Banc::nouveau();
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=c", "plateforme": "youtube", "titre": "Une balade", "auteur": "Lina Arroyo",
        "duree": 492.4, "pourquoi": "Le rythme des plans.", "categorie": "video", "dossier": "canal", "photos": { "pont.jpg": "pinterest" } }"#);
    for image in ["000m04s.jpg", "002m14s.jpg", "pont.jpg", "Pas-Une-Image.png"] {
        b.ecrire(&format!("references/une-balade/images/{image}"), "image");
    }
    b.ecrire("references/une-balade/transcript.md", "# Transcript : Une balade\n\nOn longe le canal.\n");
    b.ecrire("references/une-balade/pinterest.json", r#"{ "tableau": "https://www.pinterest.com/lina/canal/", "epingles": ["11", "12"] }"#);
    let pc = b.videos.join("une-balade");
    std::fs::create_dir_all(pc.join("plans")).unwrap();
    for plan in ["000m04s.jpg", "001m00s.jpg", "002m14s.jpg", "notes.txt"] {
        std::fs::write(pc.join("plans").join(plan), "image").unwrap();
    }
    std::fs::write(pc.join("video.mkv"), "vidéo").unwrap();
    b
}

fn json_de(b: &Banc, args: &[&str]) -> Value {
    let r = b.commande(args);
    assert!(r.reussie, "{}", r.erreur);
    serde_json::from_str(&r.sortie).unwrap_or_else(|e| panic!("{e} : {}", r.sortie))
}

#[test]
fn fiche_dit_ce_qu_il_faut_pour_montrer_la_fiche_d_une_video() {
    let b = balade();

    assert_eq!(json_de(&b, &["fiche", "une-balade", "--json"]), json!({
        "nom": "une-balade", "code": "RS-P01", "titre": "Une balade", "auteur": "Lina Arroyo", "url": "https://www.youtube.com/watch?v=c", "plateforme": "youtube",
        "duree": 492, "serie": "", "categorie": "video", "dossier": "canal", "pourquoi": "Le rythme des plans.",
        // Sa note d'intérêt : rien tant qu'aucune n'est donnée (« rate »).
        "interet": null,
        // Les images gardées d'une vidéo portent le nom de leur seconde ; le reste, ce sont des photos ajoutées, chacune avec sa provenance.
        "images": ["000m04s.jpg", "002m14s.jpg"],
        // Où elles sont sur ce PC : un autre outil les trouve sans connaître ce dépôt.
        "dossier_images": b.depot.join("references").join("une-balade").join("images").to_str().unwrap(),
        "photos": [{ "fichier": "pont.jpg", "source": "pinterest" }],
        // Sa fiche de style, écrite en mots ; rien tant qu'elle n'est pas écrite.
        "style": "",
        // Le code que lui donne un autre outil de la suite, et les styles qu'elle reproduit : pour une planche.
        "origine": "", "styles": [],
        // Les images découpées qui attendent sur le PC, celles gardées comprises.
        "plans": ["000m04s.jpg", "001m00s.jpg", "002m14s.jpg"],
        // Le texte ne voyage pas dans la réponse : elle dit où le lire.
        "texte": true, "transcript": "references/une-balade/transcript.md",
        // Ses images gardées côte à côte en une image : rien tant qu'il n'est pas fait.
        "apercu": "",
        "video": true,
        "pinterest": { "tableau": "https://www.pinterest.com/lina/canal/", "prises": 2 },
        "elements": null,
    }));
}

#[test]
fn fiche_se_lit_en_quelques_lignes() {
    let b = balade();

    let r = b.commande(&["fiche", "une-balade"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, format!("Une balade (une-balade)\n\
        Lina Arroyo · youtube · 8 min 12 s · https://www.youtube.com/watch?v=c\n\
        Rangée dans video/canal\n\
        Images gardées : 2 · photos ajoutées : 1 · images découpées sur ce PC : 3\n\
        Dossier des images : {}\n\
        Texte : references/une-balade/transcript.md\n\
        Fiche de style : pas encore écrite\n\
        Vidéo sur ce PC : oui\n\
        Tableau Pinterest : https://www.pinterest.com/lina/canal/ (épingles prises : 2)\n\
        Pourquoi : Le rythme des plans.\n", b.depot.join("references").join("une-balade").join("images").display()));
}

#[test]
fn fiche_rend_le_style_ecrit_et_pas_le_modele_encore_vide() {
    let b = balade();
    let modele = "# Style : Titre de la vidéo\n\n## Palette\nTrois à cinq couleurs dominantes.\n\n## Ce que je garde pour mes vidéos\nDeux ou trois idées à reprendre.\n";
    b.ecrire("references/_modele/style.md", modele);
    let style = |b: &Banc| json_de(b, &["fiche", "une-balade", "--json"])["style"].clone();

    // La fiche de style posée à l'ajout n'est encore que le modèle, à son titre près : elle ne dit rien du style.
    b.ecrire("references/une-balade/style.md", &modele.replace("Titre de la vidéo", "Une balade"));
    assert_eq!(style(&b), "");
    // Sur Windows, les fins de ligne ne sont pas toujours les mêmes que celles du modèle.
    b.ecrire("references/une-balade/style.md", &modele.replace("Titre de la vidéo", "Une balade").replace('\n', "\r\n"));
    assert_eq!(style(&b), "");
    assert!(b.commande(&["fiche", "une-balade"]).sortie.contains("\nFiche de style : pas encore écrite\n"));

    // Écrite, elle est rendue telle quelle : c'est le style en mots.
    let ecrite = "# Style : Une balade\n\n## Palette\nOcre #c98a3b pour les murs, bleu nuit #1b2a41 pour les ombres.\n";
    b.ecrire("references/une-balade/style.md", ecrite);
    assert_eq!(style(&b), ecrite);
    assert!(b.commande(&["fiche", "une-balade"]).sortie.contains("\nFiche de style : references/une-balade/style.md\n"));

    // Le dossier des images est donné en entier, même si le dépôt a été désigné de travers.
    let de_travers = std::process::Command::new(env!("CARGO_BIN_EXE_reference")).args(["fiche", "une-balade", "--json"])
        .env("REFERENCES_DEPOT", b.depot.join(".")).env("REFERENCES_VIDEOS", &b.videos).env("SUITE_DOSSIER", &b.suite).output().unwrap();
    let fiche: Value = serde_json::from_slice(&de_travers.stdout).unwrap();
    assert_eq!(fiche["dossier_images"], b.depot.join("references").join("une-balade").join("images").to_str().unwrap());

    // Sans modèle dans le dépôt, une fiche de style qui a du texte est rendue.
    std::fs::remove_file(b.depot.join("references/_modele/style.md")).unwrap();
    b.ecrire("references/une-balade/style.md", modele);
    assert_eq!(style(&b), modele);
}

#[test]
fn fiche_d_une_collection_montre_toutes_ses_images() {
    let b = Banc::nouveau();
    b.fiche("peintres", r#"{ "plateforme": "images", "titre": "Peintres", "source": "pinterest" }"#);
    // Dans une collection, une image peut porter n'importe quel nom, même celui d'une seconde : ce sont toutes ses images.
    for image in ["ciel.jpg", "000m04s.jpg"] {
        b.ecrire(&format!("references/peintres/images/{image}"), "image");
    }
    std::fs::create_dir_all(b.videos.join("peintres/plans")).unwrap();
    std::fs::write(b.videos.join("peintres/plans/001m00s.jpg"), "image").unwrap();

    let f = json_de(&b, &["fiche", "peintres", "--json"]);

    assert_eq!(f["images"], json!(["000m04s.jpg", "ciel.jpg"]));
    assert_eq!((f["photos"].clone(), f["plans"].clone()), (json!([]), json!([])), "une collection n'a ni photo ajoutée ni image découpée");
    assert_eq!((f["transcript"].clone(), f["texte"].clone(), f["video"].clone(), f["pinterest"].clone()), (json!(""), json!(false), json!(false), Value::Null));
    assert_eq!(b.commande(&["fiche", "peintres"]).sortie, format!("Peintres (peintres)\ncollection d'images\nÀ ranger\nImages gardées : 2\nDossier des images : {}\nTexte : pas encore\nFiche de style : pas encore écrite\n",
        b.depot.join("references").join("peintres").join("images").display()));
}

#[test]
fn fiche_d_une_reference_inconnue_le_dit() {
    let b = balade();
    std::fs::create_dir_all(b.depot.join("references/dossier-sans-fiche")).unwrap();
    const GESTE: &str = "Les noms sont ceux de la commande « list ».\n";

    let r = b.commande(&["fiche", "nulle-part"]);

    assert!(!r.reussie);
    assert_eq!(r.erreur, format!("Référence inconnue : nulle-part\n{GESTE}"));
    // Un nom qui voudrait sortir du dépôt n'est le nom d'aucune référence.
    assert_eq!(b.commande(&["fiche", "../videos/une-balade"]).erreur, format!("Référence inconnue : ../videos/une-balade\n{GESTE}"));
    assert_eq!(b.commande(&["fiche", "dossier-sans-fiche"]).erreur, format!("Référence inconnue : dossier-sans-fiche\n{GESTE}"));
    assert_eq!(b.commande(&["fiche"]).erreur, "Il manque le nom de la référence.\nPar exemple : reference show une-balade. Les noms sont ceux de la commande « list ».\n");
    // La page saura que la fiche n'existe pas.
    b.ecrire_page("index.html", "<p>page</p>");
    assert_eq!(b.page().appeler("fiche", json!({ "nom": "nulle-part" })).statut, 404);
}

#[test]
fn fiche_illisible_n_est_pas_montree_vide() {
    let b = balade();
    b.fiche("abimee", "{ ceci n'est pas du JSON");

    let r = b.commande(&["fiche", "abimee"]);

    assert!(!r.reussie, "{}", r.sortie);
    assert_eq!(r.erreur, "La fiche de abimee est illisible.\nOuvre references/abimee/reference.json et répare-la.\n");
    // Et jamais réécrite : la renommer effacerait ce qu'elle contient.
    assert!(!b.commande(&["fiche", "abimee", "--titre", "Réparée", "--pourquoi", "Pour voir."]).reussie);
    assert_eq!(b.lire("references/abimee/reference.json"), "{ ceci n'est pas du JSON");
    assert!(!b.depot.join("references/reparee").exists());
}

#[test]
fn fiche_note_pourquoi_la_reference_est_gardee() {
    let b = balade();

    let f = json_de(&b, &["fiche", "une-balade", "--pourquoi", "  Les couleurs du soir.  ", "--json"]);

    assert_eq!(f["pourquoi"], "Les couleurs du soir.");
    let ecrite = b.json("references/une-balade/reference.json");
    assert_eq!(ecrite["pourquoi"], "Les couleurs du soir.");
    // Le reste de la fiche ne bouge pas.
    assert_eq!((ecrite["titre"].clone(), ecrite["duree"].clone(), ecrite["photos"].clone()), (json!("Une balade"), json!(492.4), json!({ "pont.jpg": "pinterest" })));
    // Vider le texte est permis : c'est l'effacer.
    assert_eq!(json_de(&b, &["fiche", "une-balade", "--pourquoi", "", "--json"])["pourquoi"], "");
    assert_eq!(b.json("references/une-balade/reference.json")["pourquoi"], "");
}

#[test]
fn fiche_refuse_un_pourquoi_trop_long() {
    let b = balade();
    let long = "é".repeat(2001);

    let r = b.commande(&["fiche", "une-balade", "--pourquoi", &long]);

    assert!(!r.reussie);
    assert_eq!(r.erreur, "Ce texte fait 2001 caractères : c'est 2000 au plus.\nRaccourcis-le.\n");
    assert_eq!(b.json("references/une-balade/reference.json")["pourquoi"], "Le rythme des plans.");
    assert!(b.commande(&["fiche", "une-balade", "--pourquoi", &"é".repeat(2000)]).reussie);
}

/// La balade, citée par un groupe et par deux miniatures.
fn balade_citee() -> Banc {
    let b = balade();
    b.ecrire("groupes/ponts.json", r#"{ "titre": "Ponts", "images": ["une-balade/pont.jpg", "une-balade-de-nuit/pont.jpg"] }"#);
    b.ecrire("groupes/ciels.json", "{\"titre\":\"Ciels\",\"images\":[\"ailleurs/ciel.jpg\"]}");
    b.ecrire("categories.json", r#"[{ "nom": "video", "titre": "Vidéo", "miniature": "une-balade/000m04s.jpg", "dossiers": [{ "nom": "canal", "titre": "Canal", "miniature": "une-balade/pont.jpg" }] }]"#);
    b
}

#[test]
fn fiche_renommee_change_de_dossier_dans_le_depot_et_sur_le_pc() {
    let b = balade_citee();

    let f = json_de(&b, &["fiche", "une-balade", "--titre", "  Le canal, au petit matin ", "--json"]);

    // La réponse est la fiche sous son nouveau nom : c'est par lui qu'on la désigne maintenant.
    assert_eq!((f["nom"].clone(), f["titre"].clone()), (json!("le-canal-au-petit-matin"), json!("Le canal, au petit matin")));
    assert_eq!((f["images"].clone(), f["video"].clone()), (json!(["000m04s.jpg", "002m14s.jpg"]), json!(true)));
    assert_eq!(f["transcript"], "references/le-canal-au-petit-matin/transcript.md");
    assert!(!b.depot.join("references/une-balade").exists() && !b.videos.join("une-balade").exists(), "l'ancien nom ne reste nulle part");
    assert!(b.depot.join("references/le-canal-au-petit-matin/images/pont.jpg").is_file());
    assert!(b.videos.join("le-canal-au-petit-matin/plans/001m00s.jpg").is_file());
    let ecrite = b.json("references/le-canal-au-petit-matin/reference.json");
    assert_eq!((ecrite["titre"].clone(), ecrite["titre_origine"].clone()), (json!("Le canal, au petit matin"), json!("Une balade")));
    assert_eq!(ecrite["photos"], json!({ "pont.jpg": "pinterest" }), "le reste de la fiche ne bouge pas");
}

#[test]
fn fiche_renommee_est_suivie_par_les_groupes_et_les_miniatures() {
    let b = balade_citee();
    let ciels = b.lire("groupes/ciels.json");

    assert!(b.commande(&["fiche", "une-balade", "--titre", "Le canal"]).reussie);

    // Seules ses images changent de nom : une autre référence dont le nom commence pareil n'est pas touchée.
    assert_eq!(b.json("groupes/ponts.json")["images"], json!(["le-canal/pont.jpg", "une-balade-de-nuit/pont.jpg"]));
    assert_eq!(b.lire("groupes/ciels.json"), ciels, "un groupe qui ne la cite pas n'est pas réécrit");
    let categories = b.json("categories.json");
    assert_eq!((categories[0]["miniature"].clone(), categories[0]["dossiers"][0]["miniature"].clone()), (json!("le-canal/000m04s.jpg"), json!("le-canal/pont.jpg")));
    assert_eq!(b.commande(&["categories"]).sortie, "Vidéo\t1 référence\tle-canal/000m04s.jpg\nVidéo/Canal\t1 référence\tle-canal/pont.jpg\nÀ ranger\t0 référence\n");
}

#[test]
fn fiche_garde_son_tout_premier_titre() {
    let b = balade();

    // Un titre qui donne le même nom de dossier : rien ne bouge, seul le titre change.
    let f = json_de(&b, &["fiche", "une-balade", "--titre", "Une balade !", "--json"]);

    assert_eq!((f["nom"].clone(), f["titre"].clone()), (json!("une-balade"), json!("Une balade !")));
    assert!(b.videos.join("une-balade/video.mkv").is_file());
    json_de(&b, &["fiche", "une-balade", "--titre", "Canal", "--json"]);
    let ecrite = b.json("references/canal/reference.json");
    assert_eq!((ecrite["titre"].clone(), ecrite["titre_origine"].clone()), (json!("Canal"), json!("Une balade")));
}

#[test]
fn fiche_refuse_un_titre_vide_trop_long_ou_deja_pris() {
    let b = balade();
    b.fiche("le-canal", r#"{ "plateforme": "images", "titre": "Le canal" }"#);
    std::fs::create_dir_all(b.videos.join("au-bord-de-l-eau")).unwrap();
    let avant = b.lire("references/une-balade/reference.json");

    assert_eq!(b.commande(&["fiche", "une-balade", "--titre", "   "]).erreur, "Il manque le nouveau titre.\nPar exemple : reference show vox-cartes --title \"Vox · cartes animées\".\n");
    assert_eq!(b.commande(&["fiche", "une-balade", "--titre", &"é".repeat(201)]).erreur, "Ce titre fait 201 caractères : c'est 200 au plus.\nRaccourcis-le.\n");
    assert_eq!(b.commande(&["fiche", "une-balade", "--titre", "Le canal"]).erreur, "Le nom le-canal est déjà pris.\nDonne un autre titre.\n");
    // Pris aussi quand seul le dossier des vidéos du PC porte ce nom.
    assert_eq!(b.commande(&["fiche", "une-balade", "--titre", "Au bord de l'eau"]).erreur, "Le nom au-bord-de-l-eau est déjà pris.\nDonne un autre titre.\n");
    // Rien n'est écrit à moitié : un pourquoi donné avec un titre refusé n'est pas noté.
    assert!(!b.commande(&["fiche", "une-balade", "--titre", "Le canal", "--pourquoi", "Autre chose."]).reussie);
    assert_eq!(b.lire("references/une-balade/reference.json"), avant);
    assert!(b.videos.join("une-balade/video.mkv").is_file());
}

#[test]
fn fiche_change_le_titre_et_le_pourquoi_d_un_seul_coup() {
    let b = balade();

    let f = json_de(&b, &["fiche", "une-balade", "--titre", "Le canal", "--pourquoi", "La lumière.", "--json"]);

    assert_eq!((f["nom"].clone(), f["titre"].clone(), f["pourquoi"].clone()), (json!("le-canal"), json!("Le canal"), json!("La lumière.")));
    assert_eq!(b.json("references/le-canal/reference.json")["pourquoi"], "La lumière.");
}

#[test]
fn fiche_renomme_comme_l_outil_node() {
    let Some(node) = banc::node() else { return };
    let (a, b) = (balade_citee(), balade_citee());

    let par_node = a.node(&node, &["renommer", "une-balade", "Le canal, au petit matin"]);
    let par_rust = b.commande(&["fiche", "une-balade", "--titre", "Le canal, au petit matin"]);

    assert!(par_node.reussie && par_rust.reussie, "{}{}", par_node.erreur, par_rust.erreur);
    // Les mêmes fichiers, écrits de la même façon : l'un relit ce que l'autre a écrit sans différence.
    for fichier in ["references/le-canal-au-petit-matin/reference.json", "groupes/ponts.json", "groupes/ciels.json"] {
        assert_eq!(b.lire(fichier), a.lire(fichier), "{fichier}");
    }
    assert!(a.videos.join("le-canal-au-petit-matin/video.mkv").is_file() && b.videos.join("le-canal-au-petit-matin/video.mkv").is_file());
}

#[test]
fn fiche_garde_exactement_les_images_choisies() {
    let b = balade();
    std::fs::write(b.videos.join("une-balade/plans/001m00s.jpg"), "le pont, à une minute").unwrap();

    let f = json_de(&b, &["fiche", "une-balade", "--images", "002m14s.jpg,001m00s.jpg", "--json"]);

    assert_eq!(f["images"], json!(["001m00s.jpg", "002m14s.jpg"]));
    // L'image choisie est copiée depuis le PC ; celle qui n'est plus choisie quitte le dépôt ; ce qui n'est pas une image de la vidéo reste.
    assert_eq!(Banc::noms(&b.depot.join("references/une-balade/images")), ["001m00s.jpg", "002m14s.jpg", "Pas-Une-Image.png", "pont.jpg"]);
    assert_eq!(b.lire("references/une-balade/images/001m00s.jpg"), "le pont, à une minute");
    assert_eq!(f["photos"], json!([{ "fichier": "pont.jpg", "source": "pinterest" }]));
    // Sur le PC, rien ne bouge : une image écartée peut être reprise.
    assert_eq!(Banc::noms(&b.videos.join("une-balade/plans")), ["000m04s.jpg", "001m00s.jpg", "002m14s.jpg", "notes.txt"]);
    assert_eq!(f["plans"], json!(["000m04s.jpg", "001m00s.jpg", "002m14s.jpg"]));
    // Une liste vide : aucune image de la vidéo n'est gardée.
    assert_eq!(json_de(&b, &["fiche", "une-balade", "--images", "", "--json"])["images"], json!([]));
    assert_eq!(Banc::noms(&b.depot.join("references/une-balade/images")), ["Pas-Une-Image.png", "pont.jpg"]);
}

#[test]
fn fiche_refuse_des_images_qui_ne_sont_pas_celles_de_la_video() {
    let b = balade();
    let plans = b.videos.join("une-balade/plans");
    let onze: Vec<String> = (10..21).map(|s| format!("000m{s}s.jpg")).collect();
    for plan in &onze {
        std::fs::write(plans.join(plan), "image").unwrap();
    }
    const CHOISIR: &str = "Choisis parmi les images découpées.\n";

    assert_eq!(b.commande(&["fiche", "une-balade", "--images", &onze.join(",")]).erreur, "11 images choisies : c'est 10 au plus par référence.\nDécoches-en quelques-unes.\n");
    // Une image qui n'a pas été découpée, une photo ajoutée, un chemin qui voudrait sortir du dossier : aucune n'est une image de la vidéo.
    for (choix, inconnue) in [("000m04s.jpg,009m59s.jpg", "009m59s.jpg"), ("pont.jpg", "pont.jpg"), ("../plans/000m04s.jpg", "../plans/000m04s.jpg"), ("notes.txt", "notes.txt")] {
        assert_eq!(b.commande(&["fiche", "une-balade", "--images", choix]).erreur, format!("Image inconnue : {inconnue}\n{CHOISIR}"), "{choix}");
    }
    // Rien n'a bougé, et rien n'est fait à moitié avec un autre changement.
    assert!(!b.commande(&["fiche", "une-balade", "--images", "009m59s.jpg", "--titre", "Autre"]).reussie);
    assert_eq!(Banc::noms(&b.depot.join("references/une-balade/images")), ["000m04s.jpg", "002m14s.jpg", "Pas-Une-Image.png", "pont.jpg"]);
    assert_eq!(b.json("references/une-balade/reference.json")["titre"], "Une balade");
}

#[test]
fn fiche_d_une_collection_n_a_pas_d_images_a_choisir() {
    let b = Banc::nouveau();
    b.fiche("peintres", r#"{ "plateforme": "images", "titre": "Peintres" }"#);
    b.ecrire("references/peintres/images/000m04s.jpg", "image");

    let r = b.commande(&["fiche", "peintres", "--images", ""]);

    assert_eq!(r.erreur, "Peintres est une collection d'images : elle n'a pas d'images découpées à choisir.\n");
    assert!(b.depot.join("references/peintres/images/000m04s.jpg").is_file(), "une collection ne perd aucune image");
}

#[test]
fn fiche_garde_les_images_comme_l_outil_node() {
    let Some(node) = banc::node() else { return };
    let (a, b) = (balade(), balade());
    let script = "import(require('node:url').pathToFileURL(process.argv[2]).href).then((m) => m.garder('une-balade', process.argv[1].split(',')))";
    let outil = format!("{}/../../outil/reference.mjs", env!("CARGO_MANIFEST_DIR"));

    let par_node = std::process::Command::new(&node).args(["-e", script, "001m00s.jpg,002m14s.jpg", &outil]).env("REFERENCES_DEPOT", &a.depot).env("REFERENCES_VIDEOS", &a.videos).output().unwrap();
    let par_rust = b.commande(&["fiche", "une-balade", "--images", "001m00s.jpg,002m14s.jpg"]);

    assert!(par_node.status.success() && par_rust.reussie, "{}{}", String::from_utf8_lossy(&par_node.stderr), par_rust.erreur);
    assert_eq!(Banc::noms(&b.depot.join("references/une-balade/images")), Banc::noms(&a.depot.join("references/une-balade/images")));
    assert_eq!(b.lire("references/une-balade/reference.json"), a.lire("references/une-balade/reference.json"), "choisir ses images ne réécrit pas la fiche");
}

/// C283 : la même fiche, en anglais. Les clés du JSON et les valeurs rangées (youtube, video/canal) ne changent pas.
#[test]
fn la_fiche_se_lit_en_anglais() {
    let b = balade();
    assert_eq!(b.anglais(&["show", "une-balade"]).sortie, format!("Une balade (une-balade)\n\
        Lina Arroyo · youtube · 8 min 12 s · https://www.youtube.com/watch?v=c\n\
        Sorted into video/canal\n\
        Images kept: 2 · photos added: 1 · images cut on this PC: 3\n\
        Image folder: {}\n\
        Text: references/une-balade/transcript.md\n\
        Style sheet: not written yet\n\
        Video on this PC: yes\n\
        Pinterest board: https://www.pinterest.com/lina/canal/ (pins taken: 2)\n\
        Why: Le rythme des plans.\n", b.depot.join("references").join("une-balade").join("images").display()));
    b.fiche("peintres", r#"{ "plateforme": "images", "titre": "Peintres", "source": "pinterest" }"#);
    assert_eq!(b.anglais(&["show", "peintres"]).sortie, format!("Peintres (peintres)\nimage collection\nUnsorted\nImages kept: 0\nImage folder: {}\nText: not yet\nStyle sheet: not written yet\n",
        b.depot.join("references").join("peintres").join("images").display()));
}
