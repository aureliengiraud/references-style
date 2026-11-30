//! Une chaîne YouTube, ou une liste de lecture, par lots : au plus « max » vidéos par passage. Ce qui est déjà là n'est pas
//! refait, donc relancer la même commande reprend où le lot s'est arrêté. Une vidéo en panne est notée et le lot continue.
//! Une plateforme qui bloque arrête le lot : on n'insiste pas, on revient plus tard.

use crate::ajout::{Demande, ajouter, decoupe, erreur_yt_dlp, lancer_yt_dlp, meme_video, plateforme};
use crate::{Fiche, Lieux, Rendu, Souci, dire, references, sans_accent};
use std::thread;
use std::time::Duration;

/// Ce qu'on demande pour un passage.
pub struct Passage<'a> {
    /// Ne garder que les vidéos dont le titre porte un de ces mots.
    pub mots: &'a [String],
    /// Combien de vidéos prendre dans ce passage ; 0 compte sans rien prendre.
    pub max: i64,
    /// Les fiches et les textes seulement, sans les vidéos.
    pub textes: bool,
    pub serie: Option<&'a str>,
    /// Les secondes laissées à la plateforme entre deux vidéos.
    pub pause: u64,
}

/// Une vidéo du passage qui n'a pas pu venir, et pourquoi.
pub struct Panne {
    pub lien: String,
    pub titre: String,
    pub raison: String,
}

/// Ce qu'un passage a fait.
pub struct Lot {
    pub trouvees: usize,
    pub deja: usize,
    pub ajoutees: Vec<String>,
    pub erreurs: Vec<Panne>,
    pub restent: usize,
    /// Pourquoi le lot s'est arrêté avant la fin de son passage.
    pub arret: Option<String>,
}

/// Une vidéo vue dans la chaîne.
struct Vue {
    titre: String,
    lien: String,
}

/// La ligne de commande de yt-dlp pour lire une chaîne sans rien télécharger : une ligne « identifiant<tab>titre » par vidéo.
fn arguments_de_liste(adresse: &str) -> Vec<String> {
    // Après « -- », yt-dlp ne lit plus d'option : un lien ne peut pas en glisser une.
    ["--ignore-config", "--flat-playlist", "--no-warnings", "--encoding", "utf-8", "--print", "%(id)s\t%(title)s", "--", adresse].map(String::from).to_vec()
}

/// L'adresse à lire. D'une chaîne, c'est son onglet « Vidéos » : sans les Shorts ni les directs.
/// Une liste de lecture, ou un onglet déjà choisi, reste tel quel.
fn adresse(lien: &str) -> Rendu<String> {
    let refus = || Souci::new(dire!("Link refused: {lien}", "Lien refusé : {lien}"), dire!("Give the link of a YouTube channel or playlist.", "Donne le lien d'une chaîne ou d'une liste de lecture YouTube."));
    if plateforme(lien).ok() != Some("youtube") {
        return Err(refus());
    }
    let (site, chemin, question) = decoupe(lien).ok_or_else(refus)?;
    let chemin = chemin.strip_suffix('/').unwrap_or(chemin);
    let morceaux: Vec<&str> = chemin.strip_prefix('/').unwrap_or("").split('/').collect();
    // La racine d'une chaîne : « /@nom », « /channel/… », « /c/… » ou « /user/… », sans rien après.
    let chaine = match morceaux[..] {
        [nom] => nom.starts_with('@'),
        ["channel" | "c" | "user", _] => true,
        _ => false,
    };
    if !chaine {
        return Ok(lien.to_string());
    }
    Ok(format!("https://{site}{chemin}/videos{}{question}", if question.is_empty() { "" } else { "?" }))
}

/// Les vidéos d'une chaîne ou d'une liste de lecture YouTube, sans rien télécharger. « mots » ne garde que les titres qui en portent un.
fn lister(lien: &str, mots: &[String]) -> Rendu<Vec<Vue>> {
    let (code, sortie, erreurs) = lancer_yt_dlp(&arguments_de_liste(&adresse(lien)?))?;
    let est_un_identifiant = |id: &str| id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    let videos: Vec<Vue> = sortie.iter().filter_map(|ligne| ligne.split_once('\t')).filter(|(id, _)| est_un_identifiant(id))
        .map(|(id, titre)| Vue { titre: titre.into(), lien: format!("https://www.youtube.com/watch?v={id}") }).collect();
    if videos.is_empty() && code != Some(0) {
        return Err(erreur_yt_dlp(code, &[sortie, erreurs].concat()));
    }
    if videos.is_empty() {
        return Err(Souci::new(dire!("No video found at this address.", "Aucune vidéo trouvée à cette adresse."), dire!("Check the channel's link in the browser.", "Vérifie le lien de la chaîne dans le navigateur.")));
    }
    let cherches: Vec<String> = mots.iter().map(|mot| sans_accent(mot)).filter(|mot| !mot.is_empty()).collect();
    Ok(videos.into_iter().filter(|v| cherches.is_empty() || cherches.iter().any(|mot| sans_accent(&v.titre).contains(mot))).collect())
}

/// Un passage sur une chaîne : les vidéos qui manquent encore, « max » au plus, deviennent des références.
pub fn lot(lieux: &Lieux, lien: &str, passage: Passage) -> Rendu<Lot> {
    let max = usize::try_from(passage.max).map_err(|_| Souci::new(
        dire!("Number refused: {}", "Nombre refusé : {}", passage.max),
        dire!("Give the number of videos to take in this pass, for example 20; 0 counts without taking anything.", "Donne le nombre de vidéos à prendre dans ce passage, par exemple 20 ; 0 compte sans rien prendre."),
    ))?;
    let trouvees = lister(lien.trim(), passage.mots)?;
    let la: Vec<Fiche> = references(&lieux.depot)?.into_iter().filter(|r| !r.texte("url").is_empty()).collect();
    // Faite : la référence existe, avec sa vidéo sur le PC quand c'est la vidéo qu'on demande.
    let faite = |v: &Vue| la.iter().any(|r| meme_video(r.texte("url"), &v.lien) && (passage.textes || lieux.videos.join(&r.nom).join("video.mkv").is_file()));
    let a_faire: Vec<&Vue> = trouvees.iter().filter(|v| !faite(v)).collect();
    let a_prendre = &a_faire[..max.min(a_faire.len())];
    let mut lot = Lot { trouvees: trouvees.len(), deja: trouvees.len() - a_faire.len(), ajoutees: Vec::new(), erreurs: Vec::new(), restent: 0, arret: None };
    for (i, v) in a_prendre.iter().enumerate() {
        if i > 0 && passage.pause > 0 {
            thread::sleep(Duration::from_secs(passage.pause)); // on laisse souffler la plateforme entre deux vidéos
        }
        let rang = format!("{}/{}", i + 1, a_prendre.len());
        match ajouter(lieux, &v.lien, Demande { nom: None, pourquoi: None, serie: passage.serie, textes: passage.textes }) {
            Ok(ajout) => {
                dire(&format!("{rang} {}", ajout.nom));
                lot.ajoutees.push(ajout.nom);
            }
            // ponytail: une vidéo que la plateforme bloque à chaque fois arrête chaque passage au même endroit ; ajouter « --sauter » si ça arrive.
            Err(souci) if souci.statut == 429 => {
                lot.arret = Some(dire!("{}: {} {}", "{} : {} {}", v.titre, souci.message, souci.geste));
                break;
            }
            Err(souci) => {
                dire(&dire!("{rang} failed: {} ({})", "{rang} en panne : {} ({})", v.titre, souci.message));
                lot.erreurs.push(Panne { lien: v.lien.clone(), titre: v.titre.clone(), raison: souci.message });
            }
        }
    }
    lot.restent = a_faire.len() - lot.ajoutees.len() - lot.erreurs.len();
    Ok(lot)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn yt_dlp_lit_une_chaine_sans_rien_telecharger_et_sans_la_configuration_du_pc() {
        assert_eq!(arguments_de_liste("https://www.youtube.com/@carto/videos"),
            ["--ignore-config", "--flat-playlist", "--no-warnings", "--encoding", "utf-8", "--print", "%(id)s\t%(title)s", "--", "https://www.youtube.com/@carto/videos"]);
    }
}
