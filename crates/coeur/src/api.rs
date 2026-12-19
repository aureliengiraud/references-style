//! La porte typée du cœur : le nom d'une commande et ses arguments en JSON entrent, du JSON sort.
//! La commande, le MCP et la page passent tous par ici. Le catalogue décrit chaque commande (ce qu'elle attend,
//! ce qu'elle rend) : c'est ce qui permet à une IA d'écrire un petit programme au lieu d'appeler les outils un par un.

use crate::ajout::{Demande, ajouter};
use crate::bibliotheque::{Filtres, Groupe, PARTIES, Regroupement, Texte, chercher, decrire, groupes, grouper, retirer};
use crate::decoupe::{capturer, decouper};
use crate::etat::etat;
use crate::extraits::{Extraction, Retouche, extraire, extraits, regler_extrait, retirer_extrait};
use crate::bibliotheque::textes_de;
use crate::fiches::{Changement, regler_fiche, style_ecrit};
use crate::transcript::transcrire;
use crate::import::importer;
use crate::lots::{Passage, lot};
use crate::pinterest::{lier, synchroniser};
use crate::planches::{Projet, chercher_commons, credits, planche, prendre_commons, recherche_google};
use crate::images::{est_collection, est_un_plan, fichiers_images, noms_dans, premiere_image, source_de};
use crate::mots::{CATEGORIES, OPTIONS, VERBES, ancien, annoncee, entendus, officiel};
use crate::{Contenu, Fiche, Lieux, Ou, Reglage, Rendu, Souci, categories, changer_provenance, images, lire_json, ranger, rangs, reference_nommee, regler_categorie, selection, titre_de_source};
use std::path::Path;
use serde_json::{Map, Value, json};

pub struct Commande {
    pub nom: &'static str,
    /// Sa catégorie dans la convention « Code mode » de la suite : lire, proposer, deposer, monter (changer la bibliothèque).
    /// C'est par elle qu'un rôle ouvre ou ferme une commande.
    pub categorie: &'static str,
    pub resume: &'static str,
    /// Sur la ligne de commande, l'argument qui reçoit les mots sans tiret, et s'il en prend plusieurs.
    pub cibles: Option<(&'static str, bool)>,
    /// Ce qu'elle attend et ce qu'elle rend, en JSON Schema.
    pub entree: Value,
    pub sortie: Value,
    /// Les arguments qui suppriment quelque chose ou réécrivent ses mots : avec l'un d'eux, l'appel change la bibliothèque
    /// (catégorie « monter »), même si la commande ne fait d'habitude que lire ou proposer.
    pub reserves: &'static [&'static str],
    /// Les arguments qui restent le geste de la personne (dire qu'un texte est relu) : aucun rôle ne les ouvre.
    pub gestes: &'static [&'static str],
    /// Les arguments qui désignent des fichiers de ce PC : ils se donnent à la main, dans un terminal.
    /// La page ne les transmet jamais : aucun chemin ne vient du navigateur.
    pub chemins: &'static [&'static str],
}

/// La note d'intérêt d'une référence, telle que la fiche la garde.
fn interet() -> Value {
    json!({ "type": ["object", "null"], "description": "Its interest score; nothing until one is given.",
        "properties": { "note": { "type": "integer" }, "pourquoi": { "type": "string" }, "relu": { "type": "boolean" } }, "required": ["note", "pourquoi", "relu"] })
}

fn texte(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}

fn texte_ou_rien(description: &str) -> Value {
    json!({ "type": ["string", "null"], "description": description })
}

fn oui(description: &str) -> Value {
    json!({ "type": "boolean", "description": description })
}

fn decimal(description: &str) -> Value {
    json!({ "type": "number", "description": description })
}

fn nombre(description: &str) -> Value {
    json!({ "type": "integer", "description": description })
}

fn textes(description: &str) -> Value {
    json!({ "type": "array", "items": { "type": "string" }, "description": description })
}

fn entiers(description: &str) -> Value {
    json!({ "type": "array", "items": { "type": "integer" }, "description": description })
}

fn liste_de(element: Value, description: &str) -> Value {
    json!({ "type": "array", "items": element, "description": description })
}

fn objet(proprietes: &[(&str, Value)], requis: &[&str]) -> Value {
    let proprietes: Map<String, Value> = proprietes.iter().map(|(cle, schema)| (cle.to_string(), schema.clone())).collect();
    json!({ "type": "object", "properties": proprietes, "required": requis, "additionalProperties": false })
}

const OU: &str = "A category, or “Category/Folder”. Case and accents do not count.";

/// Toutes les commandes passées en Rust, dans l'ordre où on les apprend.
pub fn catalogue() -> Vec<Commande> {
    let case = |dossiers: Option<Value>| {
        let mut proprietes = vec![
            ("nom", texte("Its name in the sheets.")),
            ("titre", texte("Its title, as it reads.")),
            ("nombre", nombre("Its references, those of its folders included.")),
            ("videos", nombre("Among them, the videos.")),
            ("collections", nombre("Among them, the image collections.")),
            ("images", nombre("The kept images of all its references.")),
            ("miniature", texte_ou_rien("“reference/image.jpg”: the chosen one, otherwise the first image of its references.")),
        ];
        let mut requis = vec!["nom", "titre", "nombre", "videos", "collections", "images", "miniature"];
        if let Some(d) = dossiers {
            proprietes.push(("dossiers", d));
            requis.push("dossiers");
        }
        objet(&proprietes, &requis)
    };
    // Ce qui se dit d'une référence, dans une liste comme sur sa fiche.
    let reference = |en_plus: Vec<(&str, Value)>| {
        let mut proprietes = vec![
            ("nom", texte("The name of its folder: it is how it is designated.")),
            ("code", texte("Its code in the Studio suite, given once: RS-P01. It can be given in place of the name. Empty if the code register cannot be written.")),
            ("titre", texte("")), ("auteur", texte("")), ("url", texte("The link of the video; empty for an image collection.")),
            ("plateforme", texte("youtube, instagram… or “images” for an image collection.")),
            ("duree", nombre("The duration of the video in seconds; 0 if it is not noted.")),
            ("serie", texte("The batch it comes from, empty otherwise.")),
            ("categorie", texte("The name of its category, empty if it is still unsorted.")), ("dossier", texte("The name of its folder, empty otherwise.")),
            ("texte", oui("Its text (transcript) is ready.")),
            ("video", oui("Its video is on this PC.")),
        ];
        proprietes.extend(en_plus);
        let requis: Vec<&str> = proprietes.iter().map(|(cle, _)| *cle).collect();
        objet(&proprietes, &requis)
    };
    vec![
        Commande {
            nom: "liste",
            categorie: "lire",
            resume: "The references of the library: all of them, those of a category or a folder, or those still unsorted.",
            cibles: None,
            entree: objet(&[("dans", texte(OU)), ("a_ranger", oui("Only the references without a category."))], &[]),
            sortie: objet(&[("references", liste_de(reference(vec![
                ("image", texte("Its first kept image, “reference/image.jpg”; empty if it has none.")),
            ]), "By name."))], &["references"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "ranger",
            categorie: "monter",
            resume: "Sorts references, by their names or a whole series, into a category or a folder, created if needed. No file moves.",
            cibles: Some(("noms", true)),
            entree: objet(&[
                ("noms", textes("The names of the references, those of “list”.")),
                ("dans", texte("A category, or “Category/Folder”. Empty: the references are put back to unsorted.")),
                ("serie", texte("All the references of this series, in addition to the names given.")),
            ], &["dans"]),
            sortie: objet(&[
                ("nombre", nombre("The references sorted.")),
                ("ou", texte_ou_rien("Where they are now, for example “Maps › Old maps”; nothing if they are put back to unsorted.")),
                ("creations", textes("What was created along the way, in sentences.")),
            ], &["nombre", "ou", "creations"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "categories",
            categorie: "lire",
            resume: "The categories in their order, their folders, their number of references, their thumbnail, and what is left to sort.",
            cibles: None,
            entree: objet(&[], &[]),
            sortie: objet(&[
                ("categories", liste_de(case(Some(liste_de(case(None), ""))), "")),
                ("a_ranger", nombre("The references without a category.")),
            ], &["categories", "a_ranger"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "categorie",
            categorie: "monter",
            resume: "Creates a category or a folder, changes its title or its thumbnail, or removes it if it is empty.",
            cibles: Some(("chemin", false)),
            entree: objet(&[
                ("chemin", texte(OU)),
                ("titre", texte("Its new title. The sheets do not change.")),
                ("miniature", texte("An image of a reference: “reference/image.jpg”.")),
                ("retirer", oui("Removes it, only if it is empty.")),
            ], &["chemin"]),
            sortie: objet(&[("phrase", texte("What was done."))], &["phrase"]),
            reserves: &["retirer"],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "images",
            categorie: "lire",
            resume: "The images by source (Pinterest, other videos, my own): their counts, or their names for one source.",
            cibles: None,
            entree: objet(&[("dans", texte(OU)), ("source", texte("A source: pinterest, video, moi, midjourney, web, fichier. Gives the names of the images of that rank."))], &[]),
            sortie: objet(&[("rangs", liste_de(objet(&[
                ("source", texte("")), ("titre", texte("")), ("nombre", nombre("")),
                ("images", textes("“reference/image.jpg”, only when a source is asked for.")),
            ], &["source", "titre", "nombre"]), "One rank per source."))], &["rangs"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "provenance",
            categorie: "monter",
            resume: "Says where a collection comes from, or a photo added to a video. “moi”: the person's own photos.",
            cibles: Some(("cibles", true)),
            entree: objet(&[
                ("cibles", textes("Collections (their name) or photos added to a video (“reference/image.jpg”).")),
                ("source", texte("pinterest, midjourney, web, fichier or moi.")),
            ], &["cibles", "source"]),
            sortie: objet(&[("nombre", nombre("The images concerned.")), ("rang", texte("The rank where they now read."))], &["nombre", "rang"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "fiche",
            categorie: "lire",
            resume: "The sheet of a reference: its kept images, its added photos, the images of the video on this PC, where to read its text. Can rename it.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("The name of the reference, that of “list”.")),
                ("titre", texte("Its new title, 200 characters at most. Its folder is renamed after it, in the repository and on the PC: the answer gives its new name.")),
                ("pourquoi", texte("What the person likes in this style, 2000 characters at most. Empty: the text is erased.")),
                ("images", textes("Its kept images become exactly these, ten at most, taken among “plans”. The other images of the video leave the repository; they stay on the PC.")),
            ], &["nom"]),
            sortie: reference(vec![
                ("pourquoi", texte("What the person likes in this style.")),
                ("interet", interet()),
                ("style", texte("Its style sheet, written in words (style.md): palette, framing, rhythm, what the person keeps. Empty as long as it is only the template.")),
                ("origine", texte("For a board: the project code in the tool of the suite it comes from (SC-P03). Empty otherwise.")),
                ("styles", liste_de(objet(&[
                    ("nom", texte("The name of the style reference.")), ("code", texte("Its code: RS-P07.")), ("titre", texte("")),
                    ("pourquoi", texte("What the person likes in this style.")), ("style", texte("Its style sheet, written in words; empty if it is not written.")),
                    ("dossier_images", texte("The folder of its images on this PC.")), ("images", textes("Its images, by their name in that folder.")),
                ], &["nom", "code", "titre", "pourquoi", "style", "dossier_images", "images"]), "For a board: the references whose style it reproduces, with their words and their images. Empty otherwise.")),
                ("images", textes("Its kept images in the repository. For a video: those that carry the name of their second (003m12s.jpg).")),
                ("dossier_images", texte("The folder of its images on this PC, in full: each image of “images”, “photos” and “elements” is there under its name.")),
                ("photos", liste_de(objet(&[("fichier", texte("")), ("source", texte("pinterest, midjourney, web, fichier or moi."))], &["fichier", "source"]),
                    "The photos added to a video, each with its source. Empty for a collection.")),
                ("plans", textes("The images cut from the video on this PC, the kept ones included. Empty for a collection.")),
                ("apercu", texte("Its overview, from the repository: its kept images side by side in one image, “references/<name>/apercu.jpg”. Empty if there is none.")),
                ("transcript", texte("Where to read its text, from the repository: “references/<name>/transcript.md”. Empty if there is none.")),
                ("pinterest", json!({ "type": ["object", "null"], "description": "The linked Pinterest board, and the number of pins already taken; nothing without a board.",
                    "properties": { "tableau": { "type": "string" }, "prises": { "type": "integer" } }, "required": ["tableau", "prises"] })),
                ("elements", json!({ "type": ["array", "null"], "description": "For a board: its elements, each with its images; nothing if it is not one.",
                    "items": element_dit(&[("google", texte("The address of its Google Images search, to open: the tool takes nothing there, the person chooses."))]) })),
            ]),
            reserves: &["titre", "pourquoi", "images"],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "renommer",
            categorie: "monter",
            resume: "Renames a project: the board or the reference with this code gets a new title. Its code never changes. Same form in every tool of the suite.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("The code of the project (RS-P12), or its name, that of “list”.")),
                ("titre", texte("Its new title, 200 characters at most. Its folder is renamed after it, in the repository and on the PC: the answer gives its new name.")),
            ], &["nom", "titre"]),
            sortie: objet(&[
                ("code", texte("Its code, unchanged.")), ("nom", texte("Its name now.")),
                ("titre", texte("Its title now.")), ("avant", texte("Its title before.")),
            ], &["code", "nom", "titre", "avant"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "noter",
            categorie: "proposer",
            resume: "The interest score of a reference, from 1 to 5, and why in one sentence. With only its name, returns the score as it is. A score written by an AI stays “not reviewed”; a reviewed score is not changed without saying “reviewed” again.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("The code of the reference (RS-P12), or its name, that of “list”.")),
                ("interet", nombre("From 1 (keep for later) to 5 (to work on first).")),
                ("pourquoi", texte("Why, in one sentence: what can be learnt or redone from it. 2000 characters at most.")),
                ("relu", oui("The person has reviewed this score. A score written by an AI stays “not reviewed” until the person says so themselves.")),
            ], &["nom"]),
            sortie: objet(&[("nom", texte("")), ("interet", interet())], &["nom", "interet"]),
            reserves: &[],
            gestes: &["relu"],
            chemins: &[],
        },
        Commande {
            nom: "decouper",
            categorie: "monter",
            resume: "Cuts the video of a reference into images again on this PC (ffmpeg), then keeps ten at most, spread out, in the repository.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("The name of the reference, that of “list”.")),
                ("seuil", decimal("From which change of image a new shot starts: 0.3 usually. Lower gives more images, higher gives fewer.")),
            ], &["nom"]),
            sortie: objet(&[
                ("decoupees", nombre("The images cut, which wait on this PC.")),
                ("images", textes("Those kept in the repository.")),
            ], &["decoupees", "images"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "capturer",
            categorie: "monter",
            resume: "Adds to the cut images that of a precise second of the video (ffmpeg). It waits on this PC: “show” keeps it.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("The name of the reference, that of “list”.")),
                ("seconde", decimal("Where to take the image in the video, in seconds: 134.5.")),
            ], &["nom"]),
            sortie: objet(&[("image", texte("The name of the image, after its second: 002m14s.jpg."))], &["image"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "transcrire",
            categorie: "monter",
            resume: "(Re)writes the text of a video, transcript.md: from its subtitles, otherwise by transcribing its audio on this PC (Whisper, in ffmpeg).",
            cibles: Some(("nom", false)),
            entree: objet(&[("nom", texte("The name of the reference, that of “list”."))], &["nom"]),
            sortie: objet(&[
                ("lignes", nombre("The lines of text found; 0 if the video does not speak.")),
                ("transcript", texte("Where to read the text, from the repository: “references/<name>/transcript.md”.")),
            ], &["lignes", "transcript"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "ajouter",
            categorie: "deposer",
            resume: "Turns a YouTube or Instagram link into a reference: the video comes to this PC (yt-dlp); its sheet, its text and ten images at most go into the repository.",
            cibles: Some(("lien", false)),
            entree: objet(&[
                ("lien", texte("A single https link to a video: youtube.com, youtu.be or instagram.com.")),
                ("nom", texte("The name of the reference. Without it, the title of the video gives it.")),
                ("pourquoi", texte("What the person likes in this style, 2000 characters at most.")),
                ("serie", texte("What files together the videos of one channel, 80 characters at most.")),
                ("textes", oui("The sheet and the text only, without the video or its images. Giving the link again without “text_only” brings the video.")),
            ], &["lien"]),
            sortie: objet(&[
                ("nom", texte("The name of the reference, for the other commands.")),
                ("titre", texte("The title of the video.")),
                ("video", oui("The video is on this PC.")),
                ("lignes", json!({ "type": ["integer", "null"], "description": "The lines of the text written; 0 if the text is still missing (transcript.md says why); nothing if a text already there was kept." })),
                ("decoupees", nombre("The images cut, which wait on this PC.")),
                ("images", textes("Those kept in the repository.")),
            ], &["nom", "titre", "video", "lignes", "decoupees", "images"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "importer",
            categorie: "deposer",
            resume: "Brings images from this PC, or chosen on the web by their address, into the library: a collection (an artist, a theme), created if needed, or the photos added to the sheet of a video. A light copy goes into the repository, the original stays on the PC.",
            cibles: Some(("chemins", true)),
            entree: objet(&[
                // ponytail: une adresse du web se donne avec les chemins, donc seulement à la main : la page ne transmet aucun chemin. Lui donner son propre argument quand un écran choisira des images sur le web.
                ("chemins", textes("jpg, png or webp files of this PC, or folders that hold some: they are copied. Or the http(s) address of an image chosen on the web: it is downloaded (30 MB at most) and the address becomes its original link. Without a path: the images of the “_a-trier” folder, next to the videos, which leave it.")),
                ("nom", texte("The name of the collection (an artist, a theme). That of a video already there: the images become its added photos.")),
                ("source", texte("Where these images come from: pinterest, midjourney, web, fichier (usually) or moi.")),
                ("auteur", texte("The author of the images, noted when the collection is created.")),
                ("element", texte("In a board: the element where these images go.")),
            ], &["nom"]),
            sortie: objet(&[
                ("nom", texte("The name of the reference that received the images.")),
                ("images", textes("The images that entered, by name.")),
                ("refusees", liste_de(objet(&[("fichier", texte("")), ("raison", texte(""))], &["fichier", "raison"]), "What did not enter, and why.")),
            ], &["nom", "images", "refusees"]),
            reserves: &[],
            gestes: &[],
            chemins: &["chemins"],
        },
        Commande {
            nom: "lot",
            categorie: "deposer",
            resume: "The videos of a YouTube channel or playlist, in passes: twenty at most at a time (yt-dlp). What is already there is not redone: running the same command again resumes where the batch stopped.",
            cibles: Some(("lien", false)),
            entree: objet(&[
                ("lien", texte("The https link of a YouTube channel or playlist. For a channel, the “Videos” tab is read: without Shorts or live streams.")),
                ("mots", textes("Keeps only the videos whose title carries one of these words. Capitals and accents do not count.")),
                ("max", nombre("How many videos to take in this pass: 20 usually. 0 counts without taking anything.")),
                ("textes", oui("The sheets and the texts only, without the videos or their images. The same batch without “text_only” brings the videos.")),
                ("serie", texte("What files together the videos of this batch, 80 characters at most.")),
                ("pause", nombre("The seconds left to the platform between two videos: 10 usually.")),
            ], &["lien"]),
            sortie: objet(&[
                ("trouvees", nombre("The videos of the channel, once the words are applied.")),
                ("deja", nombre("Those that were already there.")),
                ("ajoutees", textes("The names of the references added or completed in this pass.")),
                ("erreurs", liste_de(objet(&[("lien", texte("")), ("titre", texte("")), ("raison", texte(""))], &["lien", "titre", "raison"]),
                    "The videos that failed (removed, members only…): the batch went on without them.")),
                ("restent", nombre("Those left to take: run the same command again.")),
                ("arret", texte_ou_rien("Why the batch stopped before the end of its pass (the platform blocks); nothing if it went to the end.")),
            ], &["trouvees", "deja", "ajoutees", "erreurs", "restent", "arret"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "decrire",
            categorie: "proposer",
            resume: "Writes or retouches the text of an image: its subject, its composition, its style, its digital art, its categories, its uses. With nothing given, returns the text as it is. A reviewed text is not changed without saying “reviewed” again.",
            cibles: Some(("image", false)),
            entree: objet(&[
                ("image", texte("“reference/image.jpg”, as in “search”.")),
                ("sujet", texte("What the image shows. 4000 characters at most, like each part.")),
                ("composition", texte("How it is built: the framing, the lines, the planes.")),
                ("style", texte("Its light, its colours, its texture.")),
                ("art", texte("What belongs to digital art: the technique, the rendering.")),
                ("lien", texte("The http or https address of the page the image comes from.")),
                ("categories", textes(FAMILLE)),
                ("pour", textes(USAGE)),
                ("relu", oui("The person has reviewed this text. A text written by an AI stays “not reviewed” until the person says so themselves.")),
            ], &["image"]),
            sortie: objet(&texte_d_image(vec![("image", texte("The image described."))]), &["image", "sujet", "composition", "style", "art", "categories", "pour", "lien", "relu"]),
            reserves: &[],
            gestes: &["relu"],
            chemins: &[],
        },
        Commande {
            nom: "grouper",
            categorie: "proposer",
            resume: "Creates or completes a group: images and a text that go together (without an image, it is a theme). Doing it again adds images and retouches what is given.",
            cibles: Some(("titre", false)),
            entree: objet(&[
                ("titre", texte("The title of the group, or its name. Written differently (accents, capitals), it designates the same group, which keeps its title.")),
                ("images", textes("Images to add to the group: “reference/image.jpg”.")),
                ("categorie", texte("What this group studies: style, composition or art-digital. Empty: nothing.")),
                ("pour", textes(USAGE)),
                ("texte", texte("What these images have in common, 4000 characters at most.")),
                ("remplacer", oui("The images given become the exact list of the group: the others leave it.")),
            ], &["titre"]),
            sortie: groupe_dit(),
            reserves: &["texte", "remplacer"],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "groupes",
            categorie: "lire",
            resume: "The groups and the themes, by name: their title, their text, their images.",
            cibles: None,
            entree: objet(&[], &[]),
            sortie: objet(&[("groupes", liste_de(groupe_dit(), ""))], &["groupes"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "chercher",
            categorie: "lire",
            resume: "Searches the library: the images, with their text and their groups, and the groups. Every word must be found; capitals and accents do not count.",
            cibles: Some(("mots", true)),
            entree: objet(&[
                ("mots", textes("Searched in the text of the image, the title and the author of its reference, the title of its groups. Without a word: everything.")),
                ("categorie", texte("Only what studies: style, composition or art-digital. An image inherits the category of its groups.")),
                ("pour", texte("Only what serves: storyboard, parallaxe or texte-video.")),
                ("source", texte("Only the images of this source: video, pinterest, midjourney, web, fichier or moi.")),
            ], &[]),
            sortie: objet(&[
                ("images", liste_de(objet(&texte_d_image(vec![
                    ("id", texte("“reference/image.jpg”.")), ("titre", texte("The title of its reference.")), ("auteur", texte("The author of its reference.")),
                    ("source", texte("Its source: video for an image of the video itself.")),
                    ("groupes", textes("The names of its groups.")),
                ]), &["id", "titre", "auteur", "source", "sujet", "composition", "style", "art", "categories", "pour", "lien", "relu", "groupes"]), "By identifier.")),
                ("groupes", liste_de(groupe_dit(), "By name.")),
            ], &["images", "groupes"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "retirer",
            categorie: "monter",
            resume: "Removes an image from its reference (its text and its place in the groups follow; the original stays on this PC), or removes a group (its images stay).",
            cibles: Some(("image", false)),
            entree: objet(&[
                ("image", texte("The image to remove: “reference/image.jpg”.")),
                ("groupe", texte("The group to remove, by its name or its title.")),
            ], &[]),
            sortie: objet(&[("image", texte_ou_rien("The image removed.")), ("groupe", texte_ou_rien("The name of the group removed."))], &["image", "groupe"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "lier",
            categorie: "monter",
            resume: "Links a Pinterest board to a reference: its pins will come from it. A board already linked is replaced; the pins already taken stay noted.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("The name of the reference, that of “list”.")),
                ("tableau", texte("The address of the board: https://www.pinterest.com/<account>/<board>/. The board must be public.")),
            ], &["nom", "tableau"]),
            sortie: objet(&[("nom", texte("")), ("tableau", texte("The address of the board, stored without what follows its name."))], &["nom", "tableau"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "synchroniser",
            categorie: "deposer",
            resume: "Takes the new images of the linked Pinterest boards: gallery-dl reads each board, then only the images of the pins not taken yet are downloaded. A pin taken does not come back, even if its image is removed.",
            cibles: Some(("noms", true)),
            entree: objet(&[("noms", textes("The references whose board is to be read. Without a name: all those that have a linked board."))], &[]),
            sortie: objet(&[("tableaux", liste_de(objet(&[
                ("nom", texte("The reference.")),
                ("tableau", texte("The address of its board.")),
                ("nouvelles", textes("The images that entered, by name.")),
                ("deja", nombre("The pins of the board already taken before.")),
                ("refusees", liste_de(objet(&[("id", texte("The number of the pin.")), ("raison", texte(""))], &["id", "raison"]), "The pins that did not enter, and why. They will be tried again.")),
                ("ignorees", nombre("What the board shows other than images: videos, sounds, texts.")),
            ], &["nom", "tableau", "nouvelles", "deja", "refusees", "ignorees"]), "One summary per reference."))], &["tableaux"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "planche",
            categorie: "proposer",
            resume: "Creates or completes a reference board: the elements of a video (a place, a building, an object), each with its photos. Also puts images of the board into an element.",
            cibles: Some(("titre", false)),
            entree: objet(&[
                ("titre", texte("The title of the board, or its name. An image collection already there becomes a board.")),
                ("elements", textes("Elements: “The lighthouse”, or “The lighthouse=Sablons lighthouse” to give its search words (no comma). New, it is added; already there, its words change.")),
                ("retirer", texte("An element to remove. Its images stay in the board.")),
                ("element", texte("The element to put the given images into.")),
                ("images", textes("Images of the board (“coque.jpg”) to put into this element: they leave the one they were in.")),
                ("styles", textes("The references whose style the board reproduces, by their name or their code: they become the exact list. Empty: none.")),
                ("origine", texte("The project code in the tool of the suite it comes from (SC-P03): the board is then found by this code. Empty: it is removed.")),
            ], &["titre"]),
            sortie: objet(&[
                ("nom", texte("The name of the board, for the other commands.")), ("titre", texte("")),
                ("elements", liste_de(element_dit(&[]), "In the order they were added.")),
                ("styles", textes("The references whose style it reproduces, by their name. “show” gives them with their words and their images.")),
                ("origine", texte("The project code in the tool it comes from; empty otherwise.")),
            ], &["nom", "titre", "elements", "styles", "origine"]),
            // Les styles d'un projet et son code d'origine sont le choix de la personne.
            reserves: &["retirer", "styles", "origine"],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "commons",
            categorie: "proposer",
            resume: "Searches Wikimedia Commons for free photos for an element of a board: twenty at most, with their author and their licence. Nothing is downloaded: “take” stores those the person ticks.",
            cibles: Some(("planche", false)),
            entree: objet(&[
                ("planche", texte("The name of the board.")),
                ("element", texte("The element to search for.")),
                ("mots", texte("Other words, for this search only. Without them: the search words of the element.")),
            ], &["planche", "element"]),
            sortie: objet(&[
                ("nom", texte("The board.")), ("element", texte("The element, under its real name.")), ("mots", texte("The words searched.")),
                ("photos", liste_de(objet(&[
                    ("id", texte("Its number on Commons: it is the one given to “take”.")), ("titre", texte("")),
                    // fr: les deux valeurs gardées telles quelles dans les fichiers, citées
                    ("auteur", texte("“auteur inconnu” if Commons does not say it.")), ("licence", texte("“licence à vérifier” if Commons does not say it.")),
                    ("largeur", nombre("Of the original, in pixels.")), ("hauteur", nombre("")),
                    ("vignette", texte("The address of a small image, to show it.")), ("page", texte("Its page on Commons.")),
                    ("deja", oui("It is already in the board.")),
                ], &["id", "titre", "auteur", "licence", "largeur", "hauteur", "vignette", "page", "deja"]), "In the order of Commons. What is not an image (PDF, film, sound) is set aside.")),
            ], &["nom", "element", "mots", "photos"]),
            // Le MCP n'appelle jamais Internet : chercher sur Commons reste un geste de la personne.
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "prendre",
            categorie: "deposer",
            resume: "Stores in an element of a board the Wikimedia Commons photos the person ticked, twenty at most: the image reduced to 1920 wide is downloaded, with its author, its licence and its original page.",
            cibles: Some(("planche", false)),
            entree: objet(&[
                ("planche", texte("The name of the board.")),
                ("element", texte("The element that receives the photos.")),
                ("photos", textes("The numbers of the photos, those of “commons”.")),
            ], &["planche", "element", "photos"]),
            sortie: objet(&[
                ("nom", texte("The board.")), ("element", texte("The element, under its real name.")),
                ("images", textes("The images that entered, in the order asked.")),
                ("deja", nombre("The ticked photos that were already in the board: they are not taken again.")),
                ("refusees", liste_de(objet(&[("photo", texte("Its title, otherwise what was given.")), ("raison", texte(""))], &["photo", "raison"]), "What did not enter, and why.")),
            ], &["nom", "element", "images", "deja", "refusees"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "credits",
            categorie: "lire",
            resume: "The credits of a board, to put under the video: one line per Wikimedia Commons photo (title, author, licence, page). An image taken elsewhere has none: it is a model.",
            cibles: Some(("planche", false)),
            entree: objet(&[("planche", texte("The name of the board."))], &["planche"]),
            sortie: objet(&[("photos", nombre("The photos credited.")), ("texte", texte("The text to copy; empty if there is nothing to credit."))], &["photos", "texte"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "extraire",
            categorie: "monter",
            resume: "Cuts a passage of a video (ffmpeg), within a crop, and keeps it on this PC as an animated model: its clip, one drawing per pose, the rate and the direction of the loop measured.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("The name of the reference, that of “list”. Its video must be on this PC.")),
                ("element", texte("What the clip shows, 80 characters at most: “The worker with the pickaxe”. It gives the clip its name.")),
                ("debut", decimal("The start of the passage in the video, in seconds: 134.")),
                ("fin", decimal("Its end, in seconds: 136.5. Twenty seconds at most after the start.")),
                ("cadre", entiers("What is kept of the image, in pixels: x, y, width, height; at least 16 on each side. Without a crop: the whole image.")),
                ("genre", texte("boucle (usually), rotation, deplacement or effet. A rotation or a deplacement keeps a single drawing, the first.")),
                ("seuil", decimal("The gap, from 0 to 255, beyond which two images are two poses: 14 usually. Lower, more poses.")),
                ("remplacer", oui("Redoes the clip that already has this name. The old one stays if the new one fails.")),
            ], &["nom", "element", "debut", "fin"]),
            sortie: extrait_dit(),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "regler",
            categorie: "monter",
            resume: "Tunes an animated clip: its kept poses, its rate, the direction of its loop, its kind, its note, its displayed name. The order of the poses follows.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("The name of the reference.")),
                ("extrait", texte("The name of the clip, that of “clips”.")),
                ("poses", textes("The kept poses become exactly these, by their number: 1, 03 or 01.png. The drawings of the others stay in the folder.")),
                ("cadence", nombre("The number of drawings per second, from 1 to 30.")),
                ("sens", texte("allerRetour (1, 2, 3, 2) or rond (1, 2, 3).")),
                ("genre", texte("boucle, rotation, deplacement or effet.")),
                ("note", texte("A free note, 4000 characters at most. Empty: it is erased.")),
                ("element", texte("The displayed name, 80 characters at most. The folder keeps its first name.")),
            ], &["nom", "extrait"]),
            sortie: extrait_dit(),
            // Les poses gardées, la cadence, le sens : ses choix sur le modèle. Le MCP les lit, il ne les change pas.
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "extraits",
            categorie: "lire",
            resume: "The animated clips of a video, in the order of the film: their poses, their rate, their folder on this PC, and the requests ready to paste into Studio Image and Studio Motion.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("The name of the reference, that of “list”.")),
                ("extrait", texte("Only this clip.")),
                ("retirer", texte("A clip to remove: its folder goes, the video stays.")),
            ], &["nom"]),
            sortie: objet(&[("extraits", liste_de(extrait_dit(), "In the order of the film; after a removal, those that remain."))], &["extraits"]),
            reserves: &["retirer"],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "etat",
            categorie: "lire",
            resume: "What is installed on this PC and what is missing, with the gesture to install it: yt-dlp, Deno, ffmpeg, Whisper and its model, gallery-dl.",
            cibles: None,
            entree: objet(&[], &[]),
            sortie: objet(&[
                ("pret", oui("There is enough to add a video: what is missing, if anything, is optional.")),
                ("lignes", liste_de(objet(&[
                    ("quoi", texte("The program, and what it is for.")),
                    ("ok", oui("It is there.")),
                    ("detail", texte("What it says about itself, on one line (its version); “missing” if it is not there.")),
                    ("geste", texte("The command that installs it, or what to put and where.")),
                    ("facultatif", oui("It only serves videos without subtitles or Pinterest boards.")),
                ], &["quoi", "ok", "detail", "geste", "facultatif"]), "One line per program, always in the same order.")),
            ], &["pret", "lignes"]),
            // Regarder ce qui est installé lance ces programmes sur son PC : par le MCP, non.
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "appels",
            categorie: "lire",
            resume: "The “Code mode” dashboard, read from the journal of this PC: who came (which AI, for which tool, with which role), on which references, what was taken, added, proposed or refused, and the thread of the last calls.",
            cibles: None,
            entree: objet(&[("depuis", nombre("Only the calls since that moment, in seconds since 1970 (the “t” of a call). With nothing: the whole journal."))], &[]),
            sortie: objet(&[
                ("outil", texte("The code of this tool in the suite: RS.")),
                ("chiffres", objet(&[
                    ("appels", nombre("The calls noted, refusals and failures included.")),
                    ("total", nombre("The calls of the whole journal, whatever “since” says.")),
                    ("ia", nombre("The different AIs that said their name.")),
                    ("outils", nombre("The different tools people came for.")),
                    ("pris", nombre("The items read or found. Help and this dashboard do not count.")),
                    ("deposes", nombre("The videos and the images added.")),
                    ("propositions", nombre("The texts, the groups and the boards proposed.")),
                    ("refus", nombre("The calls closed to the caller's role.")),
                ], &["appels", "total", "ia", "outils", "pris", "deposes", "propositions", "refus"])),
                ("venus", liste_de(objet(&[
                    ("pour", texte("The code of the tool served (SM, SV…), or “inconnu”.")),
                    ("ia", texte("The AI that came, or “inconnu”.")),
                    ("role", texte("The role of its last visit.")),
                    ("raison", texte("The reason given at its last visit.")),
                    ("appels", nombre("Its calls.")),
                    ("dernier", texte("The moment of its last call, in universal time.")),
                    ("t", nombre("The same moment, in seconds since 1970.")),
                    ("pris", nombre("The items it read or found.")),
                    ("deposes", nombre("The files it added.")),
                    ("propositions", nombre("Its proposals.")),
                    ("refus", nombre("Its refused calls.")),
                ], &["pour", "ia", "role", "raison", "appels", "dernier", "t", "pris", "deposes", "propositions", "refus"]), "One card per tool served and per AI, the last to come first.")),
                ("projets", liste_de(objet(&[
                    ("code", texte("The code of the reference: RS-P02.")),
                    ("titre", texte("Its title today; empty if it is no longer there.")),
                    ("appels", nombre("The calls that targeted it.")),
                    ("par", liste_de(objet(&[("pour", texte("The code of the tool served, or “inconnu”.")), ("appels", nombre("Its calls on this reference."))], &["pour", "appels"]), "For which tools, the most frequent first.")),
                ], &["code", "titre", "appels", "par"]), "The references targeted, the most called first.")),
                ("sans_projet", nombre("The calls that do not target a reference: a list, help, several references at once.")),
                ("fil", liste_de(objet(&[
                    ("id", texte("The number of the call: RS-000124.")),
                    ("quand", texte("The moment, in universal time.")),
                    ("t", nombre("The same moment, in seconds since 1970.")),
                    ("ia", texte("The AI, or “inconnu”.")),
                    ("pour", texte("The code of the tool served, or “inconnu”.")),
                    ("projet", texte_ou_rien("The code of the reference targeted, if there is one.")),
                    ("commande", texte("The command called.")),
                    ("categorie", texte("Its category for this call: read, propose, deposit, edit; empty for an unknown command.")),
                    ("pris", texte("What the caller took or added, in a few words, in the language of whoever reads.")),
                    ("resultat", texte("ok, refuse or erreur.")),
                ], &["id", "quand", "t", "ia", "pour", "projet", "commande", "categorie", "pris", "resultat"]), "The last fifty calls, the last one first.")),
            ], &["outil", "chiffres", "venus", "projets", "sans_projet", "fil"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "roles",
            categorie: "lire",
            resume: "What it takes to plug another tool in: the tools of the suite and the role that usually suits them here, what each role opens, the commands of each category, and where the program to launch is.",
            cibles: None,
            entree: objet(&[], &[]),
            sortie: objet(&[
                ("outil", texte("The code of this tool in the suite: RS.")),
                ("outils", liste_de(objet(&[
                    ("code", texte("Its code: SM.")), ("nom", texte("Its name.")), ("emoji", texte("Its sign.")), ("role", texte("The role that usually suits it here.")),
                ], &["code", "nom", "emoji", "role"]), "The other tools of the suite.")),
                ("roles", liste_de(objet(&[("nom", texte("The role.")), ("ouvre", textes("The categories it opens."))], &["nom", "ouvre"]), "The roles of the convention, from the most closed to the most open.")),
                ("categories", liste_de(objet(&[("nom", texte("read, propose, deposit or edit.")), ("commandes", textes("Its commands."))], &["nom", "commandes"]), "The commands of each category.")),
                ("sans_role", texte("The role of a caller who does not say theirs.")),
                ("commande", texte("The program that runs, with its full path. A tool is plugged in through it: “<command> mcp --role images --for SI”.")),
            ], &["outil", "outils", "roles", "categories", "sans_role", "commande"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
    ]
}

/// Un extrait animé, tel qu'il se lit dans une réponse.
fn extrait_dit() -> Value {
    let proprietes = [
        ("nom", texte("The name of its folder: it is how it is designated.")),
        ("element", texte("What it shows.")), ("genre", texte("boucle, rotation, deplacement or effet.")),
        ("debut", decimal("Where it starts in the video, in seconds.")), ("fin", decimal("Where it ends.")),
        ("cadre", json!({ "type": ["object", "null"], "description": "What is kept of the image, in pixels; nothing for the whole image.",
            "properties": { "x": { "type": "integer" }, "y": { "type": "integer" }, "l": { "type": "integer" }, "h": { "type": "integer" } }, "required": ["x", "y", "l", "h"] })),
        ("images_par_seconde", decimal("Those of the video.")),
        ("poses", liste_de(objet(&[
            ("fichier", texte("Its drawing, in the “poses” folder: 01.png.")), ("tenue", nombre("The number of images of the video it lasts.")), ("gardee", oui("")),
        ], &["fichier", "tenue", "gardee"]), "One drawing per pose, numbered from one end of the gesture to the other.")),
        ("suite", liste_de(json!({ "type": "integer" }), "The poses in the order the video shows them.")),
        ("cadence", nombre("The number of drawings per second; 0 for a single drawing that turns or slides.")),
        ("sens", texte("allerRetour or rond.")),
        ("ordre", liste_de(json!({ "type": "integer" }), "The order in which the kept poses play: 1, 2, 3, 2.")),
        ("note", texte("")), ("cree_le", texte("")),
        ("dossier", texte("Its folder on this PC: clip.mkv, and the drawings in “poses”.")),
        ("detail", texte("Its summary in one line, in the language of whoever reads: “3 poses · 3 drawings per second · 2.6 s”.")),
        ("demandes", objet(&[
            ("image", texte("For Studio Image.")), ("motion", texte("For Studio Motion.")), ("rotoscopie", texte("Only if needed.")),
        ], &["image", "motion", "rotoscopie"])),
    ];
    let requis: Vec<&str> = proprietes.iter().map(|(cle, _)| *cle).collect();
    objet(&proprietes, &requis)
}

/// Un élément de planche, tel qu'il se lit dans une réponse.
fn element_dit(en_plus: &[(&str, Value)]) -> Value {
    let mut proprietes = vec![
        ("nom", texte("A place, a building, an object of the video.")), ("mots", texte("Its search words, on Commons as on Google Images.")),
        ("images", textes("Its images, by their name in the board.")),
    ];
    proprietes.extend(en_plus.iter().cloned());
    let requis: Vec<&str> = proprietes.iter().map(|(cle, _)| *cle).collect();
    objet(&proprietes, &requis)
}

/// Un élément lu dans une fiche : seulement ce que son schéma annonce.
fn element(lu: &Value) -> Value {
    json!({ "nom": lu["nom"].as_str().unwrap_or(""), "mots": lu["mots"].as_str().unwrap_or(""), "images": lu["images"].as_array().cloned().unwrap_or_default() })
}

const FAMILLE: &str = "What this text studies: style, composition, art-digital. Nothing to do with the categories where references are sorted.";
const USAGE: &str = "What it can serve: storyboard, parallaxe, texte-video.";

/// Le texte d'une image, tel qu'il se lit dans une réponse, après ce qui la désigne.
fn texte_d_image(mut debut: Vec<(&'static str, Value)>) -> Vec<(&'static str, Value)> {
    let groupes = debut.iter().position(|(cle, _)| *cle == "groupes").map(|i| debut.remove(i));
    debut.extend([
        ("sujet", texte("What the image shows.")), ("composition", texte("")), ("style", texte("")), ("art", texte("What belongs to digital art.")),
        ("categories", textes("style, composition, art-digital.")), ("pour", textes("storyboard, parallaxe, texte-video.")),
        ("lien", texte("The page the image comes from, empty otherwise.")), ("relu", oui("The person has reviewed this text.")),
        ("auteur", texte("For a Wikimedia Commons photo only: its author.")), ("licence", texte("For a Wikimedia Commons photo only: its licence.")),
    ]);
    debut.extend(groupes);
    debut
}

/// Un groupe, tel qu'il se lit dans une réponse.
fn groupe_dit() -> Value {
    objet(&[
        ("nom", texte("Its name: it is how it is designated.")), ("titre", texte("")),
        ("categorie", texte("style, composition or art-digital; empty otherwise.")), ("pour", textes("storyboard, parallaxe, texte-video.")),
        ("texte", texte("What its images have in common.")), ("images", textes("“reference/image.jpg”, in the order they were added.")),
    ], &["nom", "titre", "categorie", "pour", "texte", "images"])
}

/// Une commande du catalogue, par son nom.
/// Une commande telle qu'on l'annonce à qui va l'appeler : son nom, sa catégorie et ses arguments sous leur mot anglais.
/// Entière, elle dit aussi ce qu'elle attend et ce qu'elle rend. Les clés de l'annonce ne bougent pas.
pub fn annonce(c: &Commande, entiere: bool) -> Value {
    let mut annonce = json!({ "nom": officiel(VERBES, c.nom), "resume": c.resume, "categorie": officiel(CATEGORIES, c.categorie) });
    if entiere {
        annonce["entree"] = annoncee(&c.entree);
        annonce["sortie"] = c.sortie.clone();
    }
    annonce
}

/// La commande de ce nom, qu'il soit dit en anglais ou par l'ancien mot. Celles qu'on montre en cas d'erreur sont les mots anglais.
pub fn commande(nom: &str) -> Rendu<Commande> {
    let toutes = catalogue();
    let noms: Vec<&str> = toutes.iter().map(|c| officiel(VERBES, c.nom)).collect();
    let geste = dire!("Commands: {}.", "Commandes : {}.", noms.join(", "));
    let cherchee = ancien(VERBES, nom);
    toutes.into_iter().find(|c| c.nom == cherchee).ok_or_else(|| Souci::inconnu(dire!("Unknown command: {nom}", "Commande inconnue : {nom}"), geste))
}

/// Le texte d'une référence est prêt quand son transcript existe et ne dit pas qu'il manque (même règle que l'outil Node).
/// La phrase qui dit qu'il manque est écrite dans la langue de qui a ajouté : les deux se lisent.
pub(crate) fn texte_pret(depot: &Path, nom: &str) -> bool {
    let manque = |t: &str| ["Pas encore de transcript", "No transcript yet"].iter().any(|phrase| t.contains(phrase));
    std::fs::read_to_string(depot.join("references").join(nom).join("transcript.md")).is_ok_and(|t| !manque(&t))
}

/// Les arguments, une fois vérifiés contre le schéma : chaque lecture est sûre.
struct Args<'a>(&'a Map<String, Value>);

impl Args<'_> {
    fn texte(&self, cle: &str) -> Option<&str> {
        self.0.get(cle).and_then(Value::as_str)
    }

    fn entier(&self, cle: &str) -> Option<i64> {
        self.0.get(cle).and_then(Value::as_i64)
    }

    fn decimal(&self, cle: &str) -> Option<f64> {
        self.0.get(cle).and_then(Value::as_f64)
    }

    fn oui(&self, cle: &str) -> bool {
        self.0.get(cle).and_then(Value::as_bool).unwrap_or(false)
    }

    fn textes(&self, cle: &str) -> Vec<String> {
        self.0.get(cle).and_then(Value::as_array).map(|l| l.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default()
    }

    fn entiers(&self, cle: &str) -> Option<Vec<i64>> {
        self.0.get(cle).and_then(Value::as_array).map(|l| l.iter().filter_map(Value::as_i64).collect())
    }

    /// La liste, seulement si elle est donnée : une liste vide n'est pas une liste absente.
    fn textes_donnes(&self, cle: &str) -> Option<Vec<String>> {
        self.0.contains_key(cle).then(|| self.textes(cle))
    }
}

/// Refuse un argument que la commande ne connaît pas, ou qui n'a pas le type annoncé : rien n'est ignoré en silence.
fn verifier(c: &Commande, arguments: &Map<String, Value>) -> Rendu<()> {
    let connus = c.entree["properties"].as_object().expect("une entrée a des propriétés");
    // Ce qu'on dit de la commande et de ses arguments, on le dit avec les mots qu'une IA tape : en anglais.
    let nom = officiel(VERBES, c.nom);
    for (cle, valeur) in arguments {
        let Some(schema) = connus.get(cle) else {
            let noms: Vec<&str> = connus.keys().map(|cle| officiel(OPTIONS, cle)).collect();
            let noms = if noms.is_empty() { dire!("none", "aucun") } else { noms.join(", ") };
            return Err(Souci::new(dire!("Unknown argument for “{nom}”: {cle}", "Argument inconnu pour « {nom} » : {cle}"), dire!("Arguments of “{nom}”: {noms}.", "Arguments de « {nom} » : {noms}.")));
        };
        let (bon, attendu) = match schema["type"].as_str() {
            Some("string") => (valeur.is_string(), mot!("a text", "un texte")),
            Some("boolean") => (valeur.is_boolean(), mot!("true or false", "vrai ou faux")),
            Some("number") => (valeur.is_number(), mot!("a number", "un nombre")),
            Some("integer") => (valeur.as_i64().is_some(), mot!("a whole number", "un nombre entier")),
            Some("array") if schema["items"]["type"] == "integer" => (valeur.as_array().is_some_and(|l| l.iter().all(|n| n.as_i64().is_some())), mot!("a list of whole numbers", "une liste de nombres entiers")),
            Some("array") => (valeur.as_array().is_some_and(|l| l.iter().all(Value::is_string)), mot!("a list of texts", "une liste de textes")),
            _ => (true, ""),
        };
        if !bon {
            return Err(Souci::new(dire!("The argument “{}” of “{nom}” must be {attendu}.", "L'argument « {} » de « {nom} » doit être {attendu}.", officiel(OPTIONS, cle)), ""));
        }
    }
    Ok(())
}

/// La commande existe-t-elle, et ses arguments sont-ils bien écrits ? Sans rien lancer. Les arguments sont ceux que le programme lit :
/// qui appelle les a déjà entendus.
pub fn verifier_appel(nom: &str, arguments: &Value) -> Rendu<()> {
    let c = commande(nom)?;
    match arguments {
        Value::Null => Ok(()),
        Value::Object(objet) => verifier(&c, objet),
        _ => Err(Souci::new(dire!("The arguments of “{}” are given in a JSON object.", "Les arguments de « {} » se donnent dans un objet JSON.", officiel(VERBES, c.nom)), "")),
    }
}

/// Lance une commande du catalogue avec ses arguments, et rend sa réponse telle que son schéma l'annonce.
pub fn appeler(lieux: &Lieux, nom: &str, arguments: &Value) -> Rendu<Value> {
    // C'est la porte de tous : le verbe et les arguments tapés, en anglais ou non, redeviennent ici ceux du programme.
    let (nom, arguments) = (ancien(VERBES, nom), &entendus(arguments));
    let reponse = lancer(lieux, nom, arguments)?;
    // Un appel qui a changé quelque chose a pu changer ce qui attend la personne : le lanceur de la suite le lira.
    if commande(nom).is_ok_and(|c| crate::codemode::demande(&c, arguments).1 != "lire") {
        crate::suite::publier(lieux);
    }
    Ok(reponse)
}

/// La porte de l'écran, pour la fenêtre comme pour le banc d'essai de la page : une commande, ses arguments, et la langue de l'écran,
/// qu'il dit à chaque appel (elle est posée pour cet appel). Aucun chemin de ce PC ne vient de l'écran : il ne fait entrer que ce que
/// l'outil trouve lui-même. Les gestes de la personne dans son écran ne sont pas notés au journal.
pub fn appeler_de_l_ecran(lieux: &Lieux, nom: &str, arguments: &Value, francais: bool) -> Rendu<Value> {
    crate::langue::parler(francais);
    // Sous l'ancien mot comme sous le mot anglais : on regarde les arguments tels que le programme les entend.
    let arguments = &entendus(arguments);
    match commande(nom).ok().and_then(|c| c.chemins.iter().find(|cle| arguments.get(**cle).is_some()).copied()) {
        // L'argument se montre sous son mot officiel, comme partout.
        Some(cle) => Err(Souci::new(
            dire!("“{cle}” cannot be given from the page: no path of this PC comes from the browser.", "« {cle} » ne se donne pas depuis la page : aucun chemin de ce PC ne vient du navigateur.", cle = officiel(crate::mots::OPTIONS, cle)),
            mot!("Put the images in the folder to sort, or use the command.", "Pose les images dans le dossier à trier, ou passe par la commande."),
        )),
        None => appeler(lieux, nom, arguments),
    }
}

fn lancer(lieux: &Lieux, nom: &str, arguments: &Value) -> Rendu<Value> {
    verifier_appel(nom, arguments)?;
    // Un code donné à la place d'un nom (RS-P03) redevient ce nom.
    let arguments = &crate::codemode::sans_codes(lieux, arguments)?;
    let vide = Map::new();
    let a = Args(arguments.as_object().unwrap_or(&vide));
    let depot = &lieux.depot;
    let ou = || a.texte("dans").map_or(Ou::Partout, Ou::Dans);
    // Ce qui se dit d'une référence, dans une liste comme sur sa fiche.
    let codes = std::cell::OnceCell::new();
    let reference = |r: &Fiche| json!({
        "nom": r.nom, "code": codes.get_or_init(|| crate::codemode::codes(lieux)).get(&r.nom).cloned().unwrap_or_default(), "titre": r.texte("titre"), "auteur": r.texte("auteur"), "url": r.texte("url"),
        "plateforme": r.texte("plateforme"), "duree": r.champs.get("duree").and_then(Value::as_f64).map_or(0, |d| d.max(0.0).round() as u64),
        "serie": r.texte("serie"), "categorie": r.texte("categorie"), "dossier": r.texte("dossier"),
        "texte": texte_pret(depot, &r.nom), "video": lieux.videos.join(&r.nom).join("video.mkv").is_file(),
    });
    let groupe = |g: &Groupe| json!({ "nom": g.nom, "titre": g.titre, "categorie": g.categorie, "pour": g.pour, "texte": g.texte, "images": g.images });
    Ok(match nom {
        "liste" => {
            let ou = if a.texte("dans").is_none() && a.oui("a_ranger") { Ou::ARanger } else { ou() };
            let references: Vec<Value> = selection(depot, ou)?.iter().map(|r| {
                let mut carte = reference(r);
                carte["image"] = premiere_image(depot, &r.nom).unwrap_or_default().into();
                carte
            }).collect();
            json!({ "references": references })
        }
        "ranger" => {
            let r = ranger(depot, &a.textes("noms"), a.texte("serie"), a.texte("dans"))?;
            json!({ "nombre": r.nombre, "ou": r.ou, "creations": r.creations })
        }
        "categories" => {
            let r = categories(depot)?;
            let case = |nom: &str, titre: &str, c: Contenu, miniature: &Option<String>| json!({
                "nom": nom, "titre": titre, "nombre": c.nombre, "videos": c.videos, "collections": c.collections, "images": c.images, "miniature": miniature,
            });
            let liste: Vec<Value> = r.categories.iter().map(|c| {
                let mut categorie = case(&c.nom, &c.titre, c.contenu, &c.miniature);
                categorie["dossiers"] = c.dossiers.iter().map(|d| case(&d.nom, &d.titre, d.contenu, &d.miniature)).collect();
                categorie
            }).collect();
            json!({ "categories": liste, "a_ranger": r.a_ranger })
        }
        "categorie" => {
            let chemin = a.texte("chemin").ok_or_else(|| Souci::new(mot!("The name of the category is missing.", "Il manque le nom de la catégorie."), mot!("For example: reference category \"Maps\".", "Par exemple : reference category \"Maps\".")))?;
            let reglage = Reglage { titre: a.texte("titre"), miniature: a.texte("miniature"), retirer: a.oui("retirer") };
            json!({ "phrase": regler_categorie(depot, chemin, reglage)?.phrase })
        }
        "images" => {
            let toutes = images(depot, ou())?;
            let rangs: Vec<Value> = match a.texte("source") {
                Some(source) => {
                    let siennes: Vec<&str> = toutes.iter().filter(|i| i.source == source).map(|i| i.id.as_str()).collect();
                    vec![json!({ "source": source, "titre": titre_de_source(source), "nombre": siennes.len(), "images": siennes })]
                }
                None => rangs(toutes).iter().map(|r| json!({ "source": r.source, "titre": r.titre, "nombre": r.images.len() })).collect(),
            };
            json!({ "rangs": rangs })
        }
        "provenance" => {
            let (nombre, rang) = changer_provenance(depot, &a.textes("cibles"), a.texte("source"))?;
            json!({ "nombre": nombre, "rang": rang })
        }
        "renommer" => {
            let exemple = |code: &str| dire!("For example: reference rename {code} --title \"The new title\".", "Par exemple : reference rename {code} --title \"Le nouveau titre\".");
            let nom = a.texte("nom").ok_or_else(|| Souci::new(mot!("The code of the project is missing.", "Il manque le code du projet."),
                format!("{} {}", exemple("RS-P12"), mot!("“reference list --json” gives the code of each reference.", "« reference list --json » donne le code de chaque référence."))))?;
            let avant = reference_nommee(depot, nom)?;
            let code = crate::codemode::codes(lieux).remove(nom).unwrap_or_default();
            let titre = a.texte("titre").map(str::trim).filter(|titre| !titre.is_empty())
                .ok_or_else(|| Souci::new(mot!("The new title is missing.", "Il manque le nouveau titre."), exemple(if code.is_empty() { nom } else { &code })))?;
            let ancien_titre = avant.dite().to_string();
            let f = regler_fiche(lieux, avant, Changement { titre: Some(titre), pourquoi: None, images: None })?;
            if f.nom != nom {
                crate::codemode::suivre(lieux, nom, &f.nom);
            }
            json!({ "code": code, "nom": f.nom, "titre": f.dite(), "avant": ancien_titre })
        }
        "noter" => {
            let nom = a.texte("nom").ok_or_else(|| Souci::new(mot!("The name of the reference is missing.", "Il manque le nom de la référence."), mot!("For example: reference rate RS-P12 --score 4 --why \"What I can learn from it\".", "Par exemple : reference rate RS-P12 --score 4 --why \"Ce qui m'intéresse\".")))?;
            let mut f = reference_nommee(depot, nom)?;
            let avant = f.champs.get("interet").cloned().unwrap_or(Value::Null);
            let (note, pourquoi, relu) = (a.entier("interet"), a.texte("pourquoi"), a.0.get("relu").and_then(Value::as_bool));
            if note.is_none() && pourquoi.is_none() && relu.is_none() {
                return Ok(json!({ "nom": f.nom, "interet": avant }));
            }
            let note = note.or_else(|| avant["note"].as_i64()).ok_or_else(|| Souci::new(dire!("{} has no score yet.", "{} n'a pas encore de note.", f.nom), dire!("For example: reference rate {} --score 4 --why \"What I can learn from it\".", "Par exemple : reference rate {} --score 4 --why \"Ce qui m'intéresse\".", f.nom)))?;
            if !(1..=5).contains(&note) {
                return Err(Souci::new(dire!("The score {note} does not exist: it goes from 1 to 5.", "La note {note} n'existe pas : c'est de 1 à 5."), dire!("For example: reference rate {} --score 4 --why \"What I can learn from it\".", "Par exemple : reference rate {} --score 4 --why \"Ce qui m'intéresse\".", f.nom)));
            }
            if avant["relu"] == true && relu.is_none() {
                return Err(Souci::new(dire!("The score of {} is reviewed: it is not changed by mistake.", "La note de {} est relue : elle ne se change pas par mégarde.", f.nom), mot!("Give --reviewed again to change it.", "Redonne --reviewed pour la changer.")));
            }
            let pourquoi = match pourquoi {
                Some(p) => crate::fiches::court(p, 2000, "texte")?.to_string(),
                None => avant["pourquoi"].as_str().unwrap_or("").to_string(),
            };
            let interet = json!({ "note": note, "pourquoi": pourquoi, "relu": relu.unwrap_or(false) });
            f.champs.insert("interet".into(), interet.clone());
            crate::ecrire_fiche(depot, &f)?;
            json!({ "nom": f.nom, "interet": interet })
        }
        "fiche" => {
            let nom = a.texte("nom").ok_or_else(|| Souci::new(mot!("The name of the reference is missing.", "Il manque le nom de la référence."), mot!("For example: reference show une-balade. Names are those of the “list” command.", "Par exemple : reference show une-balade. Les noms sont ceux de la commande « list ».")))?;
            let f = regler_fiche(lieux, reference_nommee(depot, nom)?, Changement { titre: a.texte("titre"), pourquoi: a.texte("pourquoi"), images: a.textes_donnes("images") })?;
            if f.nom != nom {
                crate::codemode::suivre(lieux, nom, &f.nom);
            }
            let nom = f.nom.as_str(); // un nouveau titre lui a peut-être donné un nouveau nom
            let dossier = depot.join("references").join(nom);
            let collection = est_collection(&f);
            // Une vidéo garde ses images sous le nom de leur seconde ; ce qui porte un autre nom est une photo ajoutée.
            let (images, photos): (Vec<String>, Vec<String>) = fichiers_images(depot, nom).into_iter().partition(|i| collection || est_un_plan(i));
            let mut plans = if collection { Vec::new() } else { noms_dans(&lieux.videos.join(nom).join("plans"), est_un_plan) };
            if !collection {
                plans.extend(images.iter().cloned());
                plans.sort();
                plans.dedup();
            }
            let lie = lire_json(&dossier.join("pinterest.json"));
            let tableau = lie.as_ref().and_then(|l| l["tableau"].as_str());
            // Où sont les images sur ce PC : un autre outil les trouve sans connaître ce dépôt.
            let dossier_images = |nom: &str| std::path::absolute(depot.join("references").join(nom).join("images")).map_or_else(|_| String::new(), |d| d.to_string_lossy().into_owned());
            // Les styles qu'une planche reproduit, chacun avec ses mots et ses images. Une référence partie n'est plus montrée.
            let styles: Vec<Value> = textes_de(&f.champs.get("styles").cloned().unwrap_or_default()).iter().filter_map(|style| reference_nommee(depot, style).ok()).map(|s| json!({
                "nom": s.nom, "code": reference(&s)["code"], "titre": s.texte("titre"), "pourquoi": s.texte("pourquoi"), "style": style_ecrit(depot, &s.nom),
                "dossier_images": dossier_images(&s.nom), "images": fichiers_images(depot, &s.nom),
            })).collect();
            let mut fiche = reference(&f);
            fiche["pourquoi"] = f.texte("pourquoi").into();
            fiche["interet"] = f.champs.get("interet").cloned().unwrap_or(Value::Null);
            fiche["style"] = style_ecrit(depot, nom).into();
            fiche["origine"] = f.texte("origine").into();
            fiche["styles"] = styles.into();
            fiche["images"] = json!(images);
            fiche["dossier_images"] = dossier_images(nom).into();
            fiche["photos"] = photos.iter().map(|p| json!({ "fichier": p, "source": source_de(&f, p) })).collect();
            fiche["plans"] = json!(plans);
            fiche["apercu"] = if dossier.join("apercu.jpg").is_file() { format!("references/{nom}/apercu.jpg") } else { String::new() }.into();
            fiche["transcript"] = if dossier.join("transcript.md").is_file() { format!("references/{nom}/transcript.md") } else { String::new() }.into();
            fiche["pinterest"] = tableau.map_or(Value::Null, |t| json!({ "tableau": t, "prises": lie.as_ref().and_then(|l| l["epingles"].as_array()).map_or(0, Vec::len) }));
            fiche["elements"] = f.champs.get("elements").and_then(Value::as_array).map_or(Value::Null, |elements| elements.iter().map(|e| {
                let mut dit = element(e);
                dit["google"] = recherche_google(e["mots"].as_str().unwrap_or("")).into();
                dit
            }).collect());
            fiche
        }
        "decouper" | "capturer" | "transcrire" => {
            let cible = a.texte("nom").ok_or_else(|| Souci::new(mot!("The name of the reference is missing.", "Il manque le nom de la référence."), dire!("For example: reference {} une-balade. Names are those of the “list” command.", "Par exemple : reference {} une-balade. Les noms sont ceux de la commande « list ».", officiel(VERBES, nom))))?;
            let f = reference_nommee(depot, cible)?;
            match nom {
                "capturer" => json!({ "image": capturer(lieux, &f, a.decimal("seconde"))? }),
                "transcrire" => json!({ "lignes": transcrire(lieux, &f)?, "transcript": format!("references/{cible}/transcript.md") }),
                _ => {
                    let d = decouper(lieux, &f, a.decimal("seuil"))?;
                    json!({ "decoupees": d.decoupees, "images": d.images })
                }
            }
        }
        "ajouter" => {
            let demande = Demande { nom: a.texte("nom"), pourquoi: a.texte("pourquoi"), serie: a.texte("serie"), textes: a.oui("textes") };
            let r = ajouter(lieux, a.texte("lien").unwrap_or(""), demande)?;
            json!({ "nom": r.nom, "titre": r.titre, "video": r.video, "lignes": r.lignes, "decoupees": r.decoupees, "images": r.images })
        }
        "importer" => {
            let r = importer(lieux, &a.textes("chemins"), a.texte("nom"), a.texte("source"), a.texte("auteur"), a.texte("element"))?;
            let refusees: Vec<Value> = r.refusees.iter().map(|(fichier, raison)| json!({ "fichier": fichier, "raison": raison })).collect();
            json!({ "nom": r.nom, "images": r.images, "refusees": refusees })
        }
        "lot" => {
            let mots = a.textes("mots");
            let passage = Passage { mots: &mots, max: a.entier("max").unwrap_or(20), textes: a.oui("textes"), serie: a.texte("serie"), pause: a.entier("pause").map_or(10, |p| u64::try_from(p).unwrap_or(0)) };
            let r = lot(lieux, a.texte("lien").unwrap_or(""), passage)?;
            let erreurs: Vec<Value> = r.erreurs.iter().map(|e| json!({ "lien": e.lien, "titre": e.titre, "raison": e.raison })).collect();
            json!({ "trouvees": r.trouvees, "deja": r.deja, "ajoutees": r.ajoutees, "erreurs": erreurs, "restent": r.restent, "arret": r.arret })
        }
        "decrire" => {
            let image = a.texte("image").ok_or_else(|| Souci::new(mot!("The image is missing.", "Il manque l'image."), mot!("For example: reference describe une-balade/000m04s.jpg --subject \"A bridge in the mist\".", "Par exemple : reference describe une-balade/000m04s.jpg --subject \"Un pont dans la brume\".")))?;
            let donne = Texte { parties: PARTIES.map(|partie| a.texte(partie)), categories: a.textes_donnes("categories"), pour: a.textes_donnes("pour"), relu: a.0.get("relu").and_then(Value::as_bool), credit: None };
            let ecrit = decrire(depot, image, donne)?;
            let mut reponse = json!({ "image": image });
            for partie in ["sujet", "composition", "style", "art", "categories", "pour", "lien", "relu"] {
                reponse[partie] = ecrit[partie].clone();
            }
            for partie in ["auteur", "licence"] {
                if let Some(dit) = ecrit.get(partie) {
                    reponse[partie] = dit.clone();
                }
            }
            reponse
        }
        "grouper" => {
            let donne = Regroupement { categorie: a.texte("categorie"), pour: a.textes_donnes("pour"), texte: a.texte("texte"), images: a.textes_donnes("images"), remplacer: a.oui("remplacer") };
            groupe(&grouper(depot, a.texte("titre").unwrap_or(""), donne)?)
        }
        "groupes" => json!({ "groupes": groupes(depot).iter().map(groupe).collect::<Vec<_>>() }),
        "chercher" => {
            let mots = a.textes("mots");
            let r = chercher(depot, Filtres { mots: &mots, categorie: a.texte("categorie"), pour: a.texte("pour"), source: a.texte("source") })?;
            json!({ "images": r.images, "groupes": r.groupes.iter().map(groupe).collect::<Vec<_>>() })
        }
        "retirer" => {
            let (image, groupe) = retirer(depot, a.texte("image"), a.texte("groupe"))?;
            json!({ "image": image, "groupe": groupe })
        }
        "lier" => {
            let nom = a.texte("nom").unwrap_or("");
            json!({ "nom": nom, "tableau": lier(depot, nom, a.texte("tableau").unwrap_or(""))? })
        }
        "synchroniser" => {
            let tableaux: Vec<Value> = synchroniser(lieux, &a.textes("noms"))?.into_iter().map(|r| {
                let refusees: Vec<Value> = r.refusees.iter().map(|(id, raison)| json!({ "id": id, "raison": raison })).collect();
                json!({ "nom": r.nom, "tableau": r.tableau, "nouvelles": r.nouvelles, "deja": r.deja, "refusees": refusees, "ignorees": r.ignorees })
            }).collect();
            json!({ "tableaux": tableaux })
        }
        "planche" => {
            let images = a.textes_donnes("images");
            let styles = a.textes_donnes("styles");
            let projet = Projet { styles: styles.as_deref(), origine: a.texte("origine") };
            let r = planche(lieux, a.texte("titre").unwrap_or(""), &a.textes("elements"), a.texte("retirer"), a.texte("element"), images.as_deref(), projet)?;
            json!({ "nom": r.nom, "titre": r.titre, "elements": r.elements.iter().map(element).collect::<Vec<_>>(), "styles": r.styles, "origine": r.origine })
        }
        "commons" | "prendre" | "credits" => {
            let exemple = match nom {
                "commons" => "commons port-de-brume --element \"Le phare\"",
                "prendre" => "take port-de-brume --element \"Le phare\" --photos 123,456",
                _ => "credits port-de-brume",
            };
            let donne = |cle: &str, manque: &str| a.texte(cle).filter(|dit| !dit.trim().is_empty()).ok_or_else(|| Souci::new(manque, dire!("For example: reference {exemple}.", "Par exemple : reference {exemple}.")));
            let cible = donne("planche", mot!("The name of the board is missing.", "Il manque le nom de la planche."))?;
            match nom {
                "commons" => {
                    let r = chercher_commons(depot, cible, donne("element", mot!("The element is missing.", "Il manque l'élément."))?, a.texte("mots"))?;
                    let photos: Vec<Value> = r.photos.iter().map(|p| json!({
                        "id": p.id, "titre": p.titre, "auteur": p.auteur, "licence": p.licence, "largeur": p.largeur, "hauteur": p.hauteur, "vignette": p.vignette, "page": p.page, "deja": p.deja,
                    })).collect();
                    json!({ "nom": r.nom, "element": r.element, "mots": r.mots, "photos": photos })
                }
                "prendre" => {
                    let r = prendre_commons(lieux, cible, donne("element", mot!("The element is missing.", "Il manque l'élément."))?, &a.textes("photos"))?;
                    let refusees: Vec<Value> = r.refusees.iter().map(|(photo, raison)| json!({ "photo": photo, "raison": raison })).collect();
                    json!({ "nom": r.nom, "element": r.element, "images": r.images, "deja": r.deja, "refusees": refusees })
                }
                _ => {
                    let (photos, texte) = credits(depot, cible)?;
                    json!({ "photos": photos, "texte": texte })
                }
            }
        }
        "etat" => etat(lieux),
        "appels" => crate::codemode::tableau(lieux, a.0.get("depuis").and_then(Value::as_u64).unwrap_or(0)),
        "roles" => crate::codemode::brancher(),
        "extraire" | "regler" | "extraits" => {
            let exemple = if nom == "regler" { "tune une-balade --clip le-meunier --rate 4" } else { &format!("{} une-balade", officiel(VERBES, nom)) };
            let cible = a.texte("nom").ok_or_else(|| Souci::new(mot!("The name of the reference is missing.", "Il manque le nom de la référence."), dire!("For example: reference {exemple}. Names are those of the “list” command.", "Par exemple : reference {exemple}. Les noms sont ceux de la commande « list ».")))?;
            match nom {
                "extraire" => extraire(lieux, cible, Extraction {
                    element: a.texte("element"), genre: a.texte("genre"), debut: a.decimal("debut"), fin: a.decimal("fin"),
                    cadre: a.entiers("cadre"), seuil: a.decimal("seuil"), remplacer: a.oui("remplacer"),
                })?,
                "regler" => {
                    let extrait = a.texte("extrait").ok_or_else(|| Souci::new(mot!("The clip is missing.", "Il manque l'extrait."), dire!("For example: reference {exemple}. The clips of a video are listed by the “clips” command.", "Par exemple : reference {exemple}. Les extraits d'une vidéo sont listés par la commande « clips ».")))?;
                    regler_extrait(lieux, cible, extrait, Retouche {
                        poses: a.textes_donnes("poses"), cadence: a.entier("cadence"), sens: a.texte("sens"), genre: a.texte("genre"), note: a.texte("note"), element: a.texte("element"),
                    })?
                }
                _ => {
                    if let Some(retire) = a.texte("retirer") {
                        retirer_extrait(lieux, cible, retire)?;
                    }
                    json!({ "extraits": extraits(lieux, cible, a.texte("extrait"))? })
                }
            }
        }
        _ => unreachable!("toute commande du catalogue a son code"),
    })
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn l_ecran_ne_donne_aucun_chemin_de_ce_pc_et_dit_sa_langue_a_chaque_appel() {
        let racine = std::env::temp_dir().join(format!("reference-ecran-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&racine);
        let lieux = Lieux { depot: racine.join("depot"), videos: racine.join("videos"), journal: racine.join("journal"), suite: racine.join("suite") };
        std::fs::create_dir_all(lieux.depot.join("references")).unwrap();
        let image = racine.join("une-image.jpg");
        std::fs::write(&image, "image").unwrap();
        let chemins = json!([image.display().to_string()]);

        // Sous le mot anglais, dans la langue que l'écran dit pour cet appel.
        let refus = appeler_de_l_ecran(&lieux, "import", &json!({ "paths": chemins, "name": "Brume" }), false).unwrap_err();
        assert_eq!((refus.message.as_str(), refus.geste.as_str()), ("“paths” cannot be given from the page: no path of this PC comes from the browser.", "Put the images in the folder to sort, or use the command."));
        // Sous l'ancien mot aussi, et en français quand l'écran est en français.
        let refus = appeler_de_l_ecran(&lieux, "importer", &json!({ "chemins": chemins, "nom": "Brume" }), true).unwrap_err();
        assert_eq!(refus.message, "« paths » ne se donne pas depuis la page : aucun chemin de ce PC ne vient du navigateur.");
        // Rien n'est entré : l'image est restée où elle était, la bibliothèque est vide.
        assert!(image.is_file());
        assert_eq!(std::fs::read_dir(lieux.depot.join("references")).unwrap().count(), 0);

        // Une commande sans chemin passe, et ses refus suivent la langue de l'appel.
        assert!(appeler_de_l_ecran(&lieux, "categories", &json!({}), false).unwrap()["categories"].is_array());
        assert_eq!(appeler_de_l_ecran(&lieux, "show", &json!({ "name": "nulle-part" }), true).unwrap_err().message, appeler_de_l_ecran(&lieux, "fiche", &json!({ "nom": "nulle-part" }), true).unwrap_err().message);
        let (anglais, francais) = (appeler_de_l_ecran(&lieux, "show", &json!({ "name": "nulle-part" }), false).unwrap_err().message, appeler_de_l_ecran(&lieux, "show", &json!({ "name": "nulle-part" }), true).unwrap_err().message);
        assert_ne!(anglais, francais);
        let _ = std::fs::remove_dir_all(&racine);
    }
}
