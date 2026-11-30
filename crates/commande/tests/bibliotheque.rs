//! C256 : la bibliothèque. Un texte par image, des groupes (des images et un texte qui vont ensemble), la recherche,
//! et retirer une image. Les fichiers écrits sont ceux de l'outil Node : textes.json dans la référence, un fichier par groupe.
mod banc;
use banc::Banc;
use serde_json::{Value, json};
use std::fs;

/// Une collection de trois images, et une vidéo avec une image à elle et une photo ajoutée.
fn bibliotheque() -> Banc {
    let b = Banc::nouveau();
    b.fiche("essai", r#"{"plateforme":"images","titre":"Essai","auteur":"Ana Lune","source":"pinterest"}"#);
    for image in ["digue", "canal", "craie"] {
        b.ecrire(&format!("references/essai/images/{image}.jpg"), "image");
    }
    b.fiche("vox", r#"{"url":"https://youtu.be/abc","plateforme":"youtube","titre":"Comment les cartes mentent","auteur":"Vox","photos":{"affiche.jpg":"web"}}"#);
    b.ecrire("references/vox/images/000m02s.jpg", "image");
    b.ecrire("references/vox/images/affiche.jpg", "image");
    b
}

/// La réponse en JSON d'une commande qui doit réussir.
fn reponse(b: &Banc, args: &[&str]) -> Value {
    let r = b.commande(&[args, &["--json"]].concat());
    assert!(r.reussie, "{}", r.erreur);
    serde_json::from_str(&r.sortie).unwrap_or_else(|e| panic!("{e} : {}", r.sortie))
}

/// Ce que dit une commande qui doit échouer.
fn refus(b: &Banc, args: &[&str]) -> String {
    let r = b.commande(args);
    assert!(!r.reussie, "{}", r.sortie);
    r.erreur
}

const DIGUE: [&str; 15] = ["decrire", "essai/digue.jpg", "--sujet", "Un cycliste sur une digue", "--composition", "Plan large, horizon bas", "--style", "Lumière dorée",
    "--art", "Photo, léger grain", "--pour", "parallaxe", "--lien", "https://exemple.fr/epingle/1", "--categories"];

#[test]
fn decrire_ecrit_le_texte_d_une_image_en_quatre_parties_une_retouche_garde_le_reste() {
    let b = bibliotheque();
    let texte = json!({ "sujet": "Un cycliste sur une digue", "composition": "Plan large, horizon bas", "style": "Lumière dorée", "art": "Photo, léger grain",
        "categories": ["style", "composition"], "pour": ["parallaxe"], "lien": "https://exemple.fr/epingle/1", "relu": false });
    let avec = |image: &str, texte: &Value| {
        let mut t = texte.clone();
        t["image"] = image.into();
        t
    };

    assert_eq!(reponse(&b, &[&DIGUE[..], &["style,composition,style"]].concat()), avec("essai/digue.jpg", &texte));
    assert_eq!(b.json("references/essai/textes.json"), json!({ "digue.jpg": texte }));

    let retouche = b.commande(&["decrire", "essai/digue.jpg", "--style", "  Contre-jour  "]);
    assert_eq!(retouche.sortie, "Texte écrit : essai/digue.jpg\n");
    let mut retouchee = texte.clone();
    retouchee["style"] = "Contre-jour".into();
    assert_eq!(b.json("references/essai/textes.json"), json!({ "digue.jpg": retouchee }));

    // Une image sans texte reçoit toutes ses parties, vides ; sans rien donner, la commande rend le texte tel qu'il est.
    let canal = json!({ "sujet": "Un canal", "composition": "", "style": "", "art": "", "categories": [], "pour": [], "lien": "", "relu": false });
    assert_eq!(reponse(&b, &["decrire", "essai/canal.jpg", "--sujet", "Un canal"]), avec("essai/canal.jpg", &canal));
    assert_eq!(reponse(&b, &["decrire", "essai/digue.jpg"]), avec("essai/digue.jpg", &retouchee));
    assert_eq!(b.json("references/essai/textes.json").as_object().unwrap().keys().collect::<Vec<_>>(), ["digue.jpg", "canal.jpg"], "chaque image garde sa place");
}

#[test]
fn decrire_refuse_une_image_inconnue_une_categorie_un_usage_ou_un_lien_qui_ne_vont_pas() {
    let b = bibliotheque();
    let inconnue = |image: &str| format!("Image inconnue : {image}\nUne image se désigne par « reference/image.jpg » ; la commande « search » les liste.\n");

    for image in ["essai/absente.jpg", "essai/../../etc.jpg", "essai/digue.jpg/autre", "essai", "ailleurs/digue.jpg", "../essai/digue.jpg"] {
        assert_eq!(refus(&b, &["decrire", image, "--sujet", "x"]), inconnue(image), "{image}");
    }
    assert_eq!(refus(&b, &["decrire", "--sujet", "x"]), "Il manque l'image.\nPar exemple : reference describe une-balade/000m04s.jpg --subject \"Un pont dans la brume\".\n");
    assert_eq!(refus(&b, &["decrire", "essai/digue.jpg", "--categories", "style,couleur"]), "Catégorie inconnue : couleur\nChoisis parmi : style, composition, art-digital.\n");
    assert_eq!(refus(&b, &["decrire", "essai/digue.jpg", "--pour", "affiche"]), "Usage inconnu : affiche\nChoisis parmi : storyboard, parallaxe, texte-video.\n");
    // Le lien sera cliquable dans la page : seule une adresse du web passe.
    assert_eq!(refus(&b, &["decrire", "essai/digue.jpg", "--lien", "javascript:alert(1)"]), "Lien refusé : javascript:alert(1)\nDonne l'adresse http ou https de la page d'où vient l'image.\n");
    assert_eq!(refus(&b, &["decrire", "essai/digue.jpg", "--sujet", &"a".repeat(4001)]), "Ce texte fait 4001 caractères : c'est 4000 au plus.\nRaccourcis-le.\n");
    assert!(!b.depot.join("references/essai/textes.json").exists(), "rien n'a été écrit");
}

#[test]
fn un_texte_relu_ne_se_change_pas_sans_le_dire() {
    let b = bibliotheque();
    b.commande(&["decrire", "essai/digue.jpg", "--sujet", "Un cycliste", "--relu"]);
    assert_eq!(b.json("references/essai/textes.json")["digue.jpg"]["relu"], true);

    // Une IA qui réécrit des textes par lot ne passe pas sur ceux qu'il a relus.
    assert_eq!(refus(&b, &["decrire", "essai/digue.jpg", "--sujet", "Autre chose"]),
        "Le texte de essai/digue.jpg est relu : il ne se change pas par mégarde.\nPour le changer quand même, ajoute --reviewed : il reste relu.\n");
    assert_eq!(refus(&b, &["decrire", "essai/digue.jpg", "--categories", "style"]).lines().next(), Some("Le texte de essai/digue.jpg est relu : il ne se change pas par mégarde."));
    assert_eq!(b.json("references/essai/textes.json")["digue.jpg"]["sujet"], "Un cycliste");

    // Le lire reste permis, et le changer en le disant aussi.
    assert_eq!(reponse(&b, &["decrire", "essai/digue.jpg"])["sujet"], "Un cycliste");
    assert_eq!(reponse(&b, &["decrire", "essai/digue.jpg", "--sujet", "Un cycliste au couchant", "--relu"])["sujet"], "Un cycliste au couchant");
    assert_eq!(b.json("references/essai/textes.json")["digue.jpg"]["relu"], true);
}

#[test]
fn des_textes_ou_un_groupe_illisibles_ne_sont_jamais_reecrits() {
    let b = bibliotheque();
    b.ecrire("references/essai/textes.json", "{ pas du json");
    b.ecrire("groupes/brume.json", "{ pas du json");

    assert_eq!(refus(&b, &["decrire", "essai/digue.jpg", "--sujet", "x"]),
        "Les textes de essai sont illisibles.\nOuvre references/essai/textes.json et répare-le : écrire maintenant effacerait ce qu'il contient.\n");
    assert_eq!(refus(&b, &["grouper", "Brume", "--texte", "x"]),
        "Le groupe brume est illisible.\nOuvre groupes/brume.json et répare-le : écrire maintenant effacerait ce qu'il contient.\n");

    assert_eq!(b.lire("references/essai/textes.json"), "{ pas du json");
    assert_eq!(b.lire("groupes/brume.json"), "{ pas du json");
}

#[test]
fn grouper_relie_des_images_et_un_texte_le_refaire_complete_sans_rien_perdre() {
    let b = bibliotheque();
    let groupe = json!({ "titre": "Contre-jour doré", "categorie": "style", "pour": ["parallaxe"], "texte": "Lumière basse, ombres longues.", "images": ["essai/digue.jpg"] });
    let rendu = |groupe: &Value| {
        let mut g = json!({ "nom": "contre-jour-dore" });
        g.as_object_mut().unwrap().extend(groupe.as_object().unwrap().clone());
        g
    };

    assert_eq!(reponse(&b, &["grouper", "Contre-jour doré", "--images", "essai/digue.jpg", "--categorie", "style", "--pour", "parallaxe", "--texte", "Lumière basse, ombres longues."]), rendu(&groupe));
    assert_eq!(b.json("groupes/contre-jour-dore.json"), groupe);

    // Le refaire ajoute des images, sans doublon ; un titre écrit autrement désigne le même groupe, qui garde son titre.
    let complete = b.commande(&["grouper", "contre-jour dore", "--images", "essai/canal.jpg,essai/digue.jpg"]);
    assert_eq!(complete.sortie, "contre-jour-dore : 2 images\n");
    let mut attendu = groupe.clone();
    attendu["images"] = json!(["essai/digue.jpg", "essai/canal.jpg"]);
    assert_eq!(b.json("groupes/contre-jour-dore.json"), attendu);

    // « remplacer » fait de la liste donnée la liste exacte.
    attendu["images"] = json!(["essai/craie.jpg"]);
    attendu["texte"] = "Autre".into();
    assert_eq!(reponse(&b, &["grouper", "Contre-jour doré", "--images", "essai/craie.jpg", "--texte", "Autre", "--remplacer"]), rendu(&attendu));
    assert_eq!(reponse(&b, &["groupes"]), json!({ "groupes": [rendu(&attendu)] }));
}

#[test]
fn un_groupe_peut_n_etre_qu_un_texte_un_titre_une_image_une_categorie_ou_un_usage_qui_ne_vont_pas_sont_refuses() {
    let b = bibliotheque();

    assert_eq!(reponse(&b, &["grouper", "Lisibilité de la silhouette", "--categorie", "composition", "--pour", "storyboard", "--texte", "Elle se lit d'un coup d'œil."]),
        json!({ "nom": "lisibilite-de-la-silhouette", "titre": "Lisibilité de la silhouette", "categorie": "composition", "pour": ["storyboard"], "texte": "Elle se lit d'un coup d'œil.", "images": [] }));
    // Une catégorie vide l'efface.
    assert_eq!(reponse(&b, &["grouper", "Lisibilité de la silhouette", "--categorie", ""])["categorie"], "");

    assert_eq!(refus(&b, &["grouper", "  "]), "Il manque le titre du groupe.\nDonne un titre court, par exemple « Contre-jour doré ».\n");
    assert_eq!(refus(&b, &["grouper"]), "Il manque le titre du groupe.\nDonne un titre court, par exemple « Contre-jour doré ».\n");
    assert_eq!(refus(&b, &["grouper", "X", "--images", "essai/digue.jpg,essai/absente.jpg"]).lines().next(), Some("Image inconnue : essai/absente.jpg"));
    assert_eq!(refus(&b, &["grouper", "X", "--categorie", "couleur"]), "Catégorie inconnue : couleur\nChoisis parmi : style, composition, art-digital.\n");
    assert_eq!(refus(&b, &["grouper", "X", "--pour", "affiche"]), "Usage inconnu : affiche\nChoisis parmi : storyboard, parallaxe, texte-video.\n");
    assert_eq!(refus(&b, &["grouper", "X", "--texte", &"a".repeat(4001)]), "Ce texte fait 4001 caractères : c'est 4000 au plus.\nRaccourcis-le.\n");
    assert!(!b.depot.join("groupes/x.json").exists(), "rien n'a été écrit");
}

#[test]
fn retirer_un_groupe_le_fait_disparaitre_ses_images_restent() {
    let b = bibliotheque();
    b.commande(&["grouper", "Brume", "--images", "essai/digue.jpg"]);
    let inconnu = |nom: &str| format!("Groupe inconnu : {nom}\nLes groupes sont listés par la commande « groups ».\n");

    // Par son nom ou par son titre.
    assert_eq!(b.commande(&["retirer", "--groupe", "Brume"]).sortie, "Groupe retiré : brume\n");

    assert_eq!(reponse(&b, &["groupes"]), json!({ "groupes": [] }));
    assert!(b.depot.join("references/essai/images/digue.jpg").is_file());
    assert_eq!(refus(&b, &["retirer", "--groupe", "brume"]), inconnu("brume"));
    // Un nom tordu ne sort pas du dossier des groupes.
    b.ecrire("references/essai/reference.json.json", "{}");
    assert_eq!(refus(&b, &["retirer", "--groupe", "../references/essai/reference.json"]), inconnu("../references/essai/reference.json"));
    assert!(b.depot.join("references/essai/reference.json.json").is_file());
}

#[test]
fn retirer_une_image_et_un_groupe_d_un_coup_verifie_les_deux_avant_de_rien_retirer() {
    let b = bibliotheque();
    b.commande(&["grouper", "Brume", "--images", "essai/digue.jpg"]);

    assert_eq!(refus(&b, &["retirer", "essai/digue.jpg", "--groupe", "inconnu"]).lines().next(), Some("Groupe inconnu : inconnu"));
    assert!(b.depot.join("references/essai/images/digue.jpg").is_file(), "l'image est restée");

    assert_eq!(reponse(&b, &["retirer", "essai/digue.jpg", "--groupe", "brume"]), json!({ "image": "essai/digue.jpg", "groupe": "brume" }));
    assert_eq!(reponse(&b, &["retirer", "essai/canal.jpg"]), json!({ "image": "essai/canal.jpg", "groupe": null }));
    assert_eq!(Banc::noms(&b.depot.join("references/essai/images")), ["craie.jpg"]);
    assert!(!b.depot.join("groupes/brume.json").exists());
}

/// De quoi chercher : deux textes, un groupe d'images et un thème.
fn decrite() -> Banc {
    let b = bibliotheque();
    b.commande(&["decrire", "essai/digue.jpg", "--sujet", "Un cycliste sur une digue", "--style", "Lumière dorée", "--categories", "style", "--pour", "parallaxe"]);
    b.commande(&["decrire", "essai/craie.jpg", "--sujet", "Titre écrit à la craie", "--art", "Lettres dessinées à la main", "--categories", "art-digital", "--pour", "texte-video"]);
    b.commande(&["grouper", "Contre-jour doré", "--categorie", "style", "--pour", "parallaxe", "--texte", "Lumière basse.", "--images", "essai/digue.jpg,essai/canal.jpg"]);
    b.commande(&["grouper", "Lisibilité", "--categorie", "composition", "--pour", "storyboard", "--texte", "Une silhouette qui se lit d'un coup d'œil."]);
    b
}

#[test]
fn chercher_ignore_accents_et_majuscules_et_croise_categorie_usage_et_provenance() {
    let b = decrite();
    let noms = |args: &[&str], quoi: &str, cle: &str| -> Vec<String> {
        reponse(&b, &[&["chercher"], args].concat())[quoi].as_array().unwrap().iter().map(|x| x[cle].as_str().unwrap().to_string()).collect()
    };
    let images = |args: &[&str]| noms(args, "images", "id");
    let groupes = |args: &[&str]| noms(args, "groupes", "nom");

    let tout = reponse(&b, &["chercher"]);
    assert_eq!(images(&[]), ["essai/canal.jpg", "essai/craie.jpg", "essai/digue.jpg", "vox/000m02s.jpg", "vox/affiche.jpg"]);
    assert_eq!(groupes(&[]), ["contre-jour-dore", "lisibilite"]);
    assert_eq!(tout["images"][2], json!({
        "id": "essai/digue.jpg", "titre": "Essai", "auteur": "Ana Lune", "source": "pinterest",
        "sujet": "Un cycliste sur une digue", "composition": "", "style": "Lumière dorée", "art": "", "categories": ["style"], "pour": ["parallaxe"], "lien": "", "relu": false,
        "groupes": ["contre-jour-dore"],
    }));
    assert_eq!(tout["images"][3]["source"], "video");
    assert_eq!(tout["images"][4]["source"], "web");
    assert_eq!(tout["groupes"][0], json!({ "nom": "contre-jour-dore", "titre": "Contre-jour doré", "categorie": "style", "pour": ["parallaxe"], "texte": "Lumière basse.", "images": ["essai/digue.jpg", "essai/canal.jpg"] }));

    assert_eq!(images(&["DOREE", "cycliste"]), ["essai/digue.jpg"], "tous les mots, sans accent ni majuscule");
    assert_eq!(images(&["doree cycliste"]), ["essai/digue.jpg"], "des mots donnés d'un bloc comptent chacun");
    assert_eq!(images(&["contre-jour"]), ["essai/canal.jpg", "essai/digue.jpg"], "le titre de son groupe compte");
    assert_eq!(images(&["cartes"]), ["vox/000m02s.jpg", "vox/affiche.jpg"], "le titre de sa référence aussi");
    assert_eq!(images(&["ana", "lune", "craie"]), ["essai/craie.jpg"], "et son auteur");
    assert_eq!(groupes(&["silhouette"]), ["lisibilite"]);
    assert_eq!(images(&["--categorie", "art-digital"]), ["essai/craie.jpg"]);
    assert_eq!(images(&["--categorie", "style"]), ["essai/canal.jpg", "essai/digue.jpg"], "une image hérite de la catégorie de son groupe");
    assert_eq!(groupes(&["--categorie", "style"]), ["contre-jour-dore"]);
    assert_eq!(images(&["--pour", "texte-video"]), ["essai/craie.jpg"]);
    assert_eq!(images(&["--pour", "parallaxe"]), ["essai/canal.jpg", "essai/digue.jpg"]);
    assert_eq!(groupes(&["--pour", "storyboard"]), ["lisibilite"]);
    assert_eq!(images(&["--source", "video"]), ["vox/000m02s.jpg"]);
    assert_eq!(images(&["craie", "--source", "pinterest"]), ["essai/craie.jpg"]);
    assert_eq!(images(&["cycliste", "--categorie", "composition"]), [] as [&str; 0]);
}

#[test]
fn chercher_et_groupes_se_lisent_une_ligne_par_trouvaille_un_filtre_inconnu_est_refuse() {
    let b = decrite();

    assert_eq!(b.commande(&["chercher", "contre-jour"]).sortie,
        "image\tessai/canal.jpg\t\nimage\tessai/digue.jpg\tUn cycliste sur une digue\ngroupe\tcontre-jour-dore\tContre-jour doré\t2 images\n");
    assert_eq!(b.commande(&["groupes"]).sortie, "groupe\tcontre-jour-dore\tContre-jour doré\t2 images\ngroupe\tlisibilite\tLisibilité\t0 image\n");
    assert_eq!(b.commande(&["chercher", "licorne"]).sortie, "Rien trouvé.\n");
    assert_eq!(Banc::nouveau().commande(&["groupes"]).sortie, "Rien trouvé.\n");

    assert_eq!(refus(&b, &["chercher", "--categorie", "couleur"]), "Catégorie inconnue : couleur\nChoisis parmi : style, composition, art-digital.\n");
    assert_eq!(refus(&b, &["chercher", "--pour", "affiche"]), "Usage inconnu : affiche\nChoisis parmi : storyboard, parallaxe, texte-video.\n");
    assert_eq!(refus(&b, &["chercher", "--source", "ailleurs"]), "Provenance inconnue : ailleurs\nChoisis parmi : video, pinterest, midjourney, web, fichier, moi.\n");
}

#[test]
fn retirer_une_image_la_sort_de_sa_reference_de_son_texte_et_de_ses_groupes_l_original_reste_sur_le_pc() {
    let b = decrite();
    fs::create_dir_all(b.videos.join("essai/originaux")).unwrap();
    fs::write(b.videos.join("essai/originaux/digue.png"), "original").unwrap();

    assert_eq!(b.commande(&["retirer", "essai/digue.jpg"]).sortie, "Image retirée : essai/digue.jpg\n");

    assert_eq!(Banc::noms(&b.depot.join("references/essai/images")), ["canal.jpg", "craie.jpg"]);
    assert_eq!(b.json("references/essai/textes.json").as_object().unwrap().keys().collect::<Vec<_>>(), ["craie.jpg"]);
    assert_eq!(b.json("groupes/contre-jour-dore.json")["images"], json!(["essai/canal.jpg"]));
    assert!(b.videos.join("essai/originaux/digue.png").is_file());
    let inconnue = |image: &str| format!("Image inconnue : {image}\nUne image se désigne par « reference/image.jpg » ; la commande « search » les liste.\n");
    assert_eq!(refus(&b, &["retirer", "essai/digue.jpg"]), inconnue("essai/digue.jpg"));
    assert_eq!(refus(&b, &["retirer", "essai/../reference.json"]), inconnue("essai/../reference.json"));
    assert_eq!(refus(&b, &["retirer"]), "Il manque ce qu'il faut retirer.\nDonne une image (une-balade/pont.jpg) ou un groupe (--group contre-jour).\n");
    assert!(b.depot.join("references/essai/reference.json").is_file());
}

#[test]
fn une_photo_retiree_d_une_video_quitte_la_note_de_ses_sources_et_les_elements_de_sa_planche() {
    let b = bibliotheque();
    b.fiche("vox", r#"{"plateforme":"youtube","titre":"Vox","photos":{"affiche.jpg":"web"},"elements":[{"nom":"Le port","images":["affiche.jpg","000m02s.jpg"]},{"nom":"La gare","images":[]}]}"#);

    b.commande(&["retirer", "vox/affiche.jpg"]);

    assert_eq!(b.json("references/vox/reference.json"), json!({ "plateforme": "youtube", "titre": "Vox", "photos": {},
        "elements": [{ "nom": "Le port", "images": ["000m02s.jpg"] }, { "nom": "La gare", "images": [] }] }));

    // Une fiche qui ne se lit pas n'est jamais réécrite : l'image part, la fiche reste telle quelle.
    b.fiche("vox", "{ pas du json");
    assert!(b.commande(&["retirer", "vox/000m02s.jpg"]).reussie);
    assert!(!b.depot.join("references/vox/images/000m02s.jpg").exists());
    assert_eq!(b.lire("references/vox/reference.json"), "{ pas du json");
}

#[test]
fn decrire_grouper_et_retirer_ecrivent_les_memes_fichiers_que_l_outil_node() {
    let Some(node) = banc::node() else { return };
    let (rust, jumeau) = (bibliotheque(), bibliotheque());
    let texte = ["--sujet", "Un cycliste sur une digue", "--style", "Lumière dorée", "--pour", "parallaxe,storyboard", "--lien", "https://exemple.fr/epingle/1"];
    let groupe = ["--categorie", "style", "--pour", "parallaxe", "--texte", "Lumière basse, ombres longues."];

    rust.commande(&[&["decrire", "essai/digue.jpg", "--categories", "style,composition"], &texte[..]].concat());
    rust.commande(&["decrire", "essai/canal.jpg", "--sujet", "Un canal", "--relu"]);
    rust.commande(&["decrire", "essai/craie.jpg", "--sujet", "Un titre à la craie"]);
    rust.commande(&["decrire", "vox/affiche.jpg", "--art", "Affiche imprimée"]);
    rust.commande(&[&["grouper", "Contre-jour doré", "--images", "essai/digue.jpg,essai/canal.jpg,vox/affiche.jpg"], &groupe[..]].concat());
    rust.commande(&["grouper", "Lisibilité", "--texte", "Un thème sans image"]);
    rust.commande(&["retirer", "essai/digue.jpg"]);
    rust.commande(&["retirer", "vox/affiche.jpg"]);

    let fait = |args: &[&str]| {
        let r = jumeau.node(&node, args);
        assert!(r.reussie, "{}", r.erreur);
    };
    fait(&[&["decrire", "essai/digue.jpg", "--categorie", "style,composition"], &texte[..]].concat());
    fait(&["decrire", "essai/canal.jpg", "--sujet", "Un canal", "--relu"]);
    fait(&["decrire", "essai/craie.jpg", "--sujet", "Un titre à la craie"]);
    fait(&["decrire", "vox/affiche.jpg", "--art", "Affiche imprimée"]);
    fait(&[&["grouper", "Contre-jour doré", "essai/digue.jpg", "essai/canal.jpg", "vox/affiche.jpg"], &groupe[..]].concat());
    fait(&["grouper", "Lisibilité", "--texte", "Un thème sans image"]);
    fait(&["retirer", "essai/digue.jpg"]);
    fait(&["retirer", "vox/affiche.jpg"]);

    for fichier in ["references/essai/textes.json", "references/vox/textes.json", "references/vox/reference.json", "groupes/contre-jour-dore.json", "groupes/lisibilite.json"] {
        assert_eq!(rust.lire(fichier), jumeau.lire(fichier), "{fichier}");
    }
}

/// C283 : les réponses et les refus de la bibliothèque, en anglais. Les valeurs tapées (style, parallaxe, pinterest) ne changent pas.
#[test]
fn la_bibliotheque_repond_en_anglais() {
    let b = decrite();
    assert_eq!(b.anglais(&["search", "contre-jour"]).sortie,
        "image\tessai/canal.jpg\t\nimage\tessai/digue.jpg\tUn cycliste sur une digue\ngroup\tcontre-jour-dore\tContre-jour doré\t2 images\n");
    assert_eq!(b.anglais(&["groups"]).sortie, "group\tcontre-jour-dore\tContre-jour doré\t2 images\ngroup\tlisibilite\tLisibilité\t0 images\n");
    assert_eq!(b.anglais(&["search", "licorne"]).sortie, "Nothing found.\n");
    assert_eq!(b.anglais(&["describe", "essai/digue.jpg", "--style", "Backlight"]).sortie, "Text written: essai/digue.jpg\n");
    assert_eq!(b.anglais(&["group", "Lisibilité", "--images", "essai/craie.jpg"]).sortie, "lisibilite: 1 image\n");
    assert_eq!(b.anglais(&["remove", "--group", "Lisibilité"]).sortie, "Group removed: lisibilite\n");
    assert_eq!(b.anglais(&["remove", "essai/digue.jpg"]).sortie, "Image removed: essai/digue.jpg\n");

    assert_eq!(b.anglais(&["search", "--category", "couleur"]).erreur, "Unknown category: couleur\nChoose among: style, composition, art-digital.\n");
    assert_eq!(b.anglais(&["search", "--use", "affiche"]).erreur, "Unknown use: affiche\nChoose among: storyboard, parallaxe, texte-video.\n");
    assert_eq!(b.anglais(&["search", "--source", "ailleurs"]).erreur, "Unknown source: ailleurs\nChoose among: video, pinterest, midjourney, web, fichier, moi.\n");
    assert_eq!(b.anglais(&["describe", "essai/nope.jpg", "--style", "x"]).erreur, "Unknown image: essai/nope.jpg\nAn image is written “reference/image.jpg”; the “search” command lists them.\n");
    assert_eq!(b.anglais(&["remove", "--group", "nope"]).erreur, "Unknown group: nope\nGroups are listed by the “groups” command.\n");
}
