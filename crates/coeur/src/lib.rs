//! Le cœur de l'outil « reference » : toutes les règles vivent ici.
//! La commande, le MCP et la page appellent ces fonctions, donc ils ne peuvent pas se contredire.
//! Il lit et écrit les mêmes fichiers que l'outil Node qu'il remplace.

// D'abord : la phrase en deux langues, dire!(…), sert à tous les autres.
#[macro_use]
pub mod langue;
mod ajout;
mod api;
mod bibliotheque;
mod categories;
mod codemode;
mod decoupe;
mod etat;
mod extraits;
mod fiches;
mod images;
mod import;
mod lots;
mod pinterest;
mod planches;
pub mod mots;
pub mod suite;
mod transcript;
pub use ajout::{Ajout, Demande, ajouter};
pub use api::{Commande, annonce, appeler, appeler_de_l_ecran, catalogue, commande, verifier_appel};
pub use bibliotheque::{Filtres, Groupe, PARTIES, Regroupement, Texte, Trouvailles, chercher, decrire, groupes, grouper, retirer};
pub use codemode::{Appelant, OUTIL, Porte, ROLES, appeler_note, commandes_ouvertes, compte, note, noter_l_aide, noter_la_panne, verifier_note};
pub use categories::{Categorie, Contenu, Dossier, Ou, Range, Rangement, Reglage, Regle, categories, ranger, regler_categorie, selection};
pub use etat::etat;
pub use extraits::{Extraction, GENRES, Retouche, extraire, extraits, regler_extrait, retirer_extrait};
pub use import::{Import, importer};
pub use lots::{Lot, Panne, Passage, lot};
pub use pinterest::{Prises, lier, synchroniser};
pub use planches::{Photo, Planche, Prise, Recherche, chercher_commons, credits, planche, prendre_commons, recherche_google};
pub use images::{Image, Rang, SOURCES, changer_provenance, chemin_d_image, images, rangs, titre_de_source};

use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::{env, fmt, fs};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Une panne dite simplement, avec le geste qui la répare.
#[derive(Debug)]
pub struct Souci {
    pub message: String,
    pub geste: String,
    /// Pour la page locale : 404 quand la chose demandée n'existe pas. 429 quand la plateforme bloque : c'est ce qui arrête un lot.
    pub statut: u16,
}

impl Souci {
    pub fn new(message: impl Into<String>, geste: impl Into<String>) -> Souci {
        Souci { message: message.into(), geste: geste.into(), statut: 400 }
    }

    /// La chose demandée n'existe pas.
    pub fn inconnu(message: impl Into<String>, geste: impl Into<String>) -> Souci {
        Souci { statut: 404, ..Souci::new(message, geste) }
    }

    /// La commande est fermée à cet appelant : son rôle ne l'ouvre pas.
    pub fn ferme(message: impl Into<String>, geste: impl Into<String>) -> Souci {
        Souci { statut: 403, ..Souci::new(message, geste) }
    }
}

impl fmt::Display for Souci {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.geste.is_empty() { write!(f, "{}", self.message) } else { write!(f, "{}\n{}", self.message, self.geste) }
    }
}

impl std::error::Error for Souci {}

pub type Rendu<T> = Result<T, Souci>;

/// Le dépôt (léger, dans Git) et le dossier des vidéos (lourd, sur le PC seulement).
#[derive(Clone)]
pub struct Lieux {
    pub depot: PathBuf,
    pub videos: PathBuf,
    /// Là où vont le journal des appels et les codes des projets : sur le PC seulement, jamais dans Git.
    pub journal: PathBuf,
    /// Le dossier de cet outil dans le dossier commun de la suite Studio : ce qu'il publie pour le lanceur.
    pub suite: PathBuf,
}

impl Lieux {
    /// REFERENCES_DEPOT et REFERENCES_VIDEOS, sinon le dossier courant (ou le dépôt où le programme est posé) et Parallaxes\references de l'utilisateur.
    /// Le journal va dans le dossier des vidéos, sauf si REFERENCES_JOURNAL dit un autre dossier.
    pub fn de_l_environnement() -> Lieux {
        // Un outil qui branche le programme le lance depuis son propre dossier : la bibliothèque est alors celle du dépôt où le programme
        // est posé, à sa racine ou dans target\release. Le dossier courant passe d'abord, quand c'est une bibliothèque.
        let ici = || PathBuf::from(".").join("references").is_dir();
        let pose = || env::current_exe().ok()?.ancestors().skip(1).find(|d| d.join("references").is_dir()).map(Path::to_path_buf);
        let depot = env::var_os("REFERENCES_DEPOT").map(PathBuf::from).or_else(|| if ici() { None } else { pose() }).unwrap_or_else(|| PathBuf::from("."));
        let videos = env::var_os("REFERENCES_VIDEOS").map(PathBuf::from)
            .unwrap_or_else(|| env::home_dir().unwrap_or_default().join("Parallaxes").join("references"));
        let journal = env::var_os("REFERENCES_JOURNAL").map(PathBuf::from).unwrap_or_else(|| videos.clone());
        let suite = suite::dossier(env::var_os("SUITE_DOSSIER"), env::var_os("LOCALAPPDATA"), env::home_dir());
        Lieux { depot, videos, journal, suite }
    }
}

/// Une référence : le nom de son dossier et sa fiche, gardée telle qu'elle est écrite pour ne perdre aucun champ.
pub struct Fiche {
    pub nom: String,
    pub champs: Map<String, Value>,
    /// Faux quand reference.json manque ou n'est pas du JSON : on la liste, on ne la réécrit jamais.
    pub lisible: bool,
}

impl Fiche {
    /// Un champ de texte de la fiche, vide s'il manque.
    pub fn texte(&self, champ: &str) -> &str {
        self.champs.get(champ).and_then(Value::as_str).unwrap_or("")
    }

    /// Comment la nommer dans une phrase : son titre, sinon le nom de son dossier.
    pub(crate) fn dite(&self) -> &str {
        if self.texte("titre").is_empty() { &self.nom } else { self.texte("titre") }
    }
}

pub(crate) fn lire_json(fichier: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(fichier).ok()?).ok()
}

/// Écrit comme l'outil Node : deux espaces, une fin de ligne. Un fichier écrit par l'un se relit sans différence par l'autre.
pub(crate) fn ecrire_json(fichier: &Path, valeur: &Value) -> Rendu<()> {
    let texte = format!("{}\n", serde_json::to_string_pretty(valeur).expect("une valeur JSON s'écrit toujours"));
    fs::write(fichier, texte).map_err(|e| Souci::new(dire!("Cannot write {}: {e}", "Impossible d'écrire {} : {e}", fichier.display()), ""))
}

/// Réécrit la fiche d'une référence, avec tous ses champs.
pub(crate) fn ecrire_fiche(depot: &Path, fiche: &Fiche) -> Rendu<()> {
    ecrire_json(&depot.join("references").join(&fiche.nom).join("reference.json"), &Value::Object(fiche.champs.clone()))
}

/// Le refus de réécrire une fiche qu'on n'a pas su lire : ce serait effacer ce qu'elle contient.
pub(crate) fn illisible(nom: &str, geste: &str) -> Souci {
    Souci::new(
        dire!("The sheet of {nom} cannot be read.", "La fiche de {nom} est illisible."),
        dire!("Open references/{nom}/reference.json and repair it: {geste} now would erase what it holds.", "Ouvre references/{nom}/reference.json et répare-la : {geste} maintenant effacerait ce qu'elle contient."),
    )
}

/// Ce qui se dit pendant un travail long : où il en est.
// ponytail: l'avancement part sur la sortie d'erreur du programme ; lui donner un vrai canal vers la page quand l'écran « Ajouter une vidéo » arrivera.
pub(crate) fn dire(ligne: &str) {
    eprintln!("{ligne}");
}

/// « 3 références », « 3 references » : un nombre et son nom, donné par dire!(…). En anglais, zéro prend le pluriel.
pub(crate) fn pluriel(n: usize, mot: impl AsRef<str>) -> String {
    let seul = if langue::francais() { n <= 1 } else { n == 1 };
    format!("{n} {}{}", mot.as_ref(), if seul { "" } else { "s" })
}

/// Les références du dépôt, par nom, avec leur fiche ; le modèle n'en est pas une. Une fiche illisible reste listée, vide.
pub fn references(depot: &Path) -> Rendu<Vec<Fiche>> {
    let dir = depot.join("references");
    let dossiers = fs::read_dir(&dir).map_err(|_| Souci::new(
        dire!("No library here: {}", "Pas de bibliothèque ici : {}", depot.display()),
        dire!("Run the command from the references-style repository, or give its folder in REFERENCES_DEPOT.", "Lance la commande depuis le dépôt references-style, ou donne son dossier dans REFERENCES_DEPOT."),
    ))?;
    let mut fiches: Vec<Fiche> = dossiers.flatten()
        .filter(|d| d.path().is_dir())
        .map(|d| d.file_name().to_string_lossy().into_owned())
        .filter(|nom| nom != "_modele")
        .map(|nom| {
            match lire_json(&dir.join(&nom).join("reference.json")) {
                Some(Value::Object(champs)) => Fiche { nom, champs, lisible: true },
                _ => Fiche { nom, champs: Map::new(), lisible: false },
            }
        })
        .collect();
    fiches.sort_by(|a, b| a.nom.cmp(&b.nom));
    Ok(fiches)
}

/// Une référence par son nom, pour la montrer ou la changer. Inconnue si aucune fiche ne porte ce nom ; refusée si sa fiche ne se lit pas.
pub(crate) fn reference_nommee(depot: &Path, nom: &str) -> Rendu<Fiche> {
    // ponytail: toutes les fiches sont relues pour en trouver une ; lire la seule demandée si la bibliothèque dépasse quelques milliers de références.
    let fiche = references(depot)?.into_iter().find(|f| f.nom == nom && depot.join("references").join(nom).join("reference.json").is_file())
        .ok_or_else(|| Souci::inconnu(dire!("Unknown reference: {nom}", "Référence inconnue : {nom}"), dire!("Names are those of the “list” command.", "Les noms sont ceux de la commande « list ».")))?;
    if !fiche.lisible {
        return Err(Souci::new(dire!("The sheet of {nom} cannot be read.", "La fiche de {nom} est illisible."), dire!("Open references/{nom}/reference.json and repair it.", "Ouvre references/{nom}/reference.json et répare-la.")));
    }
    Ok(fiche)
}

/// Le texte sans accent ni majuscule, pour comparer ce qui est dit de plusieurs façons.
pub fn sans_accent(texte: &str) -> String {
    texte.nfd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase()
}

/// Un nom de dossier : minuscules, chiffres et tirets, 60 caractères au plus. Le même que celui de l'outil Node.
pub fn slug(texte: &str) -> String {
    let mut s = String::new();
    for c in sans_accent(texte).chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() { s.push(c) } else if !s.ends_with('-') { s.push('-') }
    }
    s.truncate(60);
    let s = s.trim_matches('-');
    if s.is_empty() { "reference".into() } else { s.into() }
}
