//! Des images entrent dans la bibliothèque : des fichiers de ce PC, ou des images choisies sur le web par leur adresse,
//! deviennent une collection (un artiste, un thème), ou les photos ajoutées à la fiche d'une vidéo. Une copie légère va
//! dans le dépôt, l'original reste sur le PC. Les fichiers écrits sont ceux de l'outil Node.

use crate::ajout::aujourd_hui;
use crate::bibliotheque::{Texte, decrire};
use crate::decoupe::{ffmpeg, lancer};
use crate::fiches::{MAX_TITRE, court, deplacer};
use crate::images::{SOURCES, est_collection, est_un_plan};
use crate::planches::{element_de, ranger_dans};
use crate::{Lieux, Rendu, Souci, ecrire_fiche, ecrire_json, references, slug};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io};

/// Une image du web pèse 30 Mo au plus.
const MAX_OCTETS: u64 = 30_000_000;

/// Ce que « importer » a fait.
pub struct Import {
    /// La référence qui a reçu les images.
    pub nom: String,
    pub images: Vec<String>,
    /// Ce qui n'est pas entré : le fichier, et pourquoi.
    pub refusees: Vec<(String, String)>,
}

fn panne(e: io::Error) -> Souci {
    Souci::new(dire!("The images could not be stored: {e}", "Les images n'ont pas pu être rangées : {e}"), "")
}

pub(crate) fn est_une_image(fichier: &Path) -> bool {
    fichier.extension().and_then(|e| e.to_str()).is_some_and(|e| ["jpg", "jpeg", "png", "webp"].contains(&e.to_ascii_lowercase().as_str()))
}

/// Écrit la copie légère d'une image : un JPEG de 720 de haut au plus. Rend pourquoi elle est refusée, si elle l'est.
/// Seul un vrai fichier du PC est confié à ffmpeg : il sait aussi ouvrir des adresses, et ce n'est pas à lui d'aller sur le réseau.
fn alleger(fichier: &Path, legere: &Path) -> Rendu<Option<&'static str>> {
    if !est_une_image(fichier) {
        return Ok(Some(mot!("it is not a jpg, png or webp image", "ce n'est pas une image jpg, png ou webp")));
    }
    if !fichier.is_file() {
        return Ok(Some(mot!("file not found", "fichier introuvable")));
    }
    let mut commande = ffmpeg();
    commande.args(["-hide_banner", "-nostats", "-i"]).arg(fichier).args(["-frames:v", "1", "-vf", "scale=-2:'min(720,ih)'", "-q:v", "3", "-y"]).arg(legere);
    if lancer(commande)?.0 && legere.is_file() {
        return Ok(None);
    }
    let _ = fs::remove_file(legere);
    Ok(Some(mot!("ffmpeg could not read it", "ffmpeg n'a pas pu la lire")))
}

/// Une adresse du web : http ou https, rien d'autre.
pub(crate) fn du_web(adresse: &str) -> bool {
    ["http://", "https://"].iter().any(|debut| adresse.get(..debut.len()).is_some_and(|d| d.eq_ignore_ascii_case(debut)))
}

/// Le nom tel qu'on le lit : « Affiche%20gare » devient « Affiche gare ». Mal encodé, il reste tel quel.
fn decode(nom: &str) -> String {
    let (mut octets, mut reste) = (Vec::new(), nom.as_bytes());
    while let Some((&c, suite)) = reste.split_first() {
        if c != b'%' {
            octets.push(c);
            reste = suite;
            continue;
        }
        let Some(octet) = suite.get(..2).filter(|h| h.iter().all(u8::is_ascii_hexdigit)).and_then(|h| u8::from_str_radix(&String::from_utf8_lossy(h), 16).ok()) else {
            return nom.into();
        };
        octets.push(octet);
        reste = &suite[2..];
    }
    String::from_utf8(octets).unwrap_or_else(|_| nom.into())
}

/// Un nom de fichier sans son extension : « quai.png » devient « quai ».
pub(crate) fn sans_extension(nom: &str) -> &str {
    match nom.rsplit_once('.') {
        Some((tige, extension)) if !extension.is_empty() && extension.bytes().all(|c| c.is_ascii_alphanumeric()) => tige,
        _ => nom,
    }
}

/// Le nom que prend une image du web : le dernier mot du chemin de son adresse, sans son extension.
fn nom_d_image(adresse: &str) -> String {
    let chemin = adresse.split(['?', '#']).next().unwrap_or("");
    let chemin = chemin.split_once("://").and_then(|(_, suite)| suite.split_once('/')).map_or("", |(_, chemin)| chemin).trim_end_matches('/');
    slug(sans_extension(&decode(chemin.rsplit('/').next().unwrap_or(""))))
}

/// Le nom sous lequel l'outil va chercher une image choisie sur le web, sur le site qu'il a désigné.
const NAVIGATEUR: &str = "Mozilla/5.0 (references-style)";

/// Télécharge dans ce dossier l'image qu'une adresse du web désigne, et rend son chemin ; sinon, pourquoi elle est refusée.
/// Vingt secondes au plus, 30 Mo au plus, et seulement ce que le site annonce comme une image jpg, png ou webp.
/// « agent » : le nom que l'outil se donne. « nom » : celui du fichier, sans extension ; sans lui, c'est l'adresse qui le donne.
pub(crate) fn telecharger_image(adresse: &str, dossier: &Path, agent: &str, nom: Option<&str>) -> Rendu<Result<PathBuf, &'static str>> {
    let absente = mot!("the address does not answer", "l'adresse ne répond pas");
    let lourde = mot!("it weighs more than 30 MB", "elle pèse plus de 30 Mo");
    let reglage = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).user_agent(agent).http_status_as_error(false).build();
    let Ok(mut reponse) = ureq::Agent::new_with_config(reglage).get(adresse).call() else {
        return Ok(Err(absente));
    };
    let extension = match reponse.body().mime_type().map(|genre| genre.trim().to_ascii_lowercase()).as_deref() {
        Some("image/jpeg") => ".jpg",
        Some("image/png") => ".png",
        Some("image/webp") => ".webp",
        _ => "",
    };
    if extension.is_empty() || !reponse.status().is_success() {
        return Ok(Err(mot!("it is not a jpg, png or webp image", "ce n'est pas une image jpg, png ou webp")));
    }
    if reponse.body().content_length().is_some_and(|octets| octets > MAX_OCTETS) {
        return Ok(Err(lourde));
    }
    // Sans taille annoncée, la lecture s'arrête d'elle-même au-delà de la limite.
    let octets = match reponse.body_mut().with_config().limit(MAX_OCTETS).read_to_vec() {
        Ok(octets) => octets,
        Err(ureq::Error::BodyExceedsLimit(_)) => return Ok(Err(lourde)),
        Err(_) => return Ok(Err(absente)),
    };
    let fichier = dossier.join(format!("{}{extension}", nom.map_or_else(|| nom_d_image(adresse), String::from)));
    fs::create_dir_all(dossier).and_then(|()| fs::write(&fichier, octets)).map_err(panne)?;
    Ok(Ok(fichier))
}

/// Des images (fichiers ou dossiers ; sans chemin, le dossier « _a-trier » du PC) entrent dans une collection, créée au besoin.
/// Le nom d'une vidéo déjà là : ce sont des photos choisies qui entrent dans sa fiche, à côté de ses images de plan.
/// Une adresse http(s) désigne une image choisie sur le web : elle est téléchargée, et l'adresse devient son lien d'origine.
/// « element » : dans une planche, l'élément où ces images se rangent. Inconnu, il est refusé avant de rien importer.
pub fn importer(lieux: &Lieux, chemins: &[String], nom: Option<&str>, source: Option<&str>, auteur: Option<&str>, element: Option<&str>) -> Rendu<Import> {
    if let (Some(element), Some(nom)) = (element, nom.map(str::trim).filter(|nom| !nom.is_empty())) {
        element_de(&lieux.depot, &slug(nom), element)?;
    }
    let r = entrer(lieux, chemins, nom, source, auteur, &[], deplacer)?;
    if !r.images.is_empty() {
        if let Some(element) = element {
            ranger_dans(&lieux.depot, &r.nom, element, &r.images)?;
        }
        return Ok(r);
    }
    let raisons: Vec<String> = r.refusees.iter().map(|(fichier, raison)| dire!("{fichier}: {raison}", "{fichier} : {raison}")).collect();
    Err(Souci::new(
        dire!("No image imported{}.", "Aucune image importée{}.", if raisons.is_empty() { String::new() } else { format!(" ({})", raisons.join(dire!("; ", " ; ").as_str())) }),
        if chemins.is_empty() { dire!("Put images (jpg, png, webp) in {}, then run again.", "Pose des images (jpg, png, webp) dans {}, puis relance.", lieux.videos.join("_a-trier").display()) } else { dire!("Give jpg, png or webp files, or a folder that holds some.", "Donne des fichiers jpg, png ou webp, ou un dossier qui en contient.") },
    ))
}

/// Ce que fait « importer », sans se plaindre si rien n'entre : les refus sont rendus.
/// « origines » : pour une adresse du web, la page d'où vient l'image (celle de l'épingle), qui devient son lien à la place de l'adresse.
/// Le geste qui sort une image du dossier à trier est donné par celui qui appelle (pour les essais).
pub(crate) fn entrer(lieux: &Lieux, chemins: &[String], nom: Option<&str>, source: Option<&str>, auteur: Option<&str>, origines: &[(String, String)], deplacer: impl Fn(&Path, &Path) -> io::Result<()>) -> Rendu<Import> {
    let titre = court(nom.unwrap_or(""), MAX_TITRE, "nom")?;
    if titre.is_empty() {
        return Err(Souci::new(dire!("The collection name is missing.", "Il manque le nom de la collection."), dire!("Add --name \"Jamie Jones\" (an artist or a theme).", "Ajoute --name \"Jamie Jones\" (un artiste ou un thème).")));
    }
    let source = source.unwrap_or("fichier");
    if !SOURCES.contains(&source) {
        return Err(Souci::new(dire!("Unknown source: {source}", "Provenance inconnue : {source}"), dire!("Choose among: {}.", "Choisis parmi : {}.", SOURCES.join(", "))));
    }
    let cle = slug(titre);
    let (dossier, sur_le_pc) = (lieux.depot.join("references").join(&cle), lieux.videos.join(&cle));
    let (neuve, neuve_sur_le_pc) = (!dossier.exists(), !sur_le_pc.exists());
    let fichier_fiche = dossier.join("reference.json");
    let connue = references(&lieux.depot)?.into_iter().find(|f| f.nom == cle && fichier_fiche.is_file());
    // Sans lire la fiche, on ne sait pas si c'est une vidéo ou une collection : rien n'entre.
    if connue.as_ref().is_some_and(|f| !f.lisible) {
        return Err(Souci::new(dire!("The sheet of {cle} cannot be read.", "La fiche de {cle} est illisible."), dire!("Open references/{cle}/reference.json and repair it.", "Ouvre references/{cle}/reference.json et répare-la.")));
    }
    let video = connue.as_ref().is_some_and(|f| !est_collection(f));

    // Ce qui attend dans le dossier à trier le quitte ; un fichier désigné est seulement copié.
    let a_trier = lieux.videos.join("_a-trier");
    let du_dossier_a_trier = chemins.is_empty();
    if du_dossier_a_trier {
        fs::create_dir_all(&a_trier).map_err(panne)?;
    }
    let mut fichiers: Vec<PathBuf> = Vec::new();
    for donne in if du_dossier_a_trier { vec![a_trier.clone()] } else { chemins.iter().map(PathBuf::from).collect() } {
        if donne.is_dir() {
            let mut siens: Vec<PathBuf> = fs::read_dir(&donne).map_err(panne)?.flatten().map(|f| f.path()).filter(|f| est_une_image(f)).collect();
            siens.sort();
            fichiers.extend(siens);
        } else {
            fichiers.push(donne);
        }
    }

    // Ce qui vient du web attend dans « _recu », sur le PC, le temps d'être rangé.
    let (legeres, originaux, recus) = (dossier.join("images"), sur_le_pc.join("originaux"), sur_le_pc.join("_recu"));
    let (mut images, mut refusees, mut liens) = (Vec::new(), Vec::new(), Vec::new());
    let fini = (|| -> Rendu<()> {
        fs::create_dir_all(&legeres).map_err(panne)?;
        fs::create_dir_all(&originaux).map_err(panne)?;
        for (rang, donne) in fichiers.iter().enumerate() {
            let adresse = donne.to_str().filter(|donne| du_web(donne));
            let recu;
            let fichier = match adresse {
                None => donne,
                Some(adresse) => match telecharger_image(adresse, &recus.join(rang.to_string()), NAVIGATEUR, None)? {
                    Ok(chemin) => {
                        recu = chemin;
                        &recu
                    }
                    Err(raison) => {
                        refusees.push((adresse.to_string(), raison.to_string()));
                        continue;
                    }
                },
            };
            // Ce qui est refusé se nomme comme il a été donné : un fichier par son nom, une image du web par son adresse.
            let entier = fichier.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let dit = adresse.map_or_else(|| entier.clone(), String::from);
            let brut = slug(&fichier.file_stem().unwrap_or_default().to_string_lossy());
            // Dans une vidéo, un nom de plan (003m12s) est réservé aux plans.
            let base = if video && est_un_plan(&format!("{brut}.jpg")) { format!("photo-{brut}") } else { brut };
            let mut image = format!("{base}.jpg");
            let mut numero = 2;
            while legeres.join(&image).exists() {
                image = format!("{base}-{numero}.jpg");
                numero += 1;
            }
            let legere = legeres.join(&image);
            if let Some(raison) = alleger(fichier, &legere)? {
                refusees.push((dit, raison.to_string()));
                continue;
            }
            // L'original garde son nom ; si ce nom est pris, il prend celui de sa copie légère, numéroté au besoin. Rien n'est écrasé.
            let (tige, extension) = (image.trim_end_matches(".jpg"), fichier.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
            let mut original = originaux.join(&entier);
            let mut numero = 1;
            while original.exists() {
                original = originaux.join(if numero == 1 { format!("{tige}{extension}") } else { format!("{tige}-{numero}{extension}") });
                numero += 1;
            }
            let range = if du_dossier_a_trier { deplacer(fichier, &original) } else { fs::copy(fichier, &original).map(|_| ()) };
            // Un original qui ne se laisse pas ranger (une image ouverte ailleurs) est un refus, pas un arrêt : sa copie légère repart.
            if let Err(e) = range {
                let _ = fs::remove_file(&legere);
                refusees.push((dit, dire!("its original could not be stored on this PC ({e})", "son original n'a pas pu être rangé sur ce PC ({e})")));
                continue;
            }
            if let Some(adresse) = adresse {
                let page = origines.iter().find(|(image, _)| image == adresse).map_or(adresse, |(_, page)| page.as_str());
                liens.push((image.clone(), page.to_string()));
            }
            images.push(image);
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&recus);

    if images.is_empty() {
        if neuve {
            let _ = fs::remove_dir_all(&dossier);
        }
        if neuve_sur_le_pc {
            let _ = fs::remove_dir_all(&sur_le_pc);
        }
        fini?;
        return Ok(Import { nom: cle, images, refusees });
    }
    // Des images sont entrées : la fiche les note, même si la suite a cassé.
    match connue {
        None => ecrire_json(&fichier_fiche, &json!({ "plateforme": "images", "titre": titre, "auteur": auteur.unwrap_or("").trim(), "source": source, "ajoute_le": aujourd_hui(), "pourquoi": "" }))?,
        // Une collection a une seule provenance ; dans la fiche d'une vidéo, chaque photo note la sienne.
        Some(mut fiche) if video => {
            let mut photos = fiche.champs.get("photos").and_then(Value::as_object).cloned().unwrap_or_default();
            photos.extend(images.iter().map(|image| (image.clone(), Value::from(source))));
            fiche.champs.insert("photos".into(), Value::Object(photos));
            ecrire_fiche(&lieux.depot, &fiche)?;
        }
        Some(_) => {}
    }
    for (image, lien) in &liens {
        decrire(&lieux.depot, &format!("{cle}/{image}"), Texte { parties: [None, None, None, None, Some(lien)], categories: None, pour: None, relu: None, credit: None })?;
    }
    fini?;
    images.sort();
    Ok(Import { nom: cle, images, refusees })
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::process::Command;

    #[test]
    fn une_image_tenue_par_un_autre_programme_est_refusee_les_autres_entrent() {
        crate::langue::parler(true); // les phrases attendues ici sont les françaises
        let racine = std::env::temp_dir().join(format!("reference-import-{}", std::process::id()));
        let _ = fs::remove_dir_all(&racine);
        let lieux = Lieux { depot: racine.join("depot"), videos: racine.join("videos"), journal: racine.join("journal"), suite: racine.join("suite") };
        let a_trier = lieux.videos.join("_a-trier");
        fs::create_dir_all(lieux.depot.join("references")).unwrap();
        fs::create_dir_all(&a_trier).unwrap();
        for nom in ["libre.png", "tenue.png"] {
            let fabrique = Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "color=red:s=32x20", "-frames:v", "1", "-y"]).arg(a_trier.join(nom)).status();
            if !fabrique.is_ok_and(|fin| fin.success()) {
                return; // pas de ffmpeg sur cette machine
            }
        }

        // Sous Windows, une image ouverte dans une visionneuse ne se laisse pas déplacer.
        let r = entrer(&lieux, &[], Some("Brume"), None, None, &[], |de, vers| {
            if de.ends_with("tenue.png") { Err(io::ErrorKind::PermissionDenied.into()) } else { fs::rename(de, vers) }
        }).unwrap();

        assert_eq!(r.images, ["libre.jpg"]);
        assert_eq!(r.refusees, [("tenue.png".to_string(), "son original n'a pas pu être rangé sur ce PC (permission denied)".to_string())]);
        let noms = |dossier: PathBuf| fs::read_dir(dossier).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(noms(lieux.depot.join("references/brume/images")), ["libre.jpg"], "pas de copie légère sans son original");
        assert_eq!(noms(a_trier), ["tenue.png"], "elle attend toujours dans le dossier à trier");
        let _ = fs::remove_dir_all(&racine);
    }
}
