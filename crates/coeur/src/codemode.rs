//! Le « Code mode » de la suite Studio (convention 0.2 du 29 novembre 2026) : qui appelle, par quel rôle, et le journal des appels.
//! Le journal est un fichier du PC : une ligne JSON par appel, ajoutée à la fin, jamais réécrite.
//! Rien de privé n'y entre : ni titre, ni texte, ni chemin. Seulement des comptes et des noms de commandes.

use crate::ajout::maintenant;
use crate::api::{Commande, appeler, catalogue, commande, verifier_appel};
use crate::mots::{self, OPTIONS, PRESENTATION, VERBES, ancien, entendus, officiel};
use crate::{Lieux, Rendu, Souci, ecrire_json, langue, lire_json, references};
use serde_json::{Value, json};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Le code de cet outil dans la suite : Références de style.
pub const OUTIL: &str = "RS";
const INCONNU: &str = "inconnu";

/// Ce que l'appelant dit de lui, et par où il arrive. Ce qu'il ne dit pas vaut « inconnu » : l'appel passe quand même.
pub struct Appelant {
    pub ia: String,
    pub pour: String,
    pub role: String,
    pub raison: String,
    porte: Porte,
}

/// Par où l'appel arrive : la commande, ou le serveur MCP d'une appli branchée.
#[derive(Clone, Copy, PartialEq)]
pub enum Porte {
    Commande,
    Mcp,
}

/// Sur une ligne, sans blanc autour, 200 caractères au plus : ce qui vient de l'appelant ne déforme pas le journal.
fn une_ligne(dit: &str) -> String {
    dit.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect()
}

impl Appelant {
    /// Ce que l'appelant dit de lui, dans l'ordre --ai, --for, --role, --reason : l'option de sa ligne d'abord, sinon la variable
    /// SUITE_AI, SUITE_FOR, SUITE_ROLE, SUITE_REASON, sinon l'ancienne (SUITE_IA, SUITE_POUR, SUITE_RAISON). Une variable vide ne dit rien.
    /// Les mêmes dans tous les outils de la suite. Le rôle se garde sous son ancien nom, qu'il soit dit en anglais ou non.
    pub fn nouveau(porte: Porte, options: [Option<String>; 4]) -> Appelant {
        let mut options = options.into_iter();
        let variable = |mot: &str| std::env::var(format!("SUITE_{}", mot.to_uppercase())).ok().filter(|dit| !dit.trim().is_empty());
        let mut dit = |mot: &str| {
            let dit = options.next().flatten().or_else(|| variable(officiel(PRESENTATION, mot))).or_else(|| variable(mot));
            dit.map(|v| une_ligne(&v)).filter(|v| !v.is_empty()).unwrap_or_else(|| INCONNU.into())
        };
        let (ia, pour, role, raison) = (dit("ia"), dit("pour"), dit("role"), dit("raison"));
        Appelant { ia, pour, role: ancien(mots::ROLES, &role).to_string(), raison, porte }
    }

    /// Par la commande, qui ne dit rien de lui est la personne dans son terminal : rien ne lui est fermé, et ses appels ne sont pas notés.
    /// Par le MCP, ce n'est jamais elle : une appli s'est branchée.
    fn est_la_personne(&self) -> bool {
        self.porte == Porte::Commande && [&self.ia, &self.pour, &self.role, &self.raison].iter().all(|dit| *dit == INCONNU)
    }

    /// Le nom que l'appli branchée donne d'elle-même, quand SUITE_IA n'a rien dit.
    pub fn se_nomme(&mut self, appli: &str) {
        let appli = une_ligne(appli);
        if !appli.is_empty() {
            self.ia = appli;
        }
    }
}

/// Les rôles de la convention : les mêmes noms dans tous les outils de la suite.
pub const ROLES: [&str; 7] = ["lecture", "parallaxe", "animation", "carte", "images", "assistant", "pilote"];

/// Les catégories qu'un rôle ouvre dans cet outil. Les studios viennent y chercher un style : ils lisent.
/// L'assistant propose des textes et dépose ce que la personne désigne. Le pilote change aussi la bibliothèque.
fn ouvertes(role: &str) -> Option<&'static [&'static str]> {
    match role {
        "lecture" | "parallaxe" | "animation" | "carte" | "images" => Some(&["lire"]),
        "assistant" => Some(&["lire", "proposer", "deposer"]),
        "pilote" => Some(&["lire", "proposer", "deposer", "monter"]),
        _ => None,
    }
}

/// Le rôle d'un appelant qui ne dit pas le sien.
const SANS_ROLE: &str = "assistant";

/// Le rôle qui s'applique à cet appelant ; rien quand tout lui est ouvert. Sans rôle dit, c'est un assistant.
fn role_de(qui: &Appelant) -> Option<&str> {
    match qui.role.as_str() {
        _ if qui.est_la_personne() => None,
        INCONNU => Some(SANS_ROLE),
        role => Some(role),
    }
}

/// Les commandes que cet appelant peut lancer : c'est tout ce qu'on lui annonce.
pub fn commandes_ouvertes(qui: &Appelant) -> Vec<Commande> {
    let toutes = catalogue();
    match role_de(qui) {
        None => toutes,
        Some(role) => toutes.into_iter().filter(|c| ouvertes(role).is_some_and(|o| o.contains(&c.categorie))).collect(),
    }
}

/// Ce que cet appel demande : comment le nommer, sa catégorie, et s'il porte un geste qui reste celui de la personne.
/// Une commande qui lit devient un changement dès qu'on lui donne de quoi supprimer ou réécrire.
pub(crate) fn demande(c: &Commande, arguments: &Value) -> (String, &'static str, bool) {
    // Un drapeau à faux ne demande rien.
    let donne = |cle: &&&str| arguments.get(**cle).is_some_and(|v| !v.is_null() && *v != false);
    // On le nomme par les mots qu'une IA tape : le verbe et l'option en anglais.
    let nomme = |argument: &str| format!("{} --{}", officiel(VERBES, c.nom), officiel(OPTIONS, argument).replace('_', "-"));
    if let Some(geste) = c.gestes.iter().find(donne) {
        return (nomme(geste), c.categorie, true);
    }
    match c.reserves.iter().find(donne) {
        Some(reserve) => (nomme(reserve), "monter", false),
        None => (officiel(VERBES, c.nom).to_string(), c.categorie, false),
    }
}

/// Le refus, si le rôle de l'appelant n'ouvre pas cet appel : ce qu'on lui dit, et ce qu'en garde le journal.
/// Les rôles et les catégories s'y disent en anglais : ce sont les mots que l'appelant tape.
fn refus(qui: &Appelant, quoi: &str, categorie: &str, geste: bool) -> Option<(Souci, String)> {
    let role = role_de(qui)?;
    let en_anglais = |table, mots: &[&str]| mots.iter().map(|mot| officiel(table, mot)).collect::<Vec<_>>().join(", ");
    let Some(ouvertes) = ouvertes(role) else {
        return Some((Souci::ferme(dire!("Unknown role: {role}", "Rôle inconnu : {role}"), dire!("Roles: {}.", "Rôles : {}.", en_anglais(mots::ROLES, &ROLES))), "nothing: unknown role".into()));
    };
    let role = officiel(mots::ROLES, role);
    if geste {
        return Some((Souci::ferme(dire!("“{quoi}” stays the person's gesture: no role opens it.", "« {quoi} » reste le geste de la personne : aucun rôle ne l'ouvre."),
            mot!("They do it themselves, in the page or with the command.", "Elle le fait elle-même, dans la page ou par la commande.")), "nothing: the person's gesture".into()));
    }
    if ouvertes.contains(&categorie) {
        return None;
    }
    let il_faut = dire!("“{quoi}” is in “{}”: it takes the role {}. The person chooses the role when plugging the tool in.", "« {quoi} » est dans « {} » : il faut le rôle {}. La personne choisit le rôle en branchant l'outil.",
        officiel(mots::CATEGORIES, categorie), if categorie == "monter" { "pilot" } else { mot!("assistant or pilot", "assistant ou pilot") });
    let sans_le_dire = if qui.role == INCONNU { mot!(", that of a caller who does not say their role", ", celui d'un appelant qui ne dit pas son rôle") } else { "" };
    Some((Souci::ferme(dire!("“{quoi}” is closed to role “{role}”{sans_le_dire}.", "« {quoi} » est fermé au rôle « {role} »{sans_le_dire}."),
        dire!("This role opens: {}. {il_faut}", "Ce rôle ouvre : {}. {il_faut}", en_anglais(mots::CATEGORIES, ouvertes))), format!("nothing: closed to role {role}")))
}

/// Les mots d'un compte, l'anglais et le français côte à côte : un, plusieurs, puis un, plusieurs.
/// Le journal écrit l'anglais ; il écrivait le français avant le 30 novembre 2026, et c'est le français que lit qui l'a demandé.
const COMPTES: [[&str; 4]; 25] = [
    ["image", "images", "image", "images"], ["sheet", "sheets", "fiche", "fiches"], ["group", "groups", "groupe", "groupes"], ["clip", "clips", "extrait", "extraits"],
    ["line", "lines", "ligne", "lignes"], ["call", "calls", "appel", "appels"], ["text", "texts", "texte", "textes"], ["proposal", "proposals", "proposition", "propositions"],
    ["change", "changes", "changement", "changements"], ["command", "commands", "commande", "commandes"], ["user guide", "user guides", "mode d'emploi", "modes d'emploi"],
    ["tool", "tools", "outil", "outils"], ["refusal", "refusals", "refus", "refus"],
    ["reference", "references", "référence", "références"], ["category", "categories", "catégorie", "catégories"], ["result", "results", "résultat", "résultats"], // fr: la table, les deux langues côte à côte
    ["photo found", "photos found", "photo trouvée", "photos trouvées"], ["credit", "credits", "crédit", "crédits"], ["role", "roles", "rôle", "rôles"], // fr: la table
    ["video added", "videos added", "vidéo déposée", "vidéos déposées"], ["text added", "texts added", "texte déposé", "textes déposés"], // fr: la table
    ["image added", "images added", "image déposée", "images déposées"], ["reference sorted", "references sorted", "référence rangée", "références rangées"], // fr: la table
    ["item taken", "items taken", "élément pris", "éléments pris"], ["file added", "files added", "fichier déposé", "fichiers déposés"], // fr: la table
];

/// Ce que note un appel qui n'a rien pris, de même : l'anglais, puis l'ancien français. Les plus longs d'abord : « nothing » commence les autres.
const RIENS: [[&str; 2]; 4] = [
    ["nothing: unknown role", "rien : rôle inconnu"], ["nothing: the person's gesture", "rien : geste de la personne"], // fr: la table
    ["nothing: closed to role ", "rien : fermé au rôle "], ["nothing", "rien"], // fr: la table
];

fn compte_en(n: u64, mot: &str, francais: bool) -> String {
    let [un, plusieurs, seul, nombreux] = COMPTES.iter().find(|rang| rang[0] == mot).expect("un mot de la table COMPTES");
    if francais { format!("{n} {}", if n > 1 { nombreux } else { seul }) } else { format!("{n} {}", if n == 1 { un } else { plusieurs }) }
}

/// Un compte tel que le journal l'écrit, en anglais quelle que soit la langue de l'appel : « 0 references », « 1 image added ».
/// Le nombre d'abord, c'est lui que le tableau de bord additionne.
pub fn note(n: u64, mot: &str) -> String {
    compte_en(n, mot, false)
}

/// Le même compte pour qui lit, dans sa langue : « 2 références », « 2 references ».
pub fn compte(n: u64, mot: &str) -> String {
    compte_en(n, mot, langue::francais())
}

/// Le « pris » d'une ligne du journal pour qui lit, dans sa langue : celui d'une ancienne ligne (en français) comme celui d'une nouvelle.
fn pris_lu(pris: &str) -> String {
    let francais = langue::francais();
    if let Some((n, mot)) = pris.split_once(' ').and_then(|(n, mot)| Some((n.parse::<u64>().ok()?, mot))) {
        return COMPTES.iter().find(|rang| rang.contains(&mot)).map_or_else(|| pris.to_string(), |rang| compte_en(n, rang[0], francais));
    }
    for [anglais, ancien] in RIENS {
        if let Some(role) = pris.strip_prefix(anglais).or_else(|| pris.strip_prefix(ancien)) {
            // Ce qui suit est un rôle : l'ancien journal l'écrivait en français.
            return format!("{}{}", if francais { ancien } else { anglais }, officiel(mots::ROLES, role));
        }
    }
    pris.to_string()
}

fn longueur(liste: &Value) -> u64 {
    liste.as_array().map_or(0, |l| l.len() as u64)
}

/// Ce que l'appelant a reçu ou déposé, en quelques mots. Jamais un nom ni un texte : un compte.
fn pris(nom: &str, arguments: &Value, r: &Value) -> String {
    let nombre = |cle: &str| r[cle].as_u64().unwrap_or(0);
    let somme = |liste: &str, cle: &str| r[liste].as_array().map_or(0, |l| l.iter().map(|e| e[cle].as_u64().unwrap_or(0)).sum());
    match nom {
        "liste" => note(longueur(&r["references"]), "reference"),
        "categories" => note(longueur(&r["categories"]), "category"),
        "images" => note(somme("rangs", "nombre"), "image"),
        "fiche" => note(1, "sheet"),
        "groupes" => note(longueur(&r["groupes"]), "group"),
        "chercher" => note(longueur(&r["images"]) + longueur(&r["groupes"]), "result"),
        "commons" => note(longueur(&r["photos"]), "photo found"),
        "credits" => note(nombre("photos"), "credit"),
        "extraits" => note(longueur(&r["extraits"]), "clip"),
        "etat" => note(longueur(&r["lignes"]), "line"),
        "appels" => note(r["chiffres"]["appels"].as_u64().unwrap_or(0), "call"),
        "roles" => note(longueur(&r["roles"]), "role"),
        // Donner seulement l'image, c'est lire son texte ; lui donner des mots, c'est en proposer un.
        "decrire" if arguments.as_object().is_none_or(|a| a.keys().all(|cle| cle == "image")) => note(1, "text"),
        "noter" if arguments.as_object().is_none_or(|a| a.keys().all(|cle| cle == "nom")) => note(1, "sheet"),
        "decrire" | "grouper" | "planche" | "noter" => note(1, "proposal"),
        "ajouter" if r["video"] == true => note(1, "video added"),
        "ajouter" => note(1, "text added"),
        "lot" => note(longueur(&r["ajoutees"]), "video added"),
        "importer" | "prendre" => note(longueur(&r["images"]), "image added"),
        "synchroniser" => note(somme("tableaux", "nouvelles"), "image added"),
        "ranger" => note(nombre("nombre"), "reference sorted"),
        "provenance" => note(nombre("nombre"), "image"),
        "decouper" => note(longueur(&r["images"]), "image"),
        "transcrire" => note(nombre("lignes"), "line"),
        _ => note(1, "change"),
    }
}

/// Le numéro du dernier appel noté : la fin du journal suffit, une ligne tient largement dans 4 Ko.
fn dernier_numero(journal: &mut File) -> io::Result<u64> {
    let taille = journal.metadata()?.len();
    journal.seek(SeekFrom::Start(taille.saturating_sub(4096)))?;
    let mut fin = Vec::new();
    journal.read_to_end(&mut fin)?;
    let fin = String::from_utf8_lossy(&fin);
    Ok(fin.lines().rev().find_map(|l| serde_json::from_str::<Value>(l).ok()?["id"].as_str()?.rsplit('-').next()?.parse().ok()).unwrap_or(0))
}

// Les codes de projet. Dans cet outil, le « projet » de la convention est une référence : une vidéo, une collection, une planche.

fn code(numero: u64) -> String {
    format!("{OUTIL}-P{numero:02}")
}

fn est_un_code(texte: &str) -> bool {
    texte.strip_prefix(OUTIL).and_then(|reste| reste.strip_prefix("-P")).is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
}

/// Le code d'un projet chez un autre outil de la suite : deux caractères, « -P », un numéro. SC-P03, A3-P12.
pub(crate) fn code_d_ailleurs(texte: &str) -> bool {
    let Some((outil, numero)) = texte.split_once("-P") else { return false };
    outil != OUTIL && outil.len() == 2 && outil.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) && !numero.is_empty() && numero.bytes().all(|c| c.is_ascii_digit())
}

/// La planche qui porte ce code de projet, donné par l'outil d'où vient le film.
fn nom_de_l_origine(lieux: &Lieux, code: &str) -> Option<String> {
    references(&lieux.depot).ok()?.into_iter().find(|f| f.texte("origine") == code).map(|f| f.nom)
}

/// Le registre des codes : le numéro de chaque référence, par son nom. Il vit à côté du journal, sur le PC : la bibliothèque n'en porte rien.
/// Un nom n'en sort jamais, même quand la référence part : son numéro ne se redonne donc pas.
// ponytail: une référence renommée par l'ancien outil Node perd son code (elle en reçoit un neuf). Plus de souci quand Node s'éteint (C261).
type Registre = BTreeMap<String, u64>;

/// Sous le verrou du journal : lit le registre, le laisse changer, et l'écrit s'il a changé.
/// Rien si le registre ne peut pas s'écrire, ou s'il est là mais illisible : un fichier qu'on ne sait pas lire ne se réécrit pas.
fn avec_le_registre<T>(lieux: &Lieux, geste: impl FnOnce(&mut Registre) -> T) -> Option<T> {
    fs::create_dir_all(&lieux.journal).ok()?;
    let verrou = OpenOptions::new().create(true).truncate(false).write(true).open(lieux.journal.join("appels.verrou")).ok()?;
    verrou.lock().ok()?;
    let fichier = lieux.journal.join("projets.json");
    let mut registre: Registre = if fichier.exists() {
        lire_json(&fichier)?["codes"].as_object()?.iter().map(|(nom, n)| Some((nom.clone(), n.as_u64()?))).collect::<Option<_>>()?
    } else {
        Registre::new()
    };
    let avant = registre.clone();
    let rendu = geste(&mut registre);
    if registre != avant {
        ecrire_json(&fichier, &json!({ "codes": registre })).ok()?;
    }
    Some(rendu)
}

/// Les codes des références, par nom. Celle qui n'en a pas en reçoit un, dans l'ordre où elles sont arrivées (leur date d'ajout,
/// puis leur nom). Un code est donné une fois : il ne change plus, et le numéro d'une référence partie ne se redonne pas.
/// Sans registre, pas de codes : aucun appel n'échoue pour ça.
pub(crate) fn codes(lieux: &Lieux) -> BTreeMap<String, String> {
    let Ok(mut fiches) = references(&lieux.depot) else { return BTreeMap::new() };
    fiches.sort_by(|a, b| (a.texte("ajoute_le"), &a.nom).cmp(&(b.texte("ajoute_le"), &b.nom)));
    avec_le_registre(lieux, |registre| {
        for f in &fiches {
            if !registre.contains_key(&f.nom) {
                registre.insert(f.nom.clone(), registre.values().max().map_or(1, |dernier| dernier + 1));
            }
        }
        registre.iter().map(|(nom, n)| (nom.clone(), code(*n))).collect()
    })
    .unwrap_or_default()
}

/// Une référence renommée garde son code : il suit son nouveau nom.
// ponytail: si le nouveau nom est celui d'une référence partie, le numéro de celle-ci sort du registre ; garder les partis à part si ça compte un jour.
pub(crate) fn suivre(lieux: &Lieux, ancien: &str, nouveau: &str) {
    avec_le_registre(lieux, |registre| {
        if let Some(numero) = registre.remove(ancien) {
            registre.insert(nouveau.to_string(), numero);
        }
    });
}

fn est_une_reference(lieux: &Lieux, nom: &str) -> bool {
    !nom.is_empty() && lieux.depot.join("references").join(nom).join("reference.json").is_file()
}

/// Le nom de la référence qui porte ce code, si elle est encore là.
fn nom_du_code(lieux: &Lieux, code: &str) -> Option<String> {
    codes(lieux).into_iter().find(|(nom, c)| c == code && est_une_reference(lieux, nom)).map(|(nom, _)| nom)
}

/// Le code d'une référence, qu'on la désigne par son nom ou déjà par son code.
fn code_de(lieux: &Lieux, designe: &str) -> Option<String> {
    if est_un_code(designe) {
        return nom_du_code(lieux, designe).map(|_| designe.to_string());
    }
    if code_d_ailleurs(designe) {
        return codes(lieux).remove(&nom_de_l_origine(lieux, designe)?);
    }
    if est_une_reference(lieux, designe) { codes(lieux).remove(designe) } else { None }
}

/// Les arguments qui désignent une référence, ou une de ses images (« reference/image.jpg »).
const DESIGNENT: [&str; 8] = ["nom", "planche", "image", "noms", "cibles", "images", "miniature", "styles"];

/// Un code donné à la place d'un nom (RS-P03, ou RS-P03/image.jpg) redevient ce nom, avant que la commande le lise.
pub(crate) fn sans_codes(lieux: &Lieux, arguments: &Value) -> Rendu<Value> {
    let traduit = |texte: &str| -> Rendu<Option<String>> {
        let (tete, suite) = texte.split_once('/').map_or((texte, None), |(tete, suite)| (tete, Some(suite)));
        let nom = if est_un_code(tete) {
            nom_du_code(lieux, tete).ok_or_else(|| Souci::new(dire!("Unknown code: {tete}", "Code inconnu : {tete}"), mot!("“reference list --json” gives the code of each reference.", "« reference list --json » donne le code de chaque référence.")))?
        } else if code_d_ailleurs(tete) {
            // Le code que l'outil d'où vient le film a donné au projet : chaque outil le reprend tel quel.
            nom_de_l_origine(lieux, tete).ok_or_else(|| Souci::new(dire!("Unknown code: {tete}", "Code inconnu : {tete}"), dire!("No board has this code. To give it one: reference board \"<title>\" --origin {tete}", "Aucune planche ne porte ce code. Pour le lui donner : reference board \"<titre>\" --origin {tete}")))?
        } else {
            return Ok(None);
        };
        Ok(Some(suite.map_or(nom.clone(), |suite| format!("{nom}/{suite}"))))
    };
    let mut arguments = arguments.clone();
    for cle in DESIGNENT {
        let textes: Vec<&mut Value> = match arguments.get_mut(cle) {
            Some(Value::Array(liste)) => liste.iter_mut().collect(),
            Some(valeur) => vec![valeur],
            None => Vec::new(),
        };
        for valeur in textes {
            if let Some(nom) = valeur.as_str().map(traduit).transpose()?.flatten() {
                *valeur = nom.into();
            }
        }
    }
    Ok(arguments)
}

/// Le projet qu'un appel vise, s'il n'en vise qu'un : la référence qu'il nomme, ou celle dont il nomme une image.
fn projet_vise(lieux: &Lieux, arguments: &Value) -> Option<String> {
    let tete = |valeur: &Value| valeur.as_str().map(|v| v.split('/').next().unwrap_or(v).to_string());
    let designe = ["nom", "planche", "image", "noms", "cibles"].iter().find_map(|cle| match &arguments[*cle] {
        Value::Array(liste) if liste.len() == 1 => tete(&liste[0]),
        valeur => tete(valeur),
    })?;
    code_de(lieux, &designe)
}

/// Les commandes qui créent une référence : leur réponse dit son nom.
const CREENT: [&str; 3] = ["ajouter", "importer", "planche"];

/// Les commandes faites pour montrer des images : une fiche, une recherche, les images d'un dossier, des photogrammes, un extrait,
/// une planche. Les autres peuvent nommer une image (la liste, une par référence) : elles n'en montrent aucune, et n'en comptent aucune.
const MONTRENT: [&str; 9] = ["fiche", "chercher", "images", "decouper", "capturer", "extraits", "extraire", "regler", "planche"];

/// Un appel, tel que le journal le garde.
pub struct Appel<'a> {
    pub commande: &'a str,
    /// Le code de la référence visée ; rien si l'appel n'en vise pas une (liste, aide, plusieurs à la fois).
    pub projet: Option<String>,
    pub categorie: &'a str,
    pub resultat: &'a str,
    pub pris: String,
    pub ms: u64,
    pub passe: Passe,
}

/// Ce qui est passé par un appel (C287) : le texte reçu et le texte rendu, en octets ; les images que la réponse montre à l'IA,
/// et leur poids. L'outil ne compte pas de jetons : le lanceur de la suite les estime, à un seul endroit.
#[derive(Clone, Copy, Default)]
pub struct Passe {
    pub recu: u64,
    pub rendu: u64,
    pub images: u64,
    pub images_octets: u64,
}

/// Ce qu'un refus ou une panne rend : ce qui en est dit, le message puis le geste.
fn dit(souci: &Souci) -> u64 {
    souci.to_string().len() as u64
}

/// Les images que la réponse d'une commande faite pour en montrer donne à regarder : les fichiers image qu'elle nomme et qui sont là,
/// chacun compté une fois, et leur poids.
/// Trois façons de nommer une image : son chemin entier ; « reference/image.jpg », qui est dans le dépôt ; son nom seul, à côté du
/// dossier que la même réponse donne (« dossier_images », ou le « dossier » d'un extrait, dont les dessins sont dans « poses »).
// ponytail: une estimation de ce qu'une IA peut ouvrir, pas de ce qu'elle ouvre ; une autre façon de nommer une image n'est pas comptée.
fn images_montrees(lieux: &Lieux, reponse: &Value) -> (u64, u64) {
    fn voir(lieux: &Lieux, valeur: &Value, dossier: Option<&Path>, vues: &mut BTreeMap<PathBuf, u64>) {
        match valeur {
            Value::String(nom) if crate::import::est_une_image(Path::new(nom)) => {
                let ici = Path::new(nom);
                let depot = nom.split_once('/').map(|(reference, image)| lieux.depot.join("references").join(reference).join("images").join(image));
                let candidats = [Some(ici.to_path_buf()).filter(|c| c.is_absolute()), depot, dossier.map(|d| d.join(ici)), dossier.map(|d| d.join("poses").join(ici))];
                if let Some((fichier, poids)) = candidats.into_iter().flatten().find_map(|c| fs::metadata(&c).ok().filter(|m| m.is_file()).map(|m| (c, m.len()))) {
                    vues.insert(fichier, poids);
                }
            }
            Value::Array(liste) => liste.iter().for_each(|v| voir(lieux, v, dossier, vues)),
            Value::Object(objet) => {
                let le_sien = ["dossier_images", "dossier"].iter().find_map(|cle| objet.get(*cle)?.as_str().map(Path::new).filter(|d| d.is_absolute()));
                objet.values().for_each(|v| voir(lieux, v, le_sien.or(dossier), vues));
            }
            _ => {}
        }
    }
    let mut vues = BTreeMap::new();
    voir(lieux, reponse, None, &mut vues);
    (vues.len() as u64, vues.values().sum())
}

/// Note un appel. Le journal ne fait jamais échouer un appel : s'il ne s'écrit pas, l'appel a quand même eu lieu.
/// Le journal ne compte que les IA et les autres outils : les appels de la personne dans son terminal n'y entrent pas.
pub fn noter(lieux: &Lieux, qui: &Appelant, appel: &Appel) {
    if !qui.est_la_personne() {
        let _ = ecrire(lieux, qui, appel);
        // Le lanceur de la suite montre le titre d'une référence que le journal cite : il est publié aussitôt.
        if appel.projet.is_some() {
            crate::suite::publier(lieux);
        }
    }
}

/// Le verrou du journal, tenu tant qu'on le garde : deux appels au même instant ne prennent pas le même numéro.
pub(crate) fn verrou(lieux: &Lieux) -> io::Result<File> {
    fs::create_dir_all(&lieux.journal)?;
    let verrou = OpenOptions::new().create(true).truncate(false).write(true).open(lieux.journal.join("appels.verrou"))?;
    verrou.lock()?;
    Ok(verrou)
}

/// Note une demande d'aide : le mode d'emploi, ou la description des commandes. Elle ne vise aucun projet.
pub fn noter_l_aide(lieux: &Lieux, qui: &Appelant, commande: &str, pris: String, recu: u64, rendu: u64) {
    noter(lieux, qui, &Appel { commande, projet: None, categorie: "lire", resultat: "ok", pris, ms: 0, passe: Passe { recu, rendu, ..Passe::default() } });
}

fn ecrire(lieux: &Lieux, qui: &Appelant, appel: &Appel) -> io::Result<()> {
    // Un verrou à part : lire le journal n'attend jamais.
    let _verrou = verrou(lieux)?;
    let mut journal = OpenOptions::new().create(true).read(true).append(true).open(lieux.journal.join("appels.jsonl"))?;
    let (quand, t) = maintenant();
    // « pris » commence par son compte : le même en chiffre, pour que le tableau de bord additionne sans relire la phrase.
    let nombre: u64 = appel.pris.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
    let ligne = json!({
        "id": format!("{OUTIL}-{:06}", dernier_numero(&mut journal)? + 1), "quand": quand, "outil": OUTIL, "projet": appel.projet,
        "ia": qui.ia, "pour": qui.pour, "role": officiel(mots::ROLES, &qui.role), "raison": qui.raison,
        // Le verbe, la catégorie et le rôle s'écrivent en anglais, quel que soit le mot que l'appelant a tapé. Les champs ne bougent pas.
        "commande": officiel(VERBES, appel.commande), "categorie": officiel(mots::CATEGORIES, appel.categorie), "resultat": appel.resultat, "pris": appel.pris, "nombre": nombre, "ms": appel.ms, "t": t,
        // Ce qui est passé par l'appel : des octets et des images, que le lanceur change en jetons.
        "recu": appel.passe.recu, "rendu": appel.passe.rendu, "images": appel.passe.images, "images_octets": appel.passe.images_octets,
    });
    let ligne = format!("{ligne}\n");
    journal.write_all(ligne.as_bytes())?;
    // La même ligne dans le dossier commun de la suite, où le lanceur la lit.
    crate::suite::noter(lieux, &ligne);
    Ok(())
}

// Le tableau de bord « Code mode » : le journal relu. Qui est venu, pour quel outil, sur quelle référence, et ce qu'il a pris.

/// Les appels qui ne prennent rien : l'aide, le tableau de bord lui-même, et de quoi brancher un outil.
const AIDES: [&str; 4] = ["schema", "help", "calls", "roles"];

/// Une ligne du journal sous les mots officiels. Le journal n'est jamais réécrit : ses lignes d'avant le 30 novembre 2026 gardent
/// leurs mots français dans le fichier, et se lisent ici comme les nouvelles.
fn en_mots_officiels(mut appel: Value) -> Value {
    if let Some(champs) = appel.as_object_mut() {
        for (champ, table) in [("commande", VERBES), ("categorie", mots::CATEGORIES), ("role", mots::ROLES)] {
            if let Some(mot) = champs.get(champ).and_then(Value::as_str).map(|mot| officiel(table, mot).to_string()) {
                champs.insert(champ.into(), mot.into());
            }
        }
    }
    appel
}
/// Le fil ne montre que les derniers appels.
const FIL: usize = 50;

/// Ce qu'un appel apporte aux chiffres, dans l'ordre : éléments pris, fichiers déposés, propositions, refus.
fn apport(appel: &Value) -> [u64; 4] {
    let n = appel["nombre"].as_u64().unwrap_or(0);
    let (commande, categorie) = (appel["commande"].as_str().unwrap_or(""), appel["categorie"].as_str().unwrap_or(""));
    // Une panne porte le nombre 0 : elle n'ajoute rien.
    match categorie {
        _ if appel["resultat"] == "refuse" => [0, 0, 0, 1],
        _ if AIDES.contains(&commande) => [0; 4],
        // Chercher des photos sur Commons, c'est regarder ce qui existe : rien n'est proposé tant que la personne n'a pas choisi.
        _ if categorie == "read" || commande == "commons" => [n, 0, 0, 0],
        "deposit" => [0, n, 0, 0],
        "propose" => [0, 0, n, 0],
        // Un changement se lit dans le fil.
        _ => [0; 4],
    }
}

/// Le journal résumé, depuis un instant donné (0 : tout). Le journal n'est que lu.
pub(crate) fn tableau(lieux: &Lieux, depuis: u64) -> Value {
    // ponytail: le journal entier est relu à chaque fois ; garder un résumé par jour quand il passera quelques dizaines de milliers de lignes.
    let journal = fs::read_to_string(lieux.journal.join("appels.jsonl")).unwrap_or_default();
    // Une ligne abîmée est sautée : le reste se lit quand même.
    let tous: Vec<Value> = journal.lines().filter_map(|l| serde_json::from_str(l).ok()).map(en_mots_officiels).collect();
    let total = tous.len();
    let appels: Vec<Value> = tous.into_iter().filter(|a| a["t"].as_u64().is_some_and(|t| t >= depuis)).collect();
    let dit = |a: &Value, cle: &str| a[cle].as_str().unwrap_or(INCONNU).to_string();
    let somme = |a: [u64; 4], b: [u64; 4]| [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]];
    let distincts = |cle: &str| appels.iter().map(|a| dit(a, cle)).filter(|v| v != INCONNU).collect::<BTreeSet<_>>().len();

    // Une carte par outil servi et par IA : c'est son dernier passage qui dit son rôle et sa raison.
    let mut venus: BTreeMap<(String, String), (u64, [u64; 4], &Value)> = BTreeMap::new();
    let mut projets: BTreeMap<&str, BTreeMap<String, u64>> = BTreeMap::new();
    for a in &appels {
        let venu = venus.entry((dit(a, "pour"), dit(a, "ia"))).or_insert((0, [0; 4], a));
        *venu = (venu.0 + 1, somme(venu.1, apport(a)), a);
        if let Some(code) = a["projet"].as_str() {
            *projets.entry(code).or_default().entry(dit(a, "pour")).or_default() += 1;
        }
    }
    let mut venus: Vec<_> = venus.into_iter().collect();
    venus.sort_by_key(|(_, (_, _, dernier))| Reverse(dernier["t"].as_u64()));
    let venus: Vec<Value> = venus.into_iter().map(|((pour, ia), (n, [pris, deposes, propositions, refus], dernier))| json!({
        "pour": pour, "ia": ia, "role": dit(dernier, "role"), "raison": dit(dernier, "raison"), "appels": n, "dernier": dernier["quand"], "t": dernier["t"],
        "pris": pris, "deposes": deposes, "propositions": propositions, "refus": refus,
    })).collect();

    // Le titre d'une référence se lit dans la bibliothèque, pas dans le journal : il n'y entre jamais.
    let codes = codes(lieux);
    let titres: BTreeMap<&String, String> = references(&lieux.depot).unwrap_or_default().iter().filter_map(|f| Some((codes.get(&f.nom)?, f.texte("titre").to_string()))).collect();
    let sans_projet = appels.iter().filter(|a| !a["projet"].is_string()).count();
    let mut projets: Vec<_> = projets.into_iter().map(|(code, par)| {
        let mut par: Vec<_> = par.into_iter().collect();
        par.sort_by_key(|(_, n)| Reverse(*n));
        (code, par.iter().map(|(_, n)| n).sum::<u64>(), par)
    }).collect();
    projets.sort_by_key(|(_, n, _)| Reverse(*n));
    let projets: Vec<Value> = projets.into_iter().map(|(code, n, par)| json!({
        "code": code, "titre": titres.get(&code.to_string()).map_or("", String::as_str), "appels": n,
        "par": par.into_iter().map(|(pour, n)| json!({ "pour": pour, "appels": n })).collect::<Vec<_>>(),
    })).collect();

    let [pris, deposes, propositions, refus] = appels.iter().map(apport).fold([0; 4], somme);
    let fil: Vec<Value> = appels.iter().rev().take(FIL).map(|a| json!({
        "id": a["id"], "quand": a["quand"], "t": a["t"], "ia": dit(a, "ia"), "pour": dit(a, "pour"), "projet": a["projet"].as_str(),
        "commande": a["commande"], "categorie": a["categorie"], "pris": pris_lu(a["pris"].as_str().unwrap_or("")), "resultat": a["resultat"],
    })).collect();
    json!({
        "outil": OUTIL,
        "chiffres": { "appels": appels.len(), "total": total, "ia": distincts("ia"), "outils": distincts("pour"), "pris": pris, "deposes": deposes, "propositions": propositions, "refus": refus },
        "venus": venus, "projets": projets, "sans_projet": sans_projet, "fil": fil,
    })
}

// « Brancher un outil » : ce qu'il faut pour choisir qui se branche et par quel rôle.

/// Les autres outils de la suite : leur code, leur nom, leur signe, et le rôle qui leur va d'habitude ici.
/// Ils viennent chercher un style : ils lisent. La personne peut leur en donner un autre en les branchant.
const OUTILS: [[&str; 4]; 9] = [
    // fr: les noms que la personne a donnés à ses outils.
    ["SV", "Studio Vidéo", "🎬", "lecture"], ["SC", "Studio Scénario", "📝", "lecture"], ["SB", "Studio Storyboard", "🎬", "images"],
    ["SI", "Studio Image", "🖼️", "images"], ["SM", "Studio Motion", "🎞️", "animation"], ["A3", "Atelier 3D", "🧊", "lecture"],
    ["SO", "Studio Son", "🎙️", "lecture"], ["SA", "Studio Atlas", "🗺️", "carte"], ["HI", "Hub IA", "🧠", "assistant"],
];
const CATEGORIES: [&str; 4] = ["lire", "proposer", "deposer", "monter"];

/// Qui peut se brancher, ce que chaque rôle ouvre, et le programme à lancer : celui qui tourne.
pub(crate) fn brancher() -> Value {
    let catalogue = catalogue();
    json!({
        "outil": OUTIL,
        // Les rôles, les catégories et les verbes sous les mots que l'outil branché tapera : en anglais.
        "outils": OUTILS.map(|[code, nom, emoji, role]| json!({ "code": code, "nom": nom, "emoji": emoji, "role": officiel(mots::ROLES, role) })),
        "roles": ROLES.map(|role| json!({ "nom": officiel(mots::ROLES, role), "ouvre": ouvertes(role).unwrap_or_default().iter().map(|c| officiel(mots::CATEGORIES, c)).collect::<Vec<_>>() })),
        "categories": CATEGORIES.map(|categorie| json!({
            "nom": officiel(mots::CATEGORIES, categorie),
            "commandes": catalogue.iter().filter(|c| c.categorie == categorie).map(|c| officiel(VERBES, c.nom)).collect::<Vec<_>>(),
        })),
        "sans_role": officiel(mots::ROLES, SANS_ROLE),
        "commande": std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(),
    })
}

/// Note un appel qui n'a pas pu être lancé parce qu'il était mal écrit : c'est une panne, elle compte.
pub fn noter_la_panne(lieux: &Lieux, qui: &Appelant, nom: &str, recu: u64, souci: &Souci) {
    let passe = Passe { recu, rendu: dit(souci), ..Passe::default() };
    noter(lieux, qui, &Appel { commande: nom, projet: None, categorie: commande(nom).map_or("", |c| c.categorie), resultat: "erreur", pris: "nothing".into(), ms: 0, passe });
}

/// La catégorie de cet appel, s'il change ce qui est là alors que sa commande ne le fait pas d'habitude, et le refus si le rôle ne l'ouvre pas.
fn juger(qui: &Appelant, nom: &str, arguments: &Value) -> (&'static str, bool, Option<(Souci, String)>) {
    match commande(nom) {
        Ok(c) => {
            let (quoi, categorie, geste) = demande(&c, arguments);
            (categorie, categorie != c.categorie, refus(qui, &quoi, categorie, geste))
        }
        Err(_) => ("", false, None),
    }
}

/// Avant de rien lancer : l'appel est-il bien écrit, et le rôle de l'appelant l'ouvre-t-il ? Ce qui ne passe pas est noté dans le journal.
pub fn verifier_note(lieux: &Lieux, qui: &Appelant, nom: &str, arguments: &Value, recu: u64) -> Rendu<()> {
    // Les arguments tapés, en anglais ou non, redeviennent ceux du programme ; le verbe, chaque étape le retrouve sous ses deux mots.
    let arguments = &entendus(arguments);
    if let Err(souci) = verifier_appel(nom, arguments) {
        noter_la_panne(lieux, qui, nom, recu, &souci);
        return Err(souci);
    }
    let (categorie, _, ferme) = juger(qui, nom, arguments);
    match ferme {
        Some((souci, pris)) => {
            let projet = if qui.est_la_personne() { None } else { projet_vise(lieux, arguments) };
            noter(lieux, qui, &Appel { commande: nom, projet, categorie, resultat: "refuse", pris, ms: 0, passe: Passe { recu, rendu: dit(&souci), ..Passe::default() } });
            Err(souci)
        }
        None => Ok(()),
    }
}

/// Lance une commande pour le compte d'un appelant, si son rôle l'ouvre, et note l'appel dans le journal : réussi, refusé ou en panne.
/// La page n'entre pas par ici : les gestes de la personne dans son écran ne sont pas notés.
/// « recu » : le texte que la porte a reçu pour cet appel, en octets. « rendre » : la porte y rend la réponse (elle la dit, ou la range
/// dans son envoi) et dit combien d'octets de texte cela fait ; un refus ou une panne pèse ce qui en est dit.
pub fn appeler_note(lieux: &Lieux, qui: &Appelant, nom: &str, arguments: &Value, recu: u64, rendre: impl FnOnce(&Value) -> u64) -> Rendu<Value> {
    // Le verbe et les arguments tapés, en anglais ou non, redeviennent ceux du programme.
    let (nom, arguments) = (ancien(VERBES, nom), &entendus(arguments));
    let debut = Instant::now();
    let (categorie, change, ferme) = juger(qui, nom, arguments);
    // Le projet se lit avant de lancer : un nouveau titre peut changer le nom de la référence. La personne n'est pas notée : inutile de chercher.
    let note = !qui.est_la_personne();
    let projet = if note { projet_vise(lieux, arguments) } else { None };
    let (reponse, resultat, pris) = match ferme {
        Some((souci, pris)) => (Err(souci), "refuse", pris),
        None => match appeler(lieux, nom, arguments) {
            // Une commande qui lit ou propose, lancée pour réécrire ce qui est là : c'est un changement.
            Ok(r) => { let pris = if change { self::note(1, "change") } else { pris(nom, arguments, &r) }; (Ok(r), "ok", pris) }
            Err(souci) => (Err(souci), "erreur", "nothing".to_string()),
        },
    };
    // Une référence créée par l'appel reçoit son code aussitôt.
    let cree = || reponse.as_ref().ok().filter(|_| note && CREENT.contains(&nom)).and_then(|r| code_de(lieux, r["nom"].as_str()?));
    let projet = projet.or_else(cree);
    let ms = debut.elapsed().as_millis() as u64;
    let passe = match &reponse {
        Ok(r) => {
            // La personne dans son terminal n'est pas notée : inutile de peser ses images.
            let (images, images_octets) = if note && MONTRENT.contains(&nom) { images_montrees(lieux, r) } else { (0, 0) };
            Passe { recu, rendu: rendre(r), images, images_octets }
        }
        Err(souci) => Passe { recu, rendu: dit(souci), ..Passe::default() },
    };
    noter(lieux, qui, &Appel { commande: nom, projet, categorie, resultat, pris, ms, passe });
    reponse
}
