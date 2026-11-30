//! C258 : la planche de référence. Les éléments d'une vidéo (un lieu, un bâtiment, un objet), chacun avec ses photos :
//! des images rangées à la main, ou des photos libres de Wikimedia Commons, cherchées puis cochées. Les crédits se copient
//! sous la vidéo. Rien ne sort de cette machine : « Commons » est un faux, lancé ici.
mod banc;
use banc::{Banc, Commons, fabriquer_image, page_commons};
use serde_json::{Value, json};
use std::process::Command;

/// La réponse en JSON d'une commande qui doit réussir.
fn dit(b: &Banc, args: &[&str]) -> Value {
    dit_avec(b, &[], args)
}

fn dit_avec(b: &Banc, reglages: &[(&str, &str)], args: &[&str]) -> Value {
    let r = b.commande_reglee(reglages, &[args, &["--json"]].concat());
    assert!(r.reussie, "{}", r.erreur);
    serde_json::from_str(&r.sortie).unwrap_or_else(|e| panic!("{e} : {}", r.sortie))
}

/// Ce que dit une commande qui doit être refusée.
fn refus(b: &Banc, reglages: &[(&str, &str)], args: &[&str]) -> String {
    let r = b.commande_reglee(reglages, args);
    assert!(!r.reussie, "{}", r.sortie);
    r.erreur
}

/// Les éléments de la planche « Port de Brume », avec leurs images.
fn elements(b: &Banc) -> Vec<(String, Vec<String>)> {
    b.json("references/port-de-brume/reference.json")["elements"].as_array().unwrap().iter()
        .map(|e| (e["nom"].as_str().unwrap().to_string(), e["images"].as_array().unwrap().iter().map(|i| i.as_str().unwrap().to_string()).collect()))
        .collect()
}

fn element(nom: &str, images: &[&str]) -> (String, Vec<String>) {
    (nom.to_string(), images.iter().map(|i| i.to_string()).collect())
}

/// Une image d'essai, ailleurs sur le PC.
fn image(b: &Banc, nom: &str) -> String {
    fabriquer_image(&b.videos.parent().unwrap().join("ailleurs"), nom, "320x200")
}

/// Le faux Commons, qui sert une vraie image comme image réduite.
fn commons(b: &Banc) -> Commons {
    Commons::nouveau(std::fs::read(image(b, "source.png")).unwrap())
}

#[test]
fn une_planche_se_cree_avec_ses_elements_et_son_dossier_sur_le_pc() {
    let b = Banc::nouveau();

    let r = dit(&b, &["planche", "Port de Brume", "--elements", "Le phare des Sablons,Les barques=barque de pêche bois"]);

    let elements = json!([{ "nom": "Le phare des Sablons", "mots": "Le phare des Sablons", "images": [] }, { "nom": "Les barques", "mots": "barque de pêche bois", "images": [] }]);
    assert_eq!(r, json!({ "nom": "port-de-brume", "titre": "Port de Brume", "elements": elements, "styles": [], "origine": "" }));
    let fiche = b.json("references/port-de-brume/reference.json");
    let jour = fiche["ajoute_le"].as_str().unwrap();
    assert!(jour.len() == 10 && jour.split('-').all(|n| n.parse::<u32>().is_ok()), "{jour}");
    assert_eq!(fiche, json!({ "plateforme": "images", "titre": "Port de Brume", "auteur": "", "source": "web", "ajoute_le": jour, "pourquoi": "", "elements": elements }));
    assert!(b.depot.join("references/port-de-brume/images").is_dir());
    assert!(b.videos.join("port-de-brume/originaux").is_dir(), "« Ouvrir le dossier » marche dès la création");
}

#[test]
fn la_refaire_ajoute_des_elements_et_retouche_les_mots_cherches_sans_rien_perdre() {
    let b = Banc::nouveau();
    dit(&b, &["planche", "Port de Brume", "--elements", "Le phare des Sablons,Les barques=barque de pêche bois"]);

    // Un élément connu (aux accents et aux majuscules près) change de mots, un nouveau s'ajoute. Redit sans mots, il ne bouge pas.
    let r = dit(&b, &["planche", "port de brume", "--elements", "le phare des sablons= phare Sablons jetée ,Le pont tournant,les barques"]);

    assert_eq!(r["titre"], "Port de Brume", "la planche garde son titre");
    assert_eq!(r["elements"], json!([
        { "nom": "Le phare des Sablons", "mots": "phare Sablons jetée", "images": [] },
        { "nom": "Les barques", "mots": "barque de pêche bois", "images": [] },
        { "nom": "Le pont tournant", "mots": "Le pont tournant", "images": [] },
    ]));
    assert_eq!(b.json("references/port-de-brume/reference.json")["elements"], r["elements"]);
}

#[test]
fn une_collection_d_images_devient_une_planche_sans_rien_perdre_de_sa_fiche() {
    let b = Banc::nouveau();
    b.fiche("essai", r#"{ "plateforme": "images", "titre": "Essai", "auteur": "Ana Lune", "source": "pinterest", "categorie": "maps" }"#);

    let r = dit(&b, &["planche", "essai", "--elements", "La digue"]);

    assert_eq!(r, json!({ "nom": "essai", "titre": "Essai", "elements": [{ "nom": "La digue", "mots": "La digue", "images": [] }], "styles": [], "origine": "" }));
    assert_eq!(b.json("references/essai/reference.json"), json!({ "plateforme": "images", "titre": "Essai", "auteur": "Ana Lune", "source": "pinterest", "categorie": "maps",
        "elements": [{ "nom": "La digue", "mots": "La digue", "images": [] }] }));
}

#[test]
fn un_titre_vide_un_element_sans_nom_ou_le_nom_d_une_video_sont_refuses_et_rien_n_est_ecrit() {
    let b = Banc::nouveau();
    let video = r#"{ "url": "https://www.youtube.com/watch?v=abc", "plateforme": "youtube", "titre": "Cartes qui mentent" }"#;
    b.fiche("cartes-qui-mentent", video);
    b.fiche("cassee", "{ pas du json");

    assert_eq!(refus(&b, &[], &["planche", " "]), "Il manque le titre de la planche.\nPar exemple : reference board \"Port de Brume\" --elements \"Le phare,Les barques\".\n");
    assert_eq!(refus(&b, &[], &["planche"]), "Il manque le titre de la planche.\nPar exemple : reference board \"Port de Brume\" --elements \"Le phare,Les barques\".\n");
    assert_eq!(refus(&b, &[], &["planche", "Port de Brume", "--elements", "Le phare,=phare des Sablons"]),
        "Il manque le nom d'un élément.\nUn élément est un lieu, un bâtiment ou un objet de la vidéo : « Le phare », « Les barques ».\n");
    assert!(!b.depot.join("references/port-de-brume").exists());
    assert!(!b.videos.join("port-de-brume").exists());
    assert_eq!(refus(&b, &[], &["planche", "Cartes qui mentent", "--elements", "Le phare"]), "cartes-qui-mentent est une vidéo, pas une planche.\nDonne un autre titre à la planche.\n");
    assert_eq!(b.lire("references/cartes-qui-mentent/reference.json"), video);
    // Une fiche qui ne se lit pas n'est jamais réécrite.
    assert!(refus(&b, &[], &["planche", "cassee", "--elements", "Le phare"]).starts_with("La fiche de cassee est illisible."));
    assert_eq!(b.lire("references/cassee/reference.json"), "{ pas du json");
    // Des éléments qui ne sont pas ce que l'outil écrit (une fiche retouchée à la main) : il ne les réécrit pas.
    for tordus in [r#""oups""#, "[1]"] {
        let fiche = format!(r#"{{ "plateforme": "images", "titre": "Tordue", "elements": {tordus} }}"#);
        b.fiche("tordue", &fiche);
        assert!(refus(&b, &[], &["planche", "tordue", "--elements", "Le phare"]).starts_with("La fiche de tordue est illisible."), "{tordus}");
        assert_eq!(b.lire("references/tordue/reference.json"), fiche);
        assert_eq!(refus(&b, &[], &["credits", "tordue"]), "tordue n'est pas une planche.\nUne planche se crée avec la commande « board ».\n");
    }
    // Un nom d'élément ou des mots trop longs sont refusés, pas coupés.
    let long = "x".repeat(81);
    assert!(refus(&b, &[], &["planche", "Port de Brume", "--elements", &long]).starts_with("Ce nom fait 81 caractères : c'est 80 au plus."));
    assert!(!b.depot.join("references/port-de-brume").exists());
}

#[test]
fn une_planche_se_lit_en_une_ligne() {
    let b = Banc::nouveau();

    assert_eq!(b.commande(&["planche", "Port de Brume"]).sortie, "port-de-brume : 0 élément\n");
    assert_eq!(b.commande(&["planche", "Port de Brume", "--elements", "Le phare=phare des Sablons,Les barques"]).sortie, "port-de-brume : 2 éléments (Le phare, Les barques)\n");
    assert_eq!(b.commande(&["planche", "Port de Brume", "--retirer", "les barques"]).sortie, "port-de-brume : 1 élément (Le phare)\n");
}

#[test]
fn importer_range_les_images_dans_un_element_de_la_planche_et_elles_passent_d_un_element_a_l_autre() {
    if !banc::ffmpeg() { return }
    let b = Banc::nouveau();
    dit(&b, &["planche", "Port de Brume", "--elements", "Le phare,Les barques"]);

    let r = dit(&b, &["importer", &image(&b, "jetee.png"), &image(&b, "coque.png"), "--nom", "Port de Brume", "--element", "le phare"]);

    assert_eq!(r["images"], json!(["coque.jpg", "jetee.jpg"]));
    assert_eq!(elements(&b), [element("Le phare", &["coque.jpg", "jetee.jpg"]), element("Les barques", &[])]);

    // Une image rangée ailleurs quitte l'élément où elle était. La ranger deux fois ne la double pas.
    let r = dit(&b, &["planche", "port-de-brume", "--element", "les barques", "--images", "coque.jpg,coque.jpg"]);
    assert_eq!(r["elements"][1], json!({ "nom": "Les barques", "mots": "Les barques", "images": ["coque.jpg"] }));
    assert_eq!(elements(&b), [element("Le phare", &["jetee.jpg"]), element("Les barques", &["coque.jpg"])]);
    dit(&b, &["planche", "port-de-brume", "--element", "Les barques", "--images", "coque.jpg"]);
    assert_eq!(elements(&b), [element("Le phare", &["jetee.jpg"]), element("Les barques", &["coque.jpg"])]);

    // Un élément retiré laisse ses images dans la planche.
    let r = dit(&b, &["planche", "Port de Brume", "--retirer", "le phare"]);
    assert_eq!(r["elements"], json!([{ "nom": "Les barques", "mots": "Les barques", "images": ["coque.jpg"] }]));
    assert_eq!(Banc::noms(&b.depot.join("references/port-de-brume/images")), ["coque.jpg", "jetee.jpg"]);
}

#[test]
fn un_element_inconnu_une_image_absente_ou_une_collection_qui_n_est_pas_une_planche_sont_refuses_avant_de_rien_changer() {
    if !banc::ffmpeg() { return }
    let b = Banc::nouveau();
    dit(&b, &["planche", "Port de Brume", "--elements", "Le phare,Les barques"]);
    dit(&b, &["importer", &image(&b, "jetee.png"), "--nom", "Port de Brume", "--element", "Le phare"]);
    dit(&b, &["importer", &image(&b, "digue.png"), "--nom", "Essai"]);
    let avant = b.lire("references/port-de-brume/reference.json");
    let x = image(&b, "x.png");

    // Un élément inconnu est refusé avant d'importer.
    assert_eq!(refus(&b, &[], &["importer", &x, "--nom", "Port de Brume", "--element", "La halle"]), "Élément inconnu : La halle\nLes éléments de port-de-brume : Le phare, Les barques.\n");
    assert_eq!(refus(&b, &[], &["importer", &x, "--nom", "Essai", "--element", "Le phare"]), "essai n'est pas une planche.\nUne planche se crée avec la commande « board ».\n");
    assert_eq!(refus(&b, &[], &["importer", &x, "--nom", "Jamais vue", "--element", "Le phare"]), "jamais-vue n'est pas une planche.\nUne planche se crée avec la commande « board ».\n");
    assert_eq!(Banc::noms(&b.depot.join("references/port-de-brume/images")), ["jetee.jpg"]);
    assert_eq!(Banc::noms(&b.depot.join("references/essai/images")), ["digue.jpg"]);
    assert!(!b.depot.join("references/jamais-vue").exists());

    let planche = |args: &[&str]| refus(&b, &[], &[&["planche", "port-de-brume"], args].concat());
    assert_eq!(planche(&["--retirer", "absent"]), "Élément inconnu : absent\nLes éléments de port-de-brume : Le phare, Les barques.\n");
    assert_eq!(planche(&["--element", "La halle", "--images", "jetee.jpg"]), "Élément inconnu : La halle\nLes éléments de port-de-brume : Le phare, Les barques.\n");
    assert_eq!(planche(&["--element", "Les barques", "--images", "jetee.jpg,absente.jpg"]), "Image inconnue : absente.jpg\nChoisis parmi les images de la planche.\n");
    assert_eq!(planche(&["--element", "Les barques", "--images", "../reference.json"]), "Image inconnue : ../reference.json\nChoisis parmi les images de la planche.\n");
    // Ranger se dit en deux mots : où, et quoi.
    let geste = "Pour ranger des images dans un élément : --element \"Les barques\" --images coque.jpg,jetee.jpg.\n";
    assert_eq!(planche(&["--element", "Les barques"]), format!("Il manque les images à ranger.\n{geste}"));
    assert_eq!(planche(&["--images", "jetee.jpg"]), format!("Il manque l'élément où ranger ces images.\n{geste}"));
    // L'élément qu'on retire dans la même commande ne peut plus recevoir d'images.
    assert_eq!(planche(&["--retirer", "Les barques", "--element", "Les barques", "--images", "jetee.jpg"]), "Élément inconnu : Les barques\nLes éléments de port-de-brume : Le phare.\n");
    assert_eq!(b.lire("references/port-de-brume/reference.json"), avant, "rien n'a changé");
}

#[test]
fn la_fiche_d_une_planche_donne_ses_elements_et_leur_recherche_google_images_a_ouvrir() {
    let b = Banc::nouveau();
    dit(&b, &["planche", "Port de Brume", "--elements", "Le phare=phare des Sablons & jetée,Les barques"]);
    b.fiche("essai", r#"{ "plateforme": "images", "titre": "Essai" }"#);

    assert_eq!(dit(&b, &["fiche", "port-de-brume"])["elements"], json!([
        { "nom": "Le phare", "mots": "phare des Sablons & jetée", "images": [], "google": "https://www.google.com/search?udm=2&q=phare%20des%20Sablons%20%26%20jet%C3%A9e" },
        { "nom": "Les barques", "mots": "Les barques", "images": [], "google": "https://www.google.com/search?udm=2&q=Les%20barques" },
    ]));
    assert_eq!(dit(&b, &["fiche", "essai"])["elements"], Value::Null, "une collection sans éléments n'est pas une planche");
    assert!(b.commande(&["fiche", "port-de-brume"]).sortie.contains("\nÉléments : Le phare (0 image), Les barques (0 image)\n"), "{}", b.commande(&["fiche", "port-de-brume"]).sortie);
}

#[test]
fn la_recherche_d_un_element_rend_les_photos_de_commons_dans_son_ordre_ce_qui_n_est_pas_une_image_est_ecarte() {
    let (b, c) = (Banc::nouveau(), Commons::nouveau(Vec::new()));
    dit(&b, &["planche", "Port de Brume", "--elements", "Le phare=phare des Sablons"]);

    let r = dit_avec(&b, &[("COMMONS", &c.api)], &["commons", "port-de-brume", "--element", "le phare"]);

    assert_eq!(r, json!({ "nom": "port-de-brume", "element": "Le phare", "mots": "phare des Sablons", "photos": [
        { "id": "11", "titre": "Le phare vu de la jetée", "auteur": "M. Tessier", "licence": "CC BY-SA 4.0", "largeur": 4000, "hauteur": 3000,
          "vignette": c.reduite(330, "Le phare vu de la jetée.jpg"), "page": page_commons("Le_phare_vu_de_la_jetée.jpg"), "deja": false },
        { "id": "12", "titre": "Phare, côté port", "auteur": "P. Varenne", "licence": "CC BY-SA 3.0", "largeur": 2400, "hauteur": 1600,
          "vignette": c.reduite(330, "Phare, côté port.png"), "page": page_commons("Phare,_côté_port.png"), "deja": false },
        { "id": "13", "titre": "Carte postale de 1910", "auteur": "auteur inconnu", "licence": "Public domain", "largeur": 1500, "hauteur": 960,
          "vignette": c.reduite(330, "Carte postale de 1910.tif"), "page": page_commons("Carte_postale_de_1910.tif"), "deja": false },
    ] }));
    // La demande faite à Commons : les fichiers (espace 6), les mots de l'élément, vingt résultats, une petite image pour la grille.
    let d = &c.demandes()[0];
    assert_eq!(d.chemin, "/w/api.php");
    assert_eq!([d.q("action"), d.q("format"), d.q("formatversion"), d.q("generator"), d.q("gsrsearch"), d.q("gsrnamespace"), d.q("gsrlimit")], ["query", "json", "2", "search", "phare des Sablons", "6", "20"]);
    assert_eq!([d.q("prop"), d.q("iiprop"), d.q("iiextmetadatafilter"), d.q("iiurlwidth")], ["imageinfo", "url|size|mime|extmetadata", "Artist|LicenseShortName", "330"]);
    // L'outil se nomme, comme Wikimedia le demande aux outils : sans adresse d'une personne, et sans se faire passer pour un navigateur.
    assert_eq!(d.agent, "references-style/1.0 (outil personnel de planches de reference)");
}

#[test]
fn d_autres_mots_le_temps_d_une_recherche_et_le_nom_de_l_outil_se_regle_sans_toucher_au_code() {
    let (b, c) = (Banc::nouveau(), Commons::nouveau(Vec::new()));
    dit(&b, &["planche", "Port de Brume", "--elements", "Le phare=phare des Sablons"]);

    let r = dit_avec(&b, &[("COMMONS", &c.api), ("REFERENCES_AGENT", "essai/2.0 (un contact)")], &["commons", "port-de-brume", "--element", "Le phare", "--mots", " lanterne rouge "]);

    assert_eq!(r["mots"], "lanterne rouge");
    assert_eq!(c.demandes()[0].q("gsrsearch"), "lanterne rouge");
    assert_eq!(c.demandes()[0].agent, "essai/2.0 (un contact)");
    assert_eq!(b.json("references/port-de-brume/reference.json")["elements"][0]["mots"], "phare des Sablons", "les mots de l'élément ne changent pas");
    assert_eq!(dit_avec(&b, &[("COMMONS", &c.api)], &["commons", "port-de-brume", "--element", "Le phare", "--mots", "rien"])["photos"], json!([]));
}

#[test]
fn quand_commons_ne_repond_pas_la_panne_est_dite_simplement() {
    let (b, c) = (Banc::nouveau(), Commons::nouveau(Vec::new()));
    dit(&b, &["planche", "Port de Brume", "--elements", "Le phare"]);
    b.fiche("essai", r#"{ "plateforme": "images", "titre": "Essai" }"#);
    let chercher = |api: &str, args: &[&str]| refus(&b, &[("COMMONS", api)], &[&["commons"], args].concat());

    assert_eq!(chercher(&c.api, &["port-de-brume", "--element", "Le phare", "--mots", "panne"]), "Wikimedia Commons ne répond pas (code 503).\nRéessaie dans un moment.\n");
    assert_eq!(chercher(&c.api, &["port-de-brume", "--element", "Le phare", "--mots", "erreur"]), "Wikimedia Commons ne répond pas (la recherche est fermée).\nRéessaie dans un moment.\n");
    assert_eq!(chercher(&c.api, &["port-de-brume", "--element", "Le phare", "--mots", "refus"]),
        "Wikimedia Commons ne répond pas (code 403).\nCommons refuse l'outil : il réclame sans doute un contact dans son nom. On peut lui en donner un avec la variable REFERENCES_AGENT.\n");
    assert_eq!(chercher("http://127.0.0.1:1/w/api.php", &["port-de-brume", "--element", "Le phare"]), "Wikimedia Commons ne répond pas.\nRéessaie dans un moment.\n");
    // Ce qui est mal demandé est refusé sans rien demander à Commons.
    let avant = c.demandes().len();
    assert_eq!(chercher(&c.api, &["port-de-brume", "--element", "La halle"]), "Élément inconnu : La halle\nLes éléments de port-de-brume : Le phare.\n");
    assert_eq!(chercher(&c.api, &["port-de-brume"]), "Il manque l'élément.\nPar exemple : reference commons port-de-brume --element \"Le phare\".\n");
    assert_eq!(chercher(&c.api, &["essai", "--element", "Le phare"]), "essai n'est pas une planche.\nUne planche se crée avec la commande « board ».\n");
    assert_eq!(chercher(&c.api, &["jamais-vue", "--element", "Le phare"]), "jamais-vue n'est pas une planche.\nUne planche se crée avec la commande « board ».\n");
    assert_eq!(c.demandes().len(), avant);
}

#[test]
fn les_photos_cochees_entrent_dans_l_element_avec_auteur_licence_et_page_d_origine() {
    if !banc::ffmpeg() { return }
    let b = Banc::nouveau();
    let c = commons(&b);
    let reglage = [("COMMONS", c.api.as_str())];
    dit(&b, &["planche", "Port de Brume", "--elements", "Le phare,Les barques"]);

    let r = dit_avec(&b, &reglage, &["prendre", "port-de-brume", "--element", "le phare", "--photos", "11,13,14,99,x; rm,15"]);

    assert_eq!(r, json!({ "nom": "port-de-brume", "element": "Le phare", "images": ["le-phare-vu-de-la-jetee.jpg", "carte-postale-de-1910.jpg"], "deja": 0, "refusees": [
        { "photo": "Plan du phare", "raison": "ce n'est pas une image" },
        { "photo": "99", "raison": "introuvable sur Commons" },
        { "photo": "x; rm", "raison": "ce n'est pas un numéro de Commons" },
        { "photo": "Quai sans image", "raison": "ce n'est pas une image jpg, png ou webp" },
    ] }));
    assert_eq!(b.json("references/port-de-brume/textes.json")["le-phare-vu-de-la-jetee.jpg"], json!({ "sujet": "Le phare vu de la jetée", "composition": "", "style": "", "art": "",
        "categories": [], "pour": [], "lien": page_commons("Le_phare_vu_de_la_jetée.jpg"), "relu": false, "auteur": "M. Tessier", "licence": "CC BY-SA 4.0" }));
    assert_eq!(elements(&b), [element("Le phare", &["le-phare-vu-de-la-jetee.jpg", "carte-postale-de-1910.jpg"]), element("Les barques", &[])]);
    assert_eq!(std::fs::read(b.depot.join("references/port-de-brume/images/carte-postale-de-1910.jpg")).unwrap()[..2], [0xff, 0xd8], "un JPEG");

    // Une seule demande pour les fiches, par leurs numéros. C'est l'image réduite à 1920 qui est téléchargée
    // (un TIFF ou un original de 40 Mo ne passeraient pas), par l'outil qui se nomme.
    let demandes = c.demandes();
    assert_eq!([demandes[0].q("pageids"), demandes[0].q("iiurlwidth"), demandes[0].q("generator")], ["11|13|14|99|15", "1920", ""]);
    let reduites: Vec<&str> = demandes.iter().filter(|d| d.chemin.starts_with("/reduites/")).map(|d| d.chemin.as_str()).collect();
    assert_eq!(reduites, ["/reduites/1920px-Le phare vu de la jetée.jpg.png", "/reduites/1920px-Carte postale de 1910.tif.png", "/reduites/1920px-Quai sans image.jpg.png"]);
    assert_eq!(demandes.len(), 4);
    assert!(demandes.iter().all(|d| d.agent.starts_with("references-style/")));
    assert_eq!(Banc::noms(&b.videos.join("port-de-brume/originaux")), ["carte-postale-de-1910.png", "le-phare-vu-de-la-jetee.png"], "l'original porte le titre de la photo");
    assert_eq!(Banc::noms(&b.videos.join("port-de-brume")), ["originaux"], "rien ne traîne de ce qui a été reçu");

    // Ce qui est déjà dans la planche (même page d'origine) n'est pas repris, même pour un autre élément ; la recherche le dit.
    let r = dit_avec(&b, &reglage, &["prendre", "port-de-brume", "--element", "Les barques", "--photos", "11,12,12"]);
    assert_eq!(r, json!({ "nom": "port-de-brume", "element": "Les barques", "images": ["phare-cote-port.jpg"], "deja": 2, "refusees": [] }));
    assert_eq!(elements(&b), [element("Le phare", &["le-phare-vu-de-la-jetee.jpg", "carte-postale-de-1910.jpg"]), element("Les barques", &["phare-cote-port.jpg"])]);
    let photos = dit_avec(&b, &reglage, &["commons", "port-de-brume", "--element", "Le phare"])["photos"].clone();
    assert_eq!(photos.as_array().unwrap().iter().map(|p| p["deja"].as_bool().unwrap()).collect::<Vec<_>>(), [true, true, true]);
    // Le texte d'une photo de Commons dit son auteur et sa licence ; celui d'une autre image n'en a pas.
    let texte = dit(&b, &["decrire", "port-de-brume/phare-cote-port.jpg"]);
    assert_eq!([&texte["sujet"], &texte["auteur"], &texte["licence"]], ["Phare, côté port", "P. Varenne", "CC BY-SA 3.0"]);
}

#[test]
fn ce_que_commons_donne_n_entre_que_si_c_est_une_image_lisible_venue_d_une_adresse_du_web() {
    if !banc::ffmpeg() { return }
    let (b, c) = (Banc::nouveau(), Commons::nouveau(b"pas une image".to_vec()));
    dit(&b, &["planche", "Port de Brume", "--elements", "Le phare"]);

    let r = dit_avec(&b, &[("COMMONS", &c.api)], &["prendre", "port-de-brume", "--element", "Le phare", "--photos", "16,17,11"]);

    // Une page qui n'est pas une adresse du web ne devient pas un lien ; une image qui n'en est pas une n'est jamais demandée ;
    // ce que ffmpeg ne sait pas lire n'entre pas.
    assert_eq!(r, json!({ "nom": "port-de-brume", "element": "Le phare", "images": [], "deja": 0, "refusees": [
        { "photo": "Page tordue", "raison": "ce n'est pas une image" },
        { "photo": "Image tordue", "raison": "ce n'est pas une image" },
        { "photo": "Le phare vu de la jetée", "raison": "ffmpeg n'a pas pu la lire" },
    ] }));
    assert_eq!(c.demandes().iter().filter(|d| d.chemin != "/w/api.php").map(|d| d.chemin.clone()).collect::<Vec<_>>(), ["/reduites/1920px-Le phare vu de la jetée.jpg.png"]);
    assert_eq!(elements(&b), [element("Le phare", &[])]);
    assert_eq!(Banc::noms(&b.depot.join("references/port-de-brume")), ["images", "reference.json"], "aucun texte n'est écrit");
    assert_eq!(Banc::noms(&b.depot.join("references/port-de-brume/images")), Vec::<String>::new());
    assert_eq!(Banc::noms(&b.videos.join("port-de-brume")), ["originaux"], "rien ne traîne de ce qui a été reçu");
    assert_eq!(Banc::noms(&b.videos.join("port-de-brume/originaux")), Vec::<String>::new());
}

#[test]
fn rien_de_coche_plus_de_vingt_photos_ou_un_element_inconnu_sont_refuses_sans_rien_demander_a_commons() {
    let (b, c) = (Banc::nouveau(), Commons::nouveau(Vec::new()));
    dit(&b, &["planche", "Port de Brume", "--elements", "Le phare"]);
    let prendre = |args: &[&str]| refus(&b, &[("COMMONS", &c.api)], &[&["prendre", "port-de-brume"], args].concat());
    let vingt_et_une = (1..=21).map(|n| n.to_string()).collect::<Vec<_>>().join(",");

    assert_eq!(prendre(&["--element", "Le phare"]), "Aucune photo cochée.\nCoche des photos dans la grille, ou donne leurs numéros : --photos 123,456.\n");
    assert_eq!(prendre(&["--element", "Le phare", "--photos", ""]), "Aucune photo cochée.\nCoche des photos dans la grille, ou donne leurs numéros : --photos 123,456.\n");
    assert_eq!(prendre(&["--element", "Le phare", "--photos", &vingt_et_une]), "21 photos cochées : c'est 20 photos au plus à la fois.\nAjoute-les en deux fois.\n");
    assert_eq!(prendre(&["--element", "La halle", "--photos", "11"]), "Élément inconnu : La halle\nLes éléments de port-de-brume : Le phare.\n");
    assert_eq!(prendre(&["--photos", "11"]), "Il manque l'élément.\nPar exemple : reference take port-de-brume --element \"Le phare\" --photos 123,456.\n");
    assert_eq!(c.demandes().len(), 0);
    // Des numéros qui n'en sont pas : chacun est refusé, et Commons n'est pas dérangé pour rien.
    let r = dit_avec(&b, &[("COMMONS", &c.api)], &["prendre", "port-de-brume", "--element", "Le phare", "--photos", "abc,1234567890123"]);
    assert_eq!(r["refusees"], json!([{ "photo": "abc", "raison": "ce n'est pas un numéro de Commons" }, { "photo": "1234567890123", "raison": "ce n'est pas un numéro de Commons" }]));
    assert_eq!(c.demandes().len(), 0);
}

#[test]
fn quand_commons_tombe_en_panne_au_moment_de_prendre_rien_n_entre() {
    let b = Banc::nouveau();
    dit(&b, &["planche", "Port de Brume", "--elements", "Le phare"]);

    let r = refus(&b, &[("COMMONS", "http://127.0.0.1:1/w/api.php")], &["prendre", "port-de-brume", "--element", "Le phare", "--photos", "11"]);

    assert_eq!(r, "Wikimedia Commons ne répond pas.\nRéessaie dans un moment.\n");
    assert_eq!(elements(&b), [element("Le phare", &[])]);
    assert_eq!(Banc::noms(&b.videos.join("port-de-brume")), ["originaux"]);
}

#[test]
fn les_credits_une_ligne_par_photo_de_commons_une_image_du_web_reste_un_modele_sans_credit() {
    if !banc::ffmpeg() { return }
    let b = Banc::nouveau();
    let c = commons(&b);
    let reglage = [("COMMONS", c.api.as_str())];
    dit(&b, &["planche", "Port de Brume", "--elements", "Le phare,Les barques"]);
    b.fiche("essai", r#"{ "plateforme": "images", "titre": "Essai" }"#);

    assert_eq!(dit(&b, &["credits", "port-de-brume"]), json!({ "photos": 0, "texte": "" }));
    assert_eq!(b.commande(&["credits", "port-de-brume"]).sortie, "Aucune photo de Commons dans cette planche : rien à créditer.\n");
    dit_avec(&b, &reglage, &["prendre", "port-de-brume", "--element", "Les barques", "--photos", "12"]);
    dit_avec(&b, &reglage, &["prendre", "port-de-brume", "--element", "Le phare", "--photos", "13,11"]);
    // Une image prise ailleurs, même décrite et avec sa page d'origine, reste un modèle : pas de licence, pas de crédit.
    dit(&b, &["importer", &image(&b, "quai.png"), "--nom", "Port de Brume", "--element", "Le phare"]);
    dit(&b, &["decrire", "port-de-brume/quai.jpg", "--sujet", "Le quai, vu sur un site", "--lien", "https://exemple.test/quai"]);
    // Une photo de Commons sortie de tous les éléments est encore dans la planche : elle se crédite, après les autres.
    dit(&b, &["planche", "port-de-brume", "--retirer", "Les barques"]);

    let texte = [
        "Photos : Wikimedia Commons".to_string(),
        format!("« Carte postale de 1910 », auteur inconnu, Public domain, {}", page_commons("Carte_postale_de_1910.tif")),
        format!("« Le phare vu de la jetée », M. Tessier, CC BY-SA 4.0, {}", page_commons("Le_phare_vu_de_la_jetée.jpg")),
        format!("« Phare, côté port », P. Varenne, CC BY-SA 3.0, {}", page_commons("Phare,_côté_port.png")),
    ].join("\n");
    assert_eq!(dit(&b, &["credits", "port-de-brume"]), json!({ "photos": 3, "texte": texte }));
    assert_eq!(b.commande(&["credits", "port-de-brume"]).sortie, format!("{texte}\n"));
    assert_eq!(refus(&b, &[], &["credits", "essai"]), "essai n'est pas une planche.\nUne planche se crée avec la commande « board ».\n");
    assert_eq!(refus(&b, &[], &["credits"]), "Il manque le nom de la planche.\nPar exemple : reference credits port-de-brume.\n");
}

#[test]
fn chercher_et_prendre_sur_commons_se_lisent_en_quelques_lignes() {
    if !banc::ffmpeg() { return }
    let b = Banc::nouveau();
    let c = commons(&b);
    let lancee = |args: &[&str]| {
        let r = b.commande_avec(("COMMONS", &c.api), args);
        assert!(r.reussie, "{}", r.erreur);
        r.sortie
    };
    dit(&b, &["planche", "Port de Brume", "--elements", "Le phare=phare des Sablons,Les barques"]);

    assert_eq!(lancee(&["commons", "port-de-brume", "--element", "Le phare"]),
        "11\tLe phare vu de la jetée\tM. Tessier\tCC BY-SA 4.0\t4000x3000\n12\tPhare, côté port\tP. Varenne\tCC BY-SA 3.0\t2400x1600\n13\tCarte postale de 1910\tauteur inconnu\tPublic domain\t1500x960\n");
    assert_eq!(lancee(&["commons", "port-de-brume", "--element", "Le phare", "--mots", "rien"]), "Rien trouvé.\n");
    assert_eq!(lancee(&["prendre", "port-de-brume", "--element", "Le phare", "--photos", "11,14"]),
        "port-de-brume, Le phare : 1 photo ajoutée (le-phare-vu-de-la-jetee.jpg)\nrefusée : Plan du phare (ce n'est pas une image)\n");
    assert_eq!(lancee(&["prendre", "port-de-brume", "--element", "Les barques", "--photos", "11,12,13"]),
        "port-de-brume, Les barques : 2 photos ajoutées (phare-cote-port.jpg, carte-postale-de-1910.jpg), 1 déjà dans la planche\n");
    assert_eq!(lancee(&["prendre", "port-de-brume", "--element", "Les barques", "--photos", "11"]), "port-de-brume, Les barques : 0 photo ajoutée, 1 déjà dans la planche\n");
    assert!(lancee(&["commons", "port-de-brume", "--element", "Le phare"]).starts_with("11\tLe phare vu de la jetée\tM. Tessier\tCC BY-SA 4.0\t4000x3000\tdéjà dans la planche\n12\t"));
    let aide = b.commande(&[]).sortie;
    for mot in ["reference board", "reference commons", "reference take", "reference credits", "--element", "--photos"] {
        assert!(aide.contains(mot), "{mot}");
    }
    assert!(!aide.contains("planche, extraire"), "la planche n'est plus « encore dans l'outil Node »");
}

#[test]
fn la_planche_ecrit_les_memes_fichiers_que_l_outil_node() {
    let (true, Some(node)) = (banc::ffmpeg(), banc::node()) else { return };
    let (b, autre) = (Banc::nouveau(), Banc::nouveau());
    let c = commons(&b);
    let coque = image(&b, "coque.png");
    let outil = format!("{}/../../outil/reference.mjs", env!("CARGO_MANIFEST_DIR"));
    let par_node = |args: &[&str]| {
        let r = Command::new(&node).arg(&outil).args(args)
            .env("REFERENCES_DEPOT", &autre.depot).env("REFERENCES_VIDEOS", &autre.videos).env("COMMONS", &c.api).env("TZ", "UTC").output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        String::from_utf8(r.stdout).unwrap()
    };
    let par_rust = |args: &[&str]| {
        let r = b.commande_avec(("COMMONS", &c.api), args);
        assert!(r.reussie, "{}", r.erreur);
        r.sortie
    };
    let memes = |chemin: &str| assert_eq!(b.lire(chemin), autre.lire(chemin), "{chemin}");

    assert_eq!(par_rust(&["planche", "Port de Brume", "--elements", "Le phare=phare des Sablons,Les barques"]), par_node(&["planche", "Port de Brume", "Le phare=phare des Sablons", "Les barques"]));
    memes("references/port-de-brume/reference.json");
    par_node(&["importer", &coque, "--nom", "Port de Brume", "--element", "Les barques"]);
    par_rust(&["importer", &coque, "--nom", "Port de Brume", "--element", "Les barques"]);
    assert_eq!(par_rust(&["prendre", "port-de-brume", "--element", "Le phare", "--photos", "11,13,14"]), par_node(&["commons", "port-de-brume", "Le phare", "--prendre", "11,13,14"]));
    assert_eq!(par_rust(&["commons", "port-de-brume", "--element", "Les barques"]), par_node(&["commons", "port-de-brume", "Les barques"]));
    par_rust(&["planche", "Port de Brume", "--elements", "le phare=lanterne", "--element", "le phare", "--images", "coque.jpg"]);
    par_node(&["planche", "Port de Brume", "le phare=lanterne"]);
    assert_eq!(par_rust(&["planche", "Port de Brume", "--retirer", "Les barques"]), par_node(&["planche", "Port de Brume", "--retirer", "Les barques"]));
    // L'outil Node ne range une image d'un élément à l'autre que depuis sa page : ici, seule la liste des images de l'élément diffère.
    let mut fiche = b.json("references/port-de-brume/reference.json");
    assert_eq!(fiche["elements"][0]["images"], json!(["le-phare-vu-de-la-jetee.jpg", "carte-postale-de-1910.jpg", "coque.jpg"]));
    fiche["elements"][0]["images"] = json!(["le-phare-vu-de-la-jetee.jpg", "carte-postale-de-1910.jpg"]);
    assert_eq!(fiche, autre.json("references/port-de-brume/reference.json"));
    memes("references/port-de-brume/textes.json");
    assert_eq!(par_rust(&["credits", "port-de-brume"]), par_node(&["credits", "port-de-brume"]));
    for dossier in [&b.depot.join("references/port-de-brume/images"), &b.videos.join("port-de-brume/originaux")] {
        let chez_node = autre.depot.parent().unwrap().join(dossier.strip_prefix(b.depot.parent().unwrap()).unwrap());
        assert_eq!(Banc::noms(dossier), Banc::noms(&chez_node));
    }
}

// Brancher un autre outil de la suite : la planche est le projet. Elle dit quels styles elle reproduit, et garde le code que lui
// donne l'outil d'où vient le film. Exemples inventés.

/// Deux références de style et la planche « Port de Brume ».
fn planche_et_styles() -> Banc {
    let b = Banc::nouveau();
    b.fiche("un-trait-epais", r#"{ "plateforme": "youtube", "titre": "Un trait épais", "pourquoi": "Les aplats.", "ajoute_le": "2026-11-01" }"#);
    b.ecrire("references/un-trait-epais/images/000m04s.jpg", "image");
    b.ecrire("references/un-trait-epais/style.md", "# Style : Un trait épais\n\n## Palette\nOcre et bleu nuit.\n");
    b.fiche("une-lumiere-rasante", r#"{ "plateforme": "images", "titre": "Une lumière rasante", "ajoute_le": "2026-11-02" }"#);
    assert!(b.commande(&["planche", "Port de Brume", "--elements", "Le phare"]).reussie);
    b
}

fn fiche_de_la_planche(b: &Banc) -> Value {
    b.json("references/port-de-brume/reference.json")
}

#[test]
fn une_planche_dit_quels_styles_elle_reproduit_et_sa_fiche_les_donne_avec_leurs_mots() {
    let b = planche_et_styles();

    // Un style est une référence : elle se donne par son nom, ou par son code.
    let r = dit(&b, &["planche", "Port de Brume", "--styles", "un-trait-epais,RS-P02"]);
    assert_eq!(r["styles"], json!(["un-trait-epais", "une-lumiere-rasante"]));
    assert_eq!(fiche_de_la_planche(&b)["styles"], json!(["un-trait-epais", "une-lumiere-rasante"]));
    assert_eq!(elements(&b), [element("Le phare", &[])], "les éléments ne bougent pas");

    // Un seul appel donne à un autre outil ce qu'il y a à créer et les styles à reproduire, avec leurs mots et leurs images.
    let images = |nom: &str| b.depot.join("references").join(nom).join("images").to_str().unwrap().to_string();
    assert_eq!(dit(&b, &["fiche", "port-de-brume"])["styles"], json!([
        { "nom": "un-trait-epais", "code": "RS-P01", "titre": "Un trait épais", "pourquoi": "Les aplats.",
          "style": "# Style : Un trait épais\n\n## Palette\nOcre et bleu nuit.\n", "dossier_images": images("un-trait-epais"), "images": ["000m04s.jpg"] },
        { "nom": "une-lumiere-rasante", "code": "RS-P02", "titre": "Une lumière rasante", "pourquoi": "", "style": "", "dossier_images": images("une-lumiere-rasante"), "images": [] },
    ]));
    assert!(b.commande(&["fiche", "port-de-brume"]).sortie.contains("\nStyles à reproduire : Un trait épais, Une lumière rasante\n"));
    assert_eq!(b.commande(&["planche", "Port de Brume"]).sortie, "port-de-brume : 1 élément (Le phare) · 2 styles (un-trait-epais, une-lumiere-rasante)\n");

    // La liste donnée est la liste exacte. Sans la redonner, elle reste ; vide, elle est retirée.
    assert_eq!(dit(&b, &["planche", "Port de Brume", "--styles", "une-lumiere-rasante"])["styles"], json!(["une-lumiere-rasante"]));
    assert_eq!(dit(&b, &["planche", "Port de Brume", "--elements", "Les barques"])["styles"], json!(["une-lumiere-rasante"]));
    assert_eq!(dit(&b, &["planche", "Port de Brume", "--styles", ""])["styles"], json!([]));
    assert_eq!(fiche_de_la_planche(&b).get("styles"), None);
}

#[test]
fn un_style_est_une_reference_connue_et_suit_son_nouveau_nom() {
    let b = planche_et_styles();

    assert_eq!(refus(&b, &[], &["planche", "Port de Brume", "--styles", "un-trait-epais,inconnue"]), "Référence inconnue : inconnue\nLes noms sont ceux de la commande « list ».\n");
    assert_eq!(refus(&b, &[], &["planche", "Port de Brume", "--styles", "port-de-brume"]), "Une planche n'est pas son propre style.\nDonne les références dont elle reproduit le style.\n");
    assert_eq!(fiche_de_la_planche(&b).get("styles"), None, "rien n'est écrit quand un style est refusé");

    dit(&b, &["planche", "Port de Brume", "--styles", "un-trait-epais,une-lumiere-rasante"]);
    assert!(b.commande(&["planche", "Quai Nord", "--styles", "une-lumiere-rasante"]).reussie);
    let quai = b.lire("references/quai-nord/reference.json");

    // Une référence renommée reste le style des planches qui la citent ; une planche qui ne la cite pas n'est pas réécrite.
    assert!(b.commande(&["fiche", "un-trait-epais", "--titre", "Un trait large"]).reussie);
    assert_eq!(fiche_de_la_planche(&b)["styles"], json!(["un-trait-large", "une-lumiere-rasante"]));
    assert_eq!(b.lire("references/quai-nord/reference.json"), quai);

    // Une référence partie n'est plus montrée ; la planche se lit quand même.
    std::fs::remove_dir_all(b.depot.join("references/une-lumiere-rasante")).unwrap();
    let styles = dit(&b, &["fiche", "port-de-brume"])["styles"].clone();
    assert_eq!(styles.as_array().unwrap().iter().map(|s| s["nom"].as_str().unwrap()).collect::<Vec<_>>(), ["un-trait-large"]);
}

#[test]
fn une_planche_garde_le_code_que_lui_donne_un_autre_outil_et_se_trouve_par_lui() {
    let b = planche_et_styles();

    let r = dit(&b, &["planche", "Port de Brume", "--origine", "SC-P03"]);
    assert_eq!(r["origine"], "SC-P03");
    assert_eq!(fiche_de_la_planche(&b)["origine"], "SC-P03");

    // Le code du film, donné par l'outil qui l'a créé, se donne à la place du nom : chaque outil le reprend tel quel.
    let fiche = dit(&b, &["fiche", "SC-P03"]);
    assert_eq!((fiche["nom"].as_str(), fiche["origine"].as_str(), fiche["code"].as_str()), (Some("port-de-brume"), Some("SC-P03"), Some("RS-P03")));
    assert!(b.commande(&["fiche", "SC-P03"]).sortie.contains("\nProjet d'origine : SC-P03\n"));
    assert_eq!(b.commande(&["planche", "Port de Brume"]).sortie, "port-de-brume : 1 élément (Le phare) · projet d'origine SC-P03\n");
    assert_eq!(b.commande(&["credits", "SC-P03"]).sortie, "Aucune photo de Commons dans cette planche : rien à créditer.\n");
    assert_eq!(refus(&b, &[], &["fiche", "SC-P99"]), "Code inconnu : SC-P99\nAucune planche ne porte ce code. Pour le lui donner : reference board \"<titre>\" --origin SC-P99\n");

    // Un code de projet s'écrit comme partout dans la suite ; celui de cet outil n'est pas une origine.
    for faux in ["le film", "SC-03", "sc-p03", "sc-P03", "SCE-P03", "SC-P", "SC-P3a", "RS-P01"] {
        assert_eq!(refus(&b, &[], &["planche", "Port de Brume", "--origine", faux]),
            format!("Ce n'est pas le code d'un projet d'un autre outil : {faux}\nPar exemple SC-P03 : le code de l'outil, puis -P et le numéro du projet.\n"));
    }
    // Deux planches ne portent pas le même code : il doit mener à une seule.
    assert!(b.commande(&["planche", "Quai Nord"]).reussie);
    assert_eq!(refus(&b, &[], &["planche", "Quai Nord", "--origine", "SC-P03"]), "SC-P03 est déjà le projet d'origine de port-de-brume.\nUn code de projet mène à une seule planche.\n");
    assert!(b.commande(&["planche", "Port de Brume", "--origine", "SC-P03"]).reussie, "redonner le même code à la même planche ne gêne pas");

    // Vide : le code est retiré, et ne mène plus nulle part.
    assert_eq!(dit(&b, &["planche", "Port de Brume", "--origine", ""])["origine"], "");
    assert_eq!(fiche_de_la_planche(&b).get("origine"), None);
    assert!(refus(&b, &[], &["fiche", "SC-P03"]).starts_with("Code inconnu : SC-P03\n"));
}

/// C283 : une planche se crée, se complète et se lit en anglais.
#[test]
fn la_planche_repond_en_anglais() {
    let b = Banc::nouveau();
    assert_eq!(b.anglais(&["board", "Port de Brume", "--elements", "Le phare,Les barques"]).sortie, "port-de-brume: 2 elements (Le phare, Les barques)\n");
    assert_eq!(b.anglais(&["board", "Port de Brume", "--remove", "les barques"]).sortie, "port-de-brume: 1 element (Le phare)\n");
    assert_eq!(b.anglais(&["board", "Port de Brume", "--origin", "SC-P03"]).sortie, "port-de-brume: 1 element (Le phare) · origin project SC-P03\n");
    assert_eq!(b.anglais(&["credits", "port-de-brume"]).sortie, "No Commons photo on this board: nothing to credit.\n");
    assert_eq!(b.anglais(&["show", "port-de-brume"]).sortie.lines().filter(|l| l.starts_with("Elements") || l.starts_with("Origin")).collect::<Vec<_>>(), ["Elements: Le phare (0 images)", "Origin project: SC-P03"]);

    assert_eq!(b.anglais(&["board"]).erreur, "The board title is missing.\nFor example: reference board \"Misty Harbour\" --elements \"The lighthouse,The boats\".\n");
    assert_eq!(b.anglais(&["board", "Port de Brume", "--remove", "La jetée"]).erreur, "Unknown element: La jetée\nThe elements of port-de-brume: Le phare.\n");
    assert_eq!(b.anglais(&["board", "Port de Brume", "--element", "Le phare"]).erreur, "The images to put away are missing.\nTo put images into an element: --element \"The boats\" --images coque.jpg,jetee.jpg.\n");
    assert_eq!(b.anglais(&["board", "Port de Brume", "--origin", "x"]).erreur, "This is not the project code of another tool: x\nFor example SC-P03: the tool code, then -P and the project number.\n");
    assert_eq!(b.anglais(&["take", "port-de-brume", "--element", "Le phare"]).erreur, "No photo ticked.\nTick photos in the grid, or give their numbers: --photos 123,456.\n");
    assert_eq!(b.anglais(&["credits", "nope"]).erreur, "nope is not a board.\nA board is created with the “board” command.\n");
}
