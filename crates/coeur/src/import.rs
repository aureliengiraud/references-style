//! Des images entrent dans la bibliothèque : des fichiers de ce PC deviennent une collection (un artiste, un thème), ou les
//! photos ajoutées à la fiche d'une vidéo. Une copie légère va dans le dépôt, l'original reste sur le PC.
//! Les fichiers écrits sont ceux de l'outil Node.

use crate::ajout::aujourd_hui;
use crate::decoupe::{ffmpeg, lancer};
use crate::fiches::{MAX_TITRE, court, deplacer};
use crate::images::{SOURCES, est_collection, est_un_plan};
use crate::{Lieux, Rendu, Souci, ecrire_fiche, ecrire_json, references, slug};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Ce que « importer » a fait.
pub struct Import {
    /// La référence qui a reçu les images.
    pub nom: String,
    pub images: Vec<String>,
    /// Ce qui n'est pas entré : le fichier, et pourquoi.
    pub refusees: Vec<(String, String)>,
}

fn panne(e: io::Error) -> Souci {
    Souci::new(format!("Les images n'ont pas pu être rangées : {e}"), "")
}

fn est_une_image(fichier: &Path) -> bool {
    fichier.extension().and_then(|e| e.to_str()).is_some_and(|e| ["jpg", "jpeg", "png", "webp"].contains(&e.to_ascii_lowercase().as_str()))
}

/// Écrit la copie légère d'une image : un JPEG de 720 de haut au plus. Rend pourquoi elle est refusée, si elle l'est.
/// Seul un vrai fichier du PC est confié à ffmpeg : il sait aussi ouvrir des adresses, et ce n'est pas à lui d'aller sur le réseau.
fn alleger(fichier: &Path, legere: &Path) -> Rendu<Option<&'static str>> {
    if !est_une_image(fichier) {
        return Ok(Some("ce n'est pas une image jpg, png ou webp"));
    }
    if !fichier.is_file() {
        return Ok(Some("fichier introuvable"));
    }
    let mut commande = ffmpeg();
    commande.args(["-hide_banner", "-nostats", "-i"]).arg(fichier).args(["-frames:v", "1", "-vf", "scale=-2:'min(720,ih)'", "-q:v", "3", "-y"]).arg(legere);
    if lancer(commande)?.0 && legere.is_file() {
        return Ok(None);
    }
    let _ = fs::remove_file(legere);
    Ok(Some("ffmpeg n'a pas pu la lire"))
}

/// Des images (fichiers ou dossiers ; sans chemin, le dossier « _a-trier » du PC) entrent dans une collection, créée au besoin.
/// Le nom d'une vidéo déjà là : ce sont des photos choisies qui entrent dans sa fiche, à côté de ses images de plan.
pub fn importer(lieux: &Lieux, chemins: &[String], nom: Option<&str>, source: Option<&str>, auteur: Option<&str>) -> Rendu<Import> {
    importer_avec(lieux, chemins, nom, source, auteur, deplacer)
}

/// « importer », avec le geste qui sort une image du dossier à trier donné par celui qui appelle (pour les essais).
fn importer_avec(lieux: &Lieux, chemins: &[String], nom: Option<&str>, source: Option<&str>, auteur: Option<&str>, deplacer: impl Fn(&Path, &Path) -> io::Result<()>) -> Rendu<Import> {
    let titre = court(nom.unwrap_or(""), MAX_TITRE, "nom")?;
    if titre.is_empty() {
        return Err(Souci::new("Il manque le nom de la collection.", "Ajoute --nom \"Jamie Jones\" (un artiste ou un thème)."));
    }
    let source = source.unwrap_or("fichier");
    if !SOURCES.contains(&source) {
        return Err(Souci::new(format!("Provenance inconnue : {source}"), format!("Choisis parmi : {}.", SOURCES.join(", "))));
    }
    let cle = slug(titre);
    let (dossier, sur_le_pc) = (lieux.depot.join("references").join(&cle), lieux.videos.join(&cle));
    let (neuve, neuve_sur_le_pc) = (!dossier.exists(), !sur_le_pc.exists());
    let fichier_fiche = dossier.join("reference.json");
    let connue = references(&lieux.depot)?.into_iter().find(|f| f.nom == cle && fichier_fiche.is_file());
    // Sans lire la fiche, on ne sait pas si c'est une vidéo ou une collection : rien n'entre.
    if connue.as_ref().is_some_and(|f| !f.lisible) {
        return Err(Souci::new(format!("La fiche de {cle} est illisible."), format!("Ouvre references/{cle}/reference.json et répare-la.")));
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

    let (legeres, originaux) = (dossier.join("images"), sur_le_pc.join("originaux"));
    let (mut images, mut refusees) = (Vec::new(), Vec::new());
    let fini = (|| -> Rendu<()> {
        fs::create_dir_all(&legeres).map_err(panne)?;
        fs::create_dir_all(&originaux).map_err(panne)?;
        for fichier in &fichiers {
            let entier = fichier.file_name().unwrap_or_default().to_string_lossy().into_owned();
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
                refusees.push((entier, raison.to_string()));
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
                refusees.push((entier, format!("son original n'a pas pu être rangé sur ce PC ({e})")));
                continue;
            }
            images.push(image);
        }
        Ok(())
    })();

    if images.is_empty() {
        if neuve {
            let _ = fs::remove_dir_all(&dossier);
        }
        if neuve_sur_le_pc {
            let _ = fs::remove_dir_all(&sur_le_pc);
        }
        fini?;
        let raisons: Vec<String> = refusees.iter().map(|(fichier, raison)| format!("{fichier} : {raison}")).collect();
        return Err(Souci::new(
            format!("Aucune image importée{}.", if raisons.is_empty() { String::new() } else { format!(" ({})", raisons.join(" ; ")) }),
            if du_dossier_a_trier { format!("Pose des images (jpg, png, webp) dans {}, puis relance.", a_trier.display()) } else { "Donne des fichiers jpg, png ou webp, ou un dossier qui en contient.".into() },
        ));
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
        let racine = std::env::temp_dir().join(format!("reference-import-{}", std::process::id()));
        let _ = fs::remove_dir_all(&racine);
        let lieux = Lieux { depot: racine.join("depot"), videos: racine.join("videos") };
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
        let r = importer_avec(&lieux, &[], Some("Brume"), None, None, |de, vers| {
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
