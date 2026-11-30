//! La commande « reference » : une porte sur le cœur. Une commande fait un travail entier et répond en quelques lignes,
//! ou en JSON avec --json. Elle ne connaît aucune règle : elle traduit la ligne de commande en arguments, appelle le cœur
//! et met sa réponse en phrases.

mod mcp;
mod page;

use coeur::{Appelant, Commande, Lieux, Porte, Rendu, Souci, appeler_note, catalogue, commande, commandes_ouvertes, compte, noter_l_aide, noter_la_panne};
use serde_json::{Map, Value, json};
use std::process::ExitCode;

const MODE_D_EMPLOI: &str = "Références de style, en Rust : les commandes déjà passées de l'outil Node.

  reference liste [--dans \"Catégorie[/Dossier]\" | --a-ranger]
      Une ligne par référence : nom, titre, auteur, lien, série.
  reference ranger <nom…> [--serie \"<série>\"] --dans \"Catégorie[/Dossier]\"
      Range des références, ou toute une série. La catégorie et le dossier sont créés au besoin.
      --dans \"\" les remet à ranger. Aucun fichier ne bouge : la catégorie s'écrit dans la fiche.
  reference categories
      Les catégories, leurs dossiers, leur nombre de références, leur miniature, et ce qui reste à ranger.
  reference categorie \"Catégorie[/Dossier]\" [--titre \"<titre>\"] [--miniature <reference/image.jpg>] [--retirer]
      Crée une catégorie ou un dossier, change son titre ou sa miniature, le retire s'il est vide.
  reference images [--dans \"Catégorie[/Dossier]\"] [--source pinterest|video|moi|midjourney|web|fichier]
      Les images par provenance : Pinterest, autres vidéos, mon parcours. Avec --source : leurs noms, un par ligne.
  reference provenance <collection | reference/image.jpg …> --source pinterest|midjourney|web|fichier|moi
      Dit d'où vient une collection, ou une photo ajoutée à une vidéo. « moi » : tes propres photos.
  reference fiche <nom> [--titre \"<nouveau titre>\"] [--pourquoi \"<ce que tu aimes dans ce style>\"] [--images 000m04s.jpg,002m14s.jpg]
      La fiche d'une référence : ses images gardées, ses photos ajoutées, les images découpées sur ce PC, où lire son texte.
      --titre la renomme : son dossier suit, dans le dépôt et sur le PC, avec les groupes et les miniatures qui citent ses images.
      --images : ses images gardées deviennent exactement celles-ci (dix au plus), prises parmi les images découpées sur ce PC.
  reference decouper <nom> [--seuil 0.3]
      Redécoupe la vidéo en images sur ce PC (ffmpeg) et en garde dix au plus, réparties, dans le dépôt.
      Un seuil plus bas donne plus d'images, plus haut en donne moins.
  reference capturer <nom> --seconde 134.5
      Ajoute aux images découpées celle de cette seconde. Elle attend sur ce PC : « fiche --images » la garde.
  reference transcrire <nom>
      Refait le texte de la vidéo (transcript.md) : ses sous-titres, sinon son audio transcrit par Whisper (dans ffmpeg).
  reference ajouter <lien> [--nom <nom>] [--pourquoi \"<ce que tu aimes dans ce style>\"] [--serie \"<série>\"] [--textes]
      Un lien YouTube ou Instagram devient une référence : la vidéo vient sur ce PC (yt-dlp) ; sa fiche, son texte
      et dix images au plus vont dans le dépôt. --textes : la fiche et le texte seulement ; le même lien sans --textes fait venir la vidéo.
  reference importer [fichiers, dossiers ou adresses https://…] --nom \"Jamie Jones\" [--source pinterest|midjourney|web|fichier|moi] [--auteur \"…\"] [--element \"Les barques\"]
      Des images de ce PC entrent dans une collection, créée au besoin, ou dans la fiche d'une vidéo si c'est son nom :
      une copie légère dans le dépôt, l'original sur ce PC. Sans chemin : les images du dossier « _a-trier », qui le quittent.
      L'adresse d'une image choisie sur le web : elle est téléchargée (30 Mo au plus) et l'adresse devient son lien d'origine.
      Avec le nom d'une planche et --element, les images se rangent dans cet élément.
  reference lot <lien d'une chaîne ou d'une liste de lecture YouTube> [--mots map,carte] [--max 20] [--textes] [--serie \"<série>\"] [--pause 10]
      Les vidéos d'une chaîne, par passages : vingt au plus à la fois, dix secondes entre deux. Ce qui est déjà là n'est pas refait :
      relancer la même commande reprend où le lot s'est arrêté. --max 0 compte sans rien prendre. --mots ne garde que les titres
      qui portent un de ces mots. --textes : les fiches et les textes seulement ; le même lot sans --textes fait venir les vidéos.
      Une vidéo en panne est notée et le lot continue. Si la plateforme bloque, le lot s'arrête : on revient plus tard, on n'insiste pas.
  reference decrire <reference/image.jpg> [--sujet \"…\"] [--composition \"…\"] [--style \"…\"] [--art \"…\"]
        [--categories style,composition,art-digital] [--pour storyboard,parallaxe,texte-video] [--lien https://…] [--relu]
      Écrit ou retouche le texte d'une image ; sans rien donner, le rend tel qu'il est (avec --json).
      Un texte relu ne se change pas par mégarde : il faut redonner --relu.
  reference grouper \"<titre>\" [--images reference/image.jpg,…] [--categorie style] [--pour parallaxe] [--texte \"…\"] [--remplacer]
      Crée ou complète un groupe : des images et un texte qui vont ensemble (sans image, c'est un thème).
      --remplacer : les images données deviennent la liste exacte du groupe.
  reference chercher [mots…] [--categorie style|composition|art-digital] [--pour storyboard|parallaxe|texte-video] [--source video|pinterest|…]
      Une ligne par image ou par groupe trouvé. Tous les mots comptent ; les majuscules et les accents, non.
  reference groupes
      Une ligne par groupe.
  reference retirer [reference/image.jpg] [--groupe <nom>]
      Retire une image de sa référence, de ses textes et des groupes ; l'original reste sur ce PC.
      --groupe retire un groupe ; ses images restent.
  reference lier <nom> --tableau https://www.pinterest.com/<compte>/<tableau>/
      Lie un tableau Pinterest à la référence : seules ses épingles pas encore prises y entreront. Le tableau doit être public.
  reference synchroniser [nom…]
      Prend les nouvelles images des tableaux liés (gallery-dl lit le tableau) ; une ligne par référence. Sans nom : tous les tableaux liés.
      Une épingle prise ne revient pas, même si son image est retirée. Si Pinterest refuse, on n'insiste pas : on revient plus tard.
  reference planche \"<titre>\" [--elements \"Le phare=phare des Sablons,Les barques\"] [--retirer \"Élément\"] [--element \"Les barques\" --images coque.jpg,jetee.jpg]
        [--styles un-trait-epais,RS-P07] [--origine SC-P03]
      Crée ou complète une planche : les éléments d'une vidéo (un lieu, un bâtiment, un objet), chacun avec ses photos.
      « Élément=mots » donne les mots cherchés de l'élément. --element et --images rangent des images de la planche dans un élément.
      Un élément retiré laisse ses images dans la planche. « fiche <planche> » montre ses éléments.
      --styles : les références dont la planche reproduit le style ; « fiche <planche> --json » les rend avec leurs mots et leurs images.
      --origine : le code du projet chez l'outil d'où il vient ; la planche se trouve ensuite par lui (reference fiche SC-P03).
  reference commons <planche> --element \"Le phare\" [--mots \"lanterne rouge\"]
      Cherche des photos libres sur Wikimedia Commons ; une ligne par photo : numéro, titre, auteur, licence, taille. Rien n'est téléchargé.
  reference prendre <planche> --element \"Le phare\" --photos 123,456
      Range ces photos de Commons dans l'élément, avec leur auteur, leur licence et leur page d'origine. Vingt au plus à la fois.
  reference credits <planche>
      Le texte des crédits à mettre sous la vidéo : une ligne par photo de Commons.
  reference extraire <nom> --element \"L'ouvrier à la pioche\" --debut 134 --fin 136.5 [--cadre x,y,largeur,hauteur] [--genre boucle|rotation|deplacement|effet] [--seuil 14] [--remplacer]
      Garde un passage animé de la vidéo comme modèle, vingt secondes au plus (ffmpeg) : clip.mkv, un dessin par pose, la cadence et le sens mesurés.
      rotation, deplacement : un seul dessin. --seuil (0 à 255) : plus bas donne plus de poses, plus haut en donne moins.
      Tout reste sur ce PC, à côté de la vidéo. --remplacer refait un extrait du même nom ; l'ancien reste si le nouveau rate.
  reference regler <nom> --extrait <extrait> [--poses 1,3] [--cadence 4] [--sens allerRetour|rond] [--genre …] [--note \"…\"] [--element \"…\"]
      Règle un extrait : les poses gardées, le nombre de dessins par seconde, le sens de la boucle, sa note, son nom affiché.
  reference extraits <nom> [--extrait <extrait>] [--retirer <extrait>]
      Une ligne par extrait : nom, genre, résumé, dossier. Avec --extrait : les demandes prêtes à coller dans Studio Image,
      Studio Motion et la rotoscopie. --retirer : le dossier de l'extrait part, la vidéo reste.
  reference etat
      Ce qui est installé sur ce PC et ce qui manque, avec le geste pour l'installer.
  reference appels [--depuis 1764370800]
      Le tableau de bord du Code mode : les chiffres (appels, IA, outils servis, éléments pris, fichiers déposés, propositions, refus),
      puis une ligne par appel, le dernier d'abord, cinquante au plus. Avec --json : qui est venu, et les appels par référence.
      --depuis : seulement les appels depuis cet instant, en secondes depuis 1970.
  reference roles
      De quoi brancher un autre outil : ce que chaque rôle ouvre, les outils de la suite avec le rôle qui leur va d'habitude,
      et la ligne à donner à l'outil. Le programme trouve sa bibliothèque tout seul, d'où qu'on le lance.

  reference ui [--port 5200]
      La page, sur cette machine seulement. Elle sert ce que « npm run build » a construit dans web/dist.
      En démarrant sous Windows, elle inscrit l'adresse d'appli « references-style: » pour ton compte seulement : c'est par elle
      que le lanceur de la suite ouvre l'outil. Pour la retirer : reg delete HKCU\\Software\\Classes\\references-style /f
  reference open
      Ouvre la page dans ton navigateur, et la démarre d'abord si elle ne tourne pas. C'est ce que lance l'adresse d'appli.
      Rien n'est pris de ce qui suit « open » : une page web peut envoyer cette adresse.

  Pour une IA qui écrit un petit programme :
  --json, sur chaque commande : la réponse en JSON, toujours de la même forme.
  reference schema [commande]
      Ce que chaque commande attend et ce qu'elle rend, en JSON Schema.
  reference mcp [--ia …] [--pour SM] [--role parallaxe] [--raison \"…\"]
      Le serveur MCP, pour une appli sans terminal. Deux outils : chercher, appeler.
      Tout se commande par lui comme par la commande : c'est le rôle donné à l'outil qui ouvre ou ferme.

  Code mode : qui appelle, et par quel rôle. Les mêmes options dans tous les outils de la suite.
  reference [--ia claude-code] [--pour SM] [--role parallaxe] [--raison \"…\"] <commande> …
      L'IA qui appelle, l'outil pour lequel elle travaille (son code : SM, SV…), son rôle, et pourquoi en une phrase.
      Avant le nom de la commande (après aussi, sauf --pour dans decrire, grouper et chercher, où il dit l'usage),
      ou par les variables SUITE_IA, SUITE_POUR, SUITE_ROLE, SUITE_RAISON ; l'option gagne sur la variable.
      Rôles : lecture, parallaxe, animation, carte, images (lisent) ; assistant (lit, propose, dépose) ; pilote (tout).
      Sans rôle dit, c'est assistant. Sans rien dire de soi, c'est toi dans ton terminal : rien n'est fermé, rien n'est noté.
      Dire qu'un texte est relu (--relu) reste ton geste : aucun rôle ne l'ouvre.
      Chaque référence a un code, donné une fois (RS-P01) : il se donne à la place de son nom, et RS-P01/000m04s.jpg désigne une de ses images.
      « reference liste --json » donne les codes. Ils sont gardés à côté du journal, dans projets.json.
      Chaque appel d'une IA ou d'un autre outil est noté dans appels.jsonl, dans le dossier des vidéos (ou celui de REFERENCES_JOURNAL) :
      qui, pour quel outil, quelle commande, combien de choses prises. Jamais un titre, un texte ni un chemin.

Les écrans de la page pas encore refaits sont dans : node outil/reference.mjs ui";

/// Traduit la ligne de commande en arguments : les mots sans tiret vont dans l'argument des cibles,
/// « --cle valeur » et « --cle=valeur » dans le leur, un drapeau vaut vrai. Rend aussi si la réponse est voulue en JSON.
fn lire(c: &Commande, args: &[String]) -> Rendu<(Value, bool)> {
    let proprietes = c.entree["properties"].as_object().expect("une entrée a des propriétés");
    let options: Vec<&String> = proprietes.keys().filter(|cle| c.cibles.is_none_or(|(cible, _)| cible != cle.as_str())).collect();
    let mut arguments = Map::new();
    let mut cibles = Vec::new();
    let mut en_json = false;
    let mut reste = args.iter();
    while let Some(arg) = reste.next() {
        let Some(option) = arg.strip_prefix("--") else {
            cibles.push(arg.clone());
            continue;
        };
        if option == "json" {
            en_json = true;
            continue;
        }
        let (option, collee) = match option.split_once('=') { Some((o, v)) => (o, Some(v)), None => (option, None) };
        let cle = option.replace('-', "_");
        if !options.iter().any(|o| **o == cle) {
            let permises: Vec<String> = options.iter().map(|o| format!("--{}", o.replace('_', "-"))).collect();
            return Err(Souci::new(format!("Option inconnue pour « {} » : --{option}", c.nom), format!("Options de « {} » : {}.", c.nom, permises.join(", "))));
        }
        let valeur = if proprietes[&cle]["type"] == "boolean" {
            json!(true)
        } else {
            match collee.map(String::from).or_else(|| reste.next().cloned()) {
                // Une liste se donne en une fois, séparée par des virgules ; vide, c'est la liste vide.
                // Une liste de nombres mal écrite reste une liste de textes : le cœur la refuse en le disant.
                Some(v) if proprietes[&cle]["items"]["type"] == "integer" => json!(v.split(',').map(|n| n.trim().parse::<i64>().map_or(json!(n), |n| json!(n))).collect::<Vec<_>>()),
                Some(v) if proprietes[&cle]["type"] == "array" => json!(v.split(',').map(str::trim).filter(|e| !e.is_empty()).collect::<Vec<_>>()),
                // Un nombre mal écrit reste un texte : le cœur le refuse en le disant.
                Some(v) if proprietes[&cle]["type"] == "number" => v.parse::<f64>().ok().filter(|n| n.is_finite()).map_or(json!(v), |n| json!(n)),
                Some(v) if proprietes[&cle]["type"] == "integer" => v.parse::<i64>().map_or(json!(v), |n| json!(n)),
                Some(v) => json!(v),
                None => return Err(Souci::new(format!("Il manque la valeur de --{option}."), "")),
            }
        };
        arguments.insert(cle, valeur);
    }
    match c.cibles {
        Some((cle, true)) => { arguments.insert(cle.into(), json!(cibles)); }
        Some((cle, false)) if cibles.len() == 1 => { arguments.insert(cle.into(), json!(cibles[0])); }
        Some((_, false)) if cibles.len() > 1 => return Err(Souci::new(format!("« {} » prend un seul nom.", c.nom), "Mets-le entre guillemets s'il a plusieurs mots.")),
        None if !cibles.is_empty() => return Err(Souci::new(format!("« {} » ne prend pas de nom : {}", c.nom, cibles[0]), "")),
        _ => {}
    }
    Ok((Value::Object(arguments), en_json))
}

/// Ce que l'appelant dit de lui sur sa ligne, dans l'ordre que le cœur attend : les mêmes options dans toute la suite.
const PRESENTATION: [&str; 4] = ["ia", "pour", "role", "raison"];

/// Retire de la ligne ce que l'appelant dit de lui. Avant le nom de la commande, les quatre options sont toujours les siennes ;
/// après aussi, sauf celle que la commande a déjà pour elle (--pour, l'usage, dans decrire, grouper et chercher).
fn se_presenter(args: &[String]) -> Rendu<([Option<String>; 4], Vec<String>)> {
    let mut dit = [None, None, None, None];
    let mut reste = Vec::new();
    // Les options de la commande, une fois son nom passé.
    let mut propres: Option<Vec<String>> = None;
    let mut suite = args.iter();
    while let Some(arg) = suite.next() {
        let option = arg.strip_prefix("--").map(|o| o.split_once('=').map_or((o, None), |(o, v)| (o, Some(v))));
        let rang = option.and_then(|(o, _)| PRESENTATION.iter().position(|p| *p == o)).filter(|rang| !propres.as_ref().is_some_and(|p| p.iter().any(|o| o == PRESENTATION[*rang])));
        match (rang, option) {
            (Some(rang), Some((o, collee))) => {
                dit[rang] = Some(collee.map(String::from).or_else(|| suite.next().cloned()).ok_or_else(|| Souci::new(format!("Il manque la valeur de --{o}."), ""))?);
            }
            _ => {
                if propres.is_none() && option.is_none() {
                    propres = Some(commande(arg).ok().and_then(|c| c.entree["properties"].as_object().map(|p| p.keys().cloned().collect())).unwrap_or_default());
                }
                reste.push(arg.clone());
            }
        }
    }
    Ok((dit, reste))
}

fn pluriel(n: u64, mot: &str) -> String {
    format!("{n} {mot}{}", if n > 1 { "s" } else { "" })
}

/// La réponse du cœur, en lignes à lire. Ce qui a été demandé dit parfois quoi en montrer.
fn dire(commande: &str, demande: &Value, r: &Value) -> Vec<String> {
    let texte = |v: &Value| v.as_str().unwrap_or("").to_string();
    let liste = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let nombre = |v: &Value| v.as_u64().unwrap_or(0);
    match commande {
        "liste" => liste(&r["references"]).iter().map(|f| {
            let serie = texte(&f["serie"]);
            format!("{}\t{}\t{}\t{}{}", texte(&f["nom"]), texte(&f["titre"]), texte(&f["auteur"]), texte(&f["url"]), if serie.is_empty() { serie } else { format!("\t{serie}") })
        }).collect(),
        "ranger" => {
            let n = nombre(&r["nombre"]);
            let s = if n > 1 { "s" } else { "" };
            let mut lignes: Vec<String> = liste(&r["creations"]).iter().map(texte).collect();
            lignes.push(match r["ou"].as_str() {
                Some(ou) => format!("{} rangée{s} dans {ou}", pluriel(n, "référence")),
                None => format!("{} remise{s} à ranger", pluriel(n, "référence")),
            });
            lignes
        }
        "categories" => {
            let ligne = |chemin: String, c: &Value| format!("{chemin}\t{}\t{}", pluriel(nombre(&c["nombre"]), "référence"), texte(&c["miniature"]));
            let mut lignes = Vec::new();
            for c in liste(&r["categories"]) {
                lignes.push(ligne(texte(&c["titre"]), &c));
                lignes.extend(liste(&c["dossiers"]).iter().map(|d| ligne(format!("{}/{}", texte(&c["titre"]), texte(&d["titre"])), d)));
            }
            lignes.push(format!("À ranger\t{}", pluriel(nombre(&r["a_ranger"]), "référence")));
            lignes
        }
        "categorie" => vec![texte(&r["phrase"])],
        "images" => liste(&r["rangs"]).iter().flat_map(|rang| match rang.get("images") {
            Some(images) => liste(images).iter().map(texte).collect(),
            None => vec![format!("{}\t{}", texte(&rang["titre"]), pluriel(nombre(&rang["nombre"]), "image"))],
        }).collect(),
        "provenance" => {
            let n = nombre(&r["nombre"]);
            vec![format!("{} passe{} dans « {} »", pluriel(n, "image"), if n > 1 { "nt" } else { "" }, texte(&r["rang"]))]
        }
        "fiche" => {
            let collection = r["plateforme"] == "images";
            let (duree, n) = (nombre(&r["duree"]), |cle: &str| liste(&r[cle]).len());
            let identite = [texte(&r["auteur"]), if collection { "collection d'images".into() } else { texte(&r["plateforme"]) },
                if duree > 0 { format!("{} min {:02} s", duree / 60, duree % 60) } else { String::new() }, texte(&r["url"])];
            let mut comptes = vec![format!("Images gardées : {}", n("images"))];
            if !collection {
                comptes.push(format!("photos ajoutées : {}", n("photos")));
                comptes.push(format!("images découpées sur ce PC : {}", n("plans")));
            }
            let mut lignes = vec![
                format!("{} ({})", texte(&r["titre"]), texte(&r["nom"])),
                identite.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · "),
                match (texte(&r["categorie"]), texte(&r["dossier"])) {
                    (c, _) if c.is_empty() => "À ranger".into(),
                    (c, d) if d.is_empty() => format!("Rangée dans {c}"),
                    (c, d) => format!("Rangée dans {c}/{d}"),
                },
                comptes.join(" · "),
                format!("Dossier des images : {}", texte(&r["dossier_images"])),
                format!("Texte : {}", if r["texte"] == true { texte(&r["transcript"]) } else { "pas encore".into() }),
                format!("Fiche de style : {}", if texte(&r["style"]).is_empty() { "pas encore écrite".into() } else { format!("references/{}/style.md", texte(&r["nom"])) }),
            ];
            if !collection {
                lignes.push(format!("Vidéo sur ce PC : {}", if r["video"] == true { "oui" } else { "non" }));
            }
            if let Some(tableau) = r["pinterest"]["tableau"].as_str() {
                lignes.push(format!("Tableau Pinterest : {tableau} (épingles prises : {})", nombre(&r["pinterest"]["prises"])));
            }
            if let Some(elements) = r["elements"].as_array() {
                let dits: Vec<String> = elements.iter().map(|e| format!("{} ({})", texte(&e["nom"]), pluriel(liste(&e["images"]).len() as u64, "image"))).collect();
                lignes.push(format!("Éléments : {}", if dits.is_empty() { "aucun pour le moment".into() } else { dits.join(", ") }));
            }
            if !liste(&r["styles"]).is_empty() {
                lignes.push(format!("Styles à reproduire : {}", liste(&r["styles"]).iter().map(|s| texte(&s["titre"])).collect::<Vec<_>>().join(", ")));
            }
            if !texte(&r["origine"]).is_empty() {
                lignes.push(format!("Projet d'origine : {}", texte(&r["origine"])));
            }
            if !texte(&r["pourquoi"]).is_empty() {
                lignes.push(format!("Pourquoi : {}", texte(&r["pourquoi"])));
            }
            lignes
        }
        "decouper" => {
            let (decoupees, gardees) = (nombre(&r["decoupees"]), liste(&r["images"]).len() as u64);
            let s = |n: u64| if n > 1 { "s" } else { "" };
            vec![format!("{decoupees} image{} découpée{}, {gardees} gardée{} dans le dépôt", s(decoupees), s(decoupees), s(gardees))]
        }
        "capturer" => vec![format!("Image capturée : {}", texte(&r["image"]))],
        "transcrire" => vec![format!("Transcript écrit ({}) : {}", pluriel(nombre(&r["lignes"]), "ligne"), texte(&r["transcript"]))],
        "ajouter" => {
            let (nom, decoupees, gardees) = (texte(&r["nom"]), nombre(&r["decoupees"]), liste(&r["images"]).len() as u64);
            let s = |n: u64| if n > 1 { "s" } else { "" };
            vec![
                format!("Référence prête : {nom}"),
                match r["lignes"].as_u64() {
                    None => "Transcript gardé".into(),
                    Some(0) => format!("Transcript : aucune ligne, references/{nom}/transcript.md dit pourquoi"),
                    Some(n) => format!("Transcript : {}", pluriel(n, "ligne")),
                },
                if r["video"] == true { format!("Images : {gardees} gardée{} sur {decoupees} découpée{}", s(gardees), s(decoupees)) } else { "Textes seulement : la vidéo n'est pas sur ce PC".into() },
            ]
        }
        "importer" => {
            let images: Vec<String> = liste(&r["images"]).iter().map(texte).collect();
            let n = images.len() as u64;
            let mut lignes = vec![format!("{} : {} ajoutée{} ({})", texte(&r["nom"]), pluriel(n, "image"), if n > 1 { "s" } else { "" }, images.join(", "))];
            lignes.extend(liste(&r["refusees"]).iter().map(|x| format!("refusée : {} ({})", texte(&x["fichier"]), texte(&x["raison"]))));
            lignes
        }
        "lot" => {
            let (trouvees, ajoutees, restent) = (nombre(&r["trouvees"]), liste(&r["ajoutees"]).len() as u64, nombre(&r["restent"]));
            let s = |n: u64| if n > 1 { "s" } else { "" };
            let mut lignes = vec![format!("{trouvees} vidéo{} trouvée{}, {ajoutees} ajoutée{}, {} déjà là, {restent} reste{} à prendre{}",
                s(trouvees), s(trouvees), s(ajoutees), nombre(&r["deja"]), if restent > 1 { "nt" } else { "" }, if restent > 0 { " : relance la même commande." } else { "." })];
            lignes.extend(liste(&r["erreurs"]).iter().map(|e| format!("En panne : {} ({})", texte(&e["titre"]), texte(&e["raison"]))));
            if let Some(arret) = r["arret"].as_str() {
                lignes.push(format!("Arrêt : {arret}"));
            }
            lignes
        }
        "decrire" => vec![format!("Texte écrit : {}", texte(&r["image"]))],
        "grouper" => vec![format!("{} : {}", texte(&r["nom"]), pluriel(liste(&r["images"]).len() as u64, "image"))],
        "groupes" | "chercher" => {
            let mut lignes: Vec<String> = liste(&r["images"]).iter().map(|i| format!("image\t{}\t{}", texte(&i["id"]), texte(&i["sujet"]))).collect();
            lignes.extend(liste(&r["groupes"]).iter().map(|g| format!("groupe\t{}\t{}\t{}", texte(&g["nom"]), texte(&g["titre"]), pluriel(liste(&g["images"]).len() as u64, "image"))));
            if lignes.is_empty() { vec!["Rien trouvé.".into()] } else { lignes }
        }
        "retirer" => [("Image retirée", &r["image"]), ("Groupe retiré", &r["groupe"])].iter().filter_map(|(quoi, nom)| nom.as_str().map(|nom| format!("{quoi} : {nom}"))).collect(),
        "lier" => vec![format!("Tableau Pinterest lié à {} : {}", texte(&r["nom"]), texte(&r["tableau"]))],
        "synchroniser" => {
            let s = |n: u64| if n > 1 { "s" } else { "" };
            let lignes: Vec<String> = liste(&r["tableaux"]).iter().map(|t| {
                let (nouvelles, deja, refusees, ignorees) = (liste(&t["nouvelles"]).len() as u64, nombre(&t["deja"]), liste(&t["refusees"]), nombre(&t["ignorees"]));
                let mut ligne = format!("{} : {nouvelles} nouvelle{} image{}, {deja} déjà prise{}", texte(&t["nom"]), s(nouvelles), s(nouvelles), s(deja));
                if !refusees.is_empty() {
                    // Chaque raison une fois, dans l'ordre où elles arrivent.
                    let mut raisons: Vec<String> = Vec::new();
                    for raison in refusees.iter().map(|x| texte(&x["raison"])) {
                        if !raisons.contains(&raison) {
                            raisons.push(raison);
                        }
                    }
                    let n = refusees.len() as u64;
                    ligne += &format!(", {n} refusée{} ({})", s(n), raisons.join(" ; "));
                }
                if ignorees > 0 {
                    ligne += &format!(", {ignorees} ignorée{} (pas des images)", s(ignorees));
                }
                ligne
            }).collect();
            if lignes.is_empty() { vec!["Aucun tableau Pinterest n'est lié : « reference lier <nom> --tableau https://www.pinterest.com/<compte>/<tableau>/ » en lie un.".into()] } else { lignes }
        }
        "planche" => {
            let noms: Vec<String> = liste(&r["elements"]).iter().map(|e| texte(&e["nom"])).collect();
            let styles: Vec<String> = liste(&r["styles"]).iter().map(texte).collect();
            let mut dit = format!("{} : {}{}", texte(&r["nom"]), pluriel(noms.len() as u64, "élément"), if noms.is_empty() { String::new() } else { format!(" ({})", noms.join(", ")) });
            if !styles.is_empty() {
                dit += &format!(" · {} ({})", pluriel(styles.len() as u64, "style"), styles.join(", "));
            }
            if !texte(&r["origine"]).is_empty() {
                dit += &format!(" · projet d'origine {}", texte(&r["origine"]));
            }
            vec![dit]
        }
        "commons" => {
            let lignes: Vec<String> = liste(&r["photos"]).iter().map(|p| {
                let mut ligne = [texte(&p["id"]), texte(&p["titre"]), texte(&p["auteur"]), texte(&p["licence"]), format!("{}x{}", nombre(&p["largeur"]), nombre(&p["hauteur"]))].join("\t");
                if p["deja"] == true {
                    ligne += "\tdéjà dans la planche";
                }
                ligne
            }).collect();
            if lignes.is_empty() { vec!["Rien trouvé.".into()] } else { lignes }
        }
        "prendre" => {
            let images: Vec<String> = liste(&r["images"]).iter().map(texte).collect();
            let (n, deja) = (images.len() as u64, nombre(&r["deja"]));
            let mut lignes = vec![format!("{}, {} : {} ajoutée{}{}{}", texte(&r["nom"]), texte(&r["element"]), pluriel(n, "photo"), if n > 1 { "s" } else { "" },
                if images.is_empty() { String::new() } else { format!(" ({})", images.join(", ")) }, if deja > 0 { format!(", {deja} déjà dans la planche") } else { String::new() })];
            lignes.extend(liste(&r["refusees"]).iter().map(|x| format!("refusée : {} ({})", texte(&x["photo"]), texte(&x["raison"]))));
            lignes
        }
        "credits" => vec![if nombre(&r["photos"]) == 0 { "Aucune photo de Commons dans cette planche : rien à créditer.".into() } else { texte(&r["texte"]) }],
        "appels" => {
            let n = |cle: &str| nombre(&r["chiffres"][cle]);
            let mut lignes = vec![[
                compte(n("appels"), "appel", "appels"), format!("{} IA", n("ia")), compte(n("outils"), "outil", "outils"), compte(n("pris"), "élément pris", "éléments pris"),
                compte(n("deposes"), "fichier déposé", "fichiers déposés"), compte(n("propositions"), "proposition", "propositions"), format!("{} refus", n("refus")),
            ].join(" · ")];
            lignes.extend(liste(&r["fil"]).iter().map(|a| ["id", "quand", "ia", "pour", "projet", "commande", "pris", "resultat"].map(|cle| a[cle].as_str().unwrap_or("-")).join("\t")));
            lignes
        }
        "roles" => {
            let mut lignes = vec![format!("Sans rôle dit : {}", texte(&r["sans_role"]))];
            lignes.extend(liste(&r["roles"]).iter().map(|role| format!("{}\t{}", texte(&role["nom"]), liste(&role["ouvre"]).iter().map(texte).collect::<Vec<_>>().join(", "))));
            lignes.extend(liste(&r["outils"]).iter().map(|o| [texte(&o["code"]), texte(&o["nom"]), texte(&o["role"])].join("\t")));
            lignes.push(format!("Pour brancher un outil : \"{}\" mcp --role <rôle> --pour <code>", texte(&r["commande"])));
            lignes
        }
        "etat" => liste(&r["lignes"]).iter().map(|l| {
            let ok = l["ok"] == true;
            format!("{}  {} : {}", if ok { "ok    " } else { "manque" }, texte(&l["quoi"]), if ok { texte(&l["detail"]) } else { format!("manque, {}", texte(&l["geste"])) })
        }).collect(),
        "extraire" => vec![format!("Extrait prêt : {} ({})", texte(&r["nom"]), texte(&r["detail"])), format!("  dossier : {}", texte(&r["dossier"]))],
        "regler" => vec![format!("{} : {}, ordre {}", texte(&r["nom"]), texte(&r["detail"]), liste(&r["ordre"]).iter().map(Value::to_string).collect::<Vec<_>>().join(", "))],
        "extraits" => {
            let tous = liste(&r["extraits"]);
            match (demande["retirer"].as_str(), demande["extrait"].as_str()) {
                (Some(retire), _) => vec![format!("Extrait retiré : {retire}")],
                // Un seul extrait : ses demandes pour les autres outils, prêtes à coller.
                (None, Some(_)) => tous.iter().map(|e| format!("Studio Image :\n{}\n\nStudio Motion :\n{}\n\nRotoscopie, seulement si besoin :\n{}",
                    texte(&e["demandes"]["image"]), texte(&e["demandes"]["motion"]), texte(&e["demandes"]["rotoscopie"]))).collect(),
                _ if tous.is_empty() => vec!["Aucun extrait.".into()],
                _ => tous.iter().map(|e| [texte(&e["nom"]), texte(&e["genre"]), texte(&e["detail"]), texte(&e["dossier"])].join("\t")).collect(),
            }
        }
        _ => unreachable!("toute commande du catalogue a ses phrases"),
    }
}

fn en_json(valeur: &Value) -> String {
    serde_json::to_string_pretty(valeur).expect("une valeur JSON s'écrit toujours")
}

/// Fait ce que la ligne de commande demande. Rend faux quand le travail s'est arrêté avant la fin : sa réponse est dite, mais la commande n'a pas réussi.
fn executer(args: &[String], lieux: &Lieux) -> Rendu<bool> {
    let (dit, args) = se_presenter(args)?;
    let nom = args.first().map(String::as_str).unwrap_or("");
    let qui = Appelant::nouveau(if nom == "mcp" { Porte::Mcp } else { Porte::Commande }, dit);
    if nom == "schema" {
        // Un appelant qui se présente ne voit que les commandes que son rôle ouvre.
        let choisies = match args.get(1) { Some(une) => vec![commande(une)?], None => commandes_ouvertes(&qui) };
        let commandes: Vec<Value> = choisies.iter().map(|c| json!({ "nom": c.nom, "resume": c.resume, "categorie": c.categorie, "entree": c.entree, "sortie": c.sortie })).collect();
        println!("{}", en_json(&json!({ "commandes": commandes })));
        noter_l_aide(lieux, &qui, "schema", compte(commandes.len() as u64, "commande", "commandes"));
        return Ok(true);
    }
    if nom == "mcp" {
        mcp::servir(lieux, qui, std::io::stdin().lock(), std::io::stdout().lock());
        return Ok(true);
    }
    if nom == "open" {
        // Ce que Windows lance pour l'adresse de l'appli : une page web peut l'envoyer, donc rien n'est pris de la ligne de commande.
        // REFERENCES_PORT : la page d'un autre port que le 5200, pour qui a lancé « ui --port ».
        let port = std::env::var("REFERENCES_PORT").ok().and_then(|port| port.parse().ok()).unwrap_or(page::PORT);
        return page::ouvrir(port).map(|()| true);
    }
    if nom == "ui" {
        let port = match &args[1..] {
            [] => page::PORT,
            [option, port] if option == "--port" => port.parse().map_err(|_| Souci::new(format!("Ce port n'est pas un nombre : {port}"), ""))?,
            _ => return Err(Souci::new("« ui » ne prend que --port <numéro>.", "")),
        };
        return page::servir(lieux, port).map(|()| true);
    }
    let Some(c) = catalogue().into_iter().find(|c| c.nom == nom) else {
        println!("{MODE_D_EMPLOI}");
        noter_l_aide(lieux, &qui, "aide", "1 mode d'emploi".into());
        return Ok(true);
    };
    // Une ligne de commande mal écrite est une panne : elle est notée elle aussi.
    let (arguments, json) = lire(&c, &args[1..]).inspect_err(|_| noter_la_panne(lieux, &qui, nom))?;
    let reponse = appeler_note(lieux, &qui, nom, &arguments)?;
    if json {
        println!("{}", en_json(&reponse));
    } else {
        for ligne in dire(nom, &arguments, &reponse) {
            println!("{ligne}");
        }
    }
    // Un lot que la plateforme arrête, ou un état où il manque de quoi ajouter une vidéo : la réponse est dite, la commande finit en échec.
    Ok(!reponse["arret"].is_string() && reponse["pret"] != false)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let lieux = Lieux::de_l_environnement();
    // Ce que le lanceur de la suite lit de cet outil : déposé à chaque lancement, réécrit seulement si ça change.
    coeur::suite::publier(&lieux);
    match executer(&args, &lieux) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(souci) => {
            eprintln!("{souci}");
            ExitCode::FAILURE
        }
    }
}
