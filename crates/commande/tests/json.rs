//! C243 : des réponses typées. Chaque commande répond aussi en JSON (--json), et « schema » décrit
//! ce que chacune attend et ce qu'elle rend : de quoi écrire un petit programme qui les enchaîne.
mod banc;
use banc::Banc;
use serde_json::{Value, json};

fn rangee() -> Banc {
    let b = Banc::nouveau();
    b.fiche("le-relief", r#"{ "url": "https://www.youtube.com/watch?v=b", "plateforme": "youtube", "titre": "Le relief", "auteur": "Carto", "serie": "Cartes" }"#);
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=c", "plateforme": "youtube", "titre": "Une balade", "photos": { "pont.jpg": "pinterest" } }"#);
    b.ecrire("references/une-balade/images/000m04s.jpg", "image");
    b.ecrire("references/une-balade/images/pont.jpg", "image");
    b
}

fn json_de(b: &Banc, args: &[&str]) -> Value {
    let r = b.commande(args);
    assert!(r.reussie, "{}", r.erreur);
    serde_json::from_str(&r.sortie).unwrap_or_else(|e| panic!("{e} : {}", r.sortie))
}

#[test]
fn ranger_puis_liste_en_json() {
    let b = rangee();

    assert_eq!(json_de(&b, &["ranger", "une-balade", "--dans", "Vidéo/Canal de l'Ourcq", "--json"]),
        json!({ "nombre": 1, "ou": "Vidéo › Canal de l'Ourcq", "creations": ["Catégorie créée : Vidéo", "Dossier créé : Vidéo › Canal de l'Ourcq"] }));
    assert_eq!(json_de(&b, &["ranger", "une-balade", "--dans", "", "--json"]), json!({ "nombre": 1, "ou": null, "creations": [] }));
    b.commande(&["ranger", "une-balade", "--dans", "Vidéo/Canal de l'Ourcq"]);

    assert_eq!(json_de(&b, &["liste", "--json"]), json!({ "references": [
        { "nom": "le-relief", "code": "RS-P01", "titre": "Le relief", "auteur": "Carto", "url": "https://www.youtube.com/watch?v=b", "plateforme": "youtube", "duree": 0,
          "serie": "Cartes", "categorie": "", "dossier": "", "image": "", "texte": false, "video": false },
        { "nom": "une-balade", "code": "RS-P02", "titre": "Une balade", "auteur": "", "url": "https://www.youtube.com/watch?v=c", "plateforme": "youtube", "duree": 0,
          "serie": "", "categorie": "video", "dossier": "canal-de-l-ourcq", "image": "une-balade/000m04s.jpg", "texte": false, "video": false },
    ] }));
    assert_eq!(json_de(&b, &["liste", "--a-ranger", "--json"])["references"].as_array().unwrap().len(), 1);
}

#[test]
fn liste_dit_ce_qu_il_faut_pour_montrer_une_carte() {
    let b = rangee();
    b.fiche("un-trajet", r#"{ "plateforme": "youtube", "titre": "Un trajet", "duree": 724 }"#);
    b.ecrire("references/un-trajet/transcript.md", "# Transcript : Un trajet\n\nOn part du point A.\n");
    std::fs::create_dir_all(b.videos.join("un-trajet")).unwrap();
    std::fs::write(b.videos.join("un-trajet/video.mkv"), "vidéo").unwrap();
    b.ecrire("references/le-relief/transcript.md", "# Transcript : Le relief\n\nPas encore de transcript : la vidéo n'a pas de sous-titres.\n");
    b.fiche("peintres", r#"{ "plateforme": "images", "titre": "Peintres" }"#);

    let liste = json_de(&b, &["liste", "--json"]);
    let carte = |nom: &str| liste["references"].as_array().unwrap().iter().find(|r| r["nom"] == nom).unwrap().clone();

    assert_eq!((carte("un-trajet")["duree"].clone(), carte("un-trajet")["texte"].clone(), carte("un-trajet")["video"].clone()), (json!(724), json!(true), json!(true)));
    assert_eq!(carte("le-relief")["texte"], false, "un texte qui dit qu'il n'y en a pas encore n'est pas un texte");
    assert_eq!(carte("le-relief")["video"], false);
    assert_eq!(carte("peintres")["plateforme"], "images");
}

#[test]
fn categories_compte_a_part_les_collections_d_images() {
    let b = rangee();
    b.fiche("peintres", r#"{ "plateforme": "images", "titre": "Peintres" }"#);
    b.ecrire("references/peintres/images/ciel.jpg", "image");
    b.commande(&["ranger", "une-balade", "peintres", "--dans", "Digital painting"]);

    let c = json_de(&b, &["categories", "--json"])["categories"][0].clone();

    assert_eq!((c["nombre"].clone(), c["videos"].clone(), c["collections"].clone(), c["images"].clone()), (json!(2), json!(1), json!(1), json!(3)));
}

#[test]
fn categories_en_json() {
    let b = rangee();
    b.commande(&["ranger", "une-balade", "--dans", "Vidéo/Canal de l'Ourcq"]);
    b.commande(&["categorie", "Maps"]);

    assert_eq!(json_de(&b, &["categories", "--json"]), json!({
        "categories": [
            { "nom": "video", "titre": "Vidéo", "nombre": 1, "videos": 1, "collections": 0, "images": 2, "miniature": "une-balade/000m04s.jpg", "dossiers": [
                { "nom": "canal-de-l-ourcq", "titre": "Canal de l'Ourcq", "nombre": 1, "videos": 1, "collections": 0, "images": 2, "miniature": "une-balade/000m04s.jpg" },
            ] },
            { "nom": "maps", "titre": "Maps", "nombre": 0, "videos": 0, "collections": 0, "images": 0, "miniature": null, "dossiers": [] },
        ],
        "a_ranger": 1,
    }));
    assert_eq!(json_de(&b, &["categorie", "Maps", "--titre", "Cartes", "--json"]), json!({ "phrase": "Maps devient Cartes" }));
}

#[test]
fn images_en_json_les_nombres_puis_les_noms_d_une_provenance() {
    let b = rangee();

    // Sans provenance demandée : les nombres seulement, pour rester court.
    assert_eq!(json_de(&b, &["images", "--json"]), json!({ "rangs": [
        { "source": "pinterest", "titre": "Pinterest", "nombre": 1 },
        { "source": "video", "titre": "Autres vidéos", "nombre": 1 },
        { "source": "moi", "titre": "Mon parcours", "nombre": 0 },
    ] }));
    assert_eq!(json_de(&b, &["images", "--source", "pinterest", "--json"]),
        json!({ "rangs": [{ "source": "pinterest", "titre": "Pinterest", "nombre": 1, "images": ["une-balade/pont.jpg"] }] }));
    assert_eq!(json_de(&b, &["provenance", "une-balade/pont.jpg", "--source", "moi", "--json"]), json!({ "nombre": 1, "rang": "Mon parcours" }));
}

#[test]
fn schema_decrit_chaque_commande_ce_qu_elle_attend_et_ce_qu_elle_rend() {
    let b = rangee();

    let schema = json_de(&b, &["schema"]);

    let commandes = schema["commandes"].as_array().unwrap();
    let noms: Vec<&str> = commandes.iter().map(|c| c["nom"].as_str().unwrap()).collect();
    assert_eq!(noms, ["list", "sort", "categories", "category", "images", "provenance", "show", "rename", "rate", "cut", "capture", "transcribe", "add", "import", "batch", "describe", "group", "groups", "search", "remove", "link", "sync", "board", "commons", "take", "credits", "extract", "tune", "clips", "status", "calls", "roles"]);
    for c in commandes {
        assert!(c["resume"].as_str().unwrap().len() > 10, "{c}");
        for partie in ["entree", "sortie"] {
            assert_eq!(c[partie]["type"], "object", "{} {partie}", c["nom"]);
            assert!(c[partie]["properties"].is_object(), "{} {partie}", c["nom"]);
        }
        // Un argument mal écrit est refusé, pas ignoré.
        assert_eq!(c["entree"]["additionalProperties"], false, "{}", c["nom"]);
    }
    let ranger = &commandes[1];
    // Ce qu'elle attend se dit en anglais, comme son nom ; ce qu'elle rend garde ses clés.
    assert_eq!(ranger["entree"]["properties"]["names"], json!({ "type": "array", "items": { "type": "string" }, "description": "The names of the references, those of “list”." }));
    assert_eq!(ranger["entree"]["required"], json!(["in"]));
    assert_eq!(ranger["sortie"]["properties"]["ou"]["type"], json!(["string", "null"]));
}

#[test]
fn schema_d_une_seule_commande() {
    let b = rangee();

    let schema = json_de(&b, &["schema", "images"]);

    assert_eq!(schema["commandes"].as_array().unwrap().len(), 1);
    assert_eq!(schema["commandes"][0]["nom"], "images");
    assert_eq!(b.commande(&["schema", "inconnue"]).erreur, "Commande inconnue : inconnue\nCommandes : list, sort, categories, category, images, provenance, show, rename, rate, cut, capture, transcribe, add, import, batch, describe, group, groups, search, remove, link, sync, board, commons, take, credits, extract, tune, clips, status, calls, roles.\n");
}

#[test]
fn la_reponse_json_tient_ce_que_son_schema_annonce() {
    let b = rangee();
    b.commande(&["ranger", "une-balade", "--dans", "Vidéo/Canal de l'Ourcq"]);
    let schema = json_de(&b, &["schema"]);
    let sortie = |nom: &str| schema["commandes"].as_array().unwrap().iter().find(|c| c["nom"] == nom).unwrap()["sortie"].clone();

    // Le schéma nomme les commandes en anglais ; les anciens mots, tapés ici, mènent aux mêmes.
    for (nom, args) in [("list", vec!["liste"]), ("categories", vec!["categories"]), ("images", vec!["images"]), ("sort", vec!["ranger", "le-relief", "--dans", "Maps"]),
        ("category", vec!["categorie", "Maps"]), ("provenance", vec!["provenance", "une-balade/pont.jpg", "--source", "moi"]), ("show", vec!["fiche", "une-balade"])] {
        let reponse = json_de(&b, &[args.as_slice(), &["--json"]].concat());
        let annonce = sortie(nom);
        let proprietes = annonce["properties"].as_object().unwrap();
        for cle in reponse.as_object().unwrap().keys() {
            assert!(proprietes.contains_key(cle), "{nom} rend « {cle} », que son schéma n'annonce pas");
        }
        for requis in annonce["required"].as_array().unwrap() {
            assert!(reponse.get(requis.as_str().unwrap()).is_some(), "{nom} devait rendre « {requis} »");
        }
    }
}
