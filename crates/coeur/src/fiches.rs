//! Ce qu'on change sur la fiche d'une référence : son titre, ce qu'il aime dans ce style.

use crate::categories::suivre_miniatures;
use crate::images::{est_collection, est_un_plan, noms_dans};
use crate::{Fiche, Lieux, Rendu, Souci, ecrire_fiche, ecrire_json, lire_json, references, slug};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;
use std::{fs, io, thread};

pub(crate) const MAX_TITRE: usize = 200;
pub(crate) const MAX_POURQUOI: usize = 2000;
/// Les images d'une vidéo gardées dans le dépôt : dix au plus.
pub(crate) const MAX_IMAGES: usize = 10;

/// Ce que « fiche » change, si c'est demandé.
pub struct Changement<'a> {
    pub titre: Option<&'a str>,
    pub pourquoi: Option<&'a str>,
    /// Les images de la vidéo à garder dans le dépôt : exactement celles-ci.
    pub images: Option<Vec<String>>,
}

/// Un texte sans ses blancs du bord, refusé s'il est trop long : rien n'est coupé en silence.
pub(crate) fn court<'a>(texte: &'a str, max: usize, quoi: &str) -> Rendu<&'a str> {
    let texte = texte.trim();
    let longueur = texte.chars().count();
    if longueur > max {
        // Ce qui est trop long : un titre, un nom ou un texte.
        let nom = match quoi { "titre" => "title", "nom" => "name", _ => "text" };
        return Err(Souci::new(dire!("This {nom} is {longueur} characters long: {max} at most.", "Ce {quoi} fait {longueur} caractères : c'est {max} au plus."), dire!("Shorten it.", "Raccourcis-le.")));
    }
    Ok(texte)
}

/// Renomme un dossier. Sous Windows, l'antivirus ou un lecteur tient parfois un fichier une seconde : on réessaie avant d'abandonner.
pub(crate) fn deplacer(de: &Path, vers: &Path) -> io::Result<()> {
    patiemment(10, Duration::from_millis(300), || fs::rename(de, vers))
}

pub(crate) fn patiemment(essais: u32, attente: Duration, mut geste: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    for essai in 1.. {
        match geste() {
            Err(e) if essai < essais && matches!(e.kind(), io::ErrorKind::PermissionDenied | io::ErrorKind::ResourceBusy) => thread::sleep(attente),
            fini => return fini,
        }
    }
    unreachable!("la boucle rend toujours")
}

/// Les groupes qui citent les images d'une référence suivent son nouveau nom. Un groupe qui ne la cite pas n'est pas réécrit.
fn suivre_groupes(depot: &Path, ancien: &str, nouveau: &str) -> Rendu<()> {
    let dir = depot.join("groupes");
    for fichier in noms_dans(&dir, |f| f.ends_with(".json")) {
        let Some(mut groupe) = lire_json(&dir.join(&fichier)) else { continue };
        let Some(images) = groupe.get_mut("images").and_then(Value::as_array_mut) else { continue };
        let mut change = false;
        for image in images {
            if let Some(reste) = image.as_str().and_then(|i| i.strip_prefix(ancien)).filter(|r| r.starts_with('/')) {
                *image = format!("{nouveau}{reste}").into();
                change = true;
            }
        }
        if change {
            ecrire_json(&dir.join(&fichier), &groupe)?;
        }
    }
    Ok(())
}

/// Les planches qui reproduisent le style d'une référence suivent son nouveau nom. Une planche qui ne la cite pas n'est pas réécrite.
fn suivre_styles(depot: &Path, ancien: &str, nouveau: &str) -> Rendu<()> {
    for mut planche in references(depot)? {
        let Some(styles) = planche.champs.get_mut("styles").and_then(Value::as_array_mut) else { continue };
        let Some(cite) = styles.iter_mut().find(|style| *style == ancien) else { continue };
        *cite = nouveau.into();
        ecrire_fiche(depot, &planche)?;
    }
    Ok(())
}

/// La fiche de style d'une référence, si elle est écrite. Celle que l'ajout pose n'est que le modèle, à son titre près : elle ne dit rien.
pub(crate) fn style_ecrit(depot: &Path, nom: &str) -> String {
    let references = depot.join("references");
    let Ok(style) = fs::read_to_string(references.join(nom).join("style.md")) else { return String::new() };
    // Sans la première ligne (le titre), ni les fins de ligne de Windows.
    let corps = |texte: &str| texte.replace('\r', "").split_once('\n').map_or(String::new(), |(_, suite)| suite.trim().to_string());
    match fs::read_to_string(references.join("_modele").join("style.md")) {
        Ok(modele) if corps(&modele) == corps(&style) => String::new(),
        _ => style,
    }
}

/// Les images gardées d'une vidéo deviennent exactement celles-ci, copiées depuis les images découpées du PC.
/// Seules les images de la vidéo quittent le dépôt : une photo ajoutée ou un fichier déposé à la main reste.
pub(crate) fn garder(lieux: &Lieux, nom: &str, images: &[String]) -> Rendu<()> {
    let (gardees, plans) = (lieux.depot.join("references").join(nom).join("images"), lieux.videos.join(nom).join("plans"));
    let panne = |e: io::Error| Souci::new(dire!("The images of {nom} could not be filed: {e}", "Les images de {nom} n'ont pas pu être rangées : {e}"), "");
    fs::create_dir_all(&gardees).map_err(panne)?;
    // Copier d'abord : si une copie échoue, rien n'a encore été retiré.
    for image in images {
        fs::copy(plans.join(image), gardees.join(image)).map_err(panne)?;
    }
    for ancienne in noms_dans(&gardees, est_un_plan).iter().filter(|a| !images.contains(a)) {
        fs::remove_file(gardees.join(ancienne)).map_err(panne)?;
    }
    crate::decoupe::faire_apercu(lieux, nom, images);
    Ok(())
}

/// Change le titre d'une référence, ce qu'il aime dans ce style, ses images gardées. Tout est vérifié avant la première écriture.
/// Un nouveau titre renomme son dossier, dans le dépôt comme sur le PC ; les groupes et les miniatures qui citent ses images suivent.
/// Le tout premier titre reste noté dans la fiche (titre_origine). Rend la fiche telle qu'elle est maintenant.
pub(crate) fn regler_fiche(lieux: &Lieux, fiche: Fiche, changement: Changement) -> Rendu<Fiche> {
    regler_avec(lieux, fiche, changement, deplacer)
}

/// Le même travail, avec le geste qui renomme un dossier donné du dehors : un essai peut le faire refuser.
fn regler_avec(lieux: &Lieux, mut fiche: Fiche, changement: Changement, deplacer: impl Fn(&Path, &Path) -> io::Result<()>) -> Rendu<Fiche> {
    let pourquoi = changement.pourquoi.map(|p| court(p, MAX_POURQUOI, "texte")).transpose()?;
    let titre = changement.titre.map(|t| court(t, MAX_TITRE, "titre")).transpose()?;
    if let Some(images) = &changement.images {
        if est_collection(&fiche) {
            return Err(Souci::new(dire!("{} is a collection of images: it has no cut frames to choose from.", "{} est une collection d'images : elle n'a pas d'images découpées à choisir.", fiche.dite()), ""));
        }
        if images.len() > MAX_IMAGES {
            return Err(Souci::new(dire!("{} images chosen: {MAX_IMAGES} at most per reference.", "{} images choisies : c'est {MAX_IMAGES} au plus par référence.", images.len()), dire!("Untick a few.", "Décoches-en quelques-unes.")));
        }
        let plans = lieux.videos.join(&fiche.nom).join("plans");
        if let Some(inconnue) = images.iter().find(|i| !est_un_plan(i) || !plans.join(i).is_file()) {
            return Err(Souci::new(dire!("Unknown image: {inconnue}", "Image inconnue : {inconnue}"), dire!("Choose among the cut frames.", "Choisis parmi les images découpées.")));
        }
    }
    if let Some(titre) = titre {
        if titre.is_empty() {
            return Err(Souci::new(dire!("The new title is missing.", "Il manque le nouveau titre."), dire!("For example: reference show vox-cartes --title \"Vox · animated maps\".", "Par exemple : reference show vox-cartes --title \"Vox · cartes animées\".")));
        }
        let (ancien, nouveau) = (fiche.nom.clone(), slug(titre));
        if nouveau != ancien {
            let depot = lieux.depot.join("references");
            if depot.join(&nouveau).exists() || lieux.videos.join(&nouveau).exists() {
                return Err(Souci::new(dire!("The name {nouveau} is already taken.", "Le nom {nouveau} est déjà pris."), dire!("Give another title.", "Donne un autre titre.")));
            }
            let occupe = |e: io::Error| Souci::new(
                dire!("The folder of {ancien} is busy: it could not be renamed ({e}).", "Le dossier de {ancien} est occupé : il n'a pas pu être renommé ({e})."),
                dire!("Close the video or the window using it, then try again.", "Ferme la vidéo ou la fenêtre qui s'en sert, puis recommence."),
            );
            // Le dossier du PC d'abord : c'est lui qu'un lecteur peut tenir. S'il refuse, rien n'a bougé ; si le dépôt refuse ensuite, il revient.
            let sur_le_pc = lieux.videos.join(&ancien).exists();
            if sur_le_pc {
                deplacer(&lieux.videos.join(&ancien), &lieux.videos.join(&nouveau)).map_err(occupe)?;
            }
            if let Err(e) = deplacer(&depot.join(&ancien), &depot.join(&nouveau)) {
                if sur_le_pc {
                    let _ = deplacer(&lieux.videos.join(&nouveau), &lieux.videos.join(&ancien));
                }
                return Err(occupe(e));
            }
            fiche.nom = nouveau;
            suivre_groupes(&lieux.depot, &ancien, &fiche.nom)?;
            suivre_miniatures(&lieux.depot, &ancien, &fiche.nom)?;
            suivre_styles(&lieux.depot, &ancien, &fiche.nom)?;
        }
        let origine = ["titre_origine", "titre"].iter().find_map(|c| fiche.champs.get(*c).filter(|v| !v.is_null()).cloned()).unwrap_or(ancien.into());
        fiche.champs.insert("titre".into(), titre.into());
        fiche.champs.insert("titre_origine".into(), origine);
    }
    if let Some(pourquoi) = pourquoi {
        fiche.champs.insert("pourquoi".into(), pourquoi.into());
    }
    if titre.is_some() || pourquoi.is_some() {
        ecrire_fiche(&lieux.depot, &fiche)?;
    }
    if let Some(images) = &changement.images {
        garder(lieux, &fiche.nom, images)?;
    }
    Ok(fiche)
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::reference_nommee;
    use std::io::ErrorKind;

    fn tenu(fois: u32, panne: ErrorKind) -> (u32, io::Result<()>) {
        let mut appels = 0;
        let rendu = patiemment(10, Duration::ZERO, || {
            appels += 1;
            if appels <= fois { Err(panne.into()) } else { Ok(()) }
        });
        (appels, rendu)
    }

    #[test]
    fn un_dossier_tenu_un_instant_est_reessaye() {
        let (appels, rendu) = tenu(2, ErrorKind::PermissionDenied);

        assert!(rendu.is_ok());
        assert_eq!(appels, 3);
        assert!(tenu(1, ErrorKind::ResourceBusy).1.is_ok());
    }

    #[test]
    fn un_dossier_toujours_tenu_finit_par_etre_refuse() {
        let (appels, rendu) = tenu(u32::MAX, ErrorKind::PermissionDenied);

        assert_eq!(rendu.unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert_eq!(appels, 10);
    }

    #[test]
    fn une_autre_panne_n_est_pas_reessayee() {
        let (appels, rendu) = tenu(1, ErrorKind::NotFound);

        assert_eq!(rendu.unwrap_err().kind(), ErrorKind::NotFound);
        assert_eq!(appels, 1);
    }

    #[test]
    fn si_le_depot_refuse_le_dossier_du_pc_revient() {
        crate::langue::parler(true); // les phrases attendues ici sont les françaises
        let racine = std::env::temp_dir().join(format!("reference-fiches-{}", std::process::id()));
        let _ = fs::remove_dir_all(&racine);
        let lieux = Lieux { depot: racine.join("depot"), videos: racine.join("videos"), journal: racine.join("journal"), suite: racine.join("suite") };
        let fichier = lieux.depot.join("references/une-balade/reference.json");
        fs::create_dir_all(fichier.parent().unwrap()).unwrap();
        fs::write(&fichier, r#"{ "plateforme": "youtube", "titre": "Une balade" }"#).unwrap();
        fs::create_dir_all(lieux.videos.join("une-balade")).unwrap();
        fs::write(lieux.videos.join("une-balade/video.mkv"), "vidéo").unwrap();
        let fiche = reference_nommee(&lieux.depot, "une-balade").unwrap();

        // Le dossier du PC se laisse renommer, celui du dépôt est tenu par un autre programme.
        let rendu = regler_avec(&lieux, fiche, Changement { titre: Some("Le canal"), pourquoi: None, images: None }, |de, vers| {
            if de.starts_with(&lieux.depot) { Err(ErrorKind::PermissionDenied.into()) } else { fs::rename(de, vers) }
        });

        let souci = rendu.err().expect("le renommage devait être refusé");
        assert_eq!(souci.message, "Le dossier de une-balade est occupé : il n'a pas pu être renommé (permission denied).");
        assert_eq!(souci.geste, "Ferme la vidéo ou la fenêtre qui s'en sert, puis recommence.");
        assert!(lieux.videos.join("une-balade/video.mkv").is_file(), "le dossier du PC est revenu à son nom");
        assert!(!lieux.videos.join("le-canal").exists());
        assert_eq!(fs::read_to_string(&fichier).unwrap(), r#"{ "plateforme": "youtube", "titre": "Une balade" }"#);
        let _ = fs::remove_dir_all(&racine);
    }
}
