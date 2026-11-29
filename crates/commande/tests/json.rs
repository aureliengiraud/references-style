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
        { "nom": "le-relief", "titre": "Le relief", "auteur": "Carto", "url": "https://www.youtube.com/watch?v=b", "serie": "Cartes", "categorie": "", "dossier": "" },
        { "nom": "une-balade", "titre": "Une balade", "auteur": "", "url": "https://www.youtube.com/watch?v=c", "serie": "", "categorie": "video", "dossier": "canal-de-l-ourcq" },
    ] }));
    assert_eq!(json_de(&b, &["liste", "--a-ranger", "--json"])["references"].as_array().unwrap().len(), 1);
}

#[test]
fn categories_en_json() {
    let b = rangee();
    b.commande(&["ranger", "une-balade", "--dans", "Vidéo/Canal de l'Ourcq"]);
    b.commande(&["categorie", "Maps"]);

    assert_eq!(json_de(&b, &["categories", "--json"]), json!({
        "categories": [
            { "nom": "video", "titre": "Vidéo", "nombre": 1, "miniature": "une-balade/000m04s.jpg", "dossiers": [
                { "nom": "canal-de-l-ourcq", "titre": "Canal de l'Ourcq", "nombre": 1, "miniature": "une-balade/000m04s.jpg" },
            ] },
            { "nom": "maps", "titre": "Maps", "nombre": 0, "miniature": null, "dossiers": [] },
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
    assert_eq!(noms, ["liste", "ranger", "categories", "categorie", "images", "provenance"]);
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
    assert_eq!(ranger["entree"]["properties"]["noms"], json!({ "type": "array", "items": { "type": "string" }, "description": "Les noms des références, ceux de « liste »." }));
    assert_eq!(ranger["entree"]["required"], json!(["dans"]));
    assert_eq!(ranger["sortie"]["properties"]["ou"]["type"], json!(["string", "null"]));
}

#[test]
fn schema_d_une_seule_commande() {
    let b = rangee();

    let schema = json_de(&b, &["schema", "images"]);

    assert_eq!(schema["commandes"].as_array().unwrap().len(), 1);
    assert_eq!(schema["commandes"][0]["nom"], "images");
    assert_eq!(b.commande(&["schema", "inconnue"]).erreur, "Commande inconnue : inconnue\nCommandes : liste, ranger, categories, categorie, images, provenance.\n");
}

#[test]
fn la_reponse_json_tient_ce_que_son_schema_annonce() {
    let b = rangee();
    b.commande(&["ranger", "une-balade", "--dans", "Vidéo/Canal de l'Ourcq"]);
    let schema = json_de(&b, &["schema"]);
    let sortie = |nom: &str| schema["commandes"].as_array().unwrap().iter().find(|c| c["nom"] == nom).unwrap()["sortie"].clone();

    for (nom, args) in [("liste", vec!["liste"]), ("categories", vec!["categories"]), ("images", vec!["images"]), ("ranger", vec!["ranger", "le-relief", "--dans", "Maps"]),
        ("categorie", vec!["categorie", "Maps"]), ("provenance", vec!["provenance", "une-balade/pont.jpg", "--source", "moi"])] {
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
