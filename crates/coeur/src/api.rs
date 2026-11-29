//! La porte typée du cœur : le nom d'une commande et ses arguments en JSON entrent, du JSON sort.
//! La commande, le MCP et la page passent tous par ici. Le catalogue décrit chaque commande (ce qu'elle attend,
//! ce qu'elle rend) : c'est ce qui permet à une IA d'écrire un petit programme au lieu d'appeler les outils un par un.

use crate::images::premiere_image;
use crate::{Contenu, Lieux, Ou, Reglage, Rendu, Souci, categories, changer_provenance, images, ranger, rangs, regler_categorie, selection, titre_de_source};
use std::path::Path;
use serde_json::{Map, Value, json};

pub struct Commande {
    pub nom: &'static str,
    pub resume: &'static str,
    /// Sur la ligne de commande, l'argument qui reçoit les mots sans tiret, et s'il en prend plusieurs.
    pub cibles: Option<(&'static str, bool)>,
    /// Ce qu'elle attend et ce qu'elle rend, en JSON Schema.
    pub entree: Value,
    pub sortie: Value,
    /// Les arguments qui suppriment quelque chose : permis à la commande et à la page, jamais au MCP.
    pub reserves: &'static [&'static str],
}

fn texte(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}

fn texte_ou_rien(description: &str) -> Value {
    json!({ "type": ["string", "null"], "description": description })
}

fn oui(description: &str) -> Value {
    json!({ "type": "boolean", "description": description })
}

fn nombre(description: &str) -> Value {
    json!({ "type": "integer", "description": description })
}

fn textes(description: &str) -> Value {
    json!({ "type": "array", "items": { "type": "string" }, "description": description })
}

fn liste_de(element: Value, description: &str) -> Value {
    json!({ "type": "array", "items": element, "description": description })
}

fn objet(proprietes: &[(&str, Value)], requis: &[&str]) -> Value {
    let proprietes: Map<String, Value> = proprietes.iter().map(|(cle, schema)| (cle.to_string(), schema.clone())).collect();
    json!({ "type": "object", "properties": proprietes, "required": requis, "additionalProperties": false })
}

const OU: &str = "Une catégorie, ou « Catégorie/Dossier ». La casse et les accents ne comptent pas.";

/// Toutes les commandes passées en Rust, dans l'ordre où on les apprend.
pub fn catalogue() -> Vec<Commande> {
    let case = |dossiers: Option<Value>| {
        let mut proprietes = vec![
            ("nom", texte("Son nom dans les fiches.")),
            ("titre", texte("Son titre, tel qu'on le lit.")),
            ("nombre", nombre("Ses références, celles de ses dossiers comprises.")),
            ("videos", nombre("Parmi elles, les vidéos.")),
            ("collections", nombre("Parmi elles, les collections d'images.")),
            ("images", nombre("Les images gardées de toutes ses références.")),
            ("miniature", texte_ou_rien("« reference/image.jpg » : celle choisie, sinon la première image de ses références.")),
        ];
        let mut requis = vec!["nom", "titre", "nombre", "videos", "collections", "images", "miniature"];
        if let Some(d) = dossiers {
            proprietes.push(("dossiers", d));
            requis.push("dossiers");
        }
        objet(&proprietes, &requis)
    };
    vec![
        Commande {
            nom: "liste",
            resume: "Les références de la bibliothèque : toutes, celles d'une catégorie ou d'un dossier, ou celles qui restent à ranger.",
            cibles: None,
            entree: objet(&[("dans", texte(OU)), ("a_ranger", oui("Seulement les références sans catégorie."))], &[]),
            sortie: objet(&[("references", liste_de(objet(&[
                ("nom", texte("Le nom de son dossier : c'est par lui qu'on la désigne.")),
                ("titre", texte("")), ("auteur", texte("")), ("url", texte("Le lien de la vidéo ; vide pour une collection d'images.")),
                ("plateforme", texte("youtube, instagram… ou « images » pour une collection d'images.")),
                ("duree", nombre("La durée de la vidéo en secondes ; 0 si elle n'est pas notée.")),
                ("serie", texte("Le lot d'où elle vient, vide sinon.")),
                ("categorie", texte("Le nom de sa catégorie, vide si elle reste à ranger.")), ("dossier", texte("Le nom de son dossier, vide sinon.")),
                ("image", texte("Sa première image gardée, « reference/image.jpg » ; vide si elle n'en a pas.")),
                ("texte", oui("Son texte (transcript) est prêt.")),
                ("video", oui("Sa vidéo est sur ce PC.")),
            ], &["nom", "titre", "auteur", "url", "plateforme", "duree", "serie", "categorie", "dossier", "image", "texte", "video"]), "Par nom."))], &["references"]),
            reserves: &[],
        },
        Commande {
            nom: "ranger",
            resume: "Range des références, par leurs noms ou toute une série, dans une catégorie ou un dossier, créés au besoin. Aucun fichier ne bouge.",
            cibles: Some(("noms", true)),
            entree: objet(&[
                ("noms", textes("Les noms des références, ceux de « liste ».")),
                ("dans", texte("Une catégorie, ou « Catégorie/Dossier ». Vide : les références sont remises à ranger.")),
                ("serie", texte("Toutes les références de cette série, en plus des noms donnés.")),
            ], &["dans"]),
            sortie: objet(&[
                ("nombre", nombre("Les références rangées.")),
                ("ou", texte_ou_rien("Où elles sont maintenant, par exemple « Vidéo › Canal de l'Ourcq » ; rien si elles sont remises à ranger.")),
                ("creations", textes("Ce qui a été créé en passant, en phrases.")),
            ], &["nombre", "ou", "creations"]),
            reserves: &[],
        },
        Commande {
            nom: "categories",
            resume: "Les catégories dans leur ordre, leurs dossiers, leur nombre de références, leur miniature, et ce qui reste à ranger.",
            cibles: None,
            entree: objet(&[], &[]),
            sortie: objet(&[
                ("categories", liste_de(case(Some(liste_de(case(None), ""))), "")),
                ("a_ranger", nombre("Les références sans catégorie.")),
            ], &["categories", "a_ranger"]),
            reserves: &[],
        },
        Commande {
            nom: "categorie",
            resume: "Crée une catégorie ou un dossier, change son titre ou sa miniature, ou le retire s'il est vide.",
            cibles: Some(("chemin", false)),
            entree: objet(&[
                ("chemin", texte(OU)),
                ("titre", texte("Son nouveau titre. Les fiches ne changent pas.")),
                ("miniature", texte("Une image d'une référence : « reference/image.jpg ».")),
                ("retirer", oui("La retire, seulement si elle est vide.")),
            ], &["chemin"]),
            sortie: objet(&[("phrase", texte("Ce qui a été fait."))], &["phrase"]),
            reserves: &["retirer"],
        },
        Commande {
            nom: "images",
            resume: "Les images par provenance (Pinterest, autres vidéos, mon parcours) : leurs nombres, ou leurs noms pour une provenance.",
            cibles: None,
            entree: objet(&[("dans", texte(OU)), ("source", texte("Une provenance : pinterest, video, moi, midjourney, web, fichier. Donne les noms des images de ce rang."))], &[]),
            sortie: objet(&[("rangs", liste_de(objet(&[
                ("source", texte("")), ("titre", texte("")), ("nombre", nombre("")),
                ("images", textes("« reference/image.jpg », seulement quand une provenance est demandée.")),
            ], &["source", "titre", "nombre"]), "Un rang par provenance."))], &["rangs"]),
            reserves: &[],
        },
        Commande {
            nom: "provenance",
            resume: "Dit d'où vient une collection, ou une photo ajoutée à une vidéo. « moi » : ses propres photos.",
            cibles: Some(("cibles", true)),
            entree: objet(&[
                ("cibles", textes("Des collections (leur nom) ou des photos ajoutées à une vidéo (« reference/image.jpg »).")),
                ("source", texte("pinterest, midjourney, web, fichier ou moi.")),
            ], &["cibles", "source"]),
            sortie: objet(&[("nombre", nombre("Les images concernées.")), ("rang", texte("Le rang où elles se lisent maintenant."))], &["nombre", "rang"]),
            reserves: &[],
        },
    ]
}

/// Une commande du catalogue, par son nom.
pub fn commande(nom: &str) -> Rendu<Commande> {
    let toutes = catalogue();
    let noms: Vec<&str> = toutes.iter().map(|c| c.nom).collect();
    let geste = format!("Commandes : {}.", noms.join(", "));
    toutes.into_iter().find(|c| c.nom == nom).ok_or_else(|| Souci::inconnu(format!("Commande inconnue : {nom}"), geste))
}

/// Le texte d'une référence est prêt quand son transcript existe et ne dit pas qu'il manque (même règle que l'outil Node).
fn texte_pret(depot: &Path, nom: &str) -> bool {
    std::fs::read_to_string(depot.join("references").join(nom).join("transcript.md")).is_ok_and(|t| !t.contains("Pas encore de transcript"))
}

/// Les arguments, une fois vérifiés contre le schéma : chaque lecture est sûre.
struct Args<'a>(&'a Map<String, Value>);

impl Args<'_> {
    fn texte(&self, cle: &str) -> Option<&str> {
        self.0.get(cle).and_then(Value::as_str)
    }

    fn oui(&self, cle: &str) -> bool {
        self.0.get(cle).and_then(Value::as_bool).unwrap_or(false)
    }

    fn textes(&self, cle: &str) -> Vec<String> {
        self.0.get(cle).and_then(Value::as_array).map(|l| l.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default()
    }
}

/// Refuse un argument que la commande ne connaît pas, ou qui n'a pas le type annoncé : rien n'est ignoré en silence.
fn verifier(c: &Commande, arguments: &Map<String, Value>) -> Rendu<()> {
    let connus = c.entree["properties"].as_object().expect("une entrée a des propriétés");
    for (cle, valeur) in arguments {
        let Some(schema) = connus.get(cle) else {
            let noms: Vec<&str> = connus.keys().map(String::as_str).collect();
            let noms = if noms.is_empty() { "aucun".to_string() } else { noms.join(", ") };
            return Err(Souci::new(format!("Argument inconnu pour « {} » : {cle}", c.nom), format!("Arguments de « {} » : {noms}.", c.nom)));
        };
        let (bon, attendu) = match schema["type"].as_str() {
            Some("string") => (valeur.is_string(), "un texte"),
            Some("boolean") => (valeur.is_boolean(), "vrai ou faux"),
            Some("array") => (valeur.as_array().is_some_and(|l| l.iter().all(Value::is_string)), "une liste de textes"),
            _ => (true, ""),
        };
        if !bon {
            return Err(Souci::new(format!("L'argument « {cle} » de « {} » doit être {attendu}.", c.nom), ""));
        }
    }
    Ok(())
}

/// La commande existe-t-elle, et ses arguments sont-ils bien écrits ? Sans rien lancer.
pub fn verifier_appel(nom: &str, arguments: &Value) -> Rendu<()> {
    let c = commande(nom)?;
    match arguments {
        Value::Null => Ok(()),
        Value::Object(objet) => verifier(&c, objet),
        _ => Err(Souci::new(format!("Les arguments de « {nom} » se donnent dans un objet JSON."), "")),
    }
}

/// Lance une commande du catalogue avec ses arguments, et rend sa réponse telle que son schéma l'annonce.
pub fn appeler(lieux: &Lieux, nom: &str, arguments: &Value) -> Rendu<Value> {
    verifier_appel(nom, arguments)?;
    let vide = Map::new();
    let a = Args(arguments.as_object().unwrap_or(&vide));
    let depot = &lieux.depot;
    let ou = || a.texte("dans").map_or(Ou::Partout, Ou::Dans);
    Ok(match nom {
        "liste" => {
            let ou = if a.texte("dans").is_none() && a.oui("a_ranger") { Ou::ARanger } else { ou() };
            let references: Vec<Value> = selection(depot, ou)?.iter().map(|r| json!({
                "nom": r.nom, "titre": r.texte("titre"), "auteur": r.texte("auteur"), "url": r.texte("url"),
                "plateforme": r.texte("plateforme"), "duree": r.champs.get("duree").and_then(Value::as_f64).map_or(0, |d| d.max(0.0).round() as u64),
                "serie": r.texte("serie"), "categorie": r.texte("categorie"), "dossier": r.texte("dossier"),
                "image": premiere_image(depot, &r.nom).unwrap_or_default(), "texte": texte_pret(depot, &r.nom),
                "video": lieux.videos.join(&r.nom).join("video.mkv").is_file(),
            })).collect();
            json!({ "references": references })
        }
        "ranger" => {
            let r = ranger(depot, &a.textes("noms"), a.texte("serie"), a.texte("dans"))?;
            json!({ "nombre": r.nombre, "ou": r.ou, "creations": r.creations })
        }
        "categories" => {
            let r = categories(depot)?;
            let case = |nom: &str, titre: &str, c: Contenu, miniature: &Option<String>| json!({
                "nom": nom, "titre": titre, "nombre": c.nombre, "videos": c.videos, "collections": c.collections, "images": c.images, "miniature": miniature,
            });
            let liste: Vec<Value> = r.categories.iter().map(|c| {
                let mut categorie = case(&c.nom, &c.titre, c.contenu, &c.miniature);
                categorie["dossiers"] = c.dossiers.iter().map(|d| case(&d.nom, &d.titre, d.contenu, &d.miniature)).collect();
                categorie
            }).collect();
            json!({ "categories": liste, "a_ranger": r.a_ranger })
        }
        "categorie" => {
            let chemin = a.texte("chemin").ok_or_else(|| Souci::new("Il manque le nom de la catégorie.", "Par exemple : reference categorie \"Maps\"."))?;
            let reglage = Reglage { titre: a.texte("titre"), miniature: a.texte("miniature"), retirer: a.oui("retirer") };
            json!({ "phrase": regler_categorie(depot, chemin, reglage)?.phrase })
        }
        "images" => {
            let toutes = images(depot, ou())?;
            let rangs: Vec<Value> = match a.texte("source") {
                Some(source) => {
                    let siennes: Vec<&str> = toutes.iter().filter(|i| i.source == source).map(|i| i.id.as_str()).collect();
                    vec![json!({ "source": source, "titre": titre_de_source(source), "nombre": siennes.len(), "images": siennes })]
                }
                None => rangs(toutes).iter().map(|r| json!({ "source": r.source, "titre": r.titre, "nombre": r.images.len() })).collect(),
            };
            json!({ "rangs": rangs })
        }
        "provenance" => {
            let (nombre, rang) = changer_provenance(depot, &a.textes("cibles"), a.texte("source"))?;
            json!({ "nombre": nombre, "rang": rang })
        }
        _ => unreachable!("toute commande du catalogue a son code"),
    })
}
