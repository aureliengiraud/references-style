//! Le texte d'une vidéo : transcript.md, écrit depuis les sous-titres rapportés avec elle ; sans sous-titres, l'audio est
//! transcrit par Whisper, le filtre de ffmpeg. Le fichier est le même que celui de l'outil Node.

use crate::decoupe::{ffmpeg, lancer, pas_une_collection, video_de};
use crate::images::noms_dans;
use crate::{Fiche, Lieux, Rendu, Souci, dire, lire_json};
use std::path::{Path, PathBuf};
use std::{env, fs};

struct Ligne {
    /// La seconde où elle est dite.
    t: f64,
    texte: String,
}

/// Le début d'un bloc de sous-titres, en secondes : « 00:01:02.250 --> … » (WebVTT) ou « 00:01:02,250 --> … » (SRT).
fn debut_de_bloc(ligne: &str) -> Option<f64> {
    let avant = ligne.split_once("-->")?.0;
    let (hms, fraction) = avant.strip_suffix(char::is_whitespace)?.trim_end().rsplit_once(['.', ','])?;
    let chiffres = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    let parts: Vec<&str> = hms.split(':').collect();
    let (h, m, s) = match parts.as_slice() {
        [m, s] => ("0", *m, *s),
        [h, m, s] => (*h, *m, *s),
        _ => return None,
    };
    if !(chiffres(h) && chiffres(fraction) && m.len() == 2 && chiffres(m) && s.len() == 2 && chiffres(s)) {
        return None;
    }
    Some(h.parse::<f64>().ok()? * 3600.0 + m.parse::<f64>().ok()? * 60.0 + format!("{s}.{fraction}").parse::<f64>().ok()?)
}

/// Sans les balises : tout ce qui tient entre « < » et « > ».
pub(crate) fn sans_balises(ligne: &str) -> String {
    let mut reste = ligne;
    let mut texte = String::new();
    while let Some(debut) = reste.find('<') {
        match reste[debut + 1..].find('>') {
            Some(longueur) if longueur > 0 => {
                texte.push_str(&reste[..debut]);
                reste = &reste[debut + longueur + 2..];
            }
            _ => {
                texte.push_str(&reste[..=debut]);
                reste = &reste[debut + 1..];
            }
        }
    }
    texte + reste
}

/// « &amp; », « &#39; », « &#x2764; » redeviennent leur caractère. Ce qui n'est pas connu reste tel quel.
pub(crate) fn sans_entites(ligne: &str) -> String {
    let mut reste = ligne;
    let mut texte = String::new();
    while let Some(debut) = reste.find('&') {
        texte.push_str(&reste[..debut]);
        reste = &reste[debut..];
        let nom = reste[1..].find(';').map(|fin| &reste[1..=fin]);
        let caractere = nom.and_then(|nom| match nom.to_ascii_lowercase().as_str() {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''), "nbsp" => Some(' '),
            code => {
                let code = code.strip_prefix('#')?;
                let numero = match code.strip_prefix('x') { Some(hexa) => u32::from_str_radix(hexa, 16).ok()?, None => code.parse().ok()? };
                char::from_u32(numero)
            }
        });
        match (caractere, nom) {
            (Some(c), Some(nom)) => {
                texte.push(c);
                reste = &reste[nom.len() + 2..];
            }
            _ => {
                texte.push('&');
                reste = &reste[1..];
            }
        }
    }
    texte + reste
}

/// Des sous-titres (WebVTT ou SRT) deviennent des lignes : sans en-tête ni balises ; une phrase répétée n'est gardée qu'une fois.
fn lignes(sous_titres: &str) -> Vec<Ligne> {
    let brutes: Vec<&str> = sous_titres.trim_start_matches('\u{feff}').lines().map(str::trim).collect();
    let mut lignes: Vec<Ligne> = Vec::new();
    let mut t = 0.0;
    for (rang, ligne) in brutes.iter().enumerate() {
        if let Some(debut) = debut_de_bloc(ligne) {
            t = debut;
            continue;
        }
        let en_tete = ligne.is_empty() || ligne.starts_with("WEBVTT") || ligne.starts_with("Kind:") || ligne.starts_with("Language:");
        // Le numéro d'un bloc SRT.
        let numero = ligne.bytes().all(|c| c.is_ascii_digit()) && brutes.get(rang + 1).is_some_and(|suivante| suivante.contains("-->"));
        if en_tete || numero {
            continue;
        }
        let texte = sans_entites(&sans_balises(ligne)).split_whitespace().collect::<Vec<_>>().join(" ");
        if !texte.is_empty() && lignes.last().is_none_or(|derniere| derniere.texte != texte) {
            lignes.push(Ligne { t, texte });
        }
    }
    lignes
}

/// Le transcript prêt pour Markdown : un paragraphe par minute, la minute en gras devant.
fn par_minute(lignes: &[Ligne]) -> Vec<String> {
    let mut minutes: Vec<(u64, Vec<&str>)> = Vec::new();
    for ligne in lignes {
        let minute = (ligne.t / 60.0) as u64;
        match minutes.iter_mut().find(|(m, _)| *m == minute) {
            Some((_, textes)) => textes.push(&ligne.texte),
            None => minutes.push((minute, vec![&ligne.texte])),
        }
    }
    minutes.iter().map(|(minute, textes)| format!("**{minute}:00** {}", textes.join(" "))).collect()
}

/// Les meilleurs sous-titres rapportés par yt-dlp : ceux de la langue de la vidéo (les autres sont des traductions automatiques),
/// puis ceux d'origine, puis français, puis anglais.
pub(crate) fn sous_titres(dir: &Path) -> Option<PathBuf> {
    let langue = lire_json(&dir.join("video.info.json")).and_then(|i| i["language"].as_str().filter(|l| !l.is_empty()).map(|l| format!("video.{l}")));
    let rang = |f: &str| match () {
        _ if langue.as_ref().is_some_and(|l| f.starts_with(l)) => 0,
        _ if f.contains("-orig") => 1,
        _ if f.starts_with("video.fr") => 2,
        _ if f.starts_with("video.en") => 3,
        _ => 4,
    };
    let mut choix = noms_dans(dir, |f| f.starts_with("video.") && f.ends_with(".vtt") && f.len() > "video..vtt".len());
    choix.sort_by_key(|f| (rang(f), f.len()));
    choix.first().map(|f| dir.join(f))
}

/// Le chemin qui mène d'un dossier à un fichier, avec des « / ». Rien s'ils ne sont pas sur le même disque.
fn relatif(de: &Path, vers: &Path) -> Option<String> {
    let (de, vers) = (fs::canonicalize(de).ok()?, fs::canonicalize(vers).ok()?);
    let (de, vers): (Vec<_>, Vec<_>) = (de.components().collect(), vers.components().collect());
    let communs = de.iter().zip(&vers).take_while(|(a, b)| a == b).count();
    if communs == 0 {
        return None;
    }
    let remonte = std::iter::repeat_n("..".to_string(), de.len() - communs);
    Some(remonte.chain(vers[communs..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned())).collect::<Vec<_>>().join("/"))
}

/// Le dossier « modeles », à côté de celui des vidéos, et le modèle Whisper : celui que désigne WHISPER_MODELE, sinon le
/// premier fichier ggml-*.bin posé dans ce dossier.
pub(crate) fn modele_whisper(lieux: &Lieux) -> (PathBuf, Option<PathBuf>) {
    let modeles = lieux.videos.parent().unwrap_or(&lieux.videos).join("modeles");
    let pose = || noms_dans(&modeles, |f| f.starts_with("ggml-") && f.ends_with(".bin") && f.len() > "ggml-.bin".len()).first().map(|f| modeles.join(f));
    let modele = env::var_os("WHISPER_MODELE").map(PathBuf::from).or_else(pose);
    (modeles, modele)
}

/// Transcrit l'audio avec Whisper, le filtre de ffmpeg (depuis ffmpeg 8, dans la version complète « Gyan.FFmpeg »).
/// Le modèle est un fichier ggml de whisper.cpp posé dans le dossier « modeles », à côté de celui des vidéos. Rend le SRT écrit.
fn ecouter(lieux: &Lieux, nom: &str, dir: &Path) -> Rendu<PathBuf> {
    let (modeles, modele) = modele_whisper(lieux);
    let modele = modele.ok_or_else(|| Souci::new(
        dire!("the video has no subtitles, and there is no Whisper model to transcribe the audio.", "la vidéo n'a pas de sous-titres, et il n'y a pas de modèle Whisper pour transcrire l'audio."),
        dire!("Put a ggml model of whisper.cpp (for example ggml-large-v3-turbo-q5_0.bin, about 550 MB, on https://huggingface.co/ggerganov/whisper.cpp) in {}, then run: transcribe {nom}", "Pose un modèle ggml de whisper.cpp (par exemple ggml-large-v3-turbo-q5_0.bin, environ 550 Mo, sur https://huggingface.co/ggerganov/whisper.cpp) dans {}, puis lance : transcribe {nom}", modeles.display()),
    ))?;
    // Dans un filtre ffmpeg, « : » et « \ » ont un sens : le modèle est donc donné par un chemin relatif au dossier de la vidéo, avec des « / ».
    let chemin = relatif(dir, &modele).filter(|c| !c.contains([':', '\''])).ok_or_else(|| Souci::new(
        dire!("the Whisper model must be on the same disk as the videos, with no apostrophe in its path: {}", "le modèle Whisper doit être sur le même disque que les vidéos, sans apostrophe dans son chemin : {}", modele.display()),
        dire!("Move it to {}.", "Déplace-le dans {}.", modeles.display()),
    ))?;
    let dite = lire_json(&dir.join("video.info.json")).and_then(|i| i["language"].as_str().map(String::from)).unwrap_or_default();
    let langue = dite.get(..2).filter(|l| l.bytes().all(|c| c.is_ascii_lowercase())).unwrap_or("auto");
    dire(&dire!("No subtitles: transcribing the audio (Whisper, {}). This takes a few minutes…", "Pas de sous-titres : je transcris l'audio (Whisper, {}). Compte quelques minutes…", modele.file_name().unwrap_or_default().to_string_lossy()));
    let _ = fs::remove_file(dir.join("video.whisper.srt"));
    let mut commande = ffmpeg();
    commande.current_dir(dir).args(["-hide_banner", "-nostats", "-i", "video.mkv", "-vn", "-af",
        &format!("whisper=model='{chemin}':language={langue}:queue=20:destination='video.whisper.srt':format=srt"), "-f", "null", "-"]);
    let (reussi, journal) = lancer(commande)?;
    if journal.contains("No such filter: 'whisper") || journal.contains("No such filter: whisper") {
        return Err(Souci::new(dire!("this ffmpeg cannot transcribe: Whisper is not in it.", "ce ffmpeg ne sait pas transcrire : Whisper n'est pas dedans."), dire!("Install the full build: winget install Gyan.FFmpeg (version 8 or later), then reopen the terminal.", "Installe la version complète : winget install Gyan.FFmpeg (version 8 ou plus), puis rouvre le terminal.")));
    }
    if journal.contains("does not contain any stream") {
        return Err(Souci::new(dire!("the video has neither subtitles nor sound: there is no sound to transcribe.", "la vidéo n'a ni sous-titres ni son : il n'y a pas de son à transcrire."), dire!("Nothing to do: this reference is worth its images.", "Rien à faire : cette référence vaut pour ses images.")));
    }
    if !reussi {
        let derniere = journal.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(mot!("no message", "aucun message")).trim();
        return Err(Souci::new(dire!("the transcription failed: {derniere}", "la transcription a échoué : {derniere}"), dire!("Check the Whisper model, then run again.", "Vérifie le modèle Whisper, puis relance.")));
    }
    Ok(dir.join("video.whisper.srt"))
}

/// (Ré)écrit transcript.md : depuis les sous-titres de la vidéo s'il y en a, sinon en transcrivant l'audio. Rend le nombre de lignes.
/// Un transcript raté ne remplace pas celui d'avant.
pub fn transcrire(lieux: &Lieux, fiche: &Fiche) -> Rendu<usize> {
    pas_une_collection(fiche)?;
    let dir = lieux.videos.join(&fiche.nom);
    let source = match sous_titres(&dir) {
        Some(source) => source,
        None => {
            video_de(lieux, fiche)?;
            ecouter(lieux, &fiche.nom, &dir)?
        }
    };
    let lignes = lignes(&String::from_utf8_lossy(&fs::read(&source).map_err(|e| illisible(fiche, e))?));
    ecrire_transcript(lieux, fiche, &if lignes.is_empty() { dire!("No speech in this video.", "Aucune parole dans cette vidéo.") } else { par_minute(&lignes).join("\n\n") })?;
    Ok(lignes.len())
}

fn illisible(fiche: &Fiche, e: std::io::Error) -> Souci {
    Souci::new(dire!("The text of {} could not be written: {e}", "Le texte de {} n'a pas pu être écrit : {e}", fiche.nom), "")
}

/// transcript.md : le titre de la vidéo, son lien, puis son texte (ou la phrase qui dit pourquoi il manque).
pub(crate) fn ecrire_transcript(lieux: &Lieux, fiche: &Fiche, texte: &str) -> Rendu<()> {
    let fichier = lieux.depot.join("references").join(&fiche.nom).join("transcript.md");
    // fr: l'en-tête de transcript.md, le même que celui de l'outil Node.
    fs::write(fichier, format!("# Transcript : {}\n\n{}\n\n{texte}\n", fiche.texte("titre"), fiche.texte("url"))).map_err(|e| illisible(fiche, e))
}
