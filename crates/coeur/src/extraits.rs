//! Les extraits animés : un passage d'une vidéo, cadré, gardé comme modèle (un ouvrier en trois dessins, une roue qui tourne).
//! Tout reste sur le PC, à côté de la vidéo : extraits/<nom>/{clip.mkv, poses/01.png…, extrait.json}.
// ponytail: rien ne va dans le dépôt Git ; y copier la fiche (extrait.json) le jour où un extrait doit survivre au PC.

use crate::ajout::aujourd_hui;
use crate::bibliotheque::{MAX_TEXTE, permise};
use crate::decoupe::{ffmpeg, lancer, repartir, temps_des_plans, video_de};
use crate::fiches::{court, deplacer, patiemment};
use crate::images::noms_dans;
use crate::planches::MAX_NOM;
use crate::{Lieux, Rendu, Souci, ecrire_json, lire_json, reference_nommee, slug};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use std::{fs, io, process};

pub const GENRES: [&str; 4] = ["boucle", "rotation", "deplacement", "effet"];
/// Un seul dessin qui tourne ou qui glisse : pas de poses à chercher.
const UN_DESSIN: [&str; 2] = ["rotation", "deplacement"];
const SENS: [&str; 2] = ["allerRetour", "rond"];
const MAX_EXTRAIT: f64 = 20.0;
const MAX_POSES: usize = 24;
/// Deux images se comparent sur une grille de 32 × 32 points gris.
const GRILLE: usize = 32;
fn passage() -> &'static str {
    mot!("Give a start and an end in seconds, the end after the start: --start 134 --end 136.5.", "Donne un début et une fin en secondes, la fin après le début : --start 134 --end 136.5.")
}

/// Ce que « extraire » demande.
pub struct Extraction<'a> {
    pub element: Option<&'a str>,
    pub genre: Option<&'a str>,
    pub debut: Option<f64>,
    pub fin: Option<f64>,
    /// x, y, largeur, hauteur.
    pub cadre: Option<Vec<i64>>,
    /// L'écart (0 à 255) au-delà duquel deux images sont deux poses ; plus bas, plus de poses.
    pub seuil: Option<f64>,
    pub remplacer: bool,
}

/// Ce que « regler » change, si c'est demandé.
pub struct Retouche<'a> {
    pub poses: Option<Vec<String>>,
    pub cadence: Option<i64>,
    pub sens: Option<&'a str>,
    pub genre: Option<&'a str>,
    pub note: Option<&'a str>,
    pub element: Option<&'a str>,
}

fn panne(e: io::Error) -> Souci {
    Souci::new(dire!("The clip could not be stored on this PC: {e}", "L'extrait n'a pas pu être rangé sur ce PC : {e}"), "")
}

/// Un nombre dit comme on le lit : 2,6 en français, 2.6 en anglais ; un chiffre après la virgule au plus.
fn virgule(n: f64) -> String {
    let dit = ((n * 10.0).round() / 10.0).to_string();
    if crate::langue::francais() { dit.replace('.', ",") } else { dit }
}

/// Un nombre écrit comme l'outil Node l'écrit dans un fichier : 12 et non 12.0.
fn nombre(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9e15 { json!(n as i64) } else { json!(n) }
}

fn en_liste(mots: &[&str]) -> String {
    match mots {
        [debut @ .., dernier] if !debut.is_empty() => dire!("{} and {dernier}", "{} et {dernier}", debut.join(", ")),
        _ => mots.concat(),
    }
}

fn manque_l_element() -> Souci {
    Souci::new(mot!("The name of the element is missing.", "Il manque le nom de l'élément."), mot!("Give a short name, for example “The worker with the pickaxe”.", "Donne un nom court, par exemple « L'ouvrier à la pioche »."))
}

/// Le nom donné à ce que l'extrait montre : court, et jamais vide.
fn element_dit(dit: &str) -> Rendu<&str> {
    Some(court(dit, MAX_NOM, "nom")?).filter(|e| !e.is_empty()).ok_or_else(manque_l_element)
}

/// Le dossier d'un extrait sur le PC ; un nom inconnu ou tordu est refusé.
fn dossier_d_extrait(lieux: &Lieux, nom: &str, extrait: &str) -> Rendu<PathBuf> {
    reference_nommee(&lieux.depot, nom)?;
    let dir = lieux.videos.join(nom).join("extraits").join(extrait);
    if slug(extrait) != extrait || !dir.join("extrait.json").is_file() {
        return Err(Souci::inconnu(dire!("Unknown clip: {extrait}", "Extrait inconnu : {extrait}"), mot!("The clips of a video are listed by the “clips” command.", "Les extraits d'une vidéo sont listés par la commande « clips ».")));
    }
    Ok(dir)
}

/// La fiche d'un extrait, gardée telle qu'elle est écrite pour ne perdre aucun champ. Refusée si on ne sait pas la lire :
/// la réécrire effacerait ce qu'elle contient.
fn fiche_d_extrait(dir: &Path) -> Rendu<Map<String, Value>> {
    let fichier = dir.join("extrait.json");
    match lire_json(&fichier) {
        Some(Value::Object(e)) if e.get("debut").is_some_and(Value::is_number) && e.get("fin").is_some_and(Value::is_number)
            && e.get("poses").and_then(Value::as_array).is_some_and(|poses| poses.iter().all(|p| p["fichier"].is_string())) => Ok(e),
        _ => Err(Souci::new(
            dire!("The clip {} cannot be read.", "L'extrait {} est illisible.", dir.file_name().unwrap_or_default().to_string_lossy()),
            dire!("Open {} and repair it, or redo the clip: “extract” with --replace.", "Ouvre {} et répare-le, ou refais l'extrait : « extract » avec --replace.", fichier.display()),
        )),
    }
}

/// L'ordre dans lequel défilent les poses gardées : en rond (1, 2, 3), ou en aller et retour (1, 2, 3, 2).
fn ordre_de(poses: &[Value], sens: &str) -> Vec<usize> {
    let mut ordre: Vec<usize> = poses.iter().enumerate().filter(|(_, p)| p["gardee"] == true).map(|(i, _)| i + 1).collect();
    if sens == "allerRetour" && ordre.len() > 2 {
        let retour: Vec<usize> = ordre[1..ordre.len() - 1].iter().rev().copied().collect();
        ordre.extend(retour);
    }
    ordre
}

/// Un extrait tel qu'on le lit : sa fiche, son dossier, son résumé en une ligne, et les demandes prêtes à coller dans
/// les autres outils (image, motion, rotoscopie), écrites depuis la fiche : un gabarit, pas une IA.
fn extrait_lu(dir: &Path) -> Rendu<Value> {
    let e = fiche_d_extrait(dir)?;
    let texte = |cle: &str| e.get(cle).and_then(Value::as_str).unwrap_or("");
    let pris = |cle: &str| e.get(cle).cloned().unwrap_or(Value::Null);
    let (element, genre, ici) = (texte("element"), texte("genre"), dir.display().to_string());
    // Le pluriel : à partir de deux en français, tout sauf un en anglais.
    let francais = crate::langue::francais();
    let s = |n: f64| if (francais && n > 1.0) || (!francais && n != 1.0) { "s" } else { "" };
    let gardees: Vec<&str> = e["poses"].as_array().into_iter().flatten().filter(|p| p["gardee"] == true)
        .map(|p| p["fichier"].as_str().unwrap_or("")).map(|f| f.get(..2).unwrap_or(f)).collect();
    let n = gardees.len() as f64;
    let duree = e["fin"].as_f64().unwrap_or(0.0) - e["debut"].as_f64().unwrap_or(0.0);
    let cadence = e.get("cadence").and_then(Value::as_f64).unwrap_or(0.0);
    let seul = cadence == 0.0 || UN_DESSIN.contains(&genre);
    let dessins = dire!("{n} drawing{}", "{n} dessin{}", s(n));
    let par_seconde = dire!("{} drawing{} per second", "{} dessin{} par seconde", pris("cadence"), s(cadence));
    let secondes = dire!("{} second{}", "{} seconde{}", virgule(duree), if (francais && duree >= 2.0) || (!francais && duree != 1.0) { "s" } else { "" });
    let detail = if seul { dire!("1 drawing · {} s", "1 dessin · {} s", virgule(duree)) } else { format!("{n} pose{} · {par_seconde} · {} s", s(n), virgule(duree)) };
    let image = if seul {
        dire!("Draw my version of “{element}” in a single image, on a plain background. Follow model 01. Keep my style, not that of the model.",
            "Dessine ma version de « {element} » en une seule image, sur fond uni. Suis le modèle 01. Garde mon style, pas celui du modèle.")
    } else {
        dire!("Draw my version of “{element}” in {n} image{}, one per pose, on a plain background. Same size and same framing in every image. Follow the poses of models {}. Keep my style, not that of the models.",
            "Dessine ma version de « {element} » en {n} image{}, une par pose, sur fond uni. Même taille et même cadrage dans chaque image. Suis les poses des modèles {}. Garde mon style, pas celui des modèles.",
            s(n), en_liste(&gardees))
    };
    let motion = if seul {
        dire!("Place my drawing of “{element}” on my background and make it {} as in the model clip.mkv ({secondes}).",
            "Pose mon dessin de « {element} » sur mon fond et fais-le {} comme dans le modèle clip.mkv ({secondes}).", if genre == "rotation" { mot!("turn", "tourner") } else { mot!("slide", "glisser") })
    } else if genre == "effet" {
        dire!("Place my {dessins} of “{element}” over my image, in order, {par_seconde}, only once.", "Pose mes {dessins} de « {element} » par-dessus mon image, dans l'ordre, {par_seconde}, une seule fois.")
    } else {
        let ordre: Vec<String> = e.get("ordre").and_then(Value::as_array).into_iter().flatten().map(Value::to_string).collect();
        dire!("Place my {dessins} of “{element}” at the same spot on my background. Play them {} (order {}), {par_seconde}, for {secondes}, then start again.",
            "Pose mes {dessins} de « {element} » au même endroit sur mon fond. Fais-les défiler {} (ordre {}), {par_seconde}, pendant {secondes}, puis recommence.",
            if texte("sens") == "allerRetour" { mot!("back and forth", "en aller et retour") } else { mot!("in a loop", "en rond") }, ordre.join(", "))
    };
    let rotoscopie = dire!("Cut “{element}” out of clip.mkv and return one image per pose, on a transparent background.", "Détoure « {element} » dans clip.mkv et rends une image par pose, sur fond transparent.");
    let pied = dire!("\nModel folder: {ici}", "\nDossier du modèle : {ici}");
    let mut lu = json!({ "nom": dir.file_name().unwrap_or_default().to_string_lossy() });
    for cle in ["element", "genre", "debut", "fin", "cadre", "images_par_seconde", "poses", "suite", "cadence", "sens", "ordre", "note", "cree_le"] {
        lu[cle] = pris(cle);
    }
    lu["dossier"] = ici.into();
    lu["detail"] = detail.into();
    lu["demandes"] = json!({ "image": image + &pied, "motion": motion + &pied, "rotoscopie": rotoscopie + &pied });
    Ok(lu)
}

/// Les extraits d'une vidéo, dans l'ordre du film ; ou un seul, par son nom.
pub fn extraits(lieux: &Lieux, nom: &str, un: Option<&str>) -> Rendu<Vec<Value>> {
    if let Some(un) = un {
        return Ok(vec![extrait_lu(&dossier_d_extrait(lieux, nom, un)?)?]);
    }
    reference_nommee(&lieux.depot, nom)?;
    let dir = lieux.videos.join(nom).join("extraits");
    let mut tous = noms_dans(&dir, |d| slug(d) == d).iter().map(|d| dir.join(d)).filter(|d| d.join("extrait.json").is_file())
        .map(|d| extrait_lu(&d)).collect::<Rendu<Vec<Value>>>()?;
    tous.sort_by(|a, b| a["debut"].as_f64().partial_cmp(&b["debut"].as_f64()).unwrap_or(std::cmp::Ordering::Equal));
    Ok(tous)
}

/// Retire un extrait : son dossier part, la vidéo reste.
pub fn retirer_extrait(lieux: &Lieux, nom: &str, extrait: &str) -> Rendu<()> {
    vider(&dossier_d_extrait(lieux, nom, extrait)?).map_err(panne)
}

/// Supprime un dossier d'extrait, s'il est là. Sous Windows, un lecteur qui vient de lâcher le clip le tient encore un instant.
fn vider(dir: &Path) -> io::Result<()> {
    patiemment(5, Duration::from_millis(100), || match fs::remove_dir_all(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        fini => fini,
    })
}

/// Règle un extrait : les poses gardées, la cadence, le sens de la boucle, le genre, la note, le nom affiché.
pub fn regler_extrait(lieux: &Lieux, nom: &str, extrait: &str, r: Retouche) -> Rendu<Value> {
    let dir = dossier_d_extrait(lieux, nom, extrait)?;
    let mut e = fiche_d_extrait(&dir)?;
    // L'ordre mesuré se corrige à la main dans la fiche (un geste tordu) : il n'est recalculé que si les poses ou le sens changent.
    let ordre_a_refaire = r.poses.is_some() || r.sens.is_some_and(|s| !s.is_empty());
    if let Some(donnees) = r.poses {
        // « 1 », « 03 » ou « 01.png » : la pose, par son numéro.
        let gardees: Vec<String> = donnees.iter().map(|p| format!("{:0>2}.png", p.strip_suffix(".png").unwrap_or(p))).collect();
        let poses = e.get_mut("poses").and_then(Value::as_array_mut).expect("une fiche lue a ses poses");
        if let Some(inconnue) = gardees.iter().find(|g| !poses.iter().any(|p| p["fichier"] == **g)) {
            return Err(Souci::new(dire!("Unknown pose: {inconnue}", "Pose inconnue : {inconnue}"), mot!("Choose among the poses of this clip.", "Choisis parmi les poses de cet extrait.")));
        }
        if gardees.is_empty() {
            return Err(Souci::new(mot!("Keep at least one pose.", "Garde au moins une pose."), mot!("Tick the one you want to keep.", "Coche celle que tu veux garder.")));
        }
        for pose in poses {
            pose["gardee"] = gardees.iter().any(|g| pose["fichier"] == **g).into();
        }
    }
    if let Some(cadence) = r.cadence {
        if !(1..=30).contains(&cadence) {
            return Err(Souci::new(dire!("Rate refused: {cadence}", "Cadence refusée : {cadence}"), mot!("Give a number of drawings per second, from 1 to 30.", "Donne un nombre de dessins par seconde, de 1 à 30.")));
        }
        e.insert("cadence".into(), cadence.into());
    }
    for (cle, donne, permises, quoi) in [("sens", r.sens, &SENS[..], mot!("Unknown direction", "Sens inconnu")), ("genre", r.genre, &GENRES[..], mot!("Unknown kind", "Genre inconnu"))] {
        if let Some(choix) = permise(donne.unwrap_or(""), permises, quoi)? {
            e.insert(cle.into(), choix.into());
        }
    }
    if let Some(note) = r.note {
        e.insert("note".into(), court(note, MAX_TEXTE, "texte")?.into());
    }
    if let Some(element) = r.element {
        // Le dossier garde son premier nom : les chemins déjà donnés aux autres outils tiennent.
        e.insert("element".into(), element_dit(element)?.into());
    }
    if ordre_a_refaire {
        let ordre = ordre_de(e["poses"].as_array().expect("une fiche lue a ses poses"), e.get("sens").and_then(Value::as_str).unwrap_or(""));
        e.insert("ordre".into(), json!(ordre));
    }
    ecrire_json(&dir.join("extrait.json"), &Value::Object(e))?;
    extrait_lu(&dir)
}

/// La taille de la vidéo lue par ffmpeg : le premier « 320x240 » de la ligne « Stream #0:… Video: … » de son journal.
fn taille_lue(journal: &str) -> Option<(u64, u64)> {
    let ligne = journal.lines().find_map(|l| Some(l.split_once("Stream #0:")?.1.split_once("Video:")?.1))?;
    let o = ligne.as_bytes();
    (0..o.len()).filter(|&i| o[i] == b'x').find_map(|i| {
        let avant = o[..i].iter().rev().take_while(|c| c.is_ascii_digit()).count().min(5);
        let apres = o[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count().min(5);
        if avant < 2 || apres < 2 {
            return None;
        }
        Some((ligne[i - avant..i].parse().ok()?, ligne[i + 1..i + 1 + apres].parse().ok()?))
    })
}

/// Le nombre d'images par seconde lu par ffmpeg (« , 12 fps ») ; 25 s'il ne le dit pas.
fn images_par_seconde(journal: &str) -> f64 {
    journal.match_indices(" fps").find_map(|(i, _)| {
        let ecrit = journal[..i].rsplit_once(", ")?.1;
        let chiffres = |t: &str| !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit());
        let (entier, reste) = ecrit.split_once('.').map_or((ecrit, None), |(e, r)| (e, Some(r)));
        (chiffres(entier) && reste.is_none_or(chiffres)).then(|| ecrit.parse::<f64>().ok()).flatten().filter(|n| *n > 0.0)
    }).unwrap_or(25.0)
}

/// Une pose trouvée : sa grille grise, le rang de son image brute, et le temps (en images) de chacune de ses tenues.
#[derive(Clone)]
struct Modele<'a> {
    signe: &'a [u8],
    brut: usize,
    tenues: Vec<f64>,
}

static TRAVAUX: AtomicU32 = AtomicU32::new(0);

/// Découpe un passage de la vidéo (de « debut » à « fin », en secondes) dans un cadre, et le garde comme modèle :
/// clip.mkv, un dessin par pose (les images où le dessin change, les mêmes poses reconnues d'un tour à l'autre) et la fiche.
/// La cadence et le sens de la boucle sont mesurés. Une rotation ou un déplacement ne garde qu'un dessin, le premier.
pub fn extraire(lieux: &Lieux, nom: &str, d: Extraction) -> Rendu<Value> {
    let fiche = reference_nommee(&lieux.depot, nom)?;
    let element = element_dit(d.element.unwrap_or(""))?;
    let genre = permise(d.genre.unwrap_or(""), &GENRES, mot!("Unknown kind", "Genre inconnu"))?.unwrap_or("boucle");
    let (Some(debut), Some(fin)) = (d.debut, d.fin) else {
        return Err(Souci::new(mot!("The start or the end of the passage is missing.", "Il manque le début ou la fin du passage."), passage()));
    };
    if !(debut >= 0.0 && fin > debut) {
        return Err(Souci::new(dire!("Passage refused: from {debut} to {fin}.", "Passage refusé : de {debut} à {fin}."), passage()));
    }
    let duree = fin - debut;
    if duree > MAX_EXTRAIT {
        return Err(Souci::new(dire!("A clip lasts {MAX_EXTRAIT} seconds at most; this one would last {}.", "Un extrait dure {MAX_EXTRAIT} secondes au plus ; celui-ci en ferait {}.", virgule(duree)), mot!("Bring the start and the end closer.", "Rapproche le début et la fin.")));
    }
    let seuil = d.seuil.unwrap_or(14.0);
    if !(0.0..=255.0).contains(&seuil) {
        return Err(Souci::new(dire!("Threshold refused: {seuil}", "Seuil refusé : {seuil}"), mot!("Give a number from 0 to 255: lower, more poses.", "Donne un nombre de 0 à 255 : plus bas, plus de poses.")));
    }
    // Des nombres entiers, rien d'autre : ils entrent dans un filtre de ffmpeg. Largeur et hauteur paires, pour l'encodeur.
    let cadre = d.cadre.map(|c| {
        let points: Option<Vec<u32>> = c.iter().map(|n| u32::try_from(*n).ok()).collect();
        match points.as_deref() {
            Some(&[x, y, l, h]) if l - l % 2 >= 16 && h - h % 2 >= 16 => Ok([x, y, l - l % 2, h - h % 2]),
            _ => Err(Souci::new(mot!("Crop refused.", "Cadre refusé."), mot!("Give four whole numbers (x, y, width, height): a crop at least 16 pixels wide and high, inside the image.", "Donne quatre nombres entiers (x, y, largeur, hauteur) : un cadre de 16 pixels de côté au moins, dans l'image."))),
        }
    }).transpose()?;
    let video = video_de(lieux, &fiche)?;
    let cle = slug(element);
    let dir = lieux.videos.join(nom).join("extraits").join(&cle);
    if dir.exists() && !d.remplacer {
        return Err(Souci::new(dire!("A clip already has this name: {cle}", "Un extrait porte déjà ce nom : {cle}"), mot!("Give another name, or replace it.", "Donne un autre nom, ou remplace-le.")));
    }
    // Tout se fabrique dans un dossier provisoire : un échec ne laisse rien, un remplacement ne casse pas l'ancien avant d'avoir le nouveau.
    let travail = lieux.videos.join(nom).join(format!(".extrait-{}-{}", process::id(), TRAVAUX.fetch_add(1, Ordering::Relaxed)));
    let fabrique = fabriquer(&video, &travail, Mesure { element, genre, debut, fin, cadre, seuil }).and_then(|()| {
        vider(&dir).map_err(panne)?;
        fs::create_dir_all(dir.parent().expect("un extrait est dans le dossier des extraits")).map_err(panne)?;
        deplacer(&travail, &dir).map_err(panne)
    });
    if let Err(souci) = fabrique {
        let _ = fs::remove_dir_all(&travail);
        return Err(souci);
    }
    extrait_lu(&dir)
}

/// Ce qu'il faut pour fabriquer un extrait, une fois tout vérifié.
struct Mesure<'a> {
    element: &'a str,
    genre: &'a str,
    debut: f64,
    fin: f64,
    cadre: Option<[u32; 4]>,
    seuil: f64,
}

/// Fabrique l'extrait dans le dossier de travail : le clip, les poses, la fiche.
fn fabriquer(video: &Path, travail: &Path, m: Mesure) -> Rendu<()> {
    let Mesure { element, genre, debut, fin, cadre, seuil } = m;
    let (duree, un_dessin) = (fin - debut, UN_DESSIN.contains(&genre));
    fs::create_dir_all(travail.join("poses")).map_err(panne)?;
    // ponytail: réglages par défaut de mpdecimate ; les exposer si une vidéo très compressée donne trop de poses.
    let tri = if un_dessin { "select='eq(n,0)'" } else { "mpdecimate" };
    let recadre = cadre.map_or(String::new(), |[x, y, l, h]| format!("crop={l}:{h}:{x}:{y},"));
    let graphe = format!("[0:v]{recadre}split[c][d];[d]{tri},showinfo,split[p][q];[q]scale={GRILLE}:{GRILLE},format=gray[s]");
    let mut commande = ffmpeg();
    commande.args(["-hide_banner", "-nostats", "-ss", &debut.to_string(), "-t", &duree.to_string(), "-i"]).arg(video)
        .args(["-filter_complex", &graphe, "-map", "[c]", "-an", "-c:v", "libx264", "-crf", "16", "-preset", "veryfast", "-pix_fmt", "yuv420p"]).arg(travail.join("clip.mkv"))
        .args(["-map", "[p]", "-fps_mode", "vfr"]).arg(travail.join("poses").join("brut-%03d.png"))
        .args(["-map", "[s]", "-fps_mode", "vfr", "-f", "rawvideo"]).arg(travail.join("signes.bin"));
    let (reussi, journal) = lancer(commande)?;
    // ffmpeg recale sans rien dire un cadre qui dépasse : on le refuse, pour ne pas garder autre chose que ce qui a été dessiné.
    if let (Some([x, y, l, h]), Some((largeur, hauteur))) = (cadre, taille_lue(&journal))
        && (u64::from(x) + u64::from(l) > largeur || u64::from(y) + u64::from(h) > hauteur)
    {
        return Err(Souci::new(dire!("The crop goes outside the image ({largeur} × {hauteur}).", "Le cadre sort de l'image ({largeur} × {hauteur})."), mot!("Redraw it inside the image.", "Redessine-le dans l'image.")));
    }
    let temps = temps_des_plans(&journal);
    if !reussi || temps.is_empty() {
        let derniere = journal.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(mot!("no message", "aucun message")).trim();
        return Err(Souci::new(dire!("ffmpeg could not cut the clip: {derniere}", "ffmpeg n'a pas pu découper l'extrait : {derniere}"), mot!("Check that the passage is inside the video and the crop inside the image.", "Vérifie que le passage est bien dans la vidéo et le cadre dans l'image.")));
    }

    // Deux images qui se ressemblent sur une grille de 32 × 32 sont la même pose : un ouvrier qui revient à sa première position n'en fait pas une quatrième.
    let signes = fs::read(travail.join("signes.bin")).map_err(panne)?;
    let taille = GRILLE * GRILLE;
    let ecart = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
    let ips = images_par_seconde(&journal);
    let (mut modeles, mut suite): (Vec<Modele>, Vec<usize>) = (Vec::new(), Vec::new());
    for (i, signe) in signes.chunks_exact(taille).take(temps.len()).enumerate() {
        let tenue = (temps.get(i + 1).copied().unwrap_or(duree) - temps[i]) * ips;
        let k = modeles.iter().position(|m| f64::from(ecart(m.signe, signe)) <= seuil).unwrap_or_else(|| {
            modeles.push(Modele { signe, brut: i + 1, tenues: Vec::new() });
            modeles.len() - 1
        });
        // La même pose qui continue (une image presque pareille, le grain de la vidéo) n'est pas un nouveau dessin : sa tenue s'allonge.
        match modeles[k].tenues.last_mut() {
            Some(derniere) if suite.last() == Some(&(k + 1)) => *derniere += tenue,
            _ => {
                modeles[k].tenues.push(tenue);
                suite.push(k + 1);
            }
        }
    }
    // ponytail: au-delà de 24 poses (un effet long, un mouvement continu), on en garde 24 réparties et l'ordre mesuré est perdu.
    if modeles.len() > MAX_POSES {
        modeles = repartir(&modeles, MAX_POSES);
        suite = (1..=modeles.len()).collect();
    }
    // Un aller et retour pris en plein élan (milieu, droite, milieu, gauche) : les poses sont numérotées d'un bout à l'autre du geste,
    // pour que « 1, 2, 3, 2 » soit bien le mouvement de la vidéo. Le premier bout : une pose entourée deux fois de la même.
    // ponytail: un geste plus tordu (un huit, deux boucles mêlées) garde l'ordre de première apparition ; son ordre se corrige dans extrait.json.
    let dernier = suite.len().saturating_sub(1);
    let entouree = |i: usize| suite[i - 1] == suite[i + 1];
    if let Some(bout) = (1..dernier).find(|&i| entouree(i) && suite[i] != suite[i - 1])
        && (1..=modeles.len()).any(|pose| !suite[..=bout].contains(&pose))
    {
        let suivant = (bout + 1..=dernier).find(|&i| i == dernier || entouree(i)).expect("la suite a une fin");
        let mut rangs: Vec<usize> = Vec::new();
        for pose in suite[bout..=suivant].iter().chain(&suite) {
            if !rangs.contains(pose) {
                rangs.push(*pose);
            }
        }
        modeles = rangs.iter().map(|pose| modeles[pose - 1].clone()).collect();
        suite = suite.iter().map(|pose| rangs.iter().position(|r| r == pose).expect("chaque pose a son rang") + 1).collect();
    }
    let mut poses = Vec::new();
    for (k, modele) in modeles.iter().enumerate() {
        let fichier = format!("{:02}.png", k + 1);
        fs::rename(travail.join("poses").join(format!("brut-{:03}.png", modele.brut)), travail.join("poses").join(&fichier)).map_err(panne)?;
        let tenue = (modele.tenues.iter().sum::<f64>() / modele.tenues.len() as f64).round().max(1.0);
        poses.push(json!({ "fichier": fichier, "tenue": nombre(tenue), "gardee": true }));
    }
    for brut in noms_dans(&travail.join("poses"), |f| f.starts_with("brut-")) {
        fs::remove_file(travail.join("poses").join(brut)).map_err(panne)?;
    }
    fs::remove_file(travail.join("signes.bin")).map_err(panne)?;

    // Aller et retour : la boucle repasse par une pose qu'elle vient de quitter (1, 2, 3, 2).
    let sens = if modeles.len() >= 3 && suite.windows(3).any(|w| w[0] == w[2] && w[0] != w[1]) { "allerRetour" } else { "rond" };
    let cadence = if un_dessin { 0.0 } else { (suite.len() as f64 / duree).round().max(1.0) };
    let ordre = ordre_de(&poses, sens);
    ecrire_json(&travail.join("extrait.json"), &json!({
        "element": element, "genre": genre, "debut": nombre(debut), "fin": nombre(fin),
        "cadre": cadre.map(|[x, y, l, h]| json!({ "x": x, "y": y, "l": l, "h": h })), "images_par_seconde": nombre(ips),
        "poses": poses, "suite": suite, "cadence": nombre(cadence), "sens": sens, "ordre": ordre, "note": "", "cree_le": aujourd_hui(),
    }))
}

#[cfg(test)]
mod essais {
    use super::{images_par_seconde, taille_lue};

    const MKV: &str = "Input #0, matroska,webm, from 'video.mkv':\n  Duration: 00:00:04.00, start: 0.000000, bitrate: 15 kb/s\n  Stream #0:0: Video: h264 (High), yuv420p(progressive), 320x240 [SAR 1:1 DAR 4:3], 12 fps, 12 tbr, 1k tbn (default)\nOutput #0, matroska, to 'clip.mkv':\n  Stream #0:0: Video: h264, yuv420p(progressive), 240x80, q=2-31, 12 fps, 1k tbn";
    const MP4: &str = "  Stream #0:1[0x2](und): Audio: aac (LC) (mp4a / 0x6134706D), 44100 Hz, stereo, fltp, 128 kb/s (default)\n  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709, progressive), 1920x1080 [SAR 1:1 DAR 16:9], 4521 kb/s, 29.97 fps, 29.97 tbr, 30k tbn (default)";

    #[test]
    fn la_taille_de_la_video_est_celle_de_sa_premiere_ligne_video() {
        assert_eq!(taille_lue(MKV), Some((320, 240)));
        // Ni le numéro d'un codec (0x31637661), ni le débit, ni la piste du son ne sont pris pour une taille.
        assert_eq!(taille_lue(MP4), Some((1920, 1080)));
        assert_eq!(taille_lue("  Stream #0:0: Video: h264 (avc1 / 0x31637661), yuv420p, 8x8, 25 fps"), None);
        assert_eq!(taille_lue("  Stream #0:0: Audio: aac, 44100 Hz\nPas de taille ici : 640x480"), None);
    }

    #[test]
    fn les_images_par_seconde_sont_lues_dans_le_journal_et_valent_25_s_il_ne_les_dit_pas() {
        assert_eq!(images_par_seconde(MKV), 12.0);
        assert_eq!(images_par_seconde(MP4), 29.97);
        for muet in ["", "  Stream #0:0: Video: h264, 320x240, 12 tbr", "frame=   31 fps=0.0 q=-1.0", "une vidéo, 0 fps", "une vidéo, 1e3 fps", "une vidéo, .5 fps", "une vidéo, 12. fps"] {
            assert_eq!(images_par_seconde(muet), 25.0, "{muet}");
        }
        assert_eq!(images_par_seconde("frame=   31 fps=0.0 q=-1.0\n  Stream #0:0: Video: vp9, 320x240, 23.98 fps"), 23.98);
    }
}
