//! La bibliothèque : un texte par image, des groupes (des images et un texte qui vont ensemble), la recherche,
//! et retirer une image. Les fichiers sont ceux de l'outil Node : « textes.json » dans la référence, un fichier par groupe
//! dans « groupes/ ».

use crate::fiches::court;
use crate::images::{SOURCES, chemin_d_image, noms_dans};
use crate::{Ou, Rendu, Souci, ecrire_json, images, lire_json, references, sans_accent, slug};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

/// Ce qu'un texte ou un groupe étudie. Dans les fichiers, ce champ s'appelle « categories » : rien à voir avec les
/// catégories où se rangent les références.
const FAMILLES: [&str; 3] = ["style", "composition", "art-digital"];
/// À quoi une image peut servir.
const USAGES: [&str; 3] = ["storyboard", "parallaxe", "texte-video"];
pub(crate) const MAX_TEXTE: usize = 4000;
/// Les parties d'un texte qui s'écrivent en mots, dans l'ordre où « Texte » les reçoit.
pub const PARTIES: [&str; 5] = ["sujet", "composition", "style", "art", "lien"];

/// Ce que « decrire » change dans le texte d'une image, si c'est donné.
pub struct Texte<'a> {
    /// Le sujet, la composition, le style, l'art digital, le lien : l'ordre de PARTIES.
    pub parties: [Option<&'a str>; 5],
    pub categories: Option<Vec<String>>,
    pub pour: Option<Vec<String>>,
    pub relu: Option<bool>,
    /// L'auteur et la licence d'une photo de Wikimedia Commons, pour ses crédits : seul « prendre » les écrit.
    pub credit: Option<(&'a str, &'a str)>,
}

/// Un groupe : des images et un texte qui vont ensemble. Sans image, c'est un thème.
pub struct Groupe {
    pub nom: String,
    pub titre: String,
    pub categorie: String,
    pub pour: Vec<String>,
    pub texte: String,
    pub images: Vec<String>,
}

/// Ce que « grouper » change dans un groupe, si c'est donné.
pub struct Regroupement<'a> {
    pub categorie: Option<&'a str>,
    pub pour: Option<Vec<String>>,
    pub texte: Option<&'a str>,
    /// Des images à ajouter au groupe ; avec « remplacer », la liste exacte.
    pub images: Option<Vec<String>>,
    pub remplacer: bool,
}

/// Ce qu'on cherche : tous les mots, et les filtres donnés.
pub struct Filtres<'a> {
    pub mots: &'a [String],
    pub categorie: Option<&'a str>,
    pub pour: Option<&'a str>,
    pub source: Option<&'a str>,
}

pub struct Trouvailles {
    /// Chaque image avec son texte et ses groupes.
    pub images: Vec<Value>,
    pub groupes: Vec<Groupe>,
}

/// La valeur donnée si elle est permise ; rien si elle est vide ; un refus qui dit le choix sinon.
pub(crate) fn permise<'a>(valeur: &'a str, permises: &[&str], quoi: &str) -> Rendu<Option<&'a str>> {
    if valeur.is_empty() || permises.contains(&valeur) {
        return Ok(Some(valeur).filter(|v| !v.is_empty()));
    }
    Err(Souci::new(dire!("{quoi}: {valeur}", "{quoi} : {valeur}"), dire!("Choose among: {}.", "Choisis parmi : {}.", permises.join(", "))))
}

/// Une liste de catégories ou d'usages, sans doublon ; une valeur hors de la liste permise est refusée.
fn parmi(valeurs: &[String], permises: &[&str], quoi: &str) -> Rendu<Vec<String>> {
    let mut liste: Vec<String> = Vec::new();
    for valeur in valeurs {
        if let Some(valeur) = permise(valeur, permises, quoi)?.filter(|v| !liste.iter().any(|l| l == v)) {
            liste.push(valeur.into());
        }
    }
    Ok(liste)
}

pub(crate) fn textes_de(valeur: &Value) -> Vec<String> {
    valeur.as_array().map(|l| l.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default()
}

/// « reference/image.jpg » désigne une image du dépôt : rend sa référence et son fichier. Un chemin tordu ou une image absente sont refusés.
fn image_de<'a>(depot: &Path, id: &'a str) -> Rendu<(&'a str, &'a str)> {
    chemin_d_image(depot, id).and_then(|_| id.split_once('/')).ok_or_else(|| Souci::inconnu(
        dire!("Unknown image: {id}", "Image inconnue : {id}"),
        dire!("An image is written “reference/image.jpg”; the “search” command lists them.", "Une image se désigne par « reference/image.jpg » ; la commande « search » les liste."),
    ))
}

/// Un fichier JSON qu'on s'apprête à réécrire : vide s'il n'existe pas encore, refusé s'il ne se lit pas.
pub(crate) fn a_completer(depot: &Path, chemin: &str, illisible: &str) -> Rendu<Map<String, Value>> {
    let fichier = depot.join(chemin);
    match lire_json(&fichier) {
        Some(Value::Object(objet)) => Ok(objet),
        _ if !fichier.exists() => Ok(Map::new()),
        _ => Err(Souci::new(illisible, dire!("Open {chemin} and repair it: writing now would erase what it holds.", "Ouvre {chemin} et répare-le : écrire maintenant effacerait ce qu'il contient."))),
    }
}

fn objet(valeur: Value) -> Map<String, Value> {
    match valeur {
        Value::Object(objet) => objet,
        _ => unreachable!("un objet JSON"),
    }
}

/// Écrit ou retouche le texte d'une image (sujet, composition, style, art digital), ses catégories, ses usages. Rend le texte complet.
/// Sans rien donner, rend le texte tel qu'il est. Un texte relu ne se change pas sans redire « relu ».
pub fn decrire(depot: &Path, id: &str, donne: Texte) -> Rendu<Map<String, Value>> {
    let (reference, fichier) = image_de(depot, id)?;
    let chemin = format!("references/{reference}/textes.json");
    let mut textes = a_completer(depot, &chemin, &dire!("The texts of {reference} cannot be read.", "Les textes de {reference} sont illisibles."))?;
    // L'ordre des parties est celui de l'outil Node ; ce qui est déjà écrit garde sa place.
    let mut texte = objet(json!({ "sujet": "", "composition": "", "style": "", "art": "", "categories": [], "pour": [], "lien": "", "relu": false }));
    if let Some(Value::Object(ecrit)) = textes.get(fichier) {
        texte.extend(ecrit.clone());
    }
    let change = donne.parties.iter().any(Option::is_some) || donne.categories.is_some() || donne.pour.is_some();
    // Une IA qui réécrit des textes par lot ne passe pas sur ceux qu'il a relus.
    if change && texte["relu"] == true && donne.relu.is_none() {
        return Err(Souci::new(dire!("The text of {id} is reviewed: it is not changed by accident.", "Le texte de {id} est relu : il ne se change pas par mégarde."), dire!("To change it anyway, add --reviewed: it stays reviewed.", "Pour le changer quand même, ajoute --reviewed : il reste relu.")));
    }
    for (partie, mots) in PARTIES.iter().zip(donne.parties) {
        if let Some(mots) = mots {
            texte.insert(partie.to_string(), court(mots, MAX_TEXTE, "texte")?.into());
        }
    }
    // Le lien sera cliquable dans la page : seule une adresse du web passe.
    let lien = texte["lien"].as_str().unwrap_or("");
    if !lien.is_empty() && !lien.starts_with("http://") && !lien.starts_with("https://") {
        return Err(Souci::new(dire!("Link refused: {lien}", "Lien refusé : {lien}"), dire!("Give the http or https address of the page the image comes from.", "Donne l'adresse http ou https de la page d'où vient l'image.")));
    }
    if let Some(categories) = donne.categories {
        texte.insert("categories".into(), json!(parmi(&categories, &FAMILLES, &dire!("Unknown category", "Catégorie inconnue"))?));
    }
    if let Some(pour) = donne.pour {
        texte.insert("pour".into(), json!(parmi(&pour, &USAGES, &dire!("Unknown use", "Usage inconnu"))?));
    }
    if let Some(relu) = donne.relu {
        texte.insert("relu".into(), relu.into());
    }
    if let Some((auteur, licence)) = donne.credit {
        texte.insert("auteur".into(), court(auteur, MAX_TEXTE, "texte")?.into());
        texte.insert("licence".into(), court(licence, MAX_TEXTE, "texte")?.into());
    }
    textes.insert(fichier.into(), Value::Object(texte.clone()));
    ecrire_json(&depot.join(chemin), &Value::Object(textes))?;
    Ok(texte)
}

fn groupe_lu(nom: &str, g: &Value) -> Groupe {
    let texte = |cle: &str| g[cle].as_str().unwrap_or("").to_string();
    Groupe { nom: nom.into(), titre: texte("titre"), categorie: texte("categorie"), pour: textes_de(&g["pour"]), texte: texte("texte"), images: textes_de(&g["images"]) }
}

/// Les fichiers des groupes, par nom.
fn fichiers_des_groupes(depot: &Path) -> Vec<String> {
    noms_dans(&depot.join("groupes"), |f| f.ends_with(".json"))
}

/// Les groupes du dépôt, par nom : un fichier par groupe dans « groupes/ ». Un groupe illisible reste listé, vide.
pub fn groupes(depot: &Path) -> Vec<Groupe> {
    fichiers_des_groupes(depot).iter()
        .map(|f| groupe_lu(f.trim_end_matches(".json"), &lire_json(&depot.join("groupes").join(f)).unwrap_or_default()))
        .collect()
}

/// Crée ou complète un groupe. Le refaire ajoute des images et retouche ce qui est donné ; « remplacer » fait de la liste
/// d'images la liste exacte. Un titre écrit autrement (accents, majuscules) désigne le même groupe, qui garde son titre.
pub fn grouper(depot: &Path, titre: &str, donne: Regroupement) -> Rendu<Groupe> {
    let titre = titre.trim();
    if titre.is_empty() {
        return Err(Souci::new(dire!("The group title is missing.", "Il manque le titre du groupe."), dire!("Give a short title, for example “Golden backlight”.", "Donne un titre court, par exemple « Contre-jour doré ».")));
    }
    let nom = slug(titre);
    let chemin = format!("groupes/{nom}.json");
    let mut groupe = objet(json!({ "titre": titre, "categorie": "", "pour": [], "texte": "", "images": [] }));
    groupe.extend(a_completer(depot, &chemin, &dire!("The group {nom} cannot be read.", "Le groupe {nom} est illisible."))?);
    if let Some(categorie) = donne.categorie {
        groupe.insert("categorie".into(), permise(categorie, &FAMILLES, &dire!("Unknown category", "Catégorie inconnue"))?.unwrap_or("").into());
    }
    if let Some(pour) = donne.pour {
        groupe.insert("pour".into(), json!(parmi(&pour, &USAGES, &dire!("Unknown use", "Usage inconnu"))?));
    }
    if let Some(texte) = donne.texte {
        groupe.insert("texte".into(), court(texte, MAX_TEXTE, "texte")?.into());
    }
    if let Some(donnees) = donne.images {
        let mut siennes = if donne.remplacer { Vec::new() } else { textes_de(&groupe["images"]) };
        for id in donnees {
            image_de(depot, &id)?;
            if !siennes.contains(&id) {
                siennes.push(id);
            }
        }
        groupe.insert("images".into(), json!(siennes));
    }
    fs::create_dir_all(depot.join("groupes")).map_err(|e| Souci::new(dire!("The groups folder could not be created: {e}", "Le dossier des groupes n'a pas pu être créé : {e}"), ""))?;
    let groupe = Value::Object(groupe);
    ecrire_json(&depot.join(chemin), &groupe)?;
    Ok(groupe_lu(&nom, &groupe))
}

/// Toute la bibliothèque, filtrée : les images (avec leur texte et leurs groupes) et les groupes. Tous les mots doivent se
/// trouver, sans accent ni majuscule, dans le texte de l'image, le titre ou l'auteur de sa référence, ou le titre d'un de
/// ses groupes. Une image hérite de la catégorie et des usages de ses groupes.
pub fn chercher(depot: &Path, filtres: Filtres) -> Rendu<Trouvailles> {
    let categorie = permise(filtres.categorie.unwrap_or(""), &FAMILLES, &dire!("Unknown category", "Catégorie inconnue"))?;
    let pour = permise(filtres.pour.unwrap_or(""), &USAGES, &dire!("Unknown use", "Usage inconnu"))?;
    let source = permise(filtres.source.unwrap_or(""), &[&["video"][..], &SOURCES[..]].concat(), &dire!("Unknown source", "Provenance inconnue"))?;
    let mots: Vec<String> = filtres.mots.iter().flat_map(|m| sans_accent(m).split_whitespace().map(String::from).collect::<Vec<_>>()).collect();
    let dit = |textes: &[&str]| {
        let foin = sans_accent(&textes.join(" "));
        mots.iter().all(|mot| foin.contains(mot.as_str()))
    };
    let tous = groupes(depot);
    let fiches = references(depot)?;
    // ponytail: tout est relu à chaque recherche ; un index en mémoire si la bibliothèque dépasse quelques milliers d'images.
    let mut trouvees = Vec::new();
    let mut textes = (String::new(), Value::Null); // les textes de la référence en cours : les images arrivent rangées par référence
    for image in images(depot, Ou::Partout)? {
        if textes.0 != image.reference {
            textes = (image.reference.clone(), lire_json(&depot.join("references").join(&image.reference).join("textes.json")).unwrap_or_default());
        }
        let Some(fiche) = fiches.iter().find(|f| f.nom == image.reference) else { continue };
        let texte = &textes.1[&image.fichier];
        let partie = |cle: &str| texte[cle].as_str().unwrap_or("");
        let (siennes, usages) = (textes_de(&texte["categories"]), textes_de(&texte["pour"]));
        let siens: Vec<&Groupe> = tous.iter().filter(|g| g.images.contains(&image.id)).collect();
        let garde = source.is_none_or(|s| image.source == s)
            && categorie.is_none_or(|c| siennes.iter().any(|x| x == c) || siens.iter().any(|g| g.categorie == c))
            && pour.is_none_or(|p| usages.iter().any(|x| x == p) || siens.iter().any(|g| g.pour.iter().any(|x| x == p)))
            && dit(&[&[fiche.dite(), fiche.texte("auteur"), partie("sujet"), partie("composition"), partie("style"), partie("art")][..], &siens.iter().map(|g| g.titre.as_str()).collect::<Vec<_>>()[..]].concat());
        if garde {
            trouvees.push(json!({
                "id": image.id, "titre": fiche.dite(), "auteur": fiche.texte("auteur"), "source": image.source,
                "sujet": partie("sujet"), "composition": partie("composition"), "style": partie("style"), "art": partie("art"),
                "categories": siennes, "pour": usages, "lien": partie("lien"), "relu": texte["relu"] == true,
                "groupes": siens.iter().map(|g| g.nom.as_str()).collect::<Vec<_>>(),
            }));
        }
    }
    let groupes = tous.into_iter()
        .filter(|g| categorie.is_none_or(|c| g.categorie == c) && pour.is_none_or(|p| g.pour.iter().any(|x| x == p)) && dit(&[&g.titre, &g.texte]))
        .collect();
    Ok(Trouvailles { images: trouvees, groupes })
}

/// Retire une image de sa référence : le fichier léger du dépôt, son texte, sa place dans la fiche et dans les groupes.
/// L'original reste sur le PC.
fn retirer_image(depot: &Path, id: &str) -> Rendu<()> {
    let (reference, fichier) = image_de(depot, id)?;
    let dir = depot.join("references").join(reference);
    fs::remove_file(dir.join("images").join(fichier)).map_err(|e| Souci::new(dire!("The image {id} could not be removed: {e}", "L'image {id} n'a pas pu être retirée : {e}"), ""))?;
    // « shift_remove » : les autres gardent leur place, comme dans l'outil Node.
    if let Some(Value::Object(mut textes)) = lire_json(&dir.join("textes.json")) && textes.shift_remove(fichier).is_some() {
        ecrire_json(&dir.join("textes.json"), &Value::Object(textes))?;
    }
    // La note de sa provenance et les éléments de sa planche. Une fiche qui ne se lit pas n'est pas réécrite.
    if let Some(mut fiche) = lire_json(&dir.join("reference.json")).filter(Value::is_object) {
        let mut change = fiche.get_mut("photos").and_then(Value::as_object_mut).is_some_and(|photos| photos.shift_remove(fichier).is_some());
        for element in fiche.get_mut("elements").and_then(Value::as_array_mut).into_iter().flatten() {
            change |= sans(element, fichier);
        }
        if change {
            ecrire_json(&dir.join("reference.json"), &fiche)?;
        }
    }
    for groupe in fichiers_des_groupes(depot) {
        let chemin = depot.join("groupes").join(groupe);
        if let Some(mut groupe) = lire_json(&chemin) && sans(&mut groupe, id) {
            ecrire_json(&chemin, &groupe)?;
        }
    }
    Ok(())
}

/// Sort une image de la liste « images » d'un groupe ou d'un élément. Dit si elle y était.
fn sans(porteur: &mut Value, image: &str) -> bool {
    let Some(images) = porteur.get_mut("images").and_then(Value::as_array_mut) else { return false };
    let avant = images.len();
    images.retain(|i| i != image);
    images.len() != avant
}

/// Retire une image, un groupe, ou les deux : tout est vérifié avant de rien retirer. Les images d'un groupe retiré restent.
/// Rend ce qui a été retiré : l'image, le nom du groupe.
pub fn retirer(depot: &Path, image: Option<&str>, groupe: Option<&str>) -> Rendu<(Option<String>, Option<String>)> {
    if image.is_none() && groupe.is_none() {
        return Err(Souci::new(dire!("What to remove is missing.", "Il manque ce qu'il faut retirer."), dire!("Give an image (une-balade/pont.jpg) or a group (--group contre-jour).", "Donne une image (une-balade/pont.jpg) ou un groupe (--group contre-jour).")));
    }
    if let Some(id) = image {
        image_de(depot, id)?;
    }
    // Le nom d'un groupe ne sort jamais du dossier des groupes : il n'a que des lettres, des chiffres et des tirets.
    let groupe = groupe.map(|donne| {
        let nom = slug(donne);
        let fichier = depot.join("groupes").join(format!("{nom}.json"));
        if fichier.is_file() { Ok((nom, fichier)) } else { Err(Souci::inconnu(dire!("Unknown group: {donne}", "Groupe inconnu : {donne}"), dire!("Groups are listed by the “groups” command.", "Les groupes sont listés par la commande « groups »."))) }
    }).transpose()?;
    if let Some(id) = image {
        retirer_image(depot, id)?;
    }
    if let Some((nom, fichier)) = &groupe {
        fs::remove_file(fichier).map_err(|e| Souci::new(dire!("The group {nom} could not be removed: {e}", "Le groupe {nom} n'a pas pu être retiré : {e}"), ""))?;
    }
    Ok((image.map(String::from), groupe.map(|(nom, _)| nom)))
}
