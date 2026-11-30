//! Un tableau Pinterest lié à une référence : c'est de lui que viennent ses épingles. gallery-dl lit le tableau sans rien
//! télécharger ; seules les images des épingles pas encore prises sont ensuite téléchargées, une fois chacune.
//! « pinterest.json », dans la référence, garde le tableau et les épingles prises : le fichier de l'outil Node.

use crate::bibliotheque::{a_completer, textes_de};
use crate::fiches::deplacer;
use crate::import::{du_web, entrer, est_une_image};
use crate::{Lieux, Rendu, Souci, dire, ecrire_json, reference_nommee, references};
use serde_json::{Map, Value, json};
use std::env;
use std::path::Path;
use std::process::{Command, Stdio};

/// Ce qu'une synchronisation a fait pour une référence.
pub struct Prises {
    pub nom: String,
    pub tableau: String,
    /// Les images entrées, par nom.
    pub nouvelles: Vec<String>,
    /// Les épingles du tableau déjà prises avant.
    pub deja: usize,
    /// Les épingles qui ne sont pas entrées : leur numéro, et pourquoi. Elles seront retentées la fois suivante.
    pub refusees: Vec<(String, String)>,
    /// Ce que le tableau montre d'autre que des images : vidéos, sons, textes.
    pub ignorees: usize,
}

/// L'adresse d'un tableau, rangée proprement : « https://<pinterest>/<compte>/<tableau>/ », sans ce qui suit. Rien si ce n'en est pas une.
fn tableau_de(adresse: &str) -> Option<String> {
    let adresse = adresse.trim();
    let suite = adresse.get(..8).filter(|debut| debut.eq_ignore_ascii_case("https://")).map(|_| &adresse[8..])?;
    let mut morceaux = suite.split(['?', '#']).next()?.split('/');
    let hote = morceaux.next()?.to_ascii_lowercase();
    let (compte, tableau) = (morceaux.next()?, morceaux.next()?);
    // Rien après le tableau, sauf une barre : une épingle, une recherche ou une section de tableau n'en sont pas.
    let rien_apres = matches!((morceaux.next(), morceaux.next()), (None, _) | (Some(""), None));
    if !rien_apres || compte.is_empty() || tableau.is_empty() || ["pin", "search", "ideas"].iter().any(|reserve| compte.eq_ignore_ascii_case(reserve)) {
        return None;
    }
    // pinterest.com, fr.pinterest.com, pinterest.fr, pinterest.co.uk : rien d'autre.
    let lettres = |mot: &str, min: usize, max: usize| (min..=max).contains(&mot.len()) && mot.bytes().all(|c| c.is_ascii_lowercase());
    let etiquettes: Vec<&str> = hote.split('.').collect();
    let domaine = match etiquettes.as_slice() {
        [sous, reste @ ..] if reste.first() == Some(&"pinterest") && lettres(sous, 1, usize::MAX) => reste,
        tout => tout,
    };
    let pinterest = match domaine {
        ["pinterest", pays] => lettres(pays, 2, 3),
        ["pinterest", "co", pays] => lettres(pays, 2, 2),
        _ => false,
    };
    pinterest.then(|| format!("https://{hote}/{compte}/{tableau}/"))
}

/// Ce que « pinterest.json » dit d'une référence : rien s'il n'existe pas encore, un refus s'il ne se lit pas.
fn etat(depot: &Path, nom: &str) -> Rendu<Map<String, Value>> {
    a_completer(depot, &format!("references/{nom}/pinterest.json"), &dire!("The Pinterest board of {nom} cannot be read.", "Le tableau Pinterest de {nom} est illisible."))
}

/// Lie un tableau Pinterest à une référence : c'est de lui que viendront ses épingles. Les épingles déjà prises restent notées.
pub fn lier(depot: &Path, nom: &str, adresse: &str) -> Rendu<String> {
    reference_nommee(depot, nom)?;
    let tableau = tableau_de(adresse)
        .ok_or_else(|| Souci::new(dire!("This is not the address of a Pinterest board: {adresse}", "Ce n'est pas l'adresse d'un tableau Pinterest : {adresse}"), dire!("It looks like https://www.pinterest.com/<account>/<board>/", "Elle ressemble à https://www.pinterest.com/<compte>/<tableau>/")))?;
    let epingles = etat(depot, nom)?.get("epingles").cloned().unwrap_or_else(|| json!([]));
    ecrire_json(&depot.join(format!("references/{nom}/pinterest.json")), &json!({ "tableau": tableau, "epingles": epingles }))?;
    Ok(tableau)
}

/// Une épingle du tableau : son numéro, l'adresse de son image, sa page.
type Epingle = (String, String, String);

/// Range dans la référence les épingles pas encore prises, et complète le bilan : les images entrées, les épingles déjà prises, les refus.
/// Le numéro d'une épingle prise reste noté dans pinterest.json, même si son image est retirée ensuite : elle ne revient pas.
fn epingler(lieux: &Lieux, mut bilan: Prises, mut etat: Map<String, Value>, epingles: &[Epingle]) -> Rendu<Prises> {
    let nom = bilan.nom.as_str();
    let mut prises = etat.get("epingles").map(textes_de).unwrap_or_default();
    let (mut deja, mut a_prendre): (Vec<&String>, Vec<&Epingle>) = (Vec::new(), Vec::new());
    for epingle in epingles {
        let id = &epingle.0;
        // Le numéro vient de ce que gallery-dl a lu sur le web : seuls des lettres, des chiffres, « _ » et « - » sont notés.
        if !(1..=80).contains(&id.len()) || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
            bilan.refusees.push((id.clone(), dire!("it is not a pin number", "ce n'est pas un numéro d'épingle")));
        } else if prises.contains(id) {
            if !deja.contains(&id) {
                deja.push(id);
            }
        } else if !a_prendre.iter().any(|autre| &autre.0 == id) {
            a_prendre.push(epingle);
        }
    }
    bilan.deja = deja.len();
    // Rien à prendre : rien n'est lancé. Surtout pas « entrer » sans adresse, qui viderait le dossier à trier.
    if a_prendre.is_empty() {
        return Ok(bilan);
    }
    // La même image pour deux épingles n'est téléchargée qu'une fois ; son lien est la page de la dernière.
    let mut origines: Vec<(String, String)> = Vec::new();
    for (_, image, page) in &a_prendre {
        match origines.iter_mut().find(|(adresse, _)| adresse == image) {
            Some(origine) => origine.1 = page.clone(),
            None => origines.push((image.clone(), page.clone())),
        }
    }
    let adresses: Vec<String> = origines.iter().map(|(adresse, _)| adresse.clone()).collect();
    let r = entrer(lieux, &adresses, Some(nom), Some("pinterest"), None, &origines, deplacer)?;
    // Une épingle refusée n'est pas notée : elle sera retentée.
    for (id, image, _) in a_prendre {
        match r.refusees.iter().find(|(adresse, _)| adresse == image) {
            Some((_, raison)) => bilan.refusees.push((id.clone(), raison.clone())),
            None => prises.push(id.clone()),
        }
    }
    etat.insert("epingles".into(), json!(prises));
    ecrire_json(&lieux.depot.join(format!("references/{nom}/pinterest.json")), &Value::Object(etat))?;
    bilan.nouvelles = r.images;
    Ok(bilan)
}

/// Ce que gallery-dl lit d'un tableau (« -J » : il le décrit en JSON, sans rien télécharger), ou pourquoi il n'a pas pu.
fn lire_tableau(tableau: &str) -> Rendu<Vec<Value>> {
    let programme = env::var_os("GALLERY_DL").unwrap_or_else(|| "gallery-dl".into());
    // ponytail: gallery-dl est attendu sans limite de temps, comme dans l'outil Node ; lui donner un délai si un tableau reste un jour sans réponse.
    let r = Command::new(&programme).args(["-J", tableau]).stdin(Stdio::null()).output().map_err(|_| Souci::new(
        dire!("gallery-dl not found ({}).", "gallery-dl introuvable ({}).", programme.to_string_lossy()),
        dire!("Install it: winget install mikf.gallery-dl, then reopen the terminal.", "Installe-le : winget install mikf.gallery-dl, puis rouvre le terminal."),
    ))?;
    let lus = serde_json::from_slice::<Vec<Value>>(&r.stdout).ok();
    // -1 : gallery-dl dit lui-même ce qui a cassé.
    let panne = lus.iter().flatten().find(|message| message[0] == -1).map(|message| format!("{} {}", texte(&message[1]["error"]), texte(&message[1]["message"])));
    match lus {
        Some(lus) if r.status.success() && panne.is_none() => Ok(lus),
        _ => {
            let derniere = |ecrit: &[u8]| String::from_utf8_lossy(ecrit).lines().map(str::trim).rfind(|ligne| !ligne.is_empty()).map(String::from);
            let dit = panne.or_else(|| derniere(&r.stderr)).or_else(|| derniere(&r.stdout)).unwrap_or_else(|| dire!("no message", "aucun message"));
            Err(Souci::new(
                dire!("gallery-dl could not read the board {tableau}: {dit}", "gallery-dl n'a pas pu lire le tableau {tableau} : {dit}"),
                dire!("The board must be public (visible without being signed in to Pinterest). If it is, update gallery-dl.", "Le tableau doit être public (visible sans être connecté à Pinterest). S'il l'est, mets gallery-dl à jour."),
            ))
        }
    }
}

/// Un texte ou un nombre, tel qu'on l'écrit ; vide pour le reste.
fn texte(valeur: &Value) -> String {
    match valeur {
        Value::String(texte) => texte.clone(),
        Value::Number(nombre) => nombre.to_string(),
        _ => String::new(),
    }
}

/// Prend les nouvelles épingles des tableaux liés à ces références ; sans nom, de toutes celles qui ont un tableau.
/// Vidéos, sons et textes d'épingles sont ignorés. Tout est vérifié avant de rien lancer ; un tableau mal lu arrête la suite.
pub fn synchroniser(lieux: &Lieux, noms: &[String]) -> Rendu<Vec<Prises>> {
    let toutes: Vec<String>;
    let noms = if noms.is_empty() {
        toutes = references(&lieux.depot)?.into_iter().map(|fiche| fiche.nom).filter(|nom| lieux.depot.join("references").join(nom).join("pinterest.json").is_file()).collect();
        &toutes
    } else {
        noms
    };
    let mut lies = Vec::new();
    for nom in noms {
        reference_nommee(&lieux.depot, nom)?;
        let lu = etat(&lieux.depot, nom)?;
        let note = lu.get("tableau").and_then(Value::as_str).unwrap_or("");
        let lier = dire!("reference link {nom} --pinterest https://www.pinterest.com/<account>/<board>/", "reference link {nom} --pinterest https://www.pinterest.com/<compte>/<tableau>/");
        if note.is_empty() {
            return Err(Souci::new(dire!("No Pinterest board is linked to {nom}.", "Aucun tableau Pinterest n'est lié à {nom}."), dire!("Link it first: {lier}", "Lie-le d'abord : {lier}")));
        }
        // Ce qui est noté dans le fichier part vers un programme : seule l'adresse d'un tableau y va.
        let tableau = tableau_de(note).ok_or_else(|| Souci::new(dire!("What is noted for {nom} is not the address of a Pinterest board: {note}", "Ce qui est noté pour {nom} n'est pas l'adresse d'un tableau Pinterest : {note}"), dire!("Link it again: {lier}", "Lie-le de nouveau : {lier}")))?;
        lies.push((nom, tableau, lu));
    }

    let plusieurs = lies.len() > 1;
    let mut faites = Vec::new();
    for (rang, (nom, tableau, etat)) in lies.into_iter().enumerate() {
        if plusieurs {
            // ponytail: si un tableau casse, le bilan des précédents n'est pas rendu (leurs images sont rangées) ; rendre un bilan partiel si ça gêne.
            dire(&format!("{}/{} {nom}", rang + 1, noms.len()));
        }
        let lus = lire_tableau(&tableau)?;
        // 3 : un fichier d'épingle, avec son adresse et sa fiche.
        let fichiers: Vec<&Value> = lus.iter().filter(|message| message[0] == 3).collect();
        let epingles: Vec<Epingle> = fichiers.iter().filter_map(|message| {
            let adresse = message[1].as_str().filter(|adresse| du_web(adresse) && est_une_image(Path::new(adresse.split(['?', '#']).next().unwrap_or(""))))?;
            // Une épingle à plusieurs pages : chaque page a son numéro.
            let (id, page) = (texte(&message[2]["id"]), [texte(&message[2]["media_id"]), texte(&message[2]["page_id"])].into_iter().find(|page| !page.is_empty()));
            let numero = if let Some(page) = page.filter(|_| !id.is_empty()) { format!("{id}_{page}") } else { id.clone() };
            Some((numero, adresse.to_string(), format!("https://www.pinterest.com/pin/{id}/")))
        }).collect();
        let bilan = Prises { nom: nom.clone(), tableau, nouvelles: Vec::new(), deja: 0, refusees: Vec::new(), ignorees: fichiers.len() - epingles.len() };
        faites.push(epingler(lieux, bilan, etat, &epingles)?);
    }
    Ok(faites)
}
