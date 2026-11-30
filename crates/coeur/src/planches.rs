//! La planche de référence : les éléments d'une vidéo (un lieu, un bâtiment, un objet), chacun avec ses photos.
//! Une planche est une collection d'images dont la fiche porte « elements » : le nom de l'élément, ses mots cherchés,
//! ses images. Les photos viennent de ce PC, d'une adresse du web, ou de Wikimedia Commons : l'outil y cherche, il coche,
//! et elles entrent avec leur auteur, leur licence et leur page d'origine. Les fichiers écrits sont ceux de l'outil Node.

use crate::ajout::aujourd_hui;
use crate::bibliotheque::{Texte, decrire, textes_de};
use crate::fiches::{MAX_TITRE, court, deplacer};
use crate::images::{chemin_d_image, est_collection};
use crate::import::{du_web, entrer, sans_extension, telecharger_image};
use crate::transcript::{sans_balises, sans_entites};
use crate::codemode::code_d_ailleurs;
use crate::{Fiche, Lieux, Rendu, Souci, ecrire_fiche, illisible, lire_json, reference_nommee, references, slug};
use serde_json::{Map, Value, json};
use std::path::Path;
use std::time::Duration;
use std::{env, fs};

pub(crate) const MAX_NOM: usize = 80;
const MAX_MOTS: usize = 200;
/// Les photos de Commons se prennent par vingt au plus.
const MAX_PHOTOS: usize = 20;

/// Une planche, telle que « planche » la rend.
pub struct Planche {
    pub nom: String,
    pub titre: String,
    /// Ses éléments, comme dans sa fiche : « nom », « mots », « images ».
    pub elements: Vec<Value>,
    /// Les références dont elle reproduit le style, par leur nom.
    pub styles: Vec<String>,
    /// Le code du projet chez l'outil de la suite d'où il vient ; vide sinon.
    pub origine: String,
}

/// Ce qui fait d'une planche le projet d'un autre outil : les styles à reproduire, et le code que cet outil lui donne.
/// Rien : ce qui est noté reste. Une liste vide ou un code vide : c'est retiré.
#[derive(Default)]
pub struct Projet<'a> {
    pub styles: Option<&'a [String]>,
    pub origine: Option<&'a str>,
}

/// Ce qui se dit d'un fichier de Wikimedia Commons.
pub struct Photo {
    /// Son numéro sur Commons : c'est lui qu'on redonne à « prendre ».
    pub id: String,
    pub titre: String,
    pub auteur: String,
    pub licence: String,
    pub largeur: u64,
    pub hauteur: u64,
    /// L'adresse de son image réduite.
    pub vignette: String,
    /// Sa page sur Commons : l'origine notée pour la photo.
    pub page: String,
    /// Elle est déjà dans la planche.
    pub deja: bool,
    /// Pourquoi elle ne peut pas être prise : ce n'est pas une image, ou Commons ne la trouve pas.
    raison: Option<&'static str>,
}

/// Ce qu'une recherche sur Commons a trouvé pour un élément.
pub struct Recherche {
    pub nom: String,
    pub element: String,
    pub mots: String,
    pub photos: Vec<Photo>,
}

/// Ce que « prendre » a fait.
pub struct Prise {
    pub nom: String,
    pub element: String,
    pub images: Vec<String>,
    /// Les photos cochées qui étaient déjà dans la planche.
    pub deja: usize,
    /// Ce qui n'est pas entré : la photo, et pourquoi.
    pub refusees: Vec<(String, String)>,
}

fn pas_une_planche(nom: &str) -> Souci {
    Souci::new(dire!("{nom} is not a board.", "{nom} n'est pas une planche."), mot!("A board is created with the “board” command.", "Une planche se crée avec la commande « board »."))
}

/// Les éléments d'une fiche qui est une planche : une liste d'objets, rien d'autre.
fn elements_de(fiche: &Fiche) -> Option<Vec<Value>> {
    fiche.champs.get("elements").and_then(Value::as_array).filter(|liste| liste.iter().all(Value::is_object)).cloned()
}

/// Une planche : la référence d'un film, avec ses éléments.
pub(crate) fn est_une_planche(fiche: &Fiche) -> bool {
    elements_de(fiche).is_some()
}

/// La fiche d'une planche et ses éléments.
fn planche_lue(depot: &Path, nom: &str) -> Rendu<(Fiche, Vec<Value>)> {
    references(depot)?.into_iter().find(|f| f.nom == nom).and_then(|f| elements_de(&f).map(|elements| (f, elements))).ok_or_else(|| pas_une_planche(nom))
}

/// Le rang d'un élément dans la planche, par son nom : les accents et les majuscules ne comptent pas.
fn rang_de(elements: &[Value], nom: &str) -> Rendu<usize> {
    elements.iter().position(|e| slug(e["nom"].as_str().unwrap_or("")) == slug(nom)).ok_or_else(|| Souci::inconnu(dire!("Unknown element: {nom}", "Élément inconnu : {nom}"), ""))
}

/// Le refus d'un élément inconnu, avec ceux qui existent.
fn avec_les_noms(souci: Souci, planche: &str, elements: &[Value]) -> Souci {
    let noms: Vec<&str> = elements.iter().filter_map(|e| e["nom"].as_str()).collect();
    Souci { geste: dire!("The elements of {planche}: {}.", "Les éléments de {planche} : {}.", if noms.is_empty() { mot!("none yet", "aucun pour le moment").into() } else { noms.join(", ") }), ..souci }
}

/// Le vrai nom d'un élément de la planche. Refusé si ce n'est pas une planche, ou si elle n'a pas cet élément.
pub(crate) fn element_de(depot: &Path, planche: &str, element: &str) -> Rendu<String> {
    let (_, elements) = planche_lue(depot, planche)?;
    let rang = rang_de(&elements, element).map_err(|souci| avec_les_noms(souci, planche, &elements))?;
    Ok(elements[rang]["nom"].as_str().unwrap_or("").to_string())
}

/// Range des images de la planche dans un élément ; elles quittent celui où elles étaient.
fn ranger(depot: &Path, planche: &str, elements: &mut [Value], element: &str, images: &[String]) -> Rendu<()> {
    let rang = rang_de(elements, element).map_err(|souci| avec_les_noms(souci, planche, elements))?;
    if let Some(inconnue) = images.iter().find(|image| chemin_d_image(depot, &format!("{planche}/{image}")).is_none()) {
        return Err(Souci::inconnu(dire!("Unknown image: {inconnue}", "Image inconnue : {inconnue}"), mot!("Choose among the images of the board.", "Choisis parmi les images de la planche.")));
    }
    for (i, e) in elements.iter_mut().enumerate() {
        let mut siennes = textes_de(&e["images"]);
        if i == rang {
            for image in images {
                if !siennes.contains(image) {
                    siennes.push(image.clone());
                }
            }
        } else {
            siennes.retain(|sienne| !images.contains(sienne));
        }
        e["images"] = json!(siennes);
    }
    Ok(())
}

/// Range des images d'une planche déjà là dans un de ses éléments, et l'écrit.
pub(crate) fn ranger_dans(depot: &Path, planche: &str, element: &str, images: &[String]) -> Rendu<()> {
    let (mut fiche, mut elements) = planche_lue(depot, planche)?;
    ranger(depot, planche, &mut elements, element, images)?;
    fiche.champs.insert("elements".into(), Value::Array(elements));
    ecrire_fiche(depot, &fiche)
}

/// Crée une planche (une collection d'images rangée par éléments) ou la complète. Un élément se donne par son nom, ou par
/// « nom=mots cherchés » : nouveau, il s'ajoute ; connu, il change de mots. Un élément retiré laisse ses images dans la planche.
/// « element » et « images » : ces images de la planche se rangent dans cet élément. Tout est vérifié avant de rien écrire.
pub fn planche(lieux: &Lieux, titre: &str, elements: &[String], retirer: Option<&str>, element: Option<&str>, images: Option<&[String]>, projet: Projet) -> Rendu<Planche> {
    let titre = court(titre, MAX_TITRE, "titre")?;
    if titre.is_empty() {
        return Err(Souci::new(mot!("The board title is missing.", "Il manque le titre de la planche."), mot!("For example: reference board \"Misty Harbour\" --elements \"The lighthouse,The boats\".", "Par exemple : reference board \"Port de Brume\" --elements \"Le phare,Les barques\".")));
    }
    let nom = slug(titre);
    let dossier = lieux.depot.join("references").join(&nom);
    let mut fiche = match references(&lieux.depot)?.into_iter().find(|f| f.nom == nom && dossier.join("reference.json").is_file()) {
        // Une fiche qu'on n'a pas su lire n'est jamais réécrite.
        Some(f) if !f.lisible => return Err(illisible(&nom, mot!("completing the board", "compléter la planche"))),
        Some(f) if !est_collection(&f) => return Err(Souci::new(dire!("{nom} is a video, not a board.", "{nom} est une vidéo, pas une planche."), mot!("Give the board another title.", "Donne un autre titre à la planche."))),
        Some(f) => f,
        None => {
            let Value::Object(champs) = json!({ "plateforme": "images", "titre": titre, "auteur": "", "source": "web", "ajoute_le": aujourd_hui(), "pourquoi": "" }) else { unreachable!("un objet JSON") };
            Fiche { nom: nom.clone(), champs, lisible: true }
        }
    };
    let mut liste = match fiche.champs.get("elements") {
        None => Vec::new(),
        Some(_) => elements_de(&fiche).ok_or_else(|| illisible(&nom, mot!("completing the board", "compléter la planche")))?,
    };
    for donne in elements {
        let (n, mots) = donne.split_once('=').unwrap_or((donne, ""));
        let (n, mots) = (court(n, MAX_NOM, "nom")?, court(mots, MAX_MOTS, "texte")?);
        if n.is_empty() {
            return Err(Souci::new(mot!("The name of an element is missing.", "Il manque le nom d'un élément."), mot!("An element is a place, a building or an object of the video: “The lighthouse”, “The boats”.", "Un élément est un lieu, un bâtiment ou un objet de la vidéo : « Le phare », « Les barques ».")));
        }
        match rang_de(&liste, n) {
            Err(_) => liste.push(json!({ "nom": n, "mots": if mots.is_empty() { n } else { mots }, "images": [] })),
            Ok(rang) if !mots.is_empty() => liste[rang]["mots"] = mots.into(),
            Ok(_) => {}
        }
    }
    if let Some(retire) = retirer {
        let rang = rang_de(&liste, retire).map_err(|souci| avec_les_noms(souci, &nom, &liste))?;
        liste.remove(rang);
    }
    let geste = mot!("To put images into an element: --element \"The boats\" --images coque.jpg,jetee.jpg.", "Pour ranger des images dans un élément : --element \"Les barques\" --images coque.jpg,jetee.jpg.");
    match (element, images) {
        (None, None) => {}
        (Some(_), None | Some([])) => return Err(Souci::new(mot!("The images to put away are missing.", "Il manque les images à ranger."), geste)),
        (None, Some(_)) => return Err(Souci::new(mot!("The element to put these images into is missing.", "Il manque l'élément où ranger ces images."), geste)),
        (Some(element), Some(images)) => ranger(&lieux.depot, &nom, &mut liste, element, images)?,
    }
    if let Some(styles) = projet.styles {
        for style in styles {
            if *style == nom {
                return Err(Souci::new(mot!("A board is not its own style.", "Une planche n'est pas son propre style."), mot!("Give the references whose style it reproduces.", "Donne les références dont elle reproduit le style.")));
            }
            reference_nommee(&lieux.depot, style)?;
        }
        if styles.is_empty() { fiche.champs.remove("styles"); } else { fiche.champs.insert("styles".into(), json!(styles)); }
    }
    match projet.origine {
        None => {}
        Some("") => { fiche.champs.remove("origine"); }
        Some(code) => {
            if !code_d_ailleurs(code) {
                return Err(Souci::new(dire!("This is not the project code of another tool: {code}", "Ce n'est pas le code d'un projet d'un autre outil : {code}"), mot!("For example SC-P03: the tool code, then -P and the project number.", "Par exemple SC-P03 : le code de l'outil, puis -P et le numéro du projet.")));
            }
            // ponytail: un code mène à une seule planche ; une liste « par projet d'origine » si un film a un jour plusieurs planches.
            if let Some(autre) = references(&lieux.depot)?.iter().find(|f| f.nom != nom && f.texte("origine") == code) {
                return Err(Souci::new(dire!("{code} is already the origin project of {}.", "{code} est déjà le projet d'origine de {}.", autre.nom), mot!("A project code leads to a single board.", "Un code de projet mène à une seule planche.")));
            }
            fiche.champs.insert("origine".into(), code.into());
        }
    }
    let pret = fs::create_dir_all(dossier.join("images")).and_then(|()| fs::create_dir_all(lieux.videos.join(&nom).join("originaux")));
    pret.map_err(|e| Souci::new(dire!("The folders of the board could not be created: {e}", "Les dossiers de la planche n'ont pas pu être créés : {e}"), ""))?;
    fiche.champs.insert("elements".into(), Value::Array(liste.clone()));
    ecrire_fiche(&lieux.depot, &fiche)?;
    Ok(Planche { nom, titre: fiche.texte("titre").to_string(), elements: liste, styles: textes_de(&fiche.champs.get("styles").cloned().unwrap_or_default()), origine: fiche.texte("origine").to_string() })
}

/// Comme « encodeURIComponent » : des mots prêts à entrer dans une adresse.
fn encode(texte: &str) -> String {
    texte.bytes().map(|c| if c.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&c) { char::from(c).to_string() } else { format!("%{c:02X}") }).collect()
}

/// La recherche Google Images d'un élément : une adresse à ouvrir, rien de plus. C'est lui qui choisit et prend les images.
pub fn recherche_google(mots: &str) -> String {
    format!("https://www.google.com/search?udm=2&q={}", encode(mots))
}

/// Le nom que l'outil se donne auprès de Wikimedia, qui demande aux outils de se nommer (un nom à eux, pas celui d'un
/// navigateur). Aucun détail personnel ici : si Commons réclame un contact, REFERENCES_AGENT permet d'en donner un sans toucher au code.
fn agent() -> String {
    env::var("REFERENCES_AGENT").unwrap_or_else(|_| "references-style/1.0 (outil personnel de planches de reference)".into())
}

/// Du texte lisible à partir de ce que Commons donne en HTML : sans balises, sans entités, les blancs réduits.
fn propre(html: &Value) -> String {
    sans_entites(&sans_balises(html.as_str().unwrap_or(""))).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Interroge Wikimedia Commons (l'API de MediaWiki, sans clé) et rend ses fichiers dans l'ordre de la recherche, avec une
/// image réduite à « largeur ». Ce qui n'est pas une image (un PDF, un film, un son) porte une raison.
fn commons(reglages: &[(&str, &str)], largeur: u32) -> Rendu<Vec<Photo>> {
    let api = env::var("COMMONS").unwrap_or_else(|_| "https://commons.wikimedia.org/w/api.php".into());
    let reglage = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).user_agent(agent()).http_status_as_error(false).build();
    let mut demande = ureq::Agent::new_with_config(reglage).get(&api)
        .query("action", "query").query("format", "json").query("formatversion", "2").query("prop", "imageinfo")
        .query("iiprop", "url|size|mime|extmetadata").query("iiextmetadatafilter", "Artist|LicenseShortName").query("iiurlwidth", largeur.to_string());
    for (cle, valeur) in reglages {
        demande = demande.query(cle, valeur);
    }
    let reponse = demande.call().ok();
    let code = reponse.as_ref().map(|r| r.status().as_u16());
    let lu: Option<Value> = reponse.filter(|r| r.status().is_success()).and_then(|mut r| r.body_mut().read_to_string().ok()).and_then(|texte| serde_json::from_str(&texte).ok());
    let lu = match lu {
        Some(lu) if lu.get("error").is_none() => lu,
        en_panne => {
            let detail = match (en_panne.as_ref().and_then(|lu| lu["error"]["info"].as_str()), code) {
                (Some(info), _) => format!(" ({info})"),
                (None, Some(code)) => format!(" (code {code})"),
                (None, None) => String::new(),
            };
            let geste = if code == Some(403) { mot!("Commons refuses the tool: it probably wants a contact in its name. You can give it one with the REFERENCES_AGENT variable.", "Commons refuse l'outil : il réclame sans doute un contact dans son nom. On peut lui en donner un avec la variable REFERENCES_AGENT.") } else { mot!("Try again in a moment.", "Réessaie dans un moment.") };
            return Err(Souci::new(dire!("Wikimedia Commons does not answer{detail}.", "Wikimedia Commons ne répond pas{detail}."), geste));
        }
    };
    let mut pages: Vec<&Value> = lu["query"]["pages"].as_array().map(|pages| pages.iter().collect()).unwrap_or_default();
    pages.sort_by_key(|page| page["index"].as_u64().unwrap_or(0));
    Ok(pages.into_iter().map(|page| {
        let id = page["pageid"].as_u64().map(|id| id.to_string()).unwrap_or_default();
        let vide = |id: String, titre: String, raison| Photo { id, titre, auteur: String::new(), licence: String::new(), largeur: 0, hauteur: 0, vignette: String::new(), page: String::new(), deja: false, raison: Some(raison) };
        let Some(image) = page["imageinfo"].get(0) else { return vide(id.clone(), id, mot!("not found on Commons", "introuvable sur Commons")) };
        let titre = page["title"].as_str().unwrap_or(&id);
        let titre: String = sans_extension(titre.strip_prefix("File:").unwrap_or(titre)).chars().take(MAX_TITRE).collect();
        let adresse = |cle: &str| image[cle].as_str().filter(|adresse| du_web(adresse)).map(String::from);
        let (Some(vignette), Some(origine)) = (adresse("thumburl"), adresse("descriptionurl")) else { return vide(id, titre, mot!("it is not an image", "ce n'est pas une image")) };
        if !image["mime"].as_str().is_some_and(|genre| genre.starts_with("image/")) {
            return vide(id, titre, mot!("it is not an image", "ce n'est pas une image"));
        }
        let dit = |cle: &str, sinon: &str| Some(propre(&image["extmetadata"][cle]["value"])).filter(|texte| !texte.is_empty()).unwrap_or_else(|| sinon.into());
        Photo {
            // fr: rangés avec la photo dans textes.json : une donnée rangée ne change pas avec la langue de qui appelle.
            id, titre, auteur: dit("Artist", "auteur inconnu"), licence: dit("LicenseShortName", "licence à vérifier"),
            largeur: image["width"].as_u64().unwrap_or(0), hauteur: image["height"].as_u64().unwrap_or(0), vignette, page: origine, deja: false, raison: None,
        }
    }).collect())
}

/// Les textes des images d'une planche, vides s'il n'y en a pas encore.
fn textes(depot: &Path, planche: &str) -> Map<String, Value> {
    match lire_json(&depot.join("references").join(planche).join("textes.json")) {
        Some(Value::Object(textes)) => textes,
        _ => Map::new(),
    }
}

/// Les pages d'origine des images déjà dans la planche : une photo de Commons ne se prend qu'une fois.
fn pages_de(depot: &Path, planche: &str) -> Vec<String> {
    textes(depot, planche).values().filter_map(|texte| texte["lien"].as_str()).filter(|lien| !lien.is_empty()).map(String::from).collect()
}

/// Cherche sur Wikimedia Commons des photos pour un élément de la planche : avec ses mots cherchés, ou d'autres le temps d'une recherche.
pub fn chercher_commons(depot: &Path, planche: &str, element: &str, mots: Option<&str>) -> Rendu<Recherche> {
    let (_, elements) = planche_lue(depot, planche)?;
    let e = &elements[rang_de(&elements, element).map_err(|souci| avec_les_noms(souci, planche, &elements))?];
    let nom = e["nom"].as_str().unwrap_or("");
    let mots = Some(court(mots.unwrap_or(""), MAX_MOTS, "texte")?).filter(|mots| !mots.is_empty()).or(e["mots"].as_str()).unwrap_or(nom);
    let la = pages_de(depot, planche);
    // ponytail: les vingt premiers résultats seulement, films et PDF écartés après coup ; paginer (gsroffset) si vingt ne suffisent pas.
    let photos = commons(&[("generator", "search"), ("gsrsearch", mots), ("gsrnamespace", "6"), ("gsrlimit", "20")], 330)?
        .into_iter().filter(|photo| photo.raison.is_none()).map(|photo| Photo { deja: la.contains(&photo.page), ..photo }).collect();
    Ok(Recherche { nom: planche.into(), element: nom.into(), mots: mots.into(), photos })
}

/// Les photos cochées entrent dans l'élément. Seuls leurs numéros sont donnés : l'adresse, l'auteur, la licence et la page
/// d'origine viennent de Commons. C'est l'image réduite à 1920 de large qui est gardée (un original peut peser 50 Mo, ou
/// être un TIFF). Une photo déjà dans la planche n'est pas reprise.
pub fn prendre_commons(lieux: &Lieux, planche: &str, element: &str, numeros: &[String]) -> Rendu<Prise> {
    let depot = &lieux.depot;
    let element = element_de(depot, planche, element)?;
    if numeros.is_empty() {
        return Err(Souci::new(mot!("No photo ticked.", "Aucune photo cochée."), mot!("Tick photos in the grid, or give their numbers: --photos 123,456.", "Coche des photos dans la grille, ou donne leurs numéros : --photos 123,456.")));
    }
    if numeros.len() > MAX_PHOTOS {
        return Err(Souci::new(dire!("{} photos ticked: {MAX_PHOTOS} photos at most at a time.", "{} photos cochées : c'est {MAX_PHOTOS} photos au plus à la fois.", numeros.len()), mot!("Add them in two passes.", "Ajoute-les en deux fois.")));
    }
    // Seul ce qui ressemble à un numéro part vers Commons.
    let vrais: Vec<&str> = numeros.iter().map(String::as_str).filter(|n| (1..=12).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_digit())).collect();
    let fiches = if vrais.is_empty() { Vec::new() } else { commons(&[("pageids", &vrais.join("|"))], 1920)? };
    let mut la = pages_de(depot, planche);
    let mut prise = Prise { nom: planche.into(), element, images: Vec::new(), deja: 0, refusees: Vec::new() };
    // ponytail: une panne au milieu (un texte illisible) laisse les photos déjà entrées dans la planche, hors de tout élément ;
    // les ranger avant de rendre la panne si cela arrive.
    for (rang, numero) in numeros.iter().enumerate() {
        let Some(photo) = fiches.iter().find(|photo| photo.id == *numero) else {
            prise.refusees.push((numero.clone(), if vrais.contains(&numero.as_str()) { mot!("not found on Commons", "introuvable sur Commons") } else { mot!("it is not a Commons number", "ce n'est pas un numéro de Commons") }.into()));
            continue;
        };
        if let Some(raison) = photo.raison {
            prise.refusees.push((photo.titre.clone(), raison.into()));
            continue;
        }
        if la.contains(&photo.page) {
            prise.deja += 1;
            continue;
        }
        // Ce qui vient de Commons attend dans « _recu », sur le PC : « entrer » le range puis vide ce dossier.
        // L'image porte le titre de la photo, pas « 1920px-… ».
        let recue = match telecharger_image(&photo.vignette, &lieux.videos.join(planche).join("_recu").join(rang.to_string()), &agent(), Some(&slug(&photo.titre)))? {
            Ok(recue) => recue,
            Err(raison) => {
                prise.refusees.push((photo.titre.clone(), raison.into()));
                continue;
            }
        };
        let entree = entrer(lieux, &[recue.display().to_string()], Some(planche), None, None, &[], deplacer)?;
        // Une image reçue qui n'entre pas (ffmpeg ne l'a pas lue) est un refus, pas un arrêt.
        let Some(image) = entree.images.first() else {
            prise.refusees.push((photo.titre.clone(), entree.refusees.first().map(|(_, raison)| raison.clone()).unwrap_or_default()));
            continue;
        };
        decrire(depot, &format!("{planche}/{image}"), Texte { parties: [Some(&photo.titre), None, None, None, Some(&photo.page)], categories: None, pour: None, relu: None, credit: Some((&photo.auteur, &photo.licence)) })?;
        la.push(photo.page.clone());
        prise.images.push(image.clone());
    }
    if !prise.images.is_empty() {
        ranger_dans(depot, planche, &prise.element, &prise.images)?;
    }
    Ok(prise)
}

/// Les crédits d'une planche : une ligne par photo de Wikimedia Commons, à mettre sous la vidéo. Une image prise sur le web
/// n'en a pas : c'est un modèle. Rend le nombre de photos et le texte, vide s'il n'y a rien à créditer.
pub fn credits(depot: &Path, planche: &str) -> Rendu<(usize, String)> {
    let (_, elements) = planche_lue(depot, planche)?;
    let textes = textes(depot, planche);
    // Dans l'ordre des éléments, puis les photos qui ne sont plus dans aucun.
    let rangees: Vec<String> = elements.iter().flat_map(|e| textes_de(&e["images"])).collect();
    let lignes: Vec<String> = rangees.iter().chain(textes.keys().filter(|image| !rangees.contains(image))).filter_map(|image| {
        let texte = textes.get(image)?;
        let dit = |cle: &str| texte[cle].as_str().unwrap_or("");
        (!dit("licence").is_empty()).then(|| dire!("“{}”, {}, {}, {}", "« {} », {}, {}, {}", dit("sujet"), dit("auteur"), dit("licence"), dit("lien")))
    }).collect();
    let texte = if lignes.is_empty() { String::new() } else { dire!("Photos: Wikimedia Commons\n{}", "Photos : Wikimedia Commons\n{}", lignes.join("\n")) };
    Ok((lignes.len(), texte))
}
