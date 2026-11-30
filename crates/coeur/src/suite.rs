//! Ce que l'outil publie pour le Lanceur Studio : quelques petits fichiers dans « <dossier commun>/RS/ », que le lanceur vient lire.
//! Personne n'appelle personne : aucun port, et tout marche que le lanceur soit ouvert ou non.
//! Rien de privé n'y entre : des comptes, des codes, des noms de commandes, et le titre des projets.
//! Le dossier commun ne fait jamais échouer un appel : ce qui ne peut pas s'y écrire ne s'y écrit pas.

use crate::ajout::maintenant;
use crate::codemode::{OUTIL, code_d_ailleurs, codes, verrou};
use crate::planches::est_une_planche;
use crate::{Fiche, Lieux, categories, lire_json, references};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// La notice de l'outil pour une IA : ses commandes par catégorie, en anglais, la même sur tous les PC. Le lanceur met son en-tête.
const NOTICE: &str = include_str!("notice.md");

/// Le dossier de cet outil dans le dossier commun de la suite, par la même règle que le lanceur : celui de SUITE_DOSSIER, sinon
/// « Suite Studio » dans le dossier des applis de Windows (LOCALAPPDATA), sinon chez la personne. Une variable vide ne dit rien.
// ponytail: dans une appli du Store, ce sera le dossier partagé de l'éditeur (C263 à C265).
pub(crate) fn dossier(choisi: Option<OsString>, applis: Option<OsString>, maison: Option<PathBuf>) -> PathBuf {
    let plein = |d: &OsString| !d.is_empty();
    let commun = match choisi.filter(plein) {
        Some(dossier) => PathBuf::from(dossier),
        None => applis.filter(plein).map(PathBuf::from).or(maison).unwrap_or_default().join("Suite Studio"),
    };
    commun.join(OUTIL)
}

/// Dépose un fichier, seulement si son contenu change : écrit à côté puis renommé, le lanceur ne lit jamais un fichier à moitié écrit.
fn deposer(lieux: &Lieux, nom: &str, contenu: &str) {
    let fichier = lieux.suite.join(nom);
    if fs::read_to_string(&fichier).is_ok_and(|deja| deja == contenu) {
        return;
    }
    let provisoire = lieux.suite.join(format!("{nom}.{}.tmp", std::process::id()));
    if fs::create_dir_all(&lieux.suite).and_then(|()| fs::write(&provisoire, contenu)).and_then(|()| fs::rename(&provisoire, &fichier)).is_err() {
        let _ = fs::remove_file(&provisoire);
    }
}

/// Du JSON sur une ligne, en UTF-8 sans marque en tête.
fn ligne(valeur: &Value) -> String {
    format!("{valeur}\n")
}

/// Un texte d'image attend d'être relu quand il a des mots et que la personne ne l'a pas relu.
fn a_relire(texte: &Value) -> bool {
    texte["relu"] != true && ["sujet", "composition", "style", "art"].iter().any(|partie| texte[*partie].as_str().is_some_and(|mots| !mots.is_empty()))
}

/// Les codes dans l'ordre de leurs numéros : RS-P9 avant RS-P10.
fn par_numero(code: &str) -> (usize, &str) {
    (code.len(), code)
}

/// Ce qui attend la décision de la personne, dans les mots de l'écran, en anglais : les références à ranger, puis, référence par
/// référence, les textes d'images proposés et pas encore relus. Rien si le rangement ne se lit pas : on ne sait pas, on ne dit rien.
fn attentes(lieux: &Lieux, fiches: &[Fiche], codes: &BTreeMap<String, String>) -> Option<Vec<Value>> {
    let a_ranger = categories(&lieux.depot).ok()?.a_ranger;
    let mut a_relire: Vec<(&String, usize)> = fiches.iter().filter_map(|f| {
        let textes = lire_json(&lieux.depot.join("references").join(&f.nom).join("textes.json"))?;
        let nombre = textes.as_object()?.values().filter(|texte| a_relire(texte)).count();
        Some((codes.get(&f.nom)?, nombre)).filter(|(_, nombre)| *nombre > 0)
    }).collect();
    a_relire.sort_by_key(|(code, _)| par_numero(code));
    let mut liste: Vec<Value> = (a_ranger > 0).then(|| json!({ "quoi": "references to sort", "nombre": a_ranger })).into_iter().collect();
    liste.extend(a_relire.into_iter().map(|(code, nombre)| json!({ "projet": code, "quoi": "image texts to review", "nombre": nombre })));
    Some(liste)
}

/// Les projets dont le lanceur montre le titre : les planches (le projet d'un film) et les références qu'un appel noté a visées.
/// Pas toute la bibliothèque : des centaines de vidéos noieraient sa vue « par projet ». Le titre est le seul texte de la personne publié.
fn projets(lieux: &Lieux, fiches: &[Fiche], codes: &BTreeMap<String, String>) -> Vec<Value> {
    // ponytail: le journal entier est relu à chaque publication ; garder les codes cités à part quand il pèsera.
    let journal = fs::read_to_string(lieux.journal.join("appels.jsonl")).unwrap_or_default();
    let cites: BTreeSet<String> = journal.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()?["projet"].as_str().map(String::from)).collect();
    let mut liste: Vec<(&String, Value)> = fiches.iter().filter_map(|f| {
        let code = codes.get(&f.nom).filter(|code| est_une_planche(f) || cites.contains(*code))?;
        let mut projet = json!({ "code": code, "titre": f.dite() });
        // Le code du film chez l'outil d'où il vient : le lanceur s'en sert pour réunir tout un film.
        if code_d_ailleurs(f.texte("origine")) {
            projet["origine"] = f.texte("origine").into();
        }
        Some((code, projet))
    }).collect();
    liste.sort_by_key(|(code, _)| par_numero(code));
    liste.into_iter().map(|(_, projet)| projet).collect()
}

/// Le journal commun n'est qu'une copie de celui de l'outil : s'il manque ou n'a plus sa taille (dossier commun vidé, ligne perdue),
/// il est refait. Les numéros ne repartent donc jamais en arrière. Sous le verrou du journal : aucun appel ne s'y note pendant ce temps.
fn refaire_le_journal(lieux: &Lieux) {
    let prive = lieux.journal.join("appels.jsonl");
    let taille = |fichier: PathBuf| fs::metadata(fichier).map(|m| m.len()).ok();
    if !prive.is_file() {
        return;
    }
    let Ok(_verrou) = verrou(lieux) else { return };
    if taille(prive.clone()) != taille(lieux.suite.join("appels.jsonl")) && let Ok(journal) = fs::read_to_string(&prive) {
        deposer(lieux, "appels.jsonl", &journal);
    }
}

/// Ajoute au journal commun la ligne qu'on vient de noter dans celui de l'outil. Appelé sous le verrou du journal.
pub(crate) fn noter(lieux: &Lieux, ligne: &str) {
    let _ = fs::create_dir_all(&lieux.suite)
        .and_then(|()| OpenOptions::new().create(true).append(true).open(lieux.suite.join("appels.jsonl")))
        .and_then(|mut journal| journal.write_all(ligne.as_bytes()));
}

/// L'adresse d'appli de l'outil : le lanceur l'ouvre pour ouvrir la fenêtre de l'outil, ou la ramener devant.
const ADRESSE: &str = "references-style:";

/// « Je suis installé ». Pas de « licence » : la personne ne l'a pas encore décidée, et le lanceur accepte qu'elle manque.
/// « lancer » seulement quand l'adresse est inscrite : le lanceur ne reçoit pas une adresse qui ne mène nulle part.
fn fiche(inscrite: bool) -> String {
    let mut fiche = json!({
        // fr: le nom de l'outil, publié tel quel pour le lanceur
        "v": 1, "code": OUTIL, "nom": "Références de style", "quoi": "Library of style references", "version": env!("CARGO_PKG_VERSION"),
        "region": "video", "commande": "reference", "mcp": "reference mcp",
    });
    if inscrite {
        fiche["lancer"] = json!(ADRESSE);
    }
    ligne(&fiche)
}

/// Inscrit l'adresse d'appli dans Windows et la publie : à l'ouverture de la fenêtre, qui est le programme qui appelle. Pour le
/// compte de la personne seulement (HKCU, sans droits d'administrateur), avec le reg.exe de Windows. Windows lancera la fenêtre
/// pour cette adresse (avec « open » et l'adresse reçue, dont elle ne prend rien).
/// Hors de Windows il n'y a rien où l'inscrire (REFERENCES_REG : un autre programme, pour les essais). Un refus ne gêne rien.
/// Pour la retirer : reg delete HKCU\Software\Classes\references-style /f
pub fn inscrire(lieux: &Lieux) {
    let Some(reg) = env::var_os("REFERENCES_REG").or_else(|| cfg!(windows).then(|| "reg".into())) else { return };
    let Ok(programme) = env::current_exe() else { return };
    let cle = r"HKCU\Software\Classes\references-style";
    let (lancement, commande) = (format!(r"{cle}\shell\open\command"), format!("\"{}\" open \"%1\"", programme.display()));
    // fr: le nom de l'outil, tel que Windows le montre pour son adresse
    let ecritures: [&[&str]; 3] = [&[cle, "/ve", "/d", "URL:Références de style"], &[cle, "/v", "URL Protocol", "/d", ""], &[&lancement, "/ve", "/d", &commande]];
    let ecrite = |ecriture: &&[&str]| Command::new(&reg).arg("add").args(*ecriture).arg("/f").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|fin| fin.success());
    if ecritures.iter().all(ecrite) {
        deposer(lieux, "fiche.json", &fiche(true));
    }
}

/// Dépose ce que le lanceur lit de cet outil : sa fiche (« je suis installé »), sa notice pour une IA, ce qui attend la personne,
/// ses projets et le journal des appels. Au lancement du programme, puis dès que quelque chose a pu changer.
// ponytail: chaque publication relit la bibliothèque ; garder en mémoire ce qui est publié si un jour ça pèse.
pub fn publier(lieux: &Lieux) {
    // L'adresse d'appli reste dans la fiche une fois inscrite : la fenêtre fermée, c'est par elle que le lanceur rouvre l'outil.
    let inscrite = lire_json(&lieux.suite.join("fiche.json")).is_some_and(|publiee| publiee["lancer"] == ADRESSE);
    deposer(lieux, "fiche.json", &fiche(inscrite));
    deposer(lieux, "notice.md", NOTICE);
    refaire_le_journal(lieux);
    // Hors d'une bibliothèque, on ne sait pas ce qui attend : ce qui est publié reste tel quel.
    let Ok(fiches) = references(&lieux.depot) else { return };
    let codes = codes(lieux);
    if let Some(liste) = attentes(lieux, &fiches, &codes) {
        // « maj » ne change que si la liste change.
        if lire_json(&lieux.suite.join("attente.json")).is_none_or(|publiee| publiee["attentes"] != json!(liste)) {
            deposer(lieux, "attente.json", &ligne(&json!({ "v": 1, "maj": maintenant().0, "attentes": liste })));
        }
    }
    deposer(lieux, "projets.json", &ligne(&json!({ "v": 1, "projets": projets(lieux, &fiches, &codes) })));
}

/// La fenêtre dit qu'elle tourne : le numéro de son processus, que le lanceur vérifie, et depuis quand.
pub fn vivant(lieux: &Lieux) {
    deposer(lieux, "vivant.json", &ligne(&json!({ "v": 1, "pid": std::process::id(), "depuis": maintenant().0 })));
}

/// La fenêtre se ferme : elle retire le fichier qui disait qu'elle tournait.
pub fn eteint(lieux: &Lieux) {
    let _ = fs::remove_file(lieux.suite.join("vivant.json"));
}
