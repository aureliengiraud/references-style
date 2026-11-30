//! Le rangement des références : des catégories, leurs dossiers, une miniature pour chacun.
//! Rien ne bouge sur le disque. La fiche d'une référence note « categorie » et « dossier » (leurs noms),
//! et categories.json, à la racine du dépôt, garde l'ordre, les titres et les miniatures.

use crate::images::{fichiers_images, image_du_depot, premiere_image};
use crate::{Fiche, Rendu, Souci, ecrire_fiche, ecrire_json, illisible, lire_json, pluriel, references, slug};
use serde_json::{Map, Value, json};
use std::path::Path;

fn listees() -> String {
    dire!("Categories are listed by the “categories” command.", "Les catégories sont listées par la commande « categories ».")
}

/// Ce qu'une catégorie ou un dossier contient : ses références (vidéos et collections d'images) et leurs images.
#[derive(Clone, Copy)]
pub struct Contenu {
    pub nombre: usize,
    pub videos: usize,
    pub collections: usize,
    pub images: usize,
}

pub struct Dossier {
    pub nom: String,
    pub titre: String,
    pub contenu: Contenu,
    pub miniature: Option<String>,
}

pub struct Categorie {
    pub nom: String,
    pub titre: String,
    /// Celui de ses dossiers compris.
    pub contenu: Contenu,
    pub miniature: Option<String>,
    pub dossiers: Vec<Dossier>,
}

pub struct Rangement {
    pub categories: Vec<Categorie>,
    /// Les références sans catégorie connue.
    pub a_ranger: usize,
}

/// Ce que « ranger » a fait.
pub struct Range {
    pub nombre: usize,
    /// « Vidéo › Canal de l'Ourcq », ou rien quand les références sont remises à ranger.
    pub ou: Option<String>,
    /// Ce qui a été créé en passant, déjà dit en phrases.
    pub creations: Vec<String>,
}

/// Quelles références : toutes, celles d'une catégorie ou d'un dossier, ou celles qui restent à ranger.
pub enum Ou<'a> {
    Partout,
    Dans(&'a str),
    ARanger,
}

#[derive(Default)]
pub struct Reglage<'a> {
    pub titre: Option<&'a str>,
    pub miniature: Option<&'a str>,
    pub retirer: bool,
}

/// Ce que « categorie » a fait, en une phrase.
pub struct Regle {
    pub phrase: String,
}

fn fichier(depot: &Path) -> std::path::PathBuf {
    depot.join("categories.json")
}

fn lire(depot: &Path) -> Vec<Value> {
    match lire_json(&fichier(depot)) {
        Some(Value::Array(liste)) => liste,
        _ => Vec::new(),
    }
}

fn texte<'a>(v: &'a Value, champ: &str) -> &'a str {
    v.get(champ).and_then(Value::as_str).unwrap_or("")
}

fn dossiers(categorie: &Value) -> &[Value] {
    categorie.get("dossiers").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

/// Une entrée par son nom ou par son titre, sans regarder la casse ni les accents.
fn trouver(liste: &[Value], demande: &str) -> Option<usize> {
    let cle = slug(demande);
    liste.iter().position(|e| texte(e, "nom") == cle || slug(texte(e, "titre")) == cle)
}

/// « Vidéo/Canal de l'Ourcq » : la catégorie et, s'il y en a un, le dossier, tels qu'ils ont été dits.
fn destination(chemin: &str) -> Rendu<(&str, Option<&str>)> {
    let parts: Vec<&str> = chemin.split('/').map(str::trim).collect();
    let dicible = |p: &&str| p.chars().any(|c| c.is_alphanumeric());
    match parts.as_slice() {
        [c] if dicible(c) => Ok((c, None)),
        [c, d] if dicible(c) && dicible(d) => Ok((c, Some(d))),
        _ => Err(Souci::new(dire!("Destination refused: {chemin}", "Destination refusée : {chemin}"), dire!("A category, or a category and a folder: \"Category/Folder\".", "Une catégorie, ou une catégorie et un dossier : \"Catégorie/Dossier\"."))),
    }
}

/// Où mène un chemin dans les catégories connues : la place de la catégorie, et celle du dossier.
fn resoudre(liste: &[Value], chemin: &str) -> Rendu<(usize, Option<usize>)> {
    let (c, d) = destination(chemin)?;
    let i = trouver(liste, c).ok_or_else(|| Souci::inconnu(dire!("Unknown category: {c}", "Catégorie inconnue : {c}"), listees()))?;
    let j = match d {
        None => None,
        Some(d) => Some(trouver(dossiers(&liste[i]), d).ok_or_else(|| Souci::inconnu(dire!("Unknown folder: {c}/{d}", "Dossier inconnu : {c}/{d}"), listees()))?),
    };
    Ok((i, j))
}

/// « Vidéo › Canal de l'Ourcq », avec les titres tels qu'ils sont enregistrés.
fn dit(liste: &[Value], i: usize, j: Option<usize>) -> String {
    let c = texte(&liste[i], "titre");
    match j {
        Some(j) => format!("{c} › {}", texte(&dossiers(&liste[i])[j], "titre")),
        None => c.to_string(),
    }
}

/// La catégorie et le dossier d'une fiche, s'ils existent encore dans les catégories connues.
fn place(liste: &[Value], fiche: &Fiche) -> Option<(usize, Option<usize>)> {
    let i = liste.iter().position(|c| texte(c, "nom") == fiche.texte("categorie") && !fiche.texte("categorie").is_empty())?;
    let j = dossiers(&liste[i]).iter().position(|d| texte(d, "nom") == fiche.texte("dossier") && !fiche.texte("dossier").is_empty());
    Some((i, j))
}

/// Trouve la catégorie, puis le dossier, et les crée s'ils manquent. Rend leurs places et dit ce qui a été créé.
fn ouvrir(liste: &mut Vec<Value>, chemin: &str, creations: &mut Vec<String>) -> Rendu<(usize, Option<usize>)> {
    let (c, d) = destination(chemin)?;
    let i = trouver(liste, c).unwrap_or_else(|| {
        liste.push(json!({ "nom": slug(c), "titre": c }));
        creations.push(dire!("Category created: {c}", "Catégorie créée : {c}"));
        liste.len() - 1
    });
    let Some(d) = d else { return Ok((i, None)) };
    if let Some(j) = trouver(dossiers(&liste[i]), d) {
        return Ok((i, Some(j)));
    }
    let categorie = liste[i].as_object_mut().expect("une catégorie est un objet");
    let siens = categorie.entry("dossiers").or_insert_with(|| json!([])).as_array_mut().expect("les dossiers sont une liste");
    siens.push(json!({ "nom": slug(d), "titre": d }));
    let j = siens.len() - 1;
    creations.push(dire!("Folder created: {}", "Dossier créé : {}", dit(liste, i, Some(j))));
    Ok((i, Some(j)))
}

/// Range des références, par leurs noms ou toute une série, dans une catégorie ou un dossier, créés au besoin.
/// Une destination vide les remet à ranger. Tout est vérifié avant la première écriture.
pub fn ranger(depot: &Path, noms: &[String], serie: Option<&str>, dans: Option<&str>) -> Rendu<Range> {
    let dans = dans.ok_or_else(|| Souci::new(dire!("The destination is missing.", "Il manque la destination."), dire!("Add --in \"Category\" or --in \"Category/Folder\".", "Ajoute --in \"Catégorie\" ou --in \"Catégorie/Dossier\".")))?;
    if noms.is_empty() && serie.is_none() {
        return Err(Souci::new(dire!("The references to sort are missing.", "Il manque les références à ranger."), dire!("Give their names, or --series \"<series>\" for a whole batch.", "Donne leurs noms, ou --series \"<série>\" pour tout un lot.")));
    }
    let toutes = references(depot)?;
    if let Some(inconnu) = noms.iter().find(|n| !toutes.iter().any(|f| &f.nom == *n)) {
        return Err(Souci::inconnu(dire!("Unknown reference: {inconnu}", "Référence inconnue : {inconnu}"), dire!("Names are those of the “list” command.", "Les noms sont ceux de la commande « list ».")));
    }
    if let Some(s) = serie && !toutes.iter().any(|f| f.texte("serie") == s) {
        return Err(Souci::inconnu(dire!("No reference in the series “{s}”.", "Aucune référence dans la série « {s} »."), dire!("Series are read in the fifth column of the “list” command.", "Les séries se lisent dans la cinquième colonne de la commande « list ».")));
    }
    let mut choisies: Vec<Fiche> = toutes.into_iter().filter(|f| noms.contains(&f.nom) || serie.is_some_and(|s| f.texte("serie") == s)).collect();
    if let Some(abimee) = choisies.iter().find(|f| !f.lisible) {
        return Err(illisible(&abimee.nom, &dire!("sorting it", "la ranger")));
    }

    let mut liste = lire(depot);
    let mut creations = Vec::new();
    let ou = if dans.trim().is_empty() { None } else { Some(ouvrir(&mut liste, dans, &mut creations)?) };
    if !creations.is_empty() {
        ecrire_json(&fichier(depot), &Value::Array(liste.clone()))?;
    }
    for fiche in &mut choisies {
        fiche.champs.shift_remove("categorie");
        fiche.champs.shift_remove("dossier");
        if let Some((i, j)) = ou {
            fiche.champs.insert("categorie".into(), liste[i]["nom"].clone());
            if let Some(j) = j {
                fiche.champs.insert("dossier".into(), dossiers(&liste[i])[j]["nom"].clone());
            }
        }
        ecrire_fiche(depot, fiche)?;
    }
    Ok(Range { nombre: choisies.len(), ou: ou.map(|(i, j)| dit(&liste, i, j)), creations })
}

/// Les références d'une catégorie (ses dossiers compris), d'un dossier, ou celles qui restent à ranger.
pub fn selection(depot: &Path, ou: Ou) -> Rendu<Vec<Fiche>> {
    let toutes = references(depot)?;
    let liste = lire(depot);
    Ok(match ou {
        Ou::Partout => toutes,
        Ou::ARanger => toutes.into_iter().filter(|f| place(&liste, f).is_none()).collect(),
        Ou::Dans(chemin) => {
            let (i, j) = resoudre(&liste, chemin)?;
            toutes.into_iter().filter(|f| place(&liste, f).is_some_and(|(a, b)| a == i && (j.is_none() || b == j))).collect()
        }
    })
}

/// La miniature choisie si son image existe encore, sinon la première image parmi ces références.
fn miniature(depot: &Path, entree: &Value, siennes: &[&Fiche]) -> Option<String> {
    let choisie = texte(entree, "miniature");
    if image_du_depot(depot, choisie) {
        return Some(choisie.to_string());
    }
    siennes.iter().find_map(|f| premiere_image(depot, &f.nom))
}

fn contenu(depot: &Path, siennes: &[&Fiche]) -> Contenu {
    let collections = siennes.iter().filter(|f| f.texte("plateforme") == "images").count();
    let images = siennes.iter().map(|f| fichiers_images(depot, &f.nom).len()).sum();
    Contenu { nombre: siennes.len(), videos: siennes.len() - collections, collections, images }
}

/// Les miniatures prises parmi les images d'une référence suivent son nouveau nom.
pub(crate) fn suivre_miniatures(depot: &Path, ancien: &str, nouveau: &str) -> Rendu<()> {
    let mut liste = lire(depot);
    let mut change = false;
    let mut suivre = |entree: &mut Value| {
        if let Some(reste) = entree.get("miniature").and_then(Value::as_str).and_then(|m| m.strip_prefix(ancien)).filter(|r| r.starts_with('/')) {
            entree["miniature"] = format!("{nouveau}{reste}").into();
            change = true;
        }
    };
    for categorie in &mut liste {
        suivre(categorie);
        categorie.get_mut("dossiers").and_then(Value::as_array_mut).into_iter().flatten().for_each(&mut suivre);
    }
    if change { ecrire_json(&fichier(depot), &Value::Array(liste)) } else { Ok(()) }
}

/// Les catégories dans leur ordre, avec leurs dossiers, leurs nombres et leurs miniatures.
pub fn categories(depot: &Path) -> Rendu<Rangement> {
    let toutes = references(depot)?;
    let liste = lire(depot);
    let places: Vec<Option<(usize, Option<usize>)>> = toutes.iter().map(|f| place(&liste, f)).collect();
    let dans = |i: usize, j: Option<usize>| -> Vec<&Fiche> {
        toutes.iter().zip(&places).filter(|(_, p)| p.is_some_and(|(a, b)| a == i && (j.is_none() || b == j))).map(|(f, _)| f).collect()
    };
    let categories = liste.iter().enumerate().map(|(i, c)| {
        let siennes = dans(i, None);
        Categorie {
            nom: texte(c, "nom").into(),
            titre: texte(c, "titre").into(),
            contenu: contenu(depot, &siennes),
            miniature: miniature(depot, c, &siennes),
            dossiers: dossiers(c).iter().enumerate().map(|(j, d)| {
                let siennes = dans(i, Some(j));
                Dossier { nom: texte(d, "nom").into(), titre: texte(d, "titre").into(), contenu: contenu(depot, &siennes), miniature: miniature(depot, d, &siennes) }
            }).collect(),
        }
    }).collect();
    Ok(Rangement { categories, a_ranger: places.iter().filter(|p| p.is_none()).count() })
}

/// Crée une catégorie ou un dossier, change son titre ou sa miniature, ou le retire s'il est vide.
pub fn regler_categorie(depot: &Path, chemin: &str, reglage: Reglage) -> Rendu<Regle> {
    let mut liste = lire(depot);
    let cree = reglage.titre.is_none() && reglage.miniature.is_none() && !reglage.retirer;
    let mut creations = Vec::new();
    let (i, j) = if cree { ouvrir(&mut liste, chemin, &mut creations)? } else { resoudre(&liste, chemin)? };
    let avant = dit(&liste, i, j);
    let nombre = selection(depot, Ou::Dans(chemin)).map(|f| f.len()).unwrap_or(0);

    let phrase = if cree {
        if creations.is_empty() { dire!("{avant}: {}", "{avant} : {}", pluriel(nombre, dire!("reference", "référence"))) } else { creations.join("\n") }
    } else if reglage.retirer {
        if nombre > 0 {
            return Err(Souci::new(
                dire!("{avant} is not empty: {}.", "{avant} n'est pas vide : {}.", pluriel(nombre, dire!("reference", "référence"))),
                dire!("First sort its references elsewhere, or put them back to unsorted with --in \"\".", "Range d'abord ses références ailleurs, ou remets-les à ranger avec --in \"\"."),
            ));
        }
        match j {
            Some(j) => { liste[i]["dossiers"].as_array_mut().expect("les dossiers sont une liste").remove(j); dire!("Folder removed: {avant}", "Dossier retiré : {avant}") }
            None => { liste.remove(i); dire!("Category removed: {avant}", "Catégorie retirée : {avant}") }
        }
    } else {
        let mut phrases = Vec::new();
        if let Some(image) = reglage.miniature {
            if !image_du_depot(depot, image) {
                return Err(Souci::inconnu(dire!("Unknown image: {image}", "Image inconnue : {image}"), dire!("A thumbnail is an image of a reference, written “reference-name/image.jpg”.", "Une miniature est une image d'une référence, écrite « nom-de-la-reference/image.jpg ».")));
            }
            phrases.push(dire!("{avant}: thumbnail {image}", "{avant} : miniature {image}"));
        }
        if let Some(titre) = reglage.titre {
            let voisines: &[Value] = match j { Some(_) => dossiers(&liste[i]), None => &liste };
            let place = j.unwrap_or(i);
            if !titre.chars().any(|c| c.is_alphanumeric()) || trouver(voisines, titre).is_some_and(|k| k != place) {
                return Err(Souci::new(dire!("Title refused: {titre}", "Titre refusé : {titre}"), dire!("It is empty, or another category already has this name.", "Il est vide, ou une autre catégorie porte déjà ce nom.")));
            }
            phrases.push(format!("{} devient {}", texte(&voisines[place], "titre"), titre.trim()));
        }
        let entree: &mut Map<String, Value> = match j {
            Some(j) => liste[i]["dossiers"][j].as_object_mut(),
            None => liste[i].as_object_mut(),
        }.expect("une catégorie est un objet");
        if let Some(image) = reglage.miniature { entree.insert("miniature".into(), image.into()); }
        if let Some(titre) = reglage.titre { entree.insert("titre".into(), titre.trim().into()); }
        phrases.join("\n")
    };
    ecrire_json(&fichier(depot), &Value::Array(liste))?;
    Ok(Regle { phrase })
}
