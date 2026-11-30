//! Ce qui est installé sur ce PC et ce qui manque, avec le geste pour l'installer.
use crate::Lieux;
use crate::decoupe::ffmpeg;
use crate::transcript::modele_whisper;
use serde_json::{Value, json};
use std::env;
use std::process::{Command, Stdio};

/// Le programme nommé par cette variable, sinon celui du PC.
fn programme(variable: &str, nom: &str) -> Command {
    Command::new(env::var_os(variable).unwrap_or_else(|| nom.into()))
}

/// Ce que le programme répond à cette question, s'il est là et qu'il réussit ; rien sinon.
fn dit(mut programme: Command, question: &[&str]) -> Option<String> {
    let r = programme.args(question).stdin(Stdio::null()).output().ok().filter(|r| r.status.success())?;
    let reponse = format!("{}{}", String::from_utf8_lossy(&r.stdout), String::from_utf8_lossy(&r.stderr)).trim().to_string();
    (!reponse.is_empty()).then_some(reponse)
}

/// Six lignes, toujours dans cet ordre. Les trois premières sont ce qu'il faut pour ajouter une vidéo ; les trois dernières
/// ne servent qu'aux vidéos sans sous-titres et aux tableaux Pinterest. « pret » : rien de nécessaire ne manque.
pub fn etat(lieux: &Lieux) -> Value {
    let version = |variable, nom| dit(programme(variable, nom), &["--version"]);
    let (modeles, modele) = modele_whisper(lieux);
    // ponytail: les programmes sont interrogés l'un après l'autre (une à deux secondes en tout) ; en parallèle si un écran l'affiche à chaque ouverture.
    let lignes = [
        (dire!("yt-dlp (fetch the video)", "yt-dlp (récupérer la vidéo)"), version("YT_DLP", "yt-dlp"), "winget install yt-dlp.yt-dlp".to_string(), false),
        (dire!("Deno (required by YouTube)", "Deno (demandé par YouTube)"), version("DENO", "deno"), "winget install DenoLand.Deno".into(), false),
        (dire!("ffmpeg (cut the frames)", "ffmpeg (découper les images)"), dit(ffmpeg(), &["-version"]), "winget install Gyan.FFmpeg".into(), false),
        (
            dire!("Whisper in ffmpeg (transcribe without subtitles)", "Whisper dans ffmpeg (transcrire sans sous-titres)"),
            dit(ffmpeg(), &["-hide_banner", "-filters"]).filter(|filtres| filtres.contains(" whisper ")).map(|_| dire!("present", "présent")),
            dire!("winget install Gyan.FFmpeg (full build, 8 or later)", "winget install Gyan.FFmpeg (version complète, 8 ou plus)"),
            true,
        ),
        (
            dire!("Whisper model", "Modèle Whisper"),
            modele.filter(|m| m.exists()).map(|m| m.display().to_string()),
            dire!("put a ggml-*.bin file from whisper.cpp in {}", "poser un fichier ggml-*.bin de whisper.cpp dans {}", modeles.display()),
            true,
        ),
        (dire!("gallery-dl (read a linked Pinterest board)", "gallery-dl (lire un tableau Pinterest lié)"), version("GALLERY_DL", "gallery-dl"), "winget install mikf.gallery-dl".into(), true),
    ];
    let pret = lignes.iter().all(|(_, trouve, _, facultatif)| trouve.is_some() || *facultatif);
    let lignes: Vec<Value> = lignes.into_iter().map(|(quoi, trouve, geste, facultatif)| json!({
        "quoi": quoi, "ok": trouve.is_some(), "detail": trouve.as_deref().and_then(|t| t.lines().next()).map_or_else(|| dire!("missing", "manque"), String::from), "geste": geste, "facultatif": facultatif,
    })).collect();
    json!({ "pret": pret, "lignes": lignes })
}
