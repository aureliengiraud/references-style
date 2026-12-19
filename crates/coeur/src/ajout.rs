//! Un lien devient une référence : la vidéo vient sur ce PC avec yt-dlp ; sa fiche, son texte et dix images au plus
//! vont dans le dépôt. Les fichiers écrits sont ceux de l'outil Node.

use crate::api::texte_pret;
use crate::decoupe::{decouper, ffmpeg, lancer};
use crate::fiches::{MAX_POURQUOI, court, deplacer};
use crate::transcript::{ecrire_transcript, sous_titres, transcrire};
use crate::{Fiche, Lieux, Rendu, Souci, dire, ecrire_fiche, lire_json, references, slug};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs, io, process, thread};

const YOUTUBE: [&str; 4] = ["youtu.be", "youtube.com", "www.youtube.com", "m.youtube.com"];
const INSTAGRAM: [&str; 2] = ["instagram.com", "www.instagram.com"];

/// Ce qu'on demande en plus du lien.
pub struct Demande<'a> {
    /// Le nom de la référence ; sans lui, c'est le titre de la vidéo qui le donne.
    pub nom: Option<&'a str>,
    pub pourquoi: Option<&'a str>,
    pub serie: Option<&'a str>,
    /// La fiche et le texte seulement, sans la vidéo ni ses images.
    pub textes: bool,
}

/// Ce que « ajouter » a fait.
pub struct Ajout {
    pub nom: String,
    pub titre: String,
    /// La vidéo est sur ce PC.
    pub video: bool,
    /// Les lignes du texte écrit ; rien quand un texte déjà là a été gardé.
    pub lignes: Option<usize>,
    pub decoupees: usize,
    pub images: Vec<String>,
}

/// Un lien https découpé à la main : le site, le chemin, la question. Le site est tout ce qui suit « https:// » jusqu'au
/// premier « / », « ? » ou « # » : avec un identifiant, une porte, une majuscule ou une barre à l'envers, il ne ressemble
/// à aucun site permis. yt-dlp ne peut donc pas lire dans le lien un autre site que celui vérifié ici.
pub(crate) fn decoupe(lien: &str) -> Option<(&str, &str, &str)> {
    let reste = lien.strip_prefix("https://")?;
    let (site, suite) = reste.split_at(reste.find(['/', '?', '#']).unwrap_or(reste.len()));
    let suite = suite.split('#').next().unwrap_or_default();
    let (chemin, question) = suite.split_once('?').unwrap_or((suite, ""));
    Some((site, chemin, question))
}

/// « youtube » ou « instagram » pour un lien https vers l'un des deux ; tout le reste est refusé.
pub(crate) fn plateforme(lien: &str) -> Rendu<&'static str> {
    let site = if lien.contains(|c: char| c.is_whitespace() || c.is_control()) { None } else { decoupe(lien).map(|(site, ..)| site) };
    match site {
        Some(site) if YOUTUBE.contains(&site) => Ok("youtube"),
        Some(site) if INSTAGRAM.contains(&site) => Ok("instagram"),
        _ => Err(Souci::new(dire!("Link refused: {lien}", "Lien refusé : {lien}"), mot!("Give a single https link to a YouTube video (youtube.com, youtu.be) or an Instagram one (instagram.com).", "Donne un seul lien https vers une vidéo YouTube (youtube.com, youtu.be) ou Instagram (instagram.com)."))),
    }
}

/// L'identifiant d'une vidéo YouTube, quelle que soit la forme de son lien ; rien pour un autre lien.
fn id_youtube(lien: &str) -> Option<&str> {
    let (site, chemin, question) = decoupe(lien)?;
    if !YOUTUBE.contains(&site) {
        return None;
    }
    let id = if site == "youtu.be" {
        chemin.strip_prefix('/')?.split('/').next()?
    } else if let Some(v) = question.split('&').find_map(|p| p.strip_prefix("v=")) {
        v
    } else {
        ["/shorts/", "/embed/", "/live/"].iter().find_map(|debut| chemin.strip_prefix(debut))?.split('/').next()?
    };
    (!id.is_empty()).then_some(id)
}

/// L'identifiant d'un reel ou d'une publication Instagram, quelle que soit la forme de son lien : /reel/abc/, /reels/abc/,
/// /p/abc/, /tv/abc/, avec ou sans le nom du compte devant. Rien pour un autre lien.
fn id_instagram(lien: &str) -> Option<&str> {
    let (site, chemin, _) = decoupe(lien)?;
    if !INSTAGRAM.contains(&site) {
        return None;
    }
    let morceaux: Vec<&str> = chemin.split('/').skip(1).take(3).collect();
    let plein = |i: usize| morceaux.get(i).copied().filter(|m| !m.is_empty());
    let sorte = |i: usize| plein(i).is_some_and(|m| ["reel", "reels", "p", "tv"].contains(&m));
    if plein(0).is_some() && sorte(1) && plein(2).is_some() { plein(2) } else if sorte(0) { plein(1) } else { None }
}

/// La même vidéo, même par deux liens de formes différentes : même plateforme, même identifiant.
pub(crate) fn meme_video(a: &str, b: &str) -> bool {
    let id = |lien| id_youtube(lien).map(|id| ("youtube", id)).or_else(|| id_instagram(lien).map(|id| ("instagram", id)));
    a == b || id(a).is_some_and(|de_a| id(b) == Some(de_a))
}

fn deja_la(nom: &str) -> Souci {
    Souci::new(dire!("Already in the library: {nom}", "Déjà dans la bibliothèque : {nom}"), mot!("To redo its images: the “cut” command.", "Pour refaire ses images : la commande « cut »."))
}

/// La ligne de commande de yt-dlp : une seule vidéo, en MKV, ses sous-titres et sa fiche ; la configuration du PC est ignorée.
/// « textes » : sans la vidéo.
fn arguments_yt_dlp(lien: &str, dir: &Path, textes: bool) -> Vec<String> {
    // Dans le nom de fichier donné à yt-dlp, « % » annonce un champ : celui d'un dossier est doublé pour rester un « % ».
    let modele = format!("{}/video.%(ext)s", dir.display().to_string().replace('%', "%%"));
    let mut args = vec!["--ignore-config", "--no-playlist", "--no-progress"];
    if textes {
        args.push("--skip-download");
    }
    args.extend([
        "--ignore-errors", // des sous-titres refusés ne font pas perdre la vidéo ; la réussite se juge au fichier
        "-S", "res:1080", "--merge-output-format", "mkv", "--remux-video", "mkv",
        "--write-subs", "--write-auto-subs", "--sub-langs", "fr.*,en.*", "--sub-format", "vtt",
        "--write-info-json", "-o", &modele,
        "--", lien, // après « -- », yt-dlp ne lit plus d'option : un lien ne peut pas en glisser une
    ]);
    args.into_iter().map(String::from).collect()
}

/// Lit ce qu'un programme écrit, ligne par ligne, et dit en passant ce qui compte : ses avertissements et où il en est.
fn suivre(flux: impl Read) -> Vec<String> {
    let mut lignes = Vec::new();
    // Des octets, pas du texte : un titre écrit par yt-dlp n'est pas toujours de l'UTF-8.
    for brute in BufReader::new(flux).split(b'\n').map_while(Result::ok) {
        let ligne = String::from_utf8_lossy(&brute).trim().to_string();
        if ["WARNING", "ERROR", "[download]", "[Merger]", "[VideoRemuxer]"].iter().any(|debut| ligne.starts_with(debut)) {
            dire(&ligne);
        }
        if !ligne.is_empty() {
            lignes.push(ligne);
        }
    }
    lignes
}

/// Lance yt-dlp sans passer par un shell (aucun argument n'est réinterprété). Rend son code et ce qu'il a écrit : sa sortie, et ses erreurs.
pub(crate) fn lancer_yt_dlp(args: &[String]) -> Rendu<(Option<i32>, Vec<String>, Vec<String>)> {
    let programme = env::var_os("YT_DLP").unwrap_or_else(|| "yt-dlp".into());
    let mut yt_dlp = Command::new(&programme).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|_| Souci::new(
        dire!("yt-dlp not found ({}).", "yt-dlp introuvable ({}).", programme.to_string_lossy()),
        mot!("Install yt-dlp and Deno: winget install yt-dlp.yt-dlp then winget install DenoLand.Deno, and reopen the terminal.", "Installe yt-dlp et Deno : winget install yt-dlp.yt-dlp puis winget install DenoLand.Deno, et rouvre le terminal."),
    ))?;
    let (sortie, erreurs) = (yt_dlp.stdout.take().expect("la sortie est suivie"), yt_dlp.stderr.take().expect("les erreurs sont suivies"));
    // Les deux se lisent en même temps : un programme qui remplit l'une pendant qu'on attend l'autre resterait bloqué.
    let a_cote = thread::spawn(move || suivre(erreurs));
    let lignes = suivre(sortie);
    let erreurs = a_cote.join().unwrap_or_default();
    Ok((yt_dlp.wait().ok().and_then(|fin| fin.code()), lignes, erreurs))
}

/// Ce que yt-dlp a dit en échouant, traduit. Deno d'abord : sans lui, YouTube refuse pour d'autres raisons apparentes.
pub(crate) fn erreur_yt_dlp(code: Option<i32>, lignes: &[String]) -> Souci {
    let tout = lignes.join("\n").to_lowercase();
    let dit = |mots: &[&str]| mots.iter().any(|mot| tout.contains(mot));
    if dit(&["no supported javascript runtime"]) {
        return Souci::new(mot!("yt-dlp did not find Deno, the small JavaScript engine YouTube needs.", "yt-dlp n'a pas trouvé Deno, le petit moteur JavaScript dont YouTube a besoin."), mot!("Install it: winget install DenoLand.Deno, then reopen the terminal.", "Installe-le : winget install DenoLand.Deno, puis rouvre le terminal."));
    }
    if dit(&["ffmpeg is not installed", "ffmpeg is not found", "ffmpeg not installed", "ffmpeg not found"]) {
        return Souci::new(mot!("yt-dlp did not find ffmpeg to assemble the video.", "yt-dlp n'a pas trouvé ffmpeg pour assembler la vidéo."), mot!("Install it: winget install Gyan.FFmpeg, then reopen the terminal.", "Installe-le : winget install Gyan.FFmpeg, puis rouvre le terminal."));
    }
    if dit(&["private video", "video is private"]) {
        return Souci::new(mot!("The video is private: only its author and guests can play it.", "La vidéo est privée : seuls son auteur et ses invités peuvent la lire."), mot!("Choose another video.", "Choisis une autre vidéo."));
    }
    // Avant le blocage : une vidéo réservée le restera, réessayer plus tard n'y change rien.
    if dit(&["members-only", "join this channel", "confirm your age", "age-restricted"]) {
        return Souci::new(mot!("The video is reserved for channel members or a signed-in audience.", "La vidéo est réservée aux membres de la chaîne ou à un public connecté."), mot!("Choose another video.", "Choisis une autre vidéo."));
    }
    if dit(&["sign in to confirm", "http error 429", "too many requests", "rate-limit", "login required", "http error 403"]) {
        // 429 : c'est ce qui arrête un lot.
        return Souci { statut: 429, ..Souci::new(
            mot!("The platform blocks the download: it asks for a sign-in or limits robots.", "La plateforme bloque le téléchargement : elle demande une connexion ou limite les robots."),
            mot!("Try again in an hour. Meanwhile, the “Transcript YouTube en un clic” extension copies the transcript without downloading anything.", "Réessaie dans une heure. En attendant, l'extension « Transcript YouTube en un clic » copie le transcript sans rien télécharger."),
        ) };
    }
    if dit(&["video unavailable", "has been removed", "does not exist", "http error 404"]) {
        return Souci::new(mot!("Video not found or removed by its author.", "Vidéo introuvable ou retirée par son auteur."), mot!("Check the link in the browser.", "Vérifie le lien dans le navigateur."));
    }
    let derniere = lignes.iter().rev().find(|l| l.starts_with("ERROR")).or(lignes.last()).map_or(mot!("no message", "aucun message"), String::as_str);
    Souci::new(
        dire!("yt-dlp failed (code {}): {derniere}", "yt-dlp a échoué (code {}) : {derniere}", code.map_or("inconnu".into(), |c| c.to_string())),
        mot!("Update yt-dlp (winget upgrade yt-dlp.yt-dlp): YouTube changes often and an old version breaks.", "Mets yt-dlp à jour (winget upgrade yt-dlp.yt-dlp) : YouTube change souvent et une ancienne version casse."),
    )
}

/// La durée d'une vidéo en secondes, lue par ffmpeg quand la plateforme ne la donne pas ; 0 s'il ne la dit pas non plus.
fn duree_lue(video: &Path) -> f64 {
    let mut commande = ffmpeg();
    commande.args(["-hide_banner", "-i"]).arg(video);
    let journal = lancer(commande).map(|(_, journal)| journal).unwrap_or_default();
    let mut parts = journal.split_once("Duration: ").map_or("", |(_, apres)| apres).split([':', ',']).map(|p| p.trim().parse::<f64>().ok());
    match (parts.next(), parts.next(), parts.next()) {
        (Some(Some(h)), Some(Some(m)), Some(Some(s))) => h * 3600.0 + m * 60.0 + s,
        _ => 0.0,
    }
}

/// De quoi remplir la fiche d'une vidéo qui vient d'arriver.
struct Arrivee {
    titre: String,
    auteur: String,
    duree: u64,
    /// L'adresse que la plateforme donne à cette vidéo, quelle que soit la forme du lien reçu.
    page: String,
    /// Ce qui manque reste hors de la fiche : le jour de la vidéo (« 2023-11-05 ») et sa description entière.
    en_plus: Vec<(&'static str, String)>,
}

/// Fait venir la vidéo dans ce dossier avec yt-dlp ; ses sous-titres et sa fiche arrivent à côté.
/// « textes » : les sous-titres et la fiche, sans la vidéo.
fn telecharger(lien: &str, dir: &Path, textes: bool) -> Rendu<Arrivee> {
    let (code, sortie, erreurs) = lancer_yt_dlp(&arguments_yt_dlp(lien, dir, textes))?;
    let lignes = [sortie, erreurs].concat();
    // En textes seulement, la plateforme laisse parfois passer la fiche et refuse les sous-titres : c'est un blocage, pas une vidéo muette.
    let refuses = textes && sous_titres(dir).is_none() && lignes.iter().any(|l| {
        let l = l.to_lowercase();
        l.contains("http error 429") || l.contains("too many requests")
    });
    if !dir.join(if textes { "video.info.json" } else { "video.mkv" }).is_file() || refuses {
        return Err(erreur_yt_dlp(code, &lignes));
    }
    let fiche = lire_json(&dir.join("video.info.json")).unwrap_or_default();
    let texte = |champ: &str| fiche[champ].as_str().unwrap_or("").to_string();
    // Instagram ne donne pas de titre (« Video by compte ») : le début de la légende en tient lieu.
    let legende = texte("description").lines().map(str::trim).find(|l| !l.is_empty()).map(|l| l.chars().take(80).collect::<String>());
    let titre = match legende {
        Some(legende) if texte("title").starts_with("Video by ") => legende,
        _ => texte("title"),
    };
    let duree = fiche["duration"].as_f64().unwrap_or_else(|| if textes { 0.0 } else { duree_lue(&dir.join("video.mkv")) });
    let date = texte("upload_date");
    let date = if date.len() == 8 && date.bytes().all(|c| c.is_ascii_digit()) { format!("{}-{}-{}", &date[..4], &date[4..6], &date[6..]) } else { String::new() };
    let en_plus = [("date_video", date), ("description", texte("description").trim().to_string())].into_iter().filter(|(_, v)| !v.is_empty()).collect();
    Ok(Arrivee { titre, auteur: if texte("uploader").is_empty() { texte("channel") } else { texte("uploader") }, duree: duree.max(0.0).round() as u64, page: texte("webpage_url"), en_plus })
}

/// Le jour d'une seconde comptée depuis 1970, en temps universel : « 2026-11-29 » (le calcul de calendrier de Howard Hinnant).
fn jour(secondes: u64) -> String {
    let jours = secondes / 86_400 + 719_468; // depuis le 1er mars de l'an 0 : l'année commence après février, le jour bissextile tombe à la fin
    let (ere, du_cycle) = (jours / 146_097, jours % 146_097); // un cycle de 400 ans
    let annee_du_cycle = (du_cycle - du_cycle / 1_460 + du_cycle / 36_524 - du_cycle / 146_096) / 365;
    let de_l_annee = du_cycle - (365 * annee_du_cycle + annee_du_cycle / 4 - annee_du_cycle / 100);
    let mois_depuis_mars = (5 * de_l_annee + 2) / 153;
    let mois = if mois_depuis_mars < 10 { mois_depuis_mars + 3 } else { mois_depuis_mars - 9 };
    format!("{:04}-{mois:02}-{:02}", annee_du_cycle + ere * 400 + u64::from(mois <= 2), de_l_annee - (153 * mois_depuis_mars + 2) / 5 + 1)
}

fn depuis_1970() -> std::time::Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

/// Cet instant en temps universel, à la seconde, comme l'écrit le journal des appels : 2026-11-29T22:10:04Z.
pub(crate) fn maintenant() -> (String, u64) {
    let secondes = depuis_1970().as_secs();
    let du_jour = secondes % 86_400;
    (format!("{}T{:02}:{:02}:{:02}Z", jour(secondes), du_jour / 3_600, du_jour % 3_600 / 60, du_jour % 60), secondes)
}

/// Le jour d'aujourd'hui, pour dater une fiche.
// ponytail: le jour est compté en temps universel : entre minuit et une ou deux heures du matin à Paris, c'est encore la veille.
// Prendre le paquet « chrono » si ça gêne.
pub(crate) fn aujourd_hui() -> String {
    jour(depuis_1970().as_secs())
}

fn panne(e: io::Error) -> Souci {
    Souci::new(dire!("The reference could not be stored: {e}", "La référence n'a pas pu être rangée : {e}"), "")
}

/// Le transcript qui dit pourquoi il manque et quoi faire.
fn pas_encore(lieux: &Lieux, fiche: &Fiche, message: &str, geste: &str) -> Rendu<usize> {
    let phrase = dire!("No transcript yet: {message} {geste}", "Pas encore de transcript : {message} {geste}");
    ecrire_transcript(lieux, fiche, &phrase)?;
    dire(&phrase);
    Ok(0)
}

/// Écrit le transcript. Une transcription impossible n'annule pas la référence : le transcript dit quoi faire, « transcrire » le refait.
fn transcrit_ou_dit(lieux: &Lieux, fiche: &Fiche) -> Rendu<usize> {
    transcrire(lieux, fiche).or_else(|souci| pas_encore(lieux, fiche, &souci.message, &souci.geste))
}

/// Découpe la vidéo qui vient d'arriver, et rend ce qui a été fait.
fn avec_ses_images(lieux: &Lieux, fiche: Fiche, lignes: Option<usize>) -> Rendu<Ajout> {
    dire(mot!("Cutting the video into images (ffmpeg)…", "Je découpe la vidéo en images (ffmpeg)…"));
    let d = decouper(lieux, &fiche, None)?;
    Ok(Ajout { titre: fiche.texte("titre").into(), nom: fiche.nom, video: true, lignes, decoupees: d.decoupees, images: d.images })
}

/// Le parcours complet : un lien devient une référence (la vidéo sur ce PC ; la fiche, le texte et les images dans le dépôt).
/// « textes » : la fiche et le texte seulement ; redonner le lien sans « textes » fait venir la vidéo.
pub fn ajouter(lieux: &Lieux, lien: &str, demande: Demande) -> Rendu<Ajout> {
    let lien = lien.trim();
    let site = plateforme(lien)?;
    // Une chaîne ou une liste : yt-dlp irait lire toutes ses vidéos, l'une écrasant l'autre.
    if site == "youtube" && id_youtube(lien).is_none() {
        return Err(Souci::new(dire!("This link does not point to a video: {lien}", "Ce lien ne désigne pas une vidéo : {lien}"), mot!("Give the link of a single video. For the videos of a channel: the “batch” command.", "Donne le lien d'une seule vidéo. Pour les vidéos d'une chaîne : la commande « batch ».")));
    }
    let pourquoi = court(demande.pourquoi.unwrap_or(""), MAX_POURQUOI, "texte")?;
    if let Some(deja) = references(&lieux.depot)?.into_iter().find(|r| !r.texte("url").is_empty() && meme_video(r.texte("url"), lien)) {
        if demande.textes || lieux.videos.join(&deja.nom).join("video.mkv").is_file() {
            return Err(deja_la(&deja.nom));
        }
        // Elle n'avait que ses textes : la vidéo vient, la fiche reste, un texte déjà écrit aussi.
        fs::create_dir_all(lieux.videos.join(&deja.nom)).map_err(panne)?;
        dire(mot!("Fetching the video (yt-dlp)…", "Je récupère la vidéo (yt-dlp)…"));
        // Par le lien qui vient d'être vérifié, pas par celui de la fiche : c'est la même vidéo.
        telecharger(lien, &lieux.videos.join(&deja.nom), false)?;
        let lignes = if texte_pret(&lieux.depot, &deja.nom) { None } else { Some(transcrit_ou_dit(lieux, &deja)?) };
        return avec_ses_images(lieux, deja, lignes);
    }
    let pris = |nom: &str| lieux.depot.join("references").join(nom).exists() || lieux.videos.join(nom).exists();
    let voulu = demande.nom.filter(|nom| !nom.trim().is_empty()).map(slug);
    if let Some(nom) = voulu.as_deref().filter(|nom| pris(nom)) {
        return Err(Souci::new(dire!("A reference already has this name: {nom}", "Une référence porte déjà ce nom : {nom}"), mot!("Give another name.", "Donne un autre nom.")));
    }

    // La vidéo arrive dans un dossier provisoire : son titre, qui peut donner le nom, n'est connu qu'après.
    fs::create_dir_all(&lieux.videos).map_err(panne)?;
    let provisoire = lieux.videos.join(format!(".en-cours-{}-{}", process::id(), depuis_1970().subsec_nanos()));
    fs::create_dir(&provisoire).map_err(panne)?;
    dire(if demande.textes { mot!("Fetching the texts of the video (yt-dlp)…", "Je récupère les textes de la vidéo (yt-dlp)…") } else { mot!("Fetching the video (yt-dlp)…", "Je récupère la vidéo (yt-dlp)…") });
    let rangee = telecharger(lien, &provisoire, demande.textes).and_then(|arrivee| {
        // La plateforme dit de quelle vidéo il s'agit : un lien d'une forme que l'outil ne sait pas lire, ou un deuxième ajout
        // lancé pendant que le premier téléchargeait encore, s'arrête ici, et rien ne reste de cet essai.
        // ponytail: deux ajouts de la même vidéo qui finissent au même instant passent tous les deux ; un verrou par vidéo si ça arrive.
        if let Some(jumelle) = references(&lieux.depot)?.into_iter().find(|r| !r.texte("url").is_empty() && meme_video(r.texte("url"), &arrivee.page)) {
            return Err(deja_la(&jumelle.nom));
        }
        let mut nom = voulu.clone().unwrap_or_else(|| slug(&arrivee.titre));
        let mut numero = 2;
        while pris(&nom) {
            nom = format!("{}-{numero}", slug(&arrivee.titre));
            numero += 1;
        }
        deplacer(&provisoire, &lieux.videos.join(&nom)).map_err(panne)?;
        Ok((nom, arrivee))
    });
    let (nom, arrivee) = match rangee {
        Ok(rangee) => rangee,
        Err(souci) => {
            let _ = fs::remove_dir_all(&provisoire);
            return Err(souci);
        }
    };

    let titre = if arrivee.titre.is_empty() { nom.clone() } else { arrivee.titre };
    let dossier = lieux.depot.join("references").join(&nom);
    fs::create_dir_all(&dossier).map_err(panne)?;
    let Value::Object(mut champs) = json!({
        "url": lien, "plateforme": site, "titre": titre, "auteur": arrivee.auteur, "duree": arrivee.duree,
        "ajoute_le": aujourd_hui(), "pourquoi": pourquoi,
    }) else { unreachable!("un objet JSON") };
    for (champ, valeur) in arrivee.en_plus {
        champs.insert(champ.into(), valeur.into());
    }
    // La série : ce qui range ensemble les vidéos d'une même chaîne.
    let serie: String = demande.serie.unwrap_or("").trim().chars().take(80).collect();
    if !serie.is_empty() {
        champs.insert("serie".into(), serie.into());
    }
    let fiche = Fiche { nom, champs, lisible: true };
    ecrire_fiche(&lieux.depot, &fiche)?;
    if let Ok(modele) = fs::read_to_string(lieux.depot.join("references").join("_modele").join("style.md")) {
        // fr: les mots du modèle references/_modele/style.md, un fichier du dépôt.
        fs::write(dossier.join("style.md"), modele.replacen("Titre de la vidéo", &titre, 1)).map_err(panne)?;
    }
    dire(&dire!("Sheet written: references/{}", "Fiche écrite : references/{}", fiche.nom));

    // Sans la vidéo, il n'y a pas d'audio à écouter : seuls les sous-titres peuvent donner le texte.
    let lignes = if demande.textes && sous_titres(&lieux.videos.join(&fiche.nom)).is_none() {
        pas_encore(lieux, &fiche, mot!("this video has no subtitles.", "cette vidéo n'a pas de sous-titres."), &dire!("To transcribe its audio, bring the video here: add {lien}", "Pour transcrire son audio, fais venir la vidéo : add {lien}"))?
    } else {
        transcrit_ou_dit(lieux, &fiche)?
    };
    if demande.textes {
        return Ok(Ajout { nom: fiche.nom, titre, video: false, lignes: Some(lignes), decoupees: 0, images: Vec::new() });
    }
    avec_ses_images(lieux, fiche, Some(lignes))
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn yt_dlp_recoit_une_seule_video_en_mkv_ses_sous_titres_et_sa_fiche_sans_la_configuration_du_pc() {
        let commun = ["--ignore-errors", "-S", "res:1080", "--merge-output-format", "mkv", "--remux-video", "mkv",
            "--write-subs", "--write-auto-subs", "--sub-langs", "fr.*,en.*", "--sub-format", "vtt", "--write-info-json",
            "-o", "/videos/.en-cours/video.%(ext)s", "--", "https://youtu.be/abc"];

        // Après « -- », yt-dlp ne lit plus d'option : un lien ne peut pas en glisser une.
        assert_eq!(arguments_yt_dlp("https://youtu.be/abc", Path::new("/videos/.en-cours"), false), [&["--ignore-config", "--no-playlist", "--no-progress"][..], &commun].concat());
        assert_eq!(arguments_yt_dlp("https://youtu.be/abc", Path::new("/videos/.en-cours"), true), [&["--ignore-config", "--no-playlist", "--no-progress", "--skip-download"][..], &commun].concat());
    }

    #[test]
    fn un_pourcent_dans_le_dossier_des_videos_reste_un_pourcent_pour_yt_dlp() {
        let args = arguments_yt_dlp("https://youtu.be/abc", Path::new("/videos/100% moi"), false);

        assert!(args.contains(&"/videos/100%% moi/video.%(ext)s".to_string()), "{args:?}");
    }

    #[test]
    fn le_jour_se_compte_depuis_1970_annees_bissextiles_comprises() {
        let jours = [(0, "1970-01-01"), (951_868_799, "2000-02-29"), (951_868_800, "2000-03-01"), (1_735_646_400, "2024-12-31"), (1_795_996_799, "2026-11-29"), (1_798_761_600, "2027-01-01")];

        for (secondes, attendu) in jours {
            assert_eq!(jour(secondes), attendu);
        }
    }
}
