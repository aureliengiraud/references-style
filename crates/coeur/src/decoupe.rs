//! Les images d'une vidéo, prises par ffmpeg sur le PC : le découpage plan par plan, et la capture d'une seconde précise.

use crate::fiches::{MAX_IMAGES, garder};
use crate::images::est_collection;
use crate::{Fiche, Lieux, Rendu, Souci};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, io};

/// Ce que « decouper » a fait : le nombre d'images découpées sur le PC, et celles gardées dans le dépôt.
pub struct Decoupage {
    pub decoupees: usize,
    pub images: Vec<String>,
}

/// ffmpeg, par le nom donné dans FFMPEG, sinon celui du PC.
pub(crate) fn ffmpeg() -> Command {
    // ponytail: lancé depuis une appli sans console, Windows ouvrirait une fenêtre noire ; ajouter CREATE_NO_WINDOW ce jour-là.
    Command::new(env::var_os("FFMPEG").unwrap_or_else(|| "ffmpeg".into()))
}

/// Lance le programme sans passer par un shell (aucun argument n'est réinterprété). Rend s'il a réussi, et tout ce qu'il a écrit.
pub(crate) fn lancer(mut commande: Command) -> Rendu<(bool, String)> {
    let programme = commande.get_program().to_string_lossy().into_owned();
    let r = commande.output().map_err(|_| Souci::new(dire!("ffmpeg not found ({programme}).", "ffmpeg introuvable ({programme})."), dire!("Install it: winget install Gyan.FFmpeg, then reopen the terminal.", "Installe-le : winget install Gyan.FFmpeg, puis rouvre le terminal.")))?;
    Ok((r.status.success(), format!("{}{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr))))
}

fn panne(nom: &str) -> impl Fn(io::Error) -> Souci + '_ {
    move |e| Souci::new(dire!("The images of {nom} could not be stored on this PC: {e}", "Les images de {nom} n'ont pas pu être rangées sur ce PC : {e}"), "")
}

/// Une collection d'images n'a pas de vidéo : rien à découper, rien à transcrire.
pub(crate) fn pas_une_collection(fiche: &Fiche) -> Rendu<()> {
    if est_collection(fiche) {
        return Err(Souci::new(dire!("{} is an image collection: it has no video.", "{} est une collection d'images : elle n'a pas de vidéo.", fiche.dite()), ""));
    }
    Ok(())
}

/// La vidéo d'une référence sur ce PC. Une collection n'en a pas ; une vidéo pas encore téléchargée ici non plus.
pub(crate) fn video_de(lieux: &Lieux, fiche: &Fiche) -> Rendu<PathBuf> {
    pas_une_collection(fiche)?;
    let video = lieux.videos.join(&fiche.nom).join("video.mkv");
    if !video.is_file() {
        return Err(Souci::new(dire!("The video of {} is not on this PC.", "La vidéo de {} n'est pas sur ce PC.", fiche.nom), dire!("Bring it here first: the “add” command, with its link.", "Fais-la d'abord venir ici : commande « add », avec son lien.")));
    }
    Ok(video)
}

/// Le nom d'une image dit où elle est dans la vidéo : 62 min 05 s donne 062m05s.jpg.
fn nom_d_image(seconde: f64) -> String {
    let s = seconde as u64;
    format!("{:03}m{:02}s.jpg", s / 60, s % 60)
}

/// Les secondes des images sorties, lues dans le journal de ffmpeg (filtre showinfo).
pub(crate) fn temps_des_plans(journal: &str) -> Vec<f64> {
    journal.lines().filter_map(|ligne| {
        let apres = ligne.split_once("showinfo")?.1.split_once("pts_time:")?.1;
        apres.split(|c: char| !(c.is_ascii_digit() || c == '.')).next()?.parse().ok()
    }).collect()
}

/// Au plus max éléments, pris à intervalles réguliers, le premier et le dernier compris.
pub(crate) fn repartir<T: Clone>(liste: &[T], max: usize) -> Vec<T> {
    if liste.len() <= max {
        return liste.to_vec();
    }
    (0..max).map(|i| liste[((i * (liste.len() - 1)) as f64 / (max - 1) as f64).round() as usize].clone()).collect()
}

/// Découpe la vidéo en images dans ce dossier : la première image, puis une à chaque changement de plan, et au moins une
/// toutes les 30 secondes quand le plan ne change pas. Jamais deux images dans la même seconde. Rend leurs noms, dans l'ordre.
fn decouper_dans(video: &Path, dossier: &Path, seuil: f64, nom: &str) -> Rendu<Vec<String>> {
    let choix = format!("eq(n,0)+gt(scene,{seuil})*gte(t-prev_selected_t,1)+gte(t-prev_selected_t,30)");
    let mut commande = ffmpeg();
    commande.args(["-hide_banner", "-nostats", "-i"]).arg(video)
        .args(["-an", "-vf", &format!("select='{choix}',showinfo,scale=-2:'min(720,ih)'"), "-fps_mode", "vfr", "-q:v", "3"]).arg(dossier.join("plan-%05d.jpg"));
    let (reussi, journal) = lancer(commande)?;
    let temps = temps_des_plans(&journal);
    if !reussi || temps.is_empty() {
        let derniere = journal.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(mot!("no message", "aucun message")).trim();
        return Err(Souci::new(dire!("ffmpeg could not cut the video of {nom}: {derniere}", "ffmpeg n'a pas pu découper la vidéo de {nom} : {derniere}"), dire!("Check that the video plays, then run again.", "Vérifie que la vidéo se lit, puis relance.")));
    }
    // ponytail: l'image est la première du plan, parfois en plein fondu ; viser le milieu du plan si ça gêne.
    let mut noms = Vec::new();
    for (rang, t) in temps.iter().enumerate() {
        let image = nom_d_image(*t);
        fs::rename(dossier.join(format!("plan-{:05}.jpg", rang + 1)), dossier.join(&image)).map_err(panne(nom))?;
        noms.push(image);
    }
    noms.dedup();
    Ok(noms)
}

/// (Re)découpe la vidéo d'une référence en images sur le PC, puis en garde dix au plus, réparties, dans le dépôt.
/// Le découpage se fait à côté des images d'avant : s'il rate, elles sont toujours là.
pub fn decouper(lieux: &Lieux, fiche: &Fiche, seuil: Option<f64>) -> Rendu<Decoupage> {
    let seuil = seuil.unwrap_or(0.3);
    // Le seuil entre dans une expression de ffmpeg : un nombre au-dessus de zéro, rien d'autre.
    if !(seuil.is_finite() && seuil > 0.0) {
        return Err(Souci::new(dire!("Threshold refused: {seuil}", "Seuil refusé : {seuil}"), dire!("Give a number between 0.05 and 1; 0.3 suits most videos.", "Donne un nombre entre 0.05 et 1 ; 0.3 convient à la plupart des vidéos.")));
    }
    let video = video_de(lieux, fiche)?;
    let dossier = lieux.videos.join(&fiche.nom);
    let (plans, travail) = (dossier.join("plans"), dossier.join("plans-en-cours"));
    let _ = fs::remove_dir_all(&travail);
    fs::create_dir_all(&travail).map_err(panne(&fiche.nom))?;
    let noms = match decouper_dans(&video, &travail, seuil, &fiche.nom) {
        Ok(noms) => noms,
        Err(souci) => {
            let _ = fs::remove_dir_all(&travail);
            return Err(souci);
        }
    };
    let _ = fs::remove_dir_all(&plans);
    fs::rename(&travail, &plans).map_err(panne(&fiche.nom))?;
    let images = repartir(&noms, MAX_IMAGES);
    garder(lieux, &fiche.nom, &images)?;
    Ok(Decoupage { decoupees: noms.len(), images })
}

/// L'aperçu d'une vidéo : ses images gardées côte à côte en une seule image (apercu.jpg, dans le dépôt), cinq par ligne,
/// 320 de haut. On voit la vidéo d'un coup d'œil, et une IA la lit en une image au lieu de dix. Sans image gardée, pas d'aperçu.
/// Un aperçu raté n'arrête rien : les images gardées sont là, il le dit et l'ancien aperçu part.
pub(crate) fn faire_apercu(lieux: &Lieux, nom: &str, images: &[String]) {
    let (gardees, apercu) = (lieux.depot.join("references").join(nom).join("images"), lieux.depot.join("references").join(nom).join("apercu.jpg"));
    let _ = fs::remove_file(&apercu);
    if images.is_empty() {
        return;
    }
    let (colonnes, n) = (images.len().min(5), images.len());
    let mut commande = ffmpeg();
    commande.args(["-hide_banner", "-nostats", "-v", "error"]);
    for image in images {
        commande.arg("-i").arg(gardees.join(image));
    }
    // Chaque image à la même hauteur, puis bout à bout, puis rangées en grille ; les cases vides restent noires.
    let mises: String = (0..n).map(|i| format!("[{i}:v]scale=-2:320,setsar=1[v{i}];")).collect();
    let suite: String = (0..n).map(|i| format!("[v{i}]")).collect();
    let filtre = format!("{mises}{suite}concat=n={n}:v=1:a=0,tile={colonnes}x{}", n.div_ceil(colonnes));
    commande.args(["-filter_complex", &filtre, "-frames:v", "1", "-q:v", "4", "-y"]).arg(&apercu);
    if !matches!(lancer(commande), Ok((true, _))) {
        let _ = fs::remove_file(&apercu);
        crate::dire(&dire!("The overview of {nom} could not be made: its kept images are there.", "L'aperçu de {nom} n'a pas pu être fait : ses images gardées sont là."));
    }
}

/// Ajoute aux images découpées celle d'une seconde précise de la vidéo. Elle attend sur le PC : « fiche --images » la garde.
pub fn capturer(lieux: &Lieux, fiche: &Fiche, seconde: Option<f64>) -> Rendu<String> {
    let t = seconde.ok_or_else(|| Souci::new(dire!("The second to capture is missing.", "Il manque la seconde à capturer."), dire!("For example: reference capture une-balade --second 134.5.", "Par exemple : reference capture une-balade --second 134.5.")))?;
    if !(t.is_finite() && t >= 0.0) {
        return Err(Souci::new(dire!("Second refused: {t}", "Seconde refusée : {t}"), dire!("Give a number of seconds, zero or more.", "Donne un nombre de secondes, zéro ou plus.")));
    }
    let video = video_de(lieux, fiche)?;
    let plans = lieux.videos.join(&fiche.nom).join("plans");
    fs::create_dir_all(&plans).map_err(panne(&fiche.nom))?;
    // L'image s'écrit à côté : une capture ratée n'abîme pas l'image déjà prise à cette seconde.
    let (image, provisoire) = (nom_d_image(t), plans.join("capture-en-cours.jpg"));
    let mut commande = ffmpeg();
    commande.args(["-hide_banner", "-nostats", "-ss", &t.to_string(), "-i"]).arg(&video)
        .args(["-frames:v", "1", "-vf", "scale=-2:'min(720,ih)'", "-q:v", "3", "-y"]).arg(&provisoire);
    let lance = lancer(commande);
    let prise = matches!(lance, Ok((true, _))) && fs::metadata(&provisoire).is_ok_and(|f| f.len() > 0);
    if !prise {
        let _ = fs::remove_file(&provisoire);
        lance?;
        return Err(Souci::new(dire!("No image at second {t}: the video is shorter, or does not play.", "Aucune image à la seconde {t} : la vidéo est plus courte, ou ne se lit pas."), dire!("Choose a second inside the video.", "Choisis une seconde dans la vidéo.")));
    }
    fs::rename(&provisoire, plans.join(&image)).map_err(panne(&fiche.nom))?;
    Ok(image)
}
