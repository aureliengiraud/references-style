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

const OU: &str = "Une catégorie, ou « Catégorie/Dossier ». La casse et les accents ne comptent pas.";

/// Toutes les commandes passées en Rust, dans l'ordre où on les apprend.
pub fn catalogue() -> Vec<Commande> {
    let case = |dossiers: Option<Value>| {
        let mut proprietes = vec![
            ("nom", texte("Son nom dans les fiches.")),
            ("titre", texte("Son titre, tel qu'on le lit.")),
            ("nombre", nombre("Ses références, celles de ses dossiers comprises.")),
            ("videos", nombre("Parmi elles, les vidéos.")),
            ("collections", nombre("Parmi elles, les collections d'images.")),
            ("images", nombre("Les images gardées de toutes ses références.")),
            ("miniature", texte_ou_rien("« reference/image.jpg » : celle choisie, sinon la première image de ses références.")),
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
            ("nom", texte("Le nom de son dossier : c'est par lui qu'on la désigne.")),
            ("code", texte("Son code dans la suite Studio, donné une fois : RS-P01. Il se donne à la place du nom. Vide si le registre des codes ne peut pas s'écrire.")),
            ("titre", texte("")), ("auteur", texte("")), ("url", texte("Le lien de la vidéo ; vide pour une collection d'images.")),
            ("plateforme", texte("youtube, instagram… ou « images » pour une collection d'images.")),
            ("duree", nombre("La durée de la vidéo en secondes ; 0 si elle n'est pas notée.")),
            ("serie", texte("Le lot d'où elle vient, vide sinon.")),
            ("categorie", texte("Le nom de sa catégorie, vide si elle reste à ranger.")), ("dossier", texte("Le nom de son dossier, vide sinon.")),
            ("texte", oui("Son texte (transcript) est prêt.")),
            ("video", oui("Sa vidéo est sur ce PC.")),
        ];
        proprietes.extend(en_plus);
        let requis: Vec<&str> = proprietes.iter().map(|(cle, _)| *cle).collect();
        objet(&proprietes, &requis)
    };
    vec![
        Commande {
            nom: "liste",
            categorie: "lire",
            resume: "Les références de la bibliothèque : toutes, celles d'une catégorie ou d'un dossier, ou celles qui restent à ranger.",
            cibles: None,
            entree: objet(&[("dans", texte(OU)), ("a_ranger", oui("Seulement les références sans catégorie."))], &[]),
            sortie: objet(&[("references", liste_de(reference(vec![
                ("image", texte("Sa première image gardée, « reference/image.jpg » ; vide si elle n'en a pas.")),
            ]), "Par nom."))], &["references"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "ranger",
            categorie: "monter",
            resume: "Range des références, par leurs noms ou toute une série, dans une catégorie ou un dossier, créés au besoin. Aucun fichier ne bouge.",
            cibles: Some(("noms", true)),
            entree: objet(&[
                ("noms", textes("Les noms des références, ceux de « list ».")),
                ("dans", texte("Une catégorie, ou « Catégorie/Dossier ». Vide : les références sont remises à ranger.")),
                ("serie", texte("Toutes les références de cette série, en plus des noms donnés.")),
            ], &["dans"]),
            sortie: objet(&[
                ("nombre", nombre("Les références rangées.")),
                ("ou", texte_ou_rien("Où elles sont maintenant, par exemple « Vidéo › Canal de l'Ourcq » ; rien si elles sont remises à ranger.")),
                ("creations", textes("Ce qui a été créé en passant, en phrases.")),
            ], &["nombre", "ou", "creations"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "categories",
            categorie: "lire",
            resume: "Les catégories dans leur ordre, leurs dossiers, leur nombre de références, leur miniature, et ce qui reste à ranger.",
            cibles: None,
            entree: objet(&[], &[]),
            sortie: objet(&[
                ("categories", liste_de(case(Some(liste_de(case(None), ""))), "")),
                ("a_ranger", nombre("Les références sans catégorie.")),
            ], &["categories", "a_ranger"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "categorie",
            categorie: "monter",
            resume: "Crée une catégorie ou un dossier, change son titre ou sa miniature, ou le retire s'il est vide.",
            cibles: Some(("chemin", false)),
            entree: objet(&[
                ("chemin", texte(OU)),
                ("titre", texte("Son nouveau titre. Les fiches ne changent pas.")),
                ("miniature", texte("Une image d'une référence : « reference/image.jpg ».")),
                ("retirer", oui("La retire, seulement si elle est vide.")),
            ], &["chemin"]),
            sortie: objet(&[("phrase", texte("Ce qui a été fait."))], &["phrase"]),
            reserves: &["retirer"],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "images",
            categorie: "lire",
            resume: "Les images par provenance (Pinterest, autres vidéos, mon parcours) : leurs nombres, ou leurs noms pour une provenance.",
            cibles: None,
            entree: objet(&[("dans", texte(OU)), ("source", texte("Une provenance : pinterest, video, moi, midjourney, web, fichier. Donne les noms des images de ce rang."))], &[]),
            sortie: objet(&[("rangs", liste_de(objet(&[
                ("source", texte("")), ("titre", texte("")), ("nombre", nombre("")),
                ("images", textes("« reference/image.jpg », seulement quand une provenance est demandée.")),
            ], &["source", "titre", "nombre"]), "Un rang par provenance."))], &["rangs"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "provenance",
            categorie: "monter",
            resume: "Dit d'où vient une collection, ou une photo ajoutée à une vidéo. « moi » : ses propres photos.",
            cibles: Some(("cibles", true)),
            entree: objet(&[
                ("cibles", textes("Des collections (leur nom) ou des photos ajoutées à une vidéo (« reference/image.jpg »).")),
                ("source", texte("pinterest, midjourney, web, fichier ou moi.")),
            ], &["cibles", "source"]),
            sortie: objet(&[("nombre", nombre("Les images concernées.")), ("rang", texte("Le rang où elles se lisent maintenant."))], &["nombre", "rang"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "fiche",
            categorie: "lire",
            resume: "La fiche d'une référence : ses images gardées, ses photos ajoutées, les images de la vidéo sur ce PC, où lire son texte. Peut la renommer.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("Le nom de la référence, celui de « list ».")),
                ("titre", texte("Son nouveau titre, 200 caractères au plus. Son dossier est renommé d'après lui, dans le dépôt et sur le PC : la réponse donne son nouveau nom.")),
                ("pourquoi", texte("Ce qu'il aime dans ce style, 2000 caractères au plus. Vide : le texte est effacé.")),
                ("images", textes("Ses images gardées deviennent exactement celles-ci, dix au plus, prises parmi « plans ». Les autres images de la vidéo quittent le dépôt ; elles restent sur le PC.")),
            ], &["nom"]),
            sortie: reference(vec![
                ("pourquoi", texte("Ce qu'il aime dans ce style.")),
                ("style", texte("Sa fiche de style, écrite en mots (style.md) : palette, cadrage, rythme, ce qu'il garde. Vide tant qu'elle n'est que le modèle.")),
                ("origine", texte("Pour une planche : le code du projet chez l'outil de la suite d'où il vient (SC-P03). Vide sinon.")),
                ("styles", liste_de(objet(&[
                    ("nom", texte("Le nom de la référence de style.")), ("code", texte("Son code : RS-P07.")), ("titre", texte("")),
                    ("pourquoi", texte("Ce qu'il aime dans ce style.")), ("style", texte("Sa fiche de style, écrite en mots ; vide si elle n'est pas écrite.")),
                    ("dossier_images", texte("Le dossier de ses images sur ce PC.")), ("images", textes("Ses images, par leur nom dans ce dossier.")),
                ], &["nom", "code", "titre", "pourquoi", "style", "dossier_images", "images"]), "Pour une planche : les références dont elle reproduit le style, avec leurs mots et leurs images. Vide sinon.")),
                ("images", textes("Ses images gardées dans le dépôt. Pour une vidéo : celles qui portent le nom de leur seconde (003m12s.jpg).")),
                ("dossier_images", texte("Le dossier de ses images sur ce PC, en entier : chaque image de « images », de « photos » et de « elements » s'y trouve sous son nom.")),
                ("photos", liste_de(objet(&[("fichier", texte("")), ("source", texte("pinterest, midjourney, web, fichier ou moi."))], &["fichier", "source"]),
                    "Les photos ajoutées à une vidéo, chacune avec sa provenance. Vide pour une collection.")),
                ("plans", textes("Les images découpées de la vidéo sur ce PC, celles gardées comprises. Vide pour une collection.")),
                ("transcript", texte("Où lire son texte, depuis le dépôt : « references/<nom>/transcript.md ». Vide s'il n'y en a pas.")),
                ("pinterest", json!({ "type": ["object", "null"], "description": "Le tableau Pinterest lié, et le nombre d'épingles déjà prises ; rien sans tableau.",
                    "properties": { "tableau": { "type": "string" }, "prises": { "type": "integer" } }, "required": ["tableau", "prises"] })),
                ("elements", json!({ "type": ["array", "null"], "description": "Pour une planche : ses éléments, chacun avec ses images ; rien si ce n'en est pas une.",
                    "items": element_dit(&[("google", texte("L'adresse de sa recherche Google Images, à ouvrir : l'outil n'y prend rien, c'est lui qui choisit."))]) })),
            ]),
            reserves: &["titre", "pourquoi", "images"],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "decouper",
            categorie: "monter",
            resume: "Redécoupe la vidéo d'une référence en images sur ce PC (ffmpeg), puis en garde dix au plus, réparties, dans le dépôt.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("Le nom de la référence, celui de « list ».")),
                ("seuil", decimal("À partir de quel changement d'image un nouveau plan commence : 0.3 d'habitude. Plus bas donne plus d'images, plus haut en donne moins.")),
            ], &["nom"]),
            sortie: objet(&[
                ("decoupees", nombre("Les images découpées, qui attendent sur ce PC.")),
                ("images", textes("Celles gardées dans le dépôt.")),
            ], &["decoupees", "images"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "capturer",
            categorie: "monter",
            resume: "Ajoute aux images découpées celle d'une seconde précise de la vidéo (ffmpeg). Elle attend sur ce PC : « show » la garde.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("Le nom de la référence, celui de « list ».")),
                ("seconde", decimal("Où prendre l'image dans la vidéo, en secondes : 134.5.")),
            ], &["nom"]),
            sortie: objet(&[("image", texte("Le nom de l'image, d'après sa seconde : 002m14s.jpg."))], &["image"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "transcrire",
            categorie: "monter",
            resume: "(Ré)écrit le texte d'une vidéo, transcript.md : depuis ses sous-titres, sinon en transcrivant son audio sur ce PC (Whisper, dans ffmpeg).",
            cibles: Some(("nom", false)),
            entree: objet(&[("nom", texte("Le nom de la référence, celui de « list »."))], &["nom"]),
            sortie: objet(&[
                ("lignes", nombre("Les lignes de texte trouvées ; 0 si la vidéo ne parle pas.")),
                ("transcript", texte("Où lire le texte, depuis le dépôt : « references/<nom>/transcript.md ».")),
            ], &["lignes", "transcript"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "ajouter",
            categorie: "deposer",
            resume: "Fait d'un lien YouTube ou Instagram une référence : la vidéo vient sur ce PC (yt-dlp) ; sa fiche, son texte et dix images au plus vont dans le dépôt.",
            cibles: Some(("lien", false)),
            entree: objet(&[
                ("lien", texte("Un seul lien https vers une vidéo : youtube.com, youtu.be ou instagram.com.")),
                ("nom", texte("Le nom de la référence. Sans lui, le titre de la vidéo le donne.")),
                ("pourquoi", texte("Ce qu'il aime dans ce style, 2000 caractères au plus.")),
                ("serie", texte("Ce qui range ensemble les vidéos d'une même chaîne, 80 caractères au plus.")),
                ("textes", oui("La fiche et le texte seulement, sans la vidéo ni ses images. Redonner le lien sans « textes » fait venir la vidéo.")),
            ], &["lien"]),
            sortie: objet(&[
                ("nom", texte("Le nom de la référence, pour les autres commandes.")),
                ("titre", texte("Le titre de la vidéo.")),
                ("video", oui("La vidéo est sur ce PC.")),
                ("lignes", json!({ "type": ["integer", "null"], "description": "Les lignes du texte écrit ; 0 si le texte manque encore (transcript.md dit pourquoi) ; rien si un texte déjà là a été gardé." })),
                ("decoupees", nombre("Les images découpées, qui attendent sur ce PC.")),
                ("images", textes("Celles gardées dans le dépôt.")),
            ], &["nom", "titre", "video", "lignes", "decoupees", "images"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "importer",
            categorie: "deposer",
            resume: "Fait entrer des images de ce PC, ou choisies sur le web par leur adresse, dans la bibliothèque : une collection (un artiste, un thème), créée au besoin, ou les photos ajoutées à la fiche d'une vidéo. Une copie légère va dans le dépôt, l'original reste sur le PC.",
            cibles: Some(("chemins", true)),
            entree: objet(&[
                // ponytail: une adresse du web se donne avec les chemins, donc seulement à la main : la page ne transmet aucun chemin. Lui donner son propre argument quand un écran choisira des images sur le web.
                ("chemins", textes("Des fichiers jpg, png ou webp de ce PC, ou des dossiers qui en contiennent : ils sont copiés. Ou l'adresse http(s) d'une image choisie sur le web : elle est téléchargée (30 Mo au plus) et l'adresse devient son lien d'origine. Sans chemin : les images du dossier « _a-trier », à côté des vidéos, qui le quittent.")),
                ("nom", texte("Le nom de la collection (un artiste, un thème). Celui d'une vidéo déjà là : les images deviennent ses photos ajoutées.")),
                ("source", texte("D'où viennent ces images : pinterest, midjourney, web, fichier (d'habitude) ou moi.")),
                ("auteur", texte("L'auteur des images, noté quand la collection est créée.")),
                ("element", texte("Dans une planche : l'élément où ces images se rangent.")),
            ], &["nom"]),
            sortie: objet(&[
                ("nom", texte("Le nom de la référence qui a reçu les images.")),
                ("images", textes("Les images entrées, par nom.")),
                ("refusees", liste_de(objet(&[("fichier", texte("")), ("raison", texte(""))], &["fichier", "raison"]), "Ce qui n'est pas entré, et pourquoi.")),
            ], &["nom", "images", "refusees"]),
            reserves: &[],
            gestes: &[],
            chemins: &["chemins"],
        },
        Commande {
            nom: "lot",
            categorie: "deposer",
            resume: "Les vidéos d'une chaîne ou d'une liste de lecture YouTube, par passages : vingt au plus à la fois (yt-dlp). Ce qui est déjà là n'est pas refait : relancer la même commande reprend où le lot s'est arrêté.",
            cibles: Some(("lien", false)),
            entree: objet(&[
                ("lien", texte("Le lien https d'une chaîne YouTube ou d'une liste de lecture. D'une chaîne, c'est l'onglet « Vidéos » qui est lu : sans les Shorts ni les directs.")),
                ("mots", textes("Ne garde que les vidéos dont le titre porte un de ces mots. Les majuscules et les accents ne comptent pas.")),
                ("max", nombre("Combien de vidéos prendre dans ce passage : 20 d'habitude. 0 compte sans rien prendre.")),
                ("textes", oui("Les fiches et les textes seulement, sans les vidéos ni leurs images. Le même lot sans « textes » fait venir les vidéos.")),
                ("serie", texte("Ce qui range ensemble les vidéos de ce lot, 80 caractères au plus.")),
                ("pause", nombre("Les secondes laissées à la plateforme entre deux vidéos : 10 d'habitude.")),
            ], &["lien"]),
            sortie: objet(&[
                ("trouvees", nombre("Les vidéos de la chaîne, une fois les mots appliqués.")),
                ("deja", nombre("Celles qui étaient déjà là.")),
                ("ajoutees", textes("Les noms des références ajoutées ou complétées dans ce passage.")),
                ("erreurs", liste_de(objet(&[("lien", texte("")), ("titre", texte("")), ("raison", texte(""))], &["lien", "titre", "raison"]),
                    "Les vidéos en panne (retirée, réservée aux membres…) : le lot a continué sans elles.")),
                ("restent", nombre("Celles qui restent à prendre : relancer la même commande.")),
                ("arret", texte_ou_rien("Pourquoi le lot s'est arrêté avant la fin de son passage (la plateforme bloque) ; rien s'il est allé au bout.")),
            ], &["trouvees", "deja", "ajoutees", "erreurs", "restent", "arret"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "decrire",
            categorie: "proposer",
            resume: "Écrit ou retouche le texte d'une image : son sujet, sa composition, son style, son art digital, ses catégories, ses usages. Sans rien donner, rend le texte tel qu'il est. Un texte relu ne se change pas sans redire « relu ».",
            cibles: Some(("image", false)),
            entree: objet(&[
                ("image", texte("« reference/image.jpg », comme dans « search ».")),
                ("sujet", texte("Ce que l'image montre. 4000 caractères au plus, comme chaque partie.")),
                ("composition", texte("Comment elle est construite : le cadrage, les lignes, les plans.")),
                ("style", texte("Sa lumière, ses couleurs, sa matière.")),
                ("art", texte("Ce qui relève de l'art digital : la technique, le rendu.")),
                ("lien", texte("L'adresse http ou https de la page d'où vient l'image.")),
                ("categories", textes(FAMILLE)),
                ("pour", textes(USAGE)),
                ("relu", oui("Il a relu ce texte. Un texte écrit par une IA reste « pas relu » tant qu'il ne l'a pas dit lui-même.")),
            ], &["image"]),
            sortie: objet(&texte_d_image(vec![("image", texte("L'image décrite."))]), &["image", "sujet", "composition", "style", "art", "categories", "pour", "lien", "relu"]),
            reserves: &[],
            gestes: &["relu"],
            chemins: &[],
        },
        Commande {
            nom: "grouper",
            categorie: "proposer",
            resume: "Crée ou complète un groupe : des images et un texte qui vont ensemble (sans image, c'est un thème). Le refaire ajoute des images et retouche ce qui est donné.",
            cibles: Some(("titre", false)),
            entree: objet(&[
                ("titre", texte("Le titre du groupe, ou son nom. Écrit autrement (accents, majuscules), il désigne le même groupe, qui garde son titre.")),
                ("images", textes("Des images à ajouter au groupe : « reference/image.jpg ».")),
                ("categorie", texte("Ce que ce groupe étudie : style, composition ou art-digital. Vide : rien.")),
                ("pour", textes(USAGE)),
                ("texte", texte("Ce que ces images ont en commun, 4000 caractères au plus.")),
                ("remplacer", oui("Les images données deviennent la liste exacte du groupe : les autres en sortent.")),
            ], &["titre"]),
            sortie: groupe_dit(),
            reserves: &["texte", "remplacer"],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "groupes",
            categorie: "lire",
            resume: "Les groupes et les thèmes, par nom : leur titre, leur texte, leurs images.",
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
            resume: "Cherche dans la bibliothèque : les images, avec leur texte et leurs groupes, et les groupes. Tous les mots doivent s'y trouver ; les majuscules et les accents ne comptent pas.",
            cibles: Some(("mots", true)),
            entree: objet(&[
                ("mots", textes("Cherchés dans le texte de l'image, le titre et l'auteur de sa référence, le titre de ses groupes. Sans mot : tout.")),
                ("categorie", texte("Seulement ce qui étudie : style, composition ou art-digital. Une image hérite de la catégorie de ses groupes.")),
                ("pour", texte("Seulement ce qui sert à : storyboard, parallaxe ou texte-video.")),
                ("source", texte("Seulement les images de cette provenance : video, pinterest, midjourney, web, fichier ou moi.")),
            ], &[]),
            sortie: objet(&[
                ("images", liste_de(objet(&texte_d_image(vec![
                    ("id", texte("« reference/image.jpg ».")), ("titre", texte("Le titre de sa référence.")), ("auteur", texte("L'auteur de sa référence.")),
                    ("source", texte("Sa provenance : video pour une image de la vidéo elle-même.")),
                    ("groupes", textes("Les noms de ses groupes.")),
                ]), &["id", "titre", "auteur", "source", "sujet", "composition", "style", "art", "categories", "pour", "lien", "relu", "groupes"]), "Par identifiant.")),
                ("groupes", liste_de(groupe_dit(), "Par nom.")),
            ], &["images", "groupes"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "retirer",
            categorie: "monter",
            resume: "Retire une image de sa référence (son texte et sa place dans les groupes suivent ; l'original reste sur ce PC), ou retire un groupe (ses images restent).",
            cibles: Some(("image", false)),
            entree: objet(&[
                ("image", texte("L'image à retirer : « reference/image.jpg ».")),
                ("groupe", texte("Le groupe à retirer, par son nom ou son titre.")),
            ], &[]),
            sortie: objet(&[("image", texte_ou_rien("L'image retirée.")), ("groupe", texte_ou_rien("Le nom du groupe retiré."))], &["image", "groupe"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "lier",
            categorie: "monter",
            resume: "Lie un tableau Pinterest à une référence : c'est de lui que viendront ses épingles. Un tableau déjà lié est remplacé ; les épingles déjà prises restent notées.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("Le nom de la référence, celui de « list ».")),
                ("tableau", texte("L'adresse du tableau : https://www.pinterest.com/<compte>/<tableau>/. Le tableau doit être public.")),
            ], &["nom", "tableau"]),
            sortie: objet(&[("nom", texte("")), ("tableau", texte("L'adresse du tableau, rangée sans ce qui suit son nom."))], &["nom", "tableau"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "synchroniser",
            categorie: "deposer",
            resume: "Prend les nouvelles images des tableaux Pinterest liés : gallery-dl lit chaque tableau, puis seules les images des épingles pas encore prises sont téléchargées. Une épingle prise ne revient pas, même si son image est retirée.",
            cibles: Some(("noms", true)),
            entree: objet(&[("noms", textes("Les références dont le tableau est à lire. Sans nom : toutes celles qui ont un tableau lié."))], &[]),
            sortie: objet(&[("tableaux", liste_de(objet(&[
                ("nom", texte("La référence.")),
                ("tableau", texte("L'adresse de son tableau.")),
                ("nouvelles", textes("Les images entrées, par nom.")),
                ("deja", nombre("Les épingles du tableau déjà prises avant.")),
                ("refusees", liste_de(objet(&[("id", texte("Le numéro de l'épingle.")), ("raison", texte(""))], &["id", "raison"]), "Les épingles qui ne sont pas entrées, et pourquoi. Elles seront retentées.")),
                ("ignorees", nombre("Ce que le tableau montre d'autre que des images : vidéos, sons, textes.")),
            ], &["nom", "tableau", "nouvelles", "deja", "refusees", "ignorees"]), "Un bilan par référence."))], &["tableaux"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "planche",
            categorie: "proposer",
            resume: "Crée ou complète une planche de référence : les éléments d'une vidéo (un lieu, un bâtiment, un objet), chacun avec ses photos. Range aussi des images de la planche dans un élément.",
            cibles: Some(("titre", false)),
            entree: objet(&[
                ("titre", texte("Le titre de la planche, ou son nom. Une collection d'images déjà là devient une planche.")),
                ("elements", textes("Des éléments : « Le phare », ou « Le phare=phare des Sablons » pour donner ses mots cherchés (sans virgule). Nouveau, il s'ajoute ; déjà là, il change de mots.")),
                ("retirer", texte("Un élément à retirer. Ses images restent dans la planche.")),
                ("element", texte("L'élément où ranger les images données.")),
                ("images", textes("Des images de la planche (« coque.jpg ») à ranger dans cet élément : elles quittent celui où elles étaient.")),
                ("styles", textes("Les références dont la planche reproduit le style, par leur nom ou leur code : elles deviennent la liste exacte. Vide : aucune.")),
                ("origine", texte("Le code du projet chez l'outil de la suite d'où il vient (SC-P03) : la planche se trouve ensuite par ce code. Vide : il est retiré.")),
            ], &["titre"]),
            sortie: objet(&[
                ("nom", texte("Le nom de la planche, pour les autres commandes.")), ("titre", texte("")),
                ("elements", liste_de(element_dit(&[]), "Dans l'ordre où ils ont été ajoutés.")),
                ("styles", textes("Les références dont elle reproduit le style, par leur nom. « show » les donne avec leurs mots et leurs images.")),
                ("origine", texte("Le code du projet chez l'outil d'où il vient ; vide sinon.")),
            ], &["nom", "titre", "elements", "styles", "origine"]),
            // Les styles d'un projet et son code d'origine sont le choix de la personne.
            reserves: &["retirer", "styles", "origine"],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "commons",
            categorie: "proposer",
            resume: "Cherche sur Wikimedia Commons des photos libres pour un élément d'une planche : vingt au plus, avec leur auteur et leur licence. Rien n'est téléchargé : « take » range celles qu'il coche.",
            cibles: Some(("planche", false)),
            entree: objet(&[
                ("planche", texte("Le nom de la planche.")),
                ("element", texte("L'élément pour lequel chercher.")),
                ("mots", texte("D'autres mots, le temps de cette recherche. Sans eux : les mots cherchés de l'élément.")),
            ], &["planche", "element"]),
            sortie: objet(&[
                ("nom", texte("La planche.")), ("element", texte("L'élément, sous son vrai nom.")), ("mots", texte("Les mots cherchés.")),
                ("photos", liste_de(objet(&[
                    ("id", texte("Son numéro sur Commons : c'est lui qu'on donne à « take ».")), ("titre", texte("")),
                    ("auteur", texte("« auteur inconnu » si Commons ne le dit pas.")), ("licence", texte("« licence à vérifier » si Commons ne la dit pas.")),
                    ("largeur", nombre("De l'original, en points.")), ("hauteur", nombre("")),
                    ("vignette", texte("L'adresse d'une petite image, pour la montrer.")), ("page", texte("Sa page sur Commons.")),
                    ("deja", oui("Elle est déjà dans la planche.")),
                ], &["id", "titre", "auteur", "licence", "largeur", "hauteur", "vignette", "page", "deja"]), "Dans l'ordre de Commons. Ce qui n'est pas une image (PDF, film, son) est écarté.")),
            ], &["nom", "element", "mots", "photos"]),
            // Le MCP n'appelle jamais Internet : chercher sur Commons reste un geste de la personne.
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "prendre",
            categorie: "deposer",
            resume: "Range dans un élément d'une planche les photos de Wikimedia Commons qu'il a cochées, vingt au plus : l'image réduite à 1920 de large est téléchargée, avec son auteur, sa licence et sa page d'origine.",
            cibles: Some(("planche", false)),
            entree: objet(&[
                ("planche", texte("Le nom de la planche.")),
                ("element", texte("L'élément qui reçoit les photos.")),
                ("photos", textes("Les numéros des photos, ceux de « commons ».")),
            ], &["planche", "element", "photos"]),
            sortie: objet(&[
                ("nom", texte("La planche.")), ("element", texte("L'élément, sous son vrai nom.")),
                ("images", textes("Les images entrées, dans l'ordre demandé.")),
                ("deja", nombre("Les photos cochées qui étaient déjà dans la planche : elles ne sont pas reprises.")),
                ("refusees", liste_de(objet(&[("photo", texte("Son titre, sinon ce qui a été donné.")), ("raison", texte(""))], &["photo", "raison"]), "Ce qui n'est pas entré, et pourquoi.")),
            ], &["nom", "element", "images", "deja", "refusees"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "credits",
            categorie: "lire",
            resume: "Les crédits d'une planche, à mettre sous la vidéo : une ligne par photo de Wikimedia Commons (titre, auteur, licence, page). Une image prise ailleurs n'en a pas : c'est un modèle.",
            cibles: Some(("planche", false)),
            entree: objet(&[("planche", texte("Le nom de la planche."))], &["planche"]),
            sortie: objet(&[("photos", nombre("Les photos créditées.")), ("texte", texte("Le texte à copier ; vide s'il n'y a rien à créditer."))], &["photos", "texte"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "extraire",
            categorie: "monter",
            resume: "Découpe un passage d'une vidéo (ffmpeg), dans un cadre, et le garde sur ce PC comme modèle animé : son clip, un dessin par pose, la cadence et le sens de la boucle mesurés.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("Le nom de la référence, celui de « list ». Sa vidéo doit être sur ce PC.")),
                ("element", texte("Ce que l'extrait montre, 80 caractères au plus : « L'ouvrier à la pioche ». Il donne son nom à l'extrait.")),
                ("debut", decimal("Le début du passage dans la vidéo, en secondes : 134.")),
                ("fin", decimal("Sa fin, en secondes : 136.5. Vingt secondes au plus après le début.")),
                ("cadre", entiers("Ce qui est gardé de l'image, en points : x, y, largeur, hauteur ; 16 de côté au moins. Sans cadre : toute l'image.")),
                ("genre", texte("boucle (d'habitude), rotation, deplacement ou effet. Une rotation ou un déplacement ne garde qu'un dessin, le premier.")),
                ("seuil", decimal("L'écart, de 0 à 255, au-delà duquel deux images sont deux poses : 14 d'habitude. Plus bas, plus de poses.")),
                ("remplacer", oui("Refait l'extrait qui porte déjà ce nom. L'ancien reste si le nouveau rate.")),
            ], &["nom", "element", "debut", "fin"]),
            sortie: extrait_dit(),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "regler",
            categorie: "monter",
            resume: "Règle un extrait animé : ses poses gardées, sa cadence, le sens de sa boucle, son genre, sa note, son nom affiché. L'ordre des poses suit.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("Le nom de la référence.")),
                ("extrait", texte("Le nom de l'extrait, celui de « clips ».")),
                ("poses", textes("Les poses gardées deviennent exactement celles-ci, par leur numéro : 1, 03 ou 01.png. Les dessins des autres restent dans le dossier.")),
                ("cadence", nombre("Le nombre de dessins par seconde, de 1 à 30.")),
                ("sens", texte("allerRetour (1, 2, 3, 2) ou rond (1, 2, 3).")),
                ("genre", texte("boucle, rotation, deplacement ou effet.")),
                ("note", texte("Une note libre, 4000 caractères au plus. Vide : elle est effacée.")),
                ("element", texte("Le nom affiché, 80 caractères au plus. Le dossier garde son premier nom.")),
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
            resume: "Les extraits animés d'une vidéo, dans l'ordre du film : leurs poses, leur cadence, leur dossier sur ce PC, et les demandes prêtes à coller dans Studio Image et Studio Motion.",
            cibles: Some(("nom", false)),
            entree: objet(&[
                ("nom", texte("Le nom de la référence, celui de « list ».")),
                ("extrait", texte("Seulement cet extrait.")),
                ("retirer", texte("Un extrait à retirer : son dossier part, la vidéo reste.")),
            ], &["nom"]),
            sortie: objet(&[("extraits", liste_de(extrait_dit(), "Dans l'ordre du film ; après un retrait, ceux qui restent."))], &["extraits"]),
            reserves: &["retirer"],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "etat",
            categorie: "lire",
            resume: "Ce qui est installé sur ce PC et ce qui manque, avec le geste pour l'installer : yt-dlp, Deno, ffmpeg, Whisper et son modèle, gallery-dl.",
            cibles: None,
            entree: objet(&[], &[]),
            sortie: objet(&[
                ("pret", oui("Il y a de quoi ajouter une vidéo : ce qui manque, s'il manque quelque chose, est facultatif.")),
                ("lignes", liste_de(objet(&[
                    ("quoi", texte("Le programme, et à quoi il sert.")),
                    ("ok", oui("Il est là.")),
                    ("detail", texte("Ce qu'il dit de lui, sur une ligne (sa version) ; « manque » s'il n'est pas là.")),
                    ("geste", texte("La commande qui l'installe, ou ce qu'il faut poser et où.")),
                    ("facultatif", oui("Il ne sert qu'aux vidéos sans sous-titres ou aux tableaux Pinterest.")),
                ], &["quoi", "ok", "detail", "geste", "facultatif"]), "Une ligne par programme, toujours dans le même ordre.")),
            ], &["pret", "lignes"]),
            // Regarder ce qui est installé lance ces programmes sur son PC : par le MCP, non.
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "appels",
            categorie: "lire",
            resume: "Le tableau de bord du « Code mode », lu dans le journal de ce PC : qui est venu (quelle IA, pour quel outil, par quel rôle), sur quelles références, ce qui a été pris, déposé, proposé ou refusé, et le fil des derniers appels.",
            cibles: None,
            entree: objet(&[("depuis", nombre("Seulement les appels depuis cet instant, en secondes depuis 1970 (le « t » d'un appel). Sans rien : tout le journal."))], &[]),
            sortie: objet(&[
                ("outil", texte("Le code de cet outil dans la suite : RS.")),
                ("chiffres", objet(&[
                    ("appels", nombre("Les appels notés, refus et pannes compris.")),
                    ("total", nombre("Les appels de tout le journal, quel que soit « depuis ».")),
                    ("ia", nombre("Les IA différentes qui ont dit leur nom.")),
                    ("outils", nombre("Les outils différents pour lesquels on est venu.")),
                    ("pris", nombre("Les éléments lus ou trouvés. L'aide et ce tableau de bord ne comptent pas.")),
                    ("deposes", nombre("Les vidéos et les images déposées.")),
                    ("propositions", nombre("Les textes, les groupes et les planches proposés.")),
                    ("refus", nombre("Les appels fermés au rôle de l'appelant.")),
                ], &["appels", "total", "ia", "outils", "pris", "deposes", "propositions", "refus"])),
                ("venus", liste_de(objet(&[
                    ("pour", texte("Le code de l'outil servi (SM, SV…), ou « inconnu ».")),
                    ("ia", texte("L'IA qui est venue, ou « inconnu ».")),
                    ("role", texte("Le rôle de son dernier passage.")),
                    ("raison", texte("La raison donnée à son dernier passage.")),
                    ("appels", nombre("Ses appels.")),
                    ("dernier", texte("L'instant de son dernier appel, en temps universel.")),
                    ("t", nombre("Le même instant, en secondes depuis 1970.")),
                    ("pris", nombre("Les éléments qu'il a lus ou trouvés.")),
                    ("deposes", nombre("Les fichiers qu'il a déposés.")),
                    ("propositions", nombre("Ses propositions.")),
                    ("refus", nombre("Ses appels refusés.")),
                ], &["pour", "ia", "role", "raison", "appels", "dernier", "t", "pris", "deposes", "propositions", "refus"]), "Une carte par outil servi et par IA, la dernière venue d'abord.")),
                ("projets", liste_de(objet(&[
                    ("code", texte("Le code de la référence : RS-P02.")),
                    ("titre", texte("Son titre aujourd'hui ; vide si elle n'est plus là.")),
                    ("appels", nombre("Les appels qui l'ont visée.")),
                    ("par", liste_de(objet(&[("pour", texte("Le code de l'outil servi, ou « inconnu ».")), ("appels", nombre("Ses appels sur cette référence."))], &["pour", "appels"]), "Pour quels outils, le plus venu d'abord.")),
                ], &["code", "titre", "appels", "par"]), "Les références visées, la plus appelée d'abord.")),
                ("sans_projet", nombre("Les appels qui ne visent pas une référence : une liste, l'aide, plusieurs références à la fois.")),
                ("fil", liste_de(objet(&[
                    ("id", texte("Le numéro de l'appel : RS-000124.")),
                    ("quand", texte("L'instant, en temps universel.")),
                    ("t", nombre("Le même instant, en secondes depuis 1970.")),
                    ("ia", texte("L'IA, ou « inconnu ».")),
                    ("pour", texte("Le code de l'outil servi, ou « inconnu ».")),
                    ("projet", texte_ou_rien("Le code de la référence visée, s'il y en a une.")),
                    ("commande", texte("La commande appelée.")),
                    ("categorie", texte("Sa catégorie pour cet appel : lire, proposer, deposer, monter ; vide pour une commande inconnue.")),
                    ("pris", texte("Ce que l'appelant a pris ou déposé, en quelques mots.")),
                    ("resultat", texte("ok, refuse ou erreur.")),
                ], &["id", "quand", "t", "ia", "pour", "projet", "commande", "categorie", "pris", "resultat"]), "Les cinquante derniers appels, le dernier d'abord.")),
            ], &["outil", "chiffres", "venus", "projets", "sans_projet", "fil"]),
            reserves: &[],
            gestes: &[],
            chemins: &[],
        },
        Commande {
            nom: "roles",
            categorie: "lire",
            resume: "De quoi brancher un autre outil : les outils de la suite et le rôle qui leur va d'habitude ici, ce que chaque rôle ouvre, les commandes de chaque catégorie, et où est le programme à lancer.",
            cibles: None,
            entree: objet(&[], &[]),
            sortie: objet(&[
                ("outil", texte("Le code de cet outil dans la suite : RS.")),
                ("outils", liste_de(objet(&[
                    ("code", texte("Son code : SM.")), ("nom", texte("Son nom.")), ("emoji", texte("Son signe.")), ("role", texte("Le rôle qui lui va d'habitude ici.")),
                ], &["code", "nom", "emoji", "role"]), "Les autres outils de la suite.")),
                ("roles", liste_de(objet(&[("nom", texte("Le rôle.")), ("ouvre", textes("Les catégories qu'il ouvre."))], &["nom", "ouvre"]), "Les rôles de la convention, du plus fermé au plus ouvert.")),
                ("categories", liste_de(objet(&[("nom", texte("lire, proposer, deposer ou monter.")), ("commandes", textes("Ses commandes."))], &["nom", "commandes"]), "Les commandes de chaque catégorie.")),
                ("sans_role", texte("Le rôle d'un appelant qui ne dit pas le sien.")),
                ("commande", texte("Le programme qui tourne, avec son chemin complet. Un outil se branche par lui : « <commande> mcp --role images --for SI ».")),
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
        ("nom", texte("Le nom de son dossier : c'est par lui qu'on le désigne.")),
        ("element", texte("Ce qu'il montre.")), ("genre", texte("boucle, rotation, deplacement ou effet.")),
        ("debut", decimal("Où il commence dans la vidéo, en secondes.")), ("fin", decimal("Où il finit.")),
        ("cadre", json!({ "type": ["object", "null"], "description": "Ce qui est gardé de l'image, en points ; rien pour toute l'image.",
            "properties": { "x": { "type": "integer" }, "y": { "type": "integer" }, "l": { "type": "integer" }, "h": { "type": "integer" } }, "required": ["x", "y", "l", "h"] })),
        ("images_par_seconde", decimal("Celles de la vidéo.")),
        ("poses", liste_de(objet(&[
            ("fichier", texte("Son dessin, dans le dossier « poses » : 01.png.")), ("tenue", nombre("Le nombre d'images de la vidéo où elle tient.")), ("gardee", oui("")),
        ], &["fichier", "tenue", "gardee"]), "Un dessin par pose, numérotés d'un bout à l'autre du geste.")),
        ("suite", liste_de(json!({ "type": "integer" }), "Les poses dans l'ordre où la vidéo les montre.")),
        ("cadence", nombre("Le nombre de dessins par seconde ; 0 pour un seul dessin qui tourne ou qui glisse.")),
        ("sens", texte("allerRetour ou rond.")),
        ("ordre", liste_de(json!({ "type": "integer" }), "L'ordre où défilent les poses gardées : 1, 2, 3, 2.")),
        ("note", texte("")), ("cree_le", texte("")),
        ("dossier", texte("Son dossier sur ce PC : clip.mkv, et les dessins dans « poses ».")),
        ("detail", texte("Son résumé en une ligne : « 3 poses · 3 dessins par seconde · 2,6 s ».")),
        ("demandes", objet(&[
            ("image", texte("Pour Studio Image.")), ("motion", texte("Pour Studio Motion.")), ("rotoscopie", texte("Seulement si besoin.")),
        ], &["image", "motion", "rotoscopie"])),
    ];
    let requis: Vec<&str> = proprietes.iter().map(|(cle, _)| *cle).collect();
    objet(&proprietes, &requis)
}

/// Un élément de planche, tel qu'il se lit dans une réponse.
fn element_dit(en_plus: &[(&str, Value)]) -> Value {
    let mut proprietes = vec![
        ("nom", texte("Un lieu, un bâtiment, un objet de la vidéo.")), ("mots", texte("Ses mots cherchés, sur Commons comme sur Google Images.")),
        ("images", textes("Ses images, par leur nom dans la planche.")),
    ];
    proprietes.extend(en_plus.iter().cloned());
    let requis: Vec<&str> = proprietes.iter().map(|(cle, _)| *cle).collect();
    objet(&proprietes, &requis)
}

/// Un élément lu dans une fiche : seulement ce que son schéma annonce.
fn element(lu: &Value) -> Value {
    json!({ "nom": lu["nom"].as_str().unwrap_or(""), "mots": lu["mots"].as_str().unwrap_or(""), "images": lu["images"].as_array().cloned().unwrap_or_default() })
}

const FAMILLE: &str = "Ce que ce texte étudie : style, composition, art-digital. Rien à voir avec les catégories où se rangent les références.";
const USAGE: &str = "À quoi cela peut servir : storyboard, parallaxe, texte-video.";

/// Le texte d'une image, tel qu'il se lit dans une réponse, après ce qui la désigne.
fn texte_d_image(mut debut: Vec<(&'static str, Value)>) -> Vec<(&'static str, Value)> {
    let groupes = debut.iter().position(|(cle, _)| *cle == "groupes").map(|i| debut.remove(i));
    debut.extend([
        ("sujet", texte("Ce que l'image montre.")), ("composition", texte("")), ("style", texte("")), ("art", texte("Ce qui relève de l'art digital.")),
        ("categories", textes("style, composition, art-digital.")), ("pour", textes("storyboard, parallaxe, texte-video.")),
        ("lien", texte("La page d'où vient l'image, vide sinon.")), ("relu", oui("Il a relu ce texte.")),
        ("auteur", texte("Pour une photo de Wikimedia Commons seulement : son auteur.")), ("licence", texte("Pour une photo de Wikimedia Commons seulement : sa licence.")),
    ]);
    debut.extend(groupes);
    debut
}

/// Un groupe, tel qu'il se lit dans une réponse.
fn groupe_dit() -> Value {
    objet(&[
        ("nom", texte("Son nom : c'est par lui qu'on le désigne.")), ("titre", texte("")),
        ("categorie", texte("style, composition ou art-digital ; vide sinon.")), ("pour", textes("storyboard, parallaxe, texte-video.")),
        ("texte", texte("Ce que ses images ont en commun.")), ("images", textes("« reference/image.jpg », dans l'ordre où elles ont été ajoutées.")),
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
    let geste = format!("Commandes : {}.", noms.join(", "));
    let cherchee = ancien(VERBES, nom);
    toutes.into_iter().find(|c| c.nom == cherchee).ok_or_else(|| Souci::inconnu(format!("Commande inconnue : {nom}"), geste))
}

/// Le texte d'une référence est prêt quand son transcript existe et ne dit pas qu'il manque (même règle que l'outil Node).
pub(crate) fn texte_pret(depot: &Path, nom: &str) -> bool {
    std::fs::read_to_string(depot.join("references").join(nom).join("transcript.md")).is_ok_and(|t| !t.contains("Pas encore de transcript"))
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
            let noms = if noms.is_empty() { "aucun".to_string() } else { noms.join(", ") };
            return Err(Souci::new(format!("Argument inconnu pour « {nom} » : {cle}"), format!("Arguments de « {nom} » : {noms}.")));
        };
        let (bon, attendu) = match schema["type"].as_str() {
            Some("string") => (valeur.is_string(), "un texte"),
            Some("boolean") => (valeur.is_boolean(), "vrai ou faux"),
            Some("number") => (valeur.is_number(), "un nombre"),
            Some("integer") => (valeur.as_i64().is_some(), "un nombre entier"),
            Some("array") if schema["items"]["type"] == "integer" => (valeur.as_array().is_some_and(|l| l.iter().all(|n| n.as_i64().is_some())), "une liste de nombres entiers"),
            Some("array") => (valeur.as_array().is_some_and(|l| l.iter().all(Value::is_string)), "une liste de textes"),
            _ => (true, ""),
        };
        if !bon {
            return Err(Souci::new(format!("L'argument « {} » de « {nom} » doit être {attendu}.", officiel(OPTIONS, cle)), ""));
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
        _ => Err(Souci::new(format!("Les arguments de « {} » se donnent dans un objet JSON.", officiel(VERBES, c.nom)), "")),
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
            let chemin = a.texte("chemin").ok_or_else(|| Souci::new("Il manque le nom de la catégorie.", "Par exemple : reference category \"Maps\"."))?;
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
        "fiche" => {
            let nom = a.texte("nom").ok_or_else(|| Souci::new("Il manque le nom de la référence.", "Par exemple : reference show une-balade. Les noms sont ceux de la commande « list »."))?;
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
            fiche["style"] = style_ecrit(depot, nom).into();
            fiche["origine"] = f.texte("origine").into();
            fiche["styles"] = styles.into();
            fiche["images"] = json!(images);
            fiche["dossier_images"] = dossier_images(nom).into();
            fiche["photos"] = photos.iter().map(|p| json!({ "fichier": p, "source": source_de(&f, p) })).collect();
            fiche["plans"] = json!(plans);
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
            let cible = a.texte("nom").ok_or_else(|| Souci::new("Il manque le nom de la référence.", format!("Par exemple : reference {} une-balade. Les noms sont ceux de la commande « list ».", officiel(VERBES, nom))))?;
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
            let image = a.texte("image").ok_or_else(|| Souci::new("Il manque l'image.", "Par exemple : reference describe une-balade/000m04s.jpg --subject \"Un pont dans la brume\"."))?;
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
                "prendre" => "prendre port-de-brume --element \"Le phare\" --photos 123,456",
                _ => "credits port-de-brume",
            };
            let donne = |cle: &str, manque: &str| a.texte(cle).filter(|dit| !dit.trim().is_empty()).ok_or_else(|| Souci::new(manque, format!("Par exemple : reference {exemple}.")));
            let cible = donne("planche", "Il manque le nom de la planche.")?;
            match nom {
                "commons" => {
                    let r = chercher_commons(depot, cible, donne("element", "Il manque l'élément.")?, a.texte("mots"))?;
                    let photos: Vec<Value> = r.photos.iter().map(|p| json!({
                        "id": p.id, "titre": p.titre, "auteur": p.auteur, "licence": p.licence, "largeur": p.largeur, "hauteur": p.hauteur, "vignette": p.vignette, "page": p.page, "deja": p.deja,
                    })).collect();
                    json!({ "nom": r.nom, "element": r.element, "mots": r.mots, "photos": photos })
                }
                "prendre" => {
                    let r = prendre_commons(lieux, cible, donne("element", "Il manque l'élément.")?, &a.textes("photos"))?;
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
            let cible = a.texte("nom").ok_or_else(|| Souci::new("Il manque le nom de la référence.", format!("Par exemple : reference {exemple}. Les noms sont ceux de la commande « list ».")))?;
            match nom {
                "extraire" => extraire(lieux, cible, Extraction {
                    element: a.texte("element"), genre: a.texte("genre"), debut: a.decimal("debut"), fin: a.decimal("fin"),
                    cadre: a.entiers("cadre"), seuil: a.decimal("seuil"), remplacer: a.oui("remplacer"),
                })?,
                "regler" => {
                    let extrait = a.texte("extrait").ok_or_else(|| Souci::new("Il manque l'extrait.", format!("Par exemple : reference {exemple}. Les extraits d'une vidéo sont listés par la commande « clips ».")))?;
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
