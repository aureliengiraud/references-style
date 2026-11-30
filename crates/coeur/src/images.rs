//! Les images gardées dans le dépôt et leur provenance : d'où vient chacune.
//! Même règle que l'outil Node : une collection a une seule source ; dans une vidéo, une photo ajoutée note la sienne
//! et les autres images viennent de la vidéo elle-même. S'y ajoute « moi », pour ses propres photos.

use crate::{Fiche, Ou, Rendu, Souci, ecrire_fiche, illisible, references, selection, slug};
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// Les provenances qu'on peut donner à une image importée. « video » ne se donne pas : c'est une image de la vidéo.
pub const SOURCES: [&str; 5] = ["pinterest", "midjourney", "web", "fichier", "moi"];

pub struct Image {
    /// « reference/image.jpg »
    pub id: String,
    pub reference: String,
    pub fichier: String,
    pub source: String,
}

/// Les images d'une même provenance.
pub struct Rang {
    pub source: String,
    pub titre: String,
    pub images: Vec<Image>,
}

/// Le nom d'un rang, tel qu'il se lit dans un dossier.
pub fn titre_de_source(source: &str) -> String {
    match source {
        "pinterest" => "Pinterest".into(),
        "video" => dire!("Other videos", "Autres vidéos"),
        "moi" => dire!("My own", "Mon parcours"),
        "midjourney" => "Midjourney".into(),
        "web" => "Web".into(),
        "fichier" => dire!("File", "Fichier"),
        autre => autre.into(),
    }
}

/// Un nom d'image du dépôt : minuscules, chiffres, tirets, « .jpg ». Rien d'autre ne passe : ni « .. », ni chemin.
fn nom_d_image(fichier: &str) -> bool {
    fichier.strip_suffix(".jpg").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
}

/// Le nom d'une image découpée d'une vidéo : sa seconde, « 003m12s.jpg ». Même règle que l'outil Node.
pub(crate) fn est_un_plan(fichier: &str) -> bool {
    fichier.strip_suffix("s.jpg").and_then(|n| n.split_once('m'))
        .is_some_and(|(m, s)| !m.is_empty() && s.len() == 2 && m.chars().chain(s.chars()).all(|c| c.is_ascii_digit()))
}

/// Les fichiers d'un dossier dont le nom passe la règle, par nom. Rien si le dossier manque.
pub(crate) fn noms_dans(dir: &Path, regle: fn(&str) -> bool) -> Vec<String> {
    let Ok(dir) = fs::read_dir(dir) else { return Vec::new() };
    let mut noms: Vec<String> = dir.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).filter(|f| regle(f)).collect();
    noms.sort();
    noms
}

/// Les images gardées d'une référence, par nom.
pub(crate) fn fichiers_images(depot: &Path, nom: &str) -> Vec<String> {
    noms_dans(&depot.join("references").join(nom).join("images"), nom_d_image)
}

/// La première image gardée d'une référence, par identifiant : celle de sa carte.
pub(crate) fn premiere_image(depot: &Path, nom: &str) -> Option<String> {
    fichiers_images(depot, nom).first().map(|image| format!("{nom}/{image}"))
}

/// « nom-de-la-reference/image.jpg » désigne-t-il une image gardée dans le dépôt ?
pub(crate) fn image_du_depot(depot: &Path, id: &str) -> bool {
    chemin_d_image(depot, id).is_some()
}

/// Le fichier d'une image du dépôt, par son identifiant « référence/image.jpg ». Rien pour un nom tordu ou une image absente :
/// c'est par là que la page sert une image, sans jamais sortir du dépôt.
pub fn chemin_d_image(depot: &Path, id: &str) -> Option<PathBuf> {
    let (reference, image) = id.split_once('/')?;
    let fichier = depot.join("references").join(reference).join("images").join(image);
    (slug(reference) == reference && nom_d_image(image) && fichier.is_file()).then_some(fichier)
}

pub(crate) fn est_collection(fiche: &Fiche) -> bool {
    fiche.texte("plateforme") == "images"
}

pub(crate) fn source_de(fiche: &Fiche, fichier: &str) -> String {
    if est_collection(fiche) {
        return fiche.champs.get("source").and_then(Value::as_str).unwrap_or("fichier").into();
    }
    fiche.champs.get("photos").and_then(|p| p.get(fichier)).and_then(Value::as_str).unwrap_or("video").into()
}

/// Les images de toute la bibliothèque, d'une catégorie ou d'un dossier, par identifiant, chacune avec sa provenance.
pub fn images(depot: &Path, ou: Ou) -> Rendu<Vec<Image>> {
    // ponytail: tout est relu à chaque appel ; un index en mémoire si la bibliothèque dépasse quelques milliers d'images.
    let mut images: Vec<Image> = selection(depot, ou)?.iter()
        .filter(|f| !f.texte("plateforme").is_empty() && slug(&f.nom) == f.nom)
        .flat_map(|f| fichiers_images(depot, &f.nom).into_iter().map(|fichier| Image {
            id: format!("{}/{fichier}", f.nom), reference: f.nom.clone(), source: source_de(f, &fichier), fichier,
        }).collect::<Vec<_>>())
        .collect();
    images.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(images)
}

/// Range les images par provenance : Pinterest, autres vidéos et mon parcours toujours, les autres seulement si elles ont des images.
pub fn rangs(images: Vec<Image>) -> Vec<Rang> {
    let mut sources: Vec<String> = ["pinterest", "video", "moi"].map(String::from).to_vec();
    let mut autres: Vec<String> = images.iter().map(|i| i.source.clone()).filter(|s| !sources.contains(s)).collect();
    autres.sort();
    autres.dedup();
    sources.extend(autres);
    let mut rangs: Vec<Rang> = sources.into_iter().map(|source| Rang { titre: titre_de_source(&source), source, images: Vec::new() }).collect();
    for image in images {
        rangs.iter_mut().find(|r| r.source == image.source).expect("chaque provenance a son rang").images.push(image);
    }
    rangs
}

/// Ce qui change de provenance : une collection entière, ou une photo ajoutée à une vidéo.
enum Cible {
    Collection(usize),
    Photo(usize, String),
}

/// Donne une provenance à des collections ou à des photos ajoutées à une vidéo. Rend le nombre d'images concernées
/// et le nom de leur nouveau rang. Tout est vérifié avant la première écriture.
pub fn changer_provenance(depot: &Path, cibles: &[String], source: Option<&str>) -> Rendu<(usize, String)> {
    let permises = SOURCES.join(", ");
    let source = source.ok_or_else(|| Souci::new(dire!("The source is missing.", "Il manque la provenance."), dire!("Add --source followed by: {permises}.", "Ajoute --source suivi de : {permises}.")))?;
    if !SOURCES.contains(&source) {
        return Err(Souci::new(dire!("Unknown source: {source}", "Provenance inconnue : {source}"), dire!("Choose among: {permises}.", "Choisis parmi : {permises}.")));
    }
    if cibles.is_empty() {
        return Err(Souci::new(dire!("What changes source is missing.", "Il manque ce qui change de provenance."), dire!("Give a collection, or a photo added to a video: “reference/image.jpg”.", "Donne une collection, ou une photo ajoutée à une vidéo : « reference/image.jpg ».")));
    }
    let mut fiches = references(depot)?;
    let mut prevues = Vec::new();
    for cible in cibles {
        let (nom, image) = match cible.split_once('/') { Some((n, i)) => (n, Some(i)), None => (cible.as_str(), None) };
        let trouvee = fiches.iter().position(|f| f.nom == nom);
        let Some(image) = image else {
            let i = trouvee.ok_or_else(|| Souci::inconnu(dire!("Unknown reference: {cible}", "Référence inconnue : {cible}"), dire!("Names are those of the “list” command.", "Les noms sont ceux de la commande « list ».")))?;
            if !est_collection(&fiches[i]) && fiches[i].lisible {
                return Err(Souci::new(dire!("{nom} is a video.", "{nom} est une vidéo."), dire!("Point to one of its added photos: “{nom}/image.jpg”.", "Désigne une de ses photos ajoutées : « {nom}/image.jpg ».")));
            }
            prevues.push(Cible::Collection(i));
            continue;
        };
        let i = trouvee.filter(|_| image_du_depot(depot, cible)).ok_or_else(|| Souci::inconnu(dire!("Unknown image: {cible}", "Image inconnue : {cible}"), dire!("An image is written “reference/image.jpg”.", "Une image se désigne par « reference/image.jpg ».")))?;
        if est_collection(&fiches[i]) {
            return Err(Souci::new(dire!("A collection has a single source.", "Une collection a une seule provenance."), dire!("Change that of the whole collection: “{nom}”.", "Change celle de la collection entière : « {nom} ».")));
        }
        if fiches[i].lisible && fiches[i].champs.get("photos").and_then(|p| p.get(image)).is_none() {
            return Err(Souci::new(dire!("{cible} is an image of the video itself: its source does not change.", "{cible} est une image de la vidéo elle-même : sa provenance ne change pas."), ""));
        }
        prevues.push(Cible::Photo(i, image.to_string()));
    }
    if let Some(abimee) = prevues.iter().map(|c| match c { Cible::Collection(i) | Cible::Photo(i, _) => &fiches[*i] }).find(|f| !f.lisible) {
        return Err(illisible(&abimee.nom, &dire!("changing it", "la changer")));
    }

    let mut nombre = 0;
    for cible in prevues {
        let i = match cible {
            Cible::Collection(i) => {
                fiches[i].champs.insert("source".into(), source.into());
                nombre += fichiers_images(depot, &fiches[i].nom).len();
                i
            }
            Cible::Photo(i, image) => {
                let photos = fiches[i].champs.entry("photos").or_insert_with(|| Value::Object(Map::new()));
                photos.as_object_mut().expect("les photos d'une fiche sont un objet").insert(image, source.into());
                nombre += 1;
                i
            }
        };
        ecrire_fiche(depot, &fiches[i])?;
    }
    Ok((nombre, titre_de_source(source)))
}
