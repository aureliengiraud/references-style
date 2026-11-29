//! C241 : ranger les références en catégories et en dossiers, chacune avec sa miniature.
//! Rien ne bouge sur le disque : la catégorie s'écrit dans la fiche, les titres et les miniatures dans categories.json.
mod banc;
use banc::Banc;
use serde_json::json;

const A: &str = r#"{
  "url": "https://www.youtube.com/watch?v=a",
  "plateforme": "youtube",
  "titre": "Un trajet animé",
  "serie": "Cartes",
  "photos": {
    "p.jpg": "web"
  }
}
"#;
const B: &str = r#"{ "url": "https://www.youtube.com/watch?v=b", "titre": "Le relief", "serie": "Cartes" }"#;
const C: &str = r#"{ "url": "https://www.youtube.com/watch?v=c", "titre": "Une balade" }"#;

fn trois() -> Banc {
    let b = Banc::nouveau();
    b.fiche("un-trajet-anime", A);
    b.fiche("le-relief", B);
    b.fiche("une-balade", C);
    b
}

#[test]
fn ranger_ecrit_la_categorie_dans_chaque_fiche_sans_rien_perdre() {
    let b = trois();

    let r = b.commande(&["ranger", "un-trajet-anime", "le-relief", "--dans", "Maps"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, "Catégorie créée : Maps\n2 références rangées dans Maps\n");
    // La fiche garde ses champs, dans leur ordre, écrite comme l'outil Node l'écrit ; la catégorie vient à la fin.
    assert_eq!(b.lire("references/un-trajet-anime/reference.json"), A.replace("\n  }\n}\n", "\n  },\n  \"categorie\": \"maps\"\n}\n"));
    assert_eq!(b.json("references/le-relief/reference.json")["categorie"], "maps");
    assert_eq!(b.json("references/une-balade/reference.json").get("categorie"), None);
    assert_eq!(b.json("categories.json"), json!([{ "nom": "maps", "titre": "Maps" }]));
    assert!(b.lire("categories.json").ends_with("]\n"));
}

#[test]
fn ranger_dans_un_dossier_d_une_categorie() {
    let b = trois();

    let r = b.commande(&["ranger", "une-balade", "--dans", "Vidéo/Canal de l'Ourcq"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, "Catégorie créée : Vidéo\nDossier créé : Vidéo › Canal de l'Ourcq\n1 référence rangée dans Vidéo › Canal de l'Ourcq\n");
    let fiche = b.json("references/une-balade/reference.json");
    assert_eq!((&fiche["categorie"], &fiche["dossier"]), (&json!("video"), &json!("canal-de-l-ourcq")));
    assert_eq!(b.json("categories.json"), json!([{ "nom": "video", "titre": "Vidéo", "dossiers": [{ "nom": "canal-de-l-ourcq", "titre": "Canal de l'Ourcq" }] }]));
}

#[test]
fn ranger_retrouve_une_categorie_malgre_la_casse_et_les_accents() {
    let b = trois();
    b.commande(&["ranger", "une-balade", "--dans", "Vidéo/Canal de l'Ourcq"]);

    let r = b.commande(&["ranger", "le-relief", "--dans", "  video / canal de l'ourcq "]);

    assert_eq!(r.sortie, "1 référence rangée dans Vidéo › Canal de l'Ourcq\n");
    assert_eq!(b.json("categories.json").as_array().unwrap().len(), 1);
}

#[test]
fn ranger_d_une_categorie_a_une_autre_quitte_l_ancien_dossier() {
    let b = trois();
    b.commande(&["ranger", "une-balade", "--dans", "Vidéo/Canal de l'Ourcq"]);

    b.commande(&["ranger", "une-balade", "--dans", "Maps"]);

    let fiche = b.json("references/une-balade/reference.json");
    assert_eq!(fiche["categorie"], "maps");
    assert_eq!(fiche.get("dossier"), None);
}

#[test]
fn ranger_toute_une_serie_d_un_coup() {
    let b = trois();

    let r = b.commande(&["ranger", "--serie", "Cartes", "--dans", "Maps"]);

    assert_eq!(r.sortie, "Catégorie créée : Maps\n2 références rangées dans Maps\n");
    assert_eq!(b.json("references/une-balade/reference.json").get("categorie"), None);
}

#[test]
fn ranger_refuse_un_nom_inconnu_sans_rien_ecrire() {
    let b = trois();

    let r = b.commande(&["ranger", "le-relief", "inconnue", "--dans", "Maps"]);

    assert!(!r.reussie);
    assert_eq!(r.erreur, "Référence inconnue : inconnue\nLes noms sont ceux de la commande « liste ».\n");
    assert_eq!(b.lire("references/le-relief/reference.json"), B);
    assert!(!b.depot.join("categories.json").exists());
}

#[test]
fn ranger_dit_ce_qui_manque() {
    let b = trois();

    assert_eq!(b.commande(&["ranger", "le-relief"]).erreur, "Il manque la destination.\nAjoute --dans \"Catégorie\" ou --dans \"Catégorie/Dossier\".\n");
    assert_eq!(b.commande(&["ranger", "--dans", "Maps"]).erreur, "Il manque les références à ranger.\nDonne leurs noms, ou --serie \"<série>\" pour tout un lot.\n");
    assert_eq!(b.commande(&["ranger", "--serie", "Inconnue", "--dans", "Maps"]).erreur, "Aucune référence dans la série « Inconnue ».\nLes séries se lisent dans la cinquième colonne de la commande « liste ».\n");
    assert_eq!(b.commande(&["ranger", "le-relief", "--dans", "Vidéo/Canal/Écluse"]).erreur, "Destination refusée : Vidéo/Canal/Écluse\nUne catégorie, ou une catégorie et un dossier : \"Catégorie/Dossier\".\n");
    assert_eq!(b.commande(&["ranger", "le-relief", "--dans", "!!!"]).erreur, "Destination refusée : !!!\nUne catégorie, ou une catégorie et un dossier : \"Catégorie/Dossier\".\n");
}

#[test]
fn sortir_une_reference_de_sa_categorie() {
    let b = trois();
    b.commande(&["ranger", "une-balade", "le-relief", "--dans", "Vidéo/Canal de l'Ourcq"]);

    let r = b.commande(&["ranger", "une-balade", "--dans", ""]);

    assert_eq!(r.sortie, "1 référence remise à ranger\n");
    let fiche = b.json("references/une-balade/reference.json");
    assert_eq!((fiche.get("categorie"), fiche.get("dossier")), (None, None));
    assert_eq!(b.json("references/le-relief/reference.json")["dossier"], "canal-de-l-ourcq");
}

#[test]
fn categories_liste_les_categories_leurs_dossiers_et_ce_qui_reste_a_ranger() {
    let b = trois();
    b.fiche("un-matin", r#"{ "url": "https://www.youtube.com/watch?v=d", "titre": "Un matin" }"#);
    b.ecrire("references/le-relief/images/000m10s.jpg", "image");
    b.ecrire("references/le-relief/images/000m02s.jpg", "image");
    b.commande(&["ranger", "un-trajet-anime", "le-relief", "--dans", "Maps"]);
    b.commande(&["ranger", "une-balade", "--dans", "Vidéo/Canal de l'Ourcq"]);

    let r = b.commande(&["categories"]);

    assert!(r.reussie, "{}", r.erreur);
    // Sans miniature choisie, la première image de la catégorie en tient lieu.
    assert_eq!(r.sortie, "Maps\t2 références\tle-relief/000m02s.jpg\n\
        Vidéo\t1 référence\t\n\
        Vidéo/Canal de l'Ourcq\t1 référence\t\n\
        À ranger\t1 référence\n");
}

#[test]
fn categories_sans_rien_de_range() {
    let b = trois();

    assert_eq!(b.commande(&["categories"]).sortie, "À ranger\t3 références\n");
}

#[test]
fn categorie_se_cree_vide_et_choisit_sa_miniature() {
    let b = trois();
    b.ecrire("references/le-relief/images/000m10s.jpg", "image");

    assert_eq!(b.commande(&["categorie", "Digital painting"]).sortie, "Catégorie créée : Digital painting\n");
    let r = b.commande(&["categorie", "digital painting", "--miniature", "le-relief/000m10s.jpg"]);

    assert_eq!(r.sortie, "Digital painting : miniature le-relief/000m10s.jpg\n");
    assert_eq!(b.json("categories.json"), json!([{ "nom": "digital-painting", "titre": "Digital painting", "miniature": "le-relief/000m10s.jpg" }]));
    assert_eq!(b.commande(&["categories"]).sortie, "Digital painting\t0 référence\tle-relief/000m10s.jpg\nÀ ranger\t3 références\n");
}

#[test]
fn la_miniature_doit_etre_une_image_du_depot() {
    let b = trois();
    b.commande(&["categorie", "Maps"]);

    for image in ["le-relief/absente.jpg", "../secret.jpg", "le-relief/../../secret.jpg", "inconnue/000m10s.jpg", "le-relief"] {
        let r = b.commande(&["categorie", "Maps", "--miniature", image]);
        assert!(!r.reussie, "{image}");
        assert_eq!(r.erreur, format!("Image inconnue : {image}\nUne miniature est une image d'une référence, écrite « nom-de-la-reference/image.jpg ».\n"));
    }
    assert_eq!(b.json("categories.json"), json!([{ "nom": "maps", "titre": "Maps" }]));
}

#[test]
fn un_dossier_a_aussi_sa_miniature() {
    let b = trois();
    b.ecrire("references/une-balade/images/000m04s.jpg", "image");
    b.commande(&["ranger", "une-balade", "--dans", "Vidéo/Canal de l'Ourcq"]);

    let r = b.commande(&["categorie", "Vidéo/Canal de l'Ourcq", "--miniature", "une-balade/000m04s.jpg"]);

    assert_eq!(r.sortie, "Vidéo › Canal de l'Ourcq : miniature une-balade/000m04s.jpg\n");
    assert_eq!(b.json("categories.json")[0]["dossiers"][0]["miniature"], "une-balade/000m04s.jpg");
}

#[test]
fn categorie_change_de_titre_sans_toucher_aux_fiches() {
    let b = trois();
    b.commande(&["ranger", "le-relief", "--dans", "Maps"]);
    let fiche = b.lire("references/le-relief/reference.json");

    let r = b.commande(&["categorie", "Maps", "--titre", "Cartes animées"]);

    assert_eq!(r.sortie, "Maps devient Cartes animées\n");
    assert_eq!(b.lire("references/le-relief/reference.json"), fiche);
    assert_eq!(b.commande(&["categories"]).sortie, "Cartes animées\t1 référence\t\nÀ ranger\t2 références\n");
    // On la retrouve par son nouveau titre comme par l'ancien nom.
    assert_eq!(b.commande(&["ranger", "une-balade", "--dans", "cartes animees"]).sortie, "1 référence rangée dans Cartes animées\n");
    assert_eq!(b.commande(&["ranger", "un-trajet-anime", "--dans", "maps"]).sortie, "1 référence rangée dans Cartes animées\n");
}

#[test]
fn categorie_se_retire_seulement_vide() {
    let b = trois();
    b.commande(&["ranger", "le-relief", "--dans", "Maps"]);
    b.commande(&["categorie", "Brouillon"]);

    let pleine = b.commande(&["categorie", "Maps", "--retirer"]);
    assert_eq!(pleine.erreur, "Maps n'est pas vide : 1 référence.\nRange d'abord ses références ailleurs, ou remets-les à ranger avec --dans \"\".\n");
    assert_eq!(b.commande(&["categorie", "Brouillon", "--retirer"]).sortie, "Catégorie retirée : Brouillon\n");
    assert_eq!(b.json("categories.json"), json!([{ "nom": "maps", "titre": "Maps" }]));
    assert_eq!(b.commande(&["categorie", "Inconnue", "--retirer"]).erreur, "Catégorie inconnue : Inconnue\nLes catégories sont listées par la commande « categories ».\n");
}

#[test]
fn liste_ne_montre_qu_une_categorie_un_dossier_ou_ce_qui_reste_a_ranger() {
    let b = trois();
    b.commande(&["ranger", "le-relief", "--dans", "Vidéo"]);
    b.commande(&["ranger", "une-balade", "--dans", "Vidéo/Canal de l'Ourcq"]);

    let noms = |args: &[&str]| b.commande(args).sortie.lines().map(|l| l.split('\t').next().unwrap().to_string()).collect::<Vec<_>>();

    assert_eq!(noms(&["liste", "--dans", "Vidéo"]), ["le-relief", "une-balade"]);
    assert_eq!(noms(&["liste", "--dans", "Vidéo/Canal de l'Ourcq"]), ["une-balade"]);
    assert_eq!(noms(&["liste", "--a-ranger"]), ["un-trajet-anime"]);
    assert_eq!(b.commande(&["liste", "--dans", "Inconnue"]).erreur, "Catégorie inconnue : Inconnue\nLes catégories sont listées par la commande « categories ».\n");
}

#[test]
fn une_fiche_illisible_n_est_jamais_recrite() {
    let b = trois();
    b.fiche("abimee", "{ pas du json");

    let r = b.commande(&["ranger", "abimee", "le-relief", "--dans", "Maps"]);

    assert_eq!(r.erreur, "La fiche de abimee est illisible.\nOuvre references/abimee/reference.json et répare-la : la ranger maintenant effacerait ce qu'elle contient.\n");
    assert_eq!(b.lire("references/abimee/reference.json"), "{ pas du json");
    assert_eq!(b.lire("references/le-relief/reference.json"), B);
}

#[test]
fn une_option_inconnue_est_refusee_au_lieu_d_etre_ignoree() {
    let b = trois();

    let r = b.commande(&["ranger", "le-relief", "--dan", "Maps"]);

    assert_eq!(r.erreur, "Option inconnue pour « ranger » : --dan\nOptions de « ranger » : --dans, --serie.\n");
    assert_eq!(b.commande(&["ranger", "le-relief", "--dans"]).erreur, "Il manque la valeur de --dans.\n");
}
