//! La commande « reference » : une porte sur le cœur. Une commande fait un travail entier et répond en quelques lignes,
//! ou en JSON avec --json. Elle ne connaît aucune règle : elle traduit la ligne de commande en arguments, appelle le cœur
//! et met sa réponse en phrases.

mod mcp;

use coeur::{dire, mot};
use coeur::mots::{OPTIONS, PRESENTATION, VERBES, ancien, officiel};
use coeur::{Appelant, Commande, Lieux, Porte, Rendu, Souci, annonce, appeler_note, catalogue, commande, commandes_ouvertes, compte, note, noter_l_aide, noter_la_panne};
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};

/// Le mode d'emploi : en anglais, ou en français pour qui l'a demandé. Les deux se suivent ligne pour ligne.
fn mode_d_emploi() -> &'static str {
    mot!("Style references, in Rust: the commands already moved over from the Node tool.
The words to type are in English. The old French words still pass, silently: they are no longer shown.
Answers are in English: add --fr, anywhere on the line, for French.

  reference list [--in \"Category[/Folder]\" | --unsorted]
      One line per reference: name, title, author, link, series.
  reference sort <name…> [--series \"<series>\"] --in \"Category[/Folder]\"
      Sorts references, or a whole series. The category and the folder are created if needed.
      --in \"\" puts them back to unsorted. No file moves: the category is written in the sheet.
  reference categories
      The categories, their folders, their number of references, their thumbnail, and what is left to sort.
  reference category \"Category[/Folder]\" [--title \"<title>\"] [--thumbnail <reference/image.jpg>] [--remove]
      Creates a category or a folder, changes its title or its thumbnail, removes it if it is empty.
  reference images [--in \"Category[/Folder]\"] [--source pinterest|video|moi|midjourney|web|fichier]
      The images by source: Pinterest, other videos, my own. With --source: their names, one per line.
  reference provenance <collection | reference/image.jpg …> --source pinterest|midjourney|web|fichier|moi
      Says where a collection comes from, or a photo added to a video. \"moi\": your own photos.
  reference show <name> [--title \"<new title>\"] [--why \"<what you like in this style>\"] [--images 000m04s.jpg,002m14s.jpg]
      The sheet of a reference: its kept images, its added photos, the images cut on this PC, where to read its text.
      --title renames it: its folder follows, in the repository and on the PC, with the groups and thumbnails that cite its images.
      --images: its kept images become exactly these (ten at most), taken among the images cut on this PC.
  reference rename <code> --title \"<new title>\"
      Renames a project, a board or a reference, by its code (RS-P12): only its title changes, never its code. Same form in every tool of the suite.
  reference rate <name> [--score 1-5] [--why \"<what you can learn from it>\"] [--reviewed]
      The interest score of a reference, from 1 (for later) to 5 (to work on first); with only its name, says it.
      A score written by an AI stays \"to review\"; a reviewed score is not changed by mistake: give --reviewed again.
  reference cut <name> [--threshold 0.3]
      Cuts the video into images again on this PC (ffmpeg) and keeps ten at most, spread out, in the repository.
      A lower threshold gives more images, a higher one gives fewer.
  reference capture <name> --second 134.5
      Adds the image of this second to the cut images. It waits on this PC: \"show --images\" keeps it.
  reference transcribe <name>
      Redoes the text of the video (transcript.md): its subtitles, otherwise its audio transcribed by Whisper (in ffmpeg).
  reference add <link> [--name <name>] [--why \"<what you like in this style>\"] [--series \"<series>\"] [--text-only]
      A YouTube or Instagram link becomes a reference: the video comes to this PC (yt-dlp); its sheet, its text
      and ten images at most go into the repository. --text-only: the sheet and the text only; the same link without --text-only brings the video.
  reference import [files, folders or https://… addresses] --name \"Jamie Jones\" [--source pinterest|midjourney|web|fichier|moi] [--author \"…\"] [--element \"The boats\"]
      Images from this PC enter a collection, created if needed, or the sheet of a video if that is its name:
      a light copy in the repository, the original on this PC. Without a path: the images of the \"_a-trier\" folder, which leave it.
      The address of an image chosen on the web: it is downloaded (30 MB at most) and the address becomes its original link.
      With the name of a board and --element, the images go into that element.
  reference batch <link of a YouTube channel or playlist> [--words map,carte] [--max 20] [--text-only] [--series \"<series>\"] [--pause 10]
      The videos of a channel, in passes: twenty at most at a time, ten seconds between two. What is already there is not redone:
      running the same command again resumes where the batch stopped. --max 0 counts without taking anything. --words keeps only the titles
      that carry one of these words. --text-only: the sheets and the texts only; the same batch without --text-only brings the videos.
      A failed video is noted and the batch goes on. If the platform blocks, the batch stops: come back later, do not insist.
  reference describe <reference/image.jpg> [--subject \"…\"] [--composition \"…\"] [--style \"…\"] [--art \"…\"]
        [--categories style,composition,art-digital] [--use storyboard,parallaxe,texte-video] [--link https://…] [--reviewed]
      Writes or retouches the text of an image; with nothing given, returns it as it is (with --json).
      A reviewed text is not changed by accident: --reviewed must be given again.
  reference group \"<title>\" [--images reference/image.jpg,…] [--category style] [--use parallaxe] [--text \"…\"] [--replace]
      Creates or completes a group: images and a text that go together (without an image, it is a theme).
      --replace: the images given become the exact list of the group.
  reference search [words…] [--category style|composition|art-digital] [--use storyboard|parallaxe|texte-video] [--source video|pinterest|…]
      One line per image or group found. Every word counts; capitals and accents do not.
  reference groups
      One line per group.
  reference remove [reference/image.jpg] [--group <name>]
      Removes an image from its reference, its texts and the groups; the original stays on this PC.
      --group removes a group; its images stay.
  reference link <name> --pinterest https://www.pinterest.com/<account>/<board>/
      Links a Pinterest board to the reference: only its pins not taken yet will enter. The board must be public.
  reference sync [name…]
      Takes the new images of the linked boards (gallery-dl reads the board); one line per reference. Without a name: every linked board.
      A pin taken does not come back, even if its image is removed. If Pinterest refuses, do not insist: come back later.
  reference board \"<title>\" [--elements \"The lighthouse=Sablons lighthouse,The boats\"] [--remove \"Element\"] [--element \"The boats\" --images coque.jpg,jetee.jpg]
        [--styles un-trait-epais,RS-P07] [--origin SC-P03]
      Creates or completes a board: the elements of a video (a place, a building, an object), each with its photos.
      \"Element=words\" gives the search words of the element. --element and --images put images of the board into an element.
      A removed element leaves its images in the board. \"show <board>\" shows its elements.
      --styles: the references whose style the board reproduces; \"show <board> --json\" returns them with their words and their images.
      --origin: the project code in the tool it comes from; the board is then found by it (reference show SC-P03).
  reference commons <board> --element \"The lighthouse\" [--words \"red lantern\"]
      Searches free photos on Wikimedia Commons; one line per photo: number, title, author, licence, size. Nothing is downloaded.
  reference take <board> --element \"The lighthouse\" --photos 123,456
      Puts these Commons photos into the element, with their author, their licence and their original page. Twenty at most at a time.
  reference credits <board>
      The text of the credits to put under the video: one line per Commons photo.
  reference extract <name> --element \"The worker with the pickaxe\" --start 134 --end 136.5 [--crop x,y,width,height] [--kind boucle|rotation|deplacement|effet] [--threshold 14] [--replace]
      Keeps an animated passage of the video as a model, twenty seconds at most (ffmpeg): clip.mkv, one drawing per pose, the rate and the direction measured.
      rotation, deplacement: a single drawing. --threshold (0 to 255): lower gives more poses, higher gives fewer.
      Everything stays on this PC, next to the video. --replace redoes a clip of the same name; the old one stays if the new one fails.
  reference tune <name> --clip <clip> [--poses 1,3] [--rate 4] [--direction allerRetour|rond] [--kind …] [--note \"…\"] [--element \"…\"]
      Tunes a clip: the poses kept, the number of drawings per second, the direction of the loop, its note, its displayed name.
  reference clips <name> [--clip <clip>] [--remove <clip>]
      One line per clip: name, kind, summary, folder. With --clip: the requests ready to paste into Studio Image,
      Studio Motion and rotoscoping. --remove: the folder of the clip goes, the video stays.
  reference status
      What is installed on this PC and what is missing, with the gesture to install it.
  reference calls [--since 1764370800]
      The Code mode dashboard: the figures (calls, AIs, tools served, items taken, files added, proposals, refusals),
      then one line per call, the last one first, fifty at most. With --json: who came, and the calls per reference.
      --since: only the calls since that moment, in seconds since 1970.
  reference roles
      What it takes to plug another tool in: what each role opens, the tools of the suite with the role that usually suits them,
      and the line to give to the tool. The program finds its library by itself, wherever it is launched from.

  reference open
      Opens the window of the app, the program \"references-style\" that sits next to this one. One window only: if it is
      already open, it comes back to the front. The tool opens no port and runs no server.
      Under Windows, the window registers the app address \"references-style:\" for your account only: it is through it
      that the launcher of the suite opens the tool. To remove it: reg delete HKCU\\Software\\Classes\\references-style /f
      Nothing is taken from what follows \"open\": a web page can send this address.

  For an AI that writes a small program:
  --json, on every command: the answer in JSON, always of the same shape.
  reference schema [command]
      What each command takes and what it returns, as JSON Schema.
  reference mcp [--ai …] [--for SM] [--role parallax] [--reason \"…\"]
      The MCP server, for an app without a terminal. Two tools: search, call.
      Everything is commanded through it as through the command: it is the role given to the tool that opens or closes.

  Code mode: who calls, and with which role. The same options in every tool of the suite.
  reference [--ai claude-code] [--for SM] [--role parallax] [--reason \"…\"] <command> …
      The AI that calls, the tool it works for (its code: SM, SV…), its role, and why in one sentence.
      Before or after the name of the command, or through the variables SUITE_AI, SUITE_FOR, SUITE_ROLE, SUITE_REASON;
      the option wins over the variable. --for always names the tool served; the use of an image or a group is said --use.
      Roles: read, parallax, animation, map, images (they read); assistant (reads, proposes, adds); pilot (everything).
      When no role is given, it is assistant. Saying nothing about yourself, it is you in your terminal: nothing is closed, nothing is noted.
      Saying that a text is reviewed (--reviewed) stays your gesture: no role opens it.
      Each reference has a code, given once (RS-P01): it is given in place of its name, and RS-P01/000m04s.jpg points to one of its images.
      \"reference list --json\" gives the codes. They are kept next to the journal, in projets.json.
      Each call of an AI or of another tool is noted in appels.jsonl, in the videos folder (or that of REFERENCES_JOURNAL):
      who, for which tool, which command, how many things taken. Never a title, a text or a path.

The screens of the page not redone yet are in: node outil/reference.mjs ui",
"Références de style, en Rust : les commandes déjà passées de l'outil Node.
Les mots à taper sont en anglais. Les anciens mots français passent encore, en silence : ils ne sont plus montrés.
Les réponses sont en anglais : ajoute --fr, où tu veux sur la ligne, pour le français.

  reference list [--in \"Catégorie[/Dossier]\" | --unsorted]
      Une ligne par référence : nom, titre, auteur, lien, série.
  reference sort <nom…> [--series \"<série>\"] --in \"Catégorie[/Dossier]\"
      Range des références, ou toute une série. La catégorie et le dossier sont créés au besoin.
      --in \"\" les remet à ranger. Aucun fichier ne bouge : la catégorie s'écrit dans la fiche.
  reference categories
      Les catégories, leurs dossiers, leur nombre de références, leur miniature, et ce qui reste à ranger.
  reference category \"Catégorie[/Dossier]\" [--title \"<titre>\"] [--thumbnail <reference/image.jpg>] [--remove]
      Crée une catégorie ou un dossier, change son titre ou sa miniature, le retire s'il est vide.
  reference images [--in \"Catégorie[/Dossier]\"] [--source pinterest|video|moi|midjourney|web|fichier]
      Les images par provenance : Pinterest, autres vidéos, mon parcours. Avec --source : leurs noms, un par ligne.
  reference provenance <collection | reference/image.jpg …> --source pinterest|midjourney|web|fichier|moi
      Dit d'où vient une collection, ou une photo ajoutée à une vidéo. « moi » : tes propres photos.
  reference show <nom> [--title \"<nouveau titre>\"] [--why \"<ce que tu aimes dans ce style>\"] [--images 000m04s.jpg,002m14s.jpg]
      La fiche d'une référence : ses images gardées, ses photos ajoutées, les images découpées sur ce PC, où lire son texte.
      --title la renomme : son dossier suit, dans le dépôt et sur le PC, avec les groupes et les miniatures qui citent ses images.
      --images : ses images gardées deviennent exactement celles-ci (dix au plus), prises parmi les images découpées sur ce PC.
  reference rename <code> --title \"<nouveau titre>\"
      Renomme un projet, planche ou référence, par son code (RS-P12) : seul son titre change, jamais son code. Même forme dans tous les outils de la suite.
  reference rate <nom> [--score 1-5] [--why \"<ce qu'on peut en apprendre>\"] [--reviewed]
      La note d'intérêt d'une référence, de 1 (pour plus tard) à 5 (à travailler d'abord) ; avec son nom seul, la dit.
      Une note écrite par une IA reste « à relire » ; une note relue ne se change pas par mégarde : il faut redonner --reviewed.
  reference cut <nom> [--threshold 0.3]
      Redécoupe la vidéo en images sur ce PC (ffmpeg) et en garde dix au plus, réparties, dans le dépôt.
      Un seuil plus bas donne plus d'images, plus haut en donne moins.
  reference capture <nom> --second 134.5
      Ajoute aux images découpées celle de cette seconde. Elle attend sur ce PC : « show --images » la garde.
  reference transcribe <nom>
      Refait le texte de la vidéo (transcript.md) : ses sous-titres, sinon son audio transcrit par Whisper (dans ffmpeg).
  reference add <lien> [--name <nom>] [--why \"<ce que tu aimes dans ce style>\"] [--series \"<série>\"] [--text-only]
      Un lien YouTube ou Instagram devient une référence : la vidéo vient sur ce PC (yt-dlp) ; sa fiche, son texte
      et dix images au plus vont dans le dépôt. --text-only : la fiche et le texte seulement ; le même lien sans --text-only fait venir la vidéo.
  reference import [fichiers, dossiers ou adresses https://…] --name \"Jamie Jones\" [--source pinterest|midjourney|web|fichier|moi] [--author \"…\"] [--element \"Les barques\"]
      Des images de ce PC entrent dans une collection, créée au besoin, ou dans la fiche d'une vidéo si c'est son nom :
      une copie légère dans le dépôt, l'original sur ce PC. Sans chemin : les images du dossier « _a-trier », qui le quittent.
      L'adresse d'une image choisie sur le web : elle est téléchargée (30 Mo au plus) et l'adresse devient son lien d'origine.
      Avec le nom d'une planche et --element, les images se rangent dans cet élément.
  reference batch <lien d'une chaîne ou d'une liste de lecture YouTube> [--words map,carte] [--max 20] [--text-only] [--series \"<série>\"] [--pause 10]
      Les vidéos d'une chaîne, par passages : vingt au plus à la fois, dix secondes entre deux. Ce qui est déjà là n'est pas refait :
      relancer la même commande reprend où le lot s'est arrêté. --max 0 compte sans rien prendre. --words ne garde que les titres
      qui portent un de ces mots. --text-only : les fiches et les textes seulement ; le même lot sans --text-only fait venir les vidéos.
      Une vidéo en panne est notée et le lot continue. Si la plateforme bloque, le lot s'arrête : on revient plus tard, on n'insiste pas.
  reference describe <reference/image.jpg> [--subject \"…\"] [--composition \"…\"] [--style \"…\"] [--art \"…\"]
        [--categories style,composition,art-digital] [--use storyboard,parallaxe,texte-video] [--link https://…] [--reviewed]
      Écrit ou retouche le texte d'une image ; sans rien donner, le rend tel qu'il est (avec --json).
      Un texte relu ne se change pas par mégarde : il faut redonner --reviewed.
  reference group \"<titre>\" [--images reference/image.jpg,…] [--category style] [--use parallaxe] [--text \"…\"] [--replace]
      Crée ou complète un groupe : des images et un texte qui vont ensemble (sans image, c'est un thème).
      --replace : les images données deviennent la liste exacte du groupe.
  reference search [mots…] [--category style|composition|art-digital] [--use storyboard|parallaxe|texte-video] [--source video|pinterest|…]
      Une ligne par image ou par groupe trouvé. Tous les mots comptent ; les majuscules et les accents, non.
  reference groups
      Une ligne par groupe.
  reference remove [reference/image.jpg] [--group <nom>]
      Retire une image de sa référence, de ses textes et des groupes ; l'original reste sur ce PC.
      --group retire un groupe ; ses images restent.
  reference link <nom> --pinterest https://www.pinterest.com/<compte>/<tableau>/
      Lie un tableau Pinterest à la référence : seules ses épingles pas encore prises y entreront. Le tableau doit être public.
  reference sync [nom…]
      Prend les nouvelles images des tableaux liés (gallery-dl lit le tableau) ; une ligne par référence. Sans nom : tous les tableaux liés.
      Une épingle prise ne revient pas, même si son image est retirée. Si Pinterest refuse, on n'insiste pas : on revient plus tard.
  reference board \"<titre>\" [--elements \"Le phare=phare des Sablons,Les barques\"] [--remove \"Élément\"] [--element \"Les barques\" --images coque.jpg,jetee.jpg]
        [--styles un-trait-epais,RS-P07] [--origin SC-P03]
      Crée ou complète une planche : les éléments d'une vidéo (un lieu, un bâtiment, un objet), chacun avec ses photos.
      « Élément=mots » donne les mots cherchés de l'élément. --element et --images rangent des images de la planche dans un élément.
      Un élément retiré laisse ses images dans la planche. « show <planche> » montre ses éléments.
      --styles : les références dont la planche reproduit le style ; « show <planche> --json » les rend avec leurs mots et leurs images.
      --origin : le code du projet chez l'outil d'où il vient ; la planche se trouve ensuite par lui (reference show SC-P03).
  reference commons <planche> --element \"Le phare\" [--words \"lanterne rouge\"]
      Cherche des photos libres sur Wikimedia Commons ; une ligne par photo : numéro, titre, auteur, licence, taille. Rien n'est téléchargé.
  reference take <planche> --element \"Le phare\" --photos 123,456
      Range ces photos de Commons dans l'élément, avec leur auteur, leur licence et leur page d'origine. Vingt au plus à la fois.
  reference credits <planche>
      Le texte des crédits à mettre sous la vidéo : une ligne par photo de Commons.
  reference extract <nom> --element \"L'ouvrier à la pioche\" --start 134 --end 136.5 [--crop x,y,largeur,hauteur] [--kind boucle|rotation|deplacement|effet] [--threshold 14] [--replace]
      Garde un passage animé de la vidéo comme modèle, vingt secondes au plus (ffmpeg) : clip.mkv, un dessin par pose, la cadence et le sens mesurés.
      rotation, deplacement : un seul dessin. --threshold (0 à 255) : plus bas donne plus de poses, plus haut en donne moins.
      Tout reste sur ce PC, à côté de la vidéo. --replace refait un extrait du même nom ; l'ancien reste si le nouveau rate.
  reference tune <nom> --clip <extrait> [--poses 1,3] [--rate 4] [--direction allerRetour|rond] [--kind …] [--note \"…\"] [--element \"…\"]
      Règle un extrait : les poses gardées, le nombre de dessins par seconde, le sens de la boucle, sa note, son nom affiché.
  reference clips <nom> [--clip <extrait>] [--remove <extrait>]
      Une ligne par extrait : nom, genre, résumé, dossier. Avec --clip : les demandes prêtes à coller dans Studio Image,
      Studio Motion et la rotoscopie. --remove : le dossier de l'extrait part, la vidéo reste.
  reference status
      Ce qui est installé sur ce PC et ce qui manque, avec le geste pour l'installer.
  reference calls [--since 1764370800]
      Le tableau de bord du Code mode : les chiffres (appels, IA, outils servis, éléments pris, fichiers déposés, propositions, refus),
      puis une ligne par appel, le dernier d'abord, cinquante au plus. Avec --json : qui est venu, et les appels par référence.
      --since : seulement les appels depuis cet instant, en secondes depuis 1970.
  reference roles
      De quoi brancher un autre outil : ce que chaque rôle ouvre, les outils de la suite avec le rôle qui leur va d'habitude,
      et la ligne à donner à l'outil. Le programme trouve sa bibliothèque tout seul, d'où qu'on le lance.

  reference open
      Ouvre la fenêtre de l'appli, le programme « references-style » posé à côté de celui-ci. Une seule fenêtre : si elle est
      déjà ouverte, elle revient devant. L'outil n'ouvre aucun port et ne lance aucun serveur.
      Sous Windows, la fenêtre inscrit l'adresse d'appli « references-style: » pour ton compte seulement : c'est par elle
      que le lanceur de la suite ouvre l'outil. Pour la retirer : reg delete HKCU\\Software\\Classes\\references-style /f
      Rien n'est pris de ce qui suit « open » : une page web peut envoyer cette adresse.

  Pour une IA qui écrit un petit programme :
  --json, sur chaque commande : la réponse en JSON, toujours de la même forme.
  reference schema [commande]
      Ce que chaque commande attend et ce qu'elle rend, en JSON Schema.
  reference mcp [--ai …] [--for SM] [--role parallax] [--reason \"…\"]
      Le serveur MCP, pour une appli sans terminal. Deux outils : search, call.
      Tout se commande par lui comme par la commande : c'est le rôle donné à l'outil qui ouvre ou ferme.

  Code mode : qui appelle, et par quel rôle. Les mêmes options dans tous les outils de la suite.
  reference [--ai claude-code] [--for SM] [--role parallax] [--reason \"…\"] <commande> …
      L'IA qui appelle, l'outil pour lequel elle travaille (son code : SM, SV…), son rôle, et pourquoi en une phrase.
      Avant ou après le nom de la commande, ou par les variables SUITE_AI, SUITE_FOR, SUITE_ROLE, SUITE_REASON ;
      l'option gagne sur la variable. --for dit toujours l'outil servi ; l'usage d'une image ou d'un groupe se dit --use.
      Rôles : read, parallax, animation, map, images (lisent) ; assistant (lit, propose, dépose) ; pilot (tout).
      Sans rôle dit, c'est assistant. Sans rien dire de soi, c'est toi dans ton terminal : rien n'est fermé, rien n'est noté.
      Dire qu'un texte est relu (--reviewed) reste ton geste : aucun rôle ne l'ouvre.
      Chaque référence a un code, donné une fois (RS-P01) : il se donne à la place de son nom, et RS-P01/000m04s.jpg désigne une de ses images.
      « reference list --json » donne les codes. Ils sont gardés à côté du journal, dans projets.json.
      Chaque appel d'une IA ou d'un autre outil est noté dans appels.jsonl, dans le dossier des vidéos (ou celui de REFERENCES_JOURNAL) :
      qui, pour quel outil, quelle commande, combien de choses prises. Jamais un titre, un texte ni un chemin.

Les écrans de la page pas encore refaits sont dans : node outil/reference.mjs ui")
}

/// Traduit la ligne de commande en arguments : les mots sans tiret vont dans l'argument des cibles,
/// « --cle valeur » et « --cle=valeur » dans le leur, un drapeau vaut vrai. Rend aussi si la réponse est voulue en JSON.
/// Une option se dit en anglais ; l'ancien mot passe encore. Ce qu'on en dit en cas d'erreur, on le dit en anglais.
fn lire(c: &Commande, args: &[String]) -> Rendu<(Value, bool)> {
    let nom = officiel(VERBES, c.nom);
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
        let cle = ancien(OPTIONS, &option.replace('-', "_")).to_string();
        if !options.iter().any(|o| **o == cle) {
            let permises: Vec<String> = options.iter().map(|o| format!("--{}", officiel(OPTIONS, o).replace('_', "-"))).collect();
            return Err(Souci::new(dire!("Unknown option for “{nom}”: --{option}", "Option inconnue pour « {nom} » : --{option}"), dire!("Options of “{nom}”: {}.", "Options de « {nom} » : {}.", permises.join(", "))));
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
                None => return Err(Souci::new(dire!("The value of --{option} is missing.", "Il manque la valeur de --{option}."), "")),
            }
        };
        arguments.insert(cle, valeur);
    }
    match c.cibles {
        Some((cle, true)) => { arguments.insert(cle.into(), json!(cibles)); }
        Some((cle, false)) if cibles.len() == 1 => { arguments.insert(cle.into(), json!(cibles[0])); }
        Some((_, false)) if cibles.len() > 1 => return Err(Souci::new(dire!("“{nom}” takes a single name.", "« {nom} » prend un seul nom."), mot!("Put it in quotes if it has several words.", "Mets-le entre guillemets s'il a plusieurs mots."))),
        None if !cibles.is_empty() => return Err(Souci::new(dire!("“{nom}” takes no name: {}", "« {nom} » ne prend pas de nom : {}", cibles[0]), "")),
        _ => {}
    }
    Ok((Value::Object(arguments), en_json))
}

/// Retire de la ligne ce que l'appelant dit de lui, dans l'ordre que le cœur attend : --ai, --for, --role, --reason, les mêmes
/// dans toute la suite, où qu'ils soient sur la ligne. Les anciens mots (--ia, --pour, --raison) passent encore : avant le nom de
/// la commande ils sont toujours les siens ; après aussi, sauf celui que la commande a déjà pour elle (--pour, l'usage, dans
/// describe, group et search). Dits ensemble, le mot anglais gagne.
fn se_presenter(args: &[String]) -> Rendu<([Option<String>; 4], Vec<String>)> {
    // Ce qui est dit par l'ancien mot, puis par le mot anglais.
    let mut dit: [[Option<String>; 4]; 2] = Default::default();
    let mut reste = Vec::new();
    // Les options de la commande, une fois son nom passé.
    let mut propres: Option<Vec<String>> = None;
    let mut suite = args.iter();
    while let Some(arg) = suite.next() {
        let option = arg.strip_prefix("--").map(|o| o.split_once('=').map_or((o, None), |(o, v)| (o, Some(v))));
        let rang = option.and_then(|(o, _)| {
            let rang = PRESENTATION.iter().position(|(ancien, anglais)| o == *ancien || o == *anglais)?;
            let anglais = o == PRESENTATION[rang].1;
            // Ce que la commande a déjà pour elle porte son ancien nom : un mot anglais n'est donc jamais le sien.
            let a_la_commande = propres.as_ref().is_some_and(|propres| propres.iter().any(|propre| propre == o));
            (!a_la_commande).then_some((rang, anglais))
        });
        match (rang, option) {
            (Some((rang, anglais)), Some((o, collee))) => {
                dit[usize::from(anglais)][rang] = Some(collee.map(String::from).or_else(|| suite.next().cloned()).ok_or_else(|| Souci::new(dire!("The value of --{o} is missing.", "Il manque la valeur de --{o}."), ""))?);
            }
            _ => {
                if propres.is_none() && option.is_none() {
                    propres = Some(commande(arg).ok().and_then(|c| c.entree["properties"].as_object().map(|p| p.keys().cloned().collect())).unwrap_or_default());
                }
                reste.push(arg.clone());
            }
        }
    }
    let [mut anciens, mut anglais] = dit;
    Ok((std::array::from_fn(|rang| anglais[rang].take().or_else(|| anciens[rang].take())), reste))
}

/// « 0 référence » en français, « 0 references » en anglais.
fn pluriel(n: u64, mot: impl AsRef<str>) -> String {
    let seul = if coeur::langue::francais() { n <= 1 } else { n == 1 };
    format!("{n} {}{}", mot.as_ref(), if seul { "" } else { "s" })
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
                Some(ou) => dire!("{} sorted into {ou}", "{} rangée{s} dans {ou}", pluriel(n, dire!("reference", "référence"))),
                None => dire!("{} put back to unsorted", "{} remise{s} à ranger", pluriel(n, dire!("reference", "référence"))),
            });
            lignes
        }
        "categories" => {
            let ligne = |chemin: String, c: &Value| format!("{chemin}\t{}\t{}", pluriel(nombre(&c["nombre"]), dire!("reference", "référence")), texte(&c["miniature"]));
            let mut lignes = Vec::new();
            for c in liste(&r["categories"]) {
                lignes.push(ligne(texte(&c["titre"]), &c));
                lignes.extend(liste(&c["dossiers"]).iter().map(|d| ligne(format!("{}/{}", texte(&c["titre"]), texte(&d["titre"])), d)));
            }
            lignes.push(dire!("Unsorted\t{}", "À ranger\t{}", pluriel(nombre(&r["a_ranger"]), dire!("reference", "référence"))));
            lignes
        }
        "categorie" => vec![texte(&r["phrase"])],
        "images" => liste(&r["rangs"]).iter().flat_map(|rang| match rang.get("images") {
            Some(images) => liste(images).iter().map(texte).collect(),
            None => vec![format!("{}\t{}", texte(&rang["titre"]), pluriel(nombre(&rang["nombre"]), "image"))],
        }).collect(),
        "provenance" => {
            let n = nombre(&r["nombre"]);
            let (images, nt, rang) = (pluriel(n, "image"), if n > 1 { "nt" } else { "" }, texte(&r["rang"]));
            vec![dire!("{images} moved to “{rang}”", "{images} passe{nt} dans « {rang} »")]
        }
        "noter" => vec![match r["interet"]["note"].as_i64() {
            Some(note) => dire!("{} : {note}/5 ({})", "{} : {note}/5 ({})", texte(&r["nom"]), if r["interet"]["relu"] == true { mot!("reviewed", "relue") } else { mot!("to review", "à relire") }),
            None => dire!("{} : no score", "{} : pas de note", texte(&r["nom"])),
        }],
        "renommer" => vec![dire!("{} is now “{}” (it was “{}”)", "{} s'appelle maintenant « {} » (avant : « {} »)", texte(&r["code"]), texte(&r["titre"]), texte(&r["avant"]))],
        "fiche" => {
            let collection = r["plateforme"] == "images";
            let (duree, n) = (nombre(&r["duree"]), |cle: &str| liste(&r[cle]).len());
            let identite = [texte(&r["auteur"]), if collection { dire!("image collection", "collection d'images") } else { texte(&r["plateforme"]) },
                if duree > 0 { format!("{} min {:02} s", duree / 60, duree % 60) } else { String::new() }, texte(&r["url"])];
            let mut comptes = vec![dire!("Images kept: {}", "Images gardées : {}", n("images"))];
            if !collection {
                comptes.push(dire!("photos added: {}", "photos ajoutées : {}", n("photos")));
                comptes.push(dire!("images cut on this PC: {}", "images découpées sur ce PC : {}", n("plans")));
            }
            let mut lignes = vec![
                format!("{} ({})", texte(&r["titre"]), texte(&r["nom"])),
                identite.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · "),
                match (texte(&r["categorie"]), texte(&r["dossier"])) {
                    (c, _) if c.is_empty() => dire!("Unsorted", "À ranger"),
                    (c, d) if d.is_empty() => dire!("Sorted into {c}", "Rangée dans {c}"),
                    (c, d) => dire!("Sorted into {c}/{d}", "Rangée dans {c}/{d}"),
                },
                comptes.join(" · "),
                dire!("Image folder: {}", "Dossier des images : {}", texte(&r["dossier_images"])),
                dire!("Text: {}", "Texte : {}", if r["texte"] == true { texte(&r["transcript"]) } else { dire!("not yet", "pas encore") }),
                dire!("Style sheet: {}", "Fiche de style : {}", if texte(&r["style"]).is_empty() { dire!("not written yet", "pas encore écrite") } else { format!("references/{}/style.md", texte(&r["nom"])) }),
            ];
            if !collection {
                lignes.push(dire!("Video on this PC: {}", "Vidéo sur ce PC : {}", if r["video"] == true { dire!("yes", "oui") } else { dire!("no", "non") }));
            }
            if let Some(tableau) = r["pinterest"]["tableau"].as_str() {
                lignes.push(dire!("Pinterest board: {tableau} (pins taken: {})", "Tableau Pinterest : {tableau} (épingles prises : {})", nombre(&r["pinterest"]["prises"])));
            }
            if let Some(elements) = r["elements"].as_array() {
                let dits: Vec<String> = elements.iter().map(|e| format!("{} ({})", texte(&e["nom"]), pluriel(liste(&e["images"]).len() as u64, "image"))).collect();
                lignes.push(dire!("Elements: {}", "Éléments : {}", if dits.is_empty() { dire!("none yet", "aucun pour le moment") } else { dits.join(", ") }));
            }
            if !liste(&r["styles"]).is_empty() {
                lignes.push(dire!("Styles to reproduce: {}", "Styles à reproduire : {}", liste(&r["styles"]).iter().map(|s| texte(&s["titre"])).collect::<Vec<_>>().join(", ")));
            }
            if !texte(&r["origine"]).is_empty() {
                lignes.push(dire!("Origin project: {}", "Projet d'origine : {}", texte(&r["origine"])));
            }
            if !texte(&r["pourquoi"]).is_empty() {
                lignes.push(dire!("Why: {}", "Pourquoi : {}", texte(&r["pourquoi"])));
            }
            lignes
        }
        "decouper" => {
            let (decoupees, gardees) = (nombre(&r["decoupees"]), liste(&r["images"]).len() as u64);
            let s = |n: u64| if n > 1 { "s" } else { "" };
            // Les accords du français n'ont pas de jumeau anglais : chaque langue prend ce qu'il lui faut, par son nom.
            let (images, sd, sg) = (pluriel(decoupees, "image"), s(decoupees), s(gardees));
            vec![dire!("{images} cut, {gardees} kept in the repository", "{decoupees} image{sd} découpée{sd}, {gardees} gardée{sg} dans le dépôt")]
        }
        "capturer" => vec![dire!("Image captured: {}", "Image capturée : {}", texte(&r["image"]))],
        "transcrire" => vec![dire!("Transcript written ({}): {}", "Transcript écrit ({}) : {}", pluriel(nombre(&r["lignes"]), dire!("line", "ligne")), texte(&r["transcript"]))],
        "ajouter" => {
            let (nom, decoupees, gardees) = (texte(&r["nom"]), nombre(&r["decoupees"]), liste(&r["images"]).len() as u64);
            let (sg, sd) = (if gardees > 1 { "s" } else { "" }, if decoupees > 1 { "s" } else { "" });
            vec![
                dire!("Reference ready: {nom}", "Référence prête : {nom}"),
                match r["lignes"].as_u64() {
                    None => dire!("Transcript kept", "Transcript gardé"),
                    Some(0) => dire!("Transcript: no line, references/{nom}/transcript.md says why", "Transcript : aucune ligne, references/{nom}/transcript.md dit pourquoi"),
                    Some(n) => dire!("Transcript: {}", "Transcript : {}", pluriel(n, dire!("line", "ligne"))),
                },
                if r["video"] == true {
                    dire!("Images: {gardees} kept out of {decoupees} cut", "Images : {gardees} gardée{sg} sur {decoupees} découpée{sd}")
                } else {
                    dire!("Texts only: the video is not on this PC", "Textes seulement : la vidéo n'est pas sur ce PC")
                },
            ]
        }
        "importer" => {
            let images: Vec<String> = liste(&r["images"]).iter().map(texte).collect();
            let n = images.len() as u64;
            let (nom, combien, s, lesquelles) = (texte(&r["nom"]), pluriel(n, "image"), if n > 1 { "s" } else { "" }, images.join(", "));
            let mut lignes = vec![dire!("{nom}: {combien} added ({lesquelles})", "{nom} : {combien} ajoutée{s} ({lesquelles})")];
            lignes.extend(liste(&r["refusees"]).iter().map(|x| dire!("refused: {} ({})", "refusée : {} ({})", texte(&x["fichier"]), texte(&x["raison"]))));
            lignes
        }
        "lot" => {
            let (trouvees, ajoutees, restent) = (nombre(&r["trouvees"]), liste(&r["ajoutees"]).len() as u64, nombre(&r["restent"]));
            let s = |n: u64| if n > 1 { "s" } else { "" };
            let (videos, st, sa, deja, nt) = (pluriel(trouvees, "video"), s(trouvees), s(ajoutees), nombre(&r["deja"]), if restent > 1 { "nt" } else { "" });
            let suite = if restent > 0 { dire!(": run the same command again.", " : relance la même commande.") } else { ".".into() };
            let mut lignes = vec![dire!("{videos} found, {ajoutees} added, {deja} already there, {restent} left to take{suite}",
                "{trouvees} vidéo{st} trouvée{st}, {ajoutees} ajoutée{sa}, {deja} déjà là, {restent} reste{nt} à prendre{suite}")];
            lignes.extend(liste(&r["erreurs"]).iter().map(|e| dire!("Failed: {} ({})", "En panne : {} ({})", texte(&e["titre"]), texte(&e["raison"]))));
            if let Some(arret) = r["arret"].as_str() {
                lignes.push(dire!("Stop: {arret}", "Arrêt : {arret}"));
            }
            lignes
        }
        "decrire" => vec![dire!("Text written: {}", "Texte écrit : {}", texte(&r["image"]))],
        "grouper" => vec![dire!("{}: {}", "{} : {}", texte(&r["nom"]), pluriel(liste(&r["images"]).len() as u64, "image"))],
        "groupes" | "chercher" => {
            let mut lignes: Vec<String> = liste(&r["images"]).iter().map(|i| format!("image\t{}\t{}", texte(&i["id"]), texte(&i["sujet"]))).collect();
            lignes.extend(liste(&r["groupes"]).iter().map(|g| dire!("group\t{}\t{}\t{}", "groupe\t{}\t{}\t{}", texte(&g["nom"]), texte(&g["titre"]), pluriel(liste(&g["images"]).len() as u64, "image"))));
            if lignes.is_empty() { vec![dire!("Nothing found.", "Rien trouvé.")] } else { lignes }
        }
        "retirer" => [(dire!("Image removed", "Image retirée"), &r["image"]), (dire!("Group removed", "Groupe retiré"), &r["groupe"])].iter()
            .filter_map(|(quoi, nom)| nom.as_str().map(|nom| dire!("{quoi}: {nom}", "{quoi} : {nom}"))).collect(),
        "lier" => vec![dire!("Pinterest board linked to {}: {}", "Tableau Pinterest lié à {} : {}", texte(&r["nom"]), texte(&r["tableau"]))],
        "synchroniser" => {
            let s = |n: u64| if n > 1 { "s" } else { "" };
            let lignes: Vec<String> = liste(&r["tableaux"]).iter().map(|t| {
                let (nouvelles, deja, refusees, ignorees) = (liste(&t["nouvelles"]).len() as u64, nombre(&t["deja"]), liste(&t["refusees"]), nombre(&t["ignorees"]));
                let (nom, neuves, sn, sd) = (texte(&t["nom"]), pluriel(nouvelles, "new image"), s(nouvelles), s(deja));
                let mut ligne = dire!("{nom}: {neuves}, {deja} already taken", "{nom} : {nouvelles} nouvelle{sn} image{sn}, {deja} déjà prise{sd}");
                if !refusees.is_empty() {
                    // Chaque raison une fois, dans l'ordre où elles arrivent.
                    let mut raisons: Vec<String> = Vec::new();
                    for raison in refusees.iter().map(|x| texte(&x["raison"])) {
                        if !raisons.contains(&raison) {
                            raisons.push(raison);
                        }
                    }
                    let (n, sr) = (refusees.len(), s(refusees.len() as u64));
                    ligne += &dire!(", {n} refused ({})", ", {n} refusée{sr} ({})", raisons.join(dire!("; ", " ; ").as_str()));
                }
                if ignorees > 0 {
                    let si = s(ignorees);
                    ligne += &dire!(", {ignorees} ignored (not images)", ", {ignorees} ignorée{si} (pas des images)");
                }
                ligne
            }).collect();
            if lignes.is_empty() {
                vec![dire!("No Pinterest board is linked: “reference link <name> --pinterest https://www.pinterest.com/<account>/<board>/” links one.",
                    "Aucun tableau Pinterest n'est lié : « reference link <nom> --pinterest https://www.pinterest.com/<compte>/<tableau>/ » en lie un.")]
            } else {
                lignes
            }
        }
        "planche" => {
            let noms: Vec<String> = liste(&r["elements"]).iter().map(|e| texte(&e["nom"])).collect();
            let styles: Vec<String> = liste(&r["styles"]).iter().map(texte).collect();
            let mut dit = dire!("{}: {}{}", "{} : {}{}", texte(&r["nom"]), pluriel(noms.len() as u64, dire!("element", "élément")), if noms.is_empty() { String::new() } else { format!(" ({})", noms.join(", ")) });
            if !styles.is_empty() {
                dit += &format!(" · {} ({})", pluriel(styles.len() as u64, "style"), styles.join(", "));
            }
            if !texte(&r["origine"]).is_empty() {
                dit += &dire!(" · origin project {}", " · projet d'origine {}", texte(&r["origine"]));
            }
            vec![dit]
        }
        "commons" => {
            let lignes: Vec<String> = liste(&r["photos"]).iter().map(|p| {
                let mut ligne = [texte(&p["id"]), texte(&p["titre"]), texte(&p["auteur"]), texte(&p["licence"]), format!("{}x{}", nombre(&p["largeur"]), nombre(&p["hauteur"]))].join("\t");
                if p["deja"] == true {
                    ligne += &dire!("\talready on the board", "\tdéjà dans la planche");
                }
                ligne
            }).collect();
            if lignes.is_empty() { vec![dire!("Nothing found.", "Rien trouvé.")] } else { lignes }
        }
        "prendre" => {
            let images: Vec<String> = liste(&r["images"]).iter().map(texte).collect();
            let (n, deja) = (images.len() as u64, nombre(&r["deja"]));
            let mut lignes = vec![dire!("{}, {}: {} added{}{}{}", "{}, {} : {} ajoutée{}{}{}", texte(&r["nom"]), texte(&r["element"]), pluriel(n, "photo"), if n > 1 && coeur::langue::francais() { "s" } else { "" },
                if images.is_empty() { String::new() } else { format!(" ({})", images.join(", ")) }, if deja > 0 { dire!(", {deja} already on the board", ", {deja} déjà dans la planche") } else { String::new() })];
            lignes.extend(liste(&r["refusees"]).iter().map(|x| dire!("refused: {} ({})", "refusée : {} ({})", texte(&x["photo"]), texte(&x["raison"]))));
            lignes
        }
        "credits" => vec![if nombre(&r["photos"]) == 0 { dire!("No Commons photo on this board: nothing to credit.", "Aucune photo de Commons dans cette planche : rien à créditer.") } else { texte(&r["texte"]) }],
        "appels" => {
            let n = |cle: &str| nombre(&r["chiffres"][cle]);
            let mut lignes = vec![[
                compte(n("appels"), "call"), dire!("{} AI", "{} IA", n("ia")), compte(n("outils"), "tool"), compte(n("pris"), "item taken"),
                compte(n("deposes"), "file added"), compte(n("propositions"), "proposal"), compte(n("refus"), "refusal"),
            ].join(" · ")];
            lignes.extend(liste(&r["fil"]).iter().map(|a| ["id", "quand", "ia", "pour", "projet", "commande", "pris", "resultat"].map(|cle| a[cle].as_str().unwrap_or("-")).join("\t")));
            lignes
        }
        "roles" => {
            let mut lignes = vec![dire!("When no role is given: {}", "Sans rôle dit : {}", texte(&r["sans_role"]))];
            lignes.extend(liste(&r["roles"]).iter().map(|role| format!("{}\t{}", texte(&role["nom"]), liste(&role["ouvre"]).iter().map(texte).collect::<Vec<_>>().join(", "))));
            lignes.extend(liste(&r["outils"]).iter().map(|o| [texte(&o["code"]), texte(&o["nom"]), texte(&o["role"])].join("\t")));
            lignes.push(dire!("To plug a tool in: \"{}\" mcp --role <role> --for <code>", "Pour brancher un outil : \"{}\" mcp --role <rôle> --for <code>", texte(&r["commande"])));
            lignes
        }
        "etat" => liste(&r["lignes"]).iter().map(|l| {
            let ok = l["ok"] == true;
            let etat = if ok { dire!("ok     ", "ok    ") } else { dire!("missing", "manque") };
            let detail = if ok { texte(&l["detail"]) } else { dire!("missing, {}", "manque, {}", texte(&l["geste"])) };
            dire!("{etat}  {}: {detail}", "{etat}  {} : {detail}", texte(&l["quoi"]))
        }).collect(),
        "extraire" => vec![dire!("Clip ready: {} ({})", "Extrait prêt : {} ({})", texte(&r["nom"]), texte(&r["detail"])), dire!("  folder: {}", "  dossier : {}", texte(&r["dossier"]))],
        "regler" => vec![dire!("{}: {}, order {}", "{} : {}, ordre {}", texte(&r["nom"]), texte(&r["detail"]), liste(&r["ordre"]).iter().map(Value::to_string).collect::<Vec<_>>().join(", "))],
        "extraits" => {
            let tous = liste(&r["extraits"]);
            match (demande["retirer"].as_str(), demande["extrait"].as_str()) {
                (Some(retire), _) => vec![dire!("Clip removed: {retire}", "Extrait retiré : {retire}")],
                // Un seul extrait : ses demandes pour les autres outils, prêtes à coller.
                (None, Some(_)) => tous.iter().map(|e| dire!("Studio Image:\n{}\n\nStudio Motion:\n{}\n\nRotoscoping, only if needed:\n{}", "Studio Image :\n{}\n\nStudio Motion :\n{}\n\nRotoscopie, seulement si besoin :\n{}",
                    texte(&e["demandes"]["image"]), texte(&e["demandes"]["motion"]), texte(&e["demandes"]["rotoscopie"]))).collect(),
                _ if tous.is_empty() => vec![dire!("No clip.", "Aucun extrait.")],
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
    // Ce que la commande a reçu : ses mots, tels qu'ils sont tapés (C287).
    let recu = args.join(" ").len() as u64;
    let (dit, args) = se_presenter(args)?;
    let nom = args.first().map(String::as_str).unwrap_or("");
    let qui = Appelant::nouveau(if nom == "mcp" { Porte::Mcp } else { Porte::Commande }, dit);
    if nom == "schema" {
        // Un appelant qui se présente ne voit que les commandes que son rôle ouvre.
        let choisies = match args.get(1) { Some(une) => vec![commande(une)?], None => commandes_ouvertes(&qui) };
        let commandes: Vec<Value> = choisies.iter().map(|c| annonce(c, true)).collect();
        let texte = en_json(&json!({ "commandes": commandes }));
        println!("{texte}");
        noter_l_aide(lieux, &qui, "schema", note(commandes.len() as u64, "command"), recu, texte.len() as u64 + 1);
        return Ok(true);
    }
    if nom == "mcp" {
        mcp::servir(lieux, qui, std::io::stdin().lock(), std::io::stdout().lock());
        return Ok(true);
    }
    if nom == "open" {
        // Ce que le lanceur ou un terminal lance pour montrer l'outil. Une page web peut envoyer l'adresse de l'appli : rien n'est
        // pris de la ligne de commande.
        return ouvrir_la_fenetre().map(|()| true);
    }
    // Le verbe se dit en anglais ; l'ancien mot passe encore. Tout autre mot, « help » compris, montre le mode d'emploi.
    let Some(c) = catalogue().into_iter().find(|c| c.nom == ancien(VERBES, nom)) else {
        println!("{}", mode_d_emploi());
        noter_l_aide(lieux, &qui, "aide", note(1, "user guide"), recu, mode_d_emploi().len() as u64 + 1);
        return Ok(true);
    };
    // Une ligne de commande mal écrite est une panne : elle est notée elle aussi.
    let (arguments, json) = lire(&c, &args[1..]).inspect_err(|souci| noter_la_panne(lieux, &qui, nom, recu, souci))?;
    // La réponse est dite avant d'être notée : le journal garde le poids de ce qui a été dit.
    let reponse = appeler_note(lieux, &qui, c.nom, &arguments, recu, |reponse| {
        let texte = if json { en_json(reponse) } else { dire(c.nom, &arguments, reponse).join("\n") };
        // Une commande qui n'a rien à dire ne dit rien, pas même une ligne vide.
        if texte.is_empty() {
            return 0;
        }
        println!("{texte}");
        texte.len() as u64 + 1
    })?;
    // Un lot que la plateforme arrête, ou un état où il manque de quoi ajouter une vidéo : la réponse est dite, la commande finit en échec.
    Ok(!reponse["arret"].is_string() && reponse["pret"] != false)
}

/// Ouvre la fenêtre de l'appli : le programme posé à côté de celui-ci (REFERENCES_FENETRE : un autre, pour les essais).
/// Elle sait n'en ouvrir qu'une : relancée, elle ramène devant celle qui est ouverte.
fn ouvrir_la_fenetre() -> Rendu<()> {
    let a_cote = || Some(std::env::current_exe().ok()?.with_file_name(format!("references-style{}", std::env::consts::EXE_SUFFIX)));
    let fenetre = std::env::var_os("REFERENCES_FENETRE").map(PathBuf::from).or_else(a_cote).unwrap_or_default();
    if !fenetre.is_file() {
        return Err(Souci::new(
            dire!("The window is not built: {}", "La fenêtre n'est pas construite : {}", fenetre.display()),
            mot!("At the root of the repository: npm run build in the web folder, then cargo build --release -p fenetre.", "À la racine du dépôt : npm run build dans le dossier web, puis cargo build --release -p fenetre."),
        ));
    }
    // Sous Windows, elle part comme d'un double-clic : elle n'hérite d'aucune poignée de ce programme.
    let mut lancement = if cfg!(windows) { par_l_explorateur(&fenetre.display().to_string()) } else { Command::new(&fenetre) };
    // Elle ne tient ni l'entrée ni la sortie de « open » : qui lit ce que « open » écrit n'attend pas la fermeture de la fenêtre.
    lancement.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ())
        .map_err(|e| Souci::new(dire!("The window did not open: {e}", "La fenêtre ne s'est pas ouverte : {e}"), ""))
}

/// Sous Windows, lance un programme comme le fait l'Explorateur (« Start-Process » de PowerShell).
/// Ce qui est lancé ainsi n'hérite d'aucune poignée de ce programme : « cmd /c start » transmettait sa sortie au programme lancé, et
/// qui lisait la sortie de « open » attendait alors sa fin (vu sur le PC le 30 novembre 2026).
// ponytail: PowerShell met une demi-seconde à démarrer ; le lanceur, lui, ouvre la fenêtre par son adresse d'appli, sans passer par ici.
fn par_l_explorateur(programme: &str) -> Command {
    // Une apostrophe dans un chemin ne ferme pas le texte : elle est doublée.
    let ligne = format!("Start-Process -FilePath '{}'", programme.replace('\'', "''"));
    let mut powershell = Command::new("powershell");
    powershell.args(["-NoProfile", "-NonInteractive", "-Command", &ligne]);
    powershell
}

fn main() -> ExitCode {
    // Les phrases sont en anglais d'abord ; « --fr », où qu'il soit sur la ligne, rend le français.
    let (fr, args): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|arg| arg == "--fr");
    coeur::langue::parler(!fr.is_empty());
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

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn sous_windows_la_fenetre_part_comme_d_un_double_clic_son_chemin_entre_apostrophes() {
        let ligne = |programme: &str| {
            let commande = par_l_explorateur(programme);
            assert_eq!(commande.get_program(), "powershell");
            commande.get_args().map(|a| a.to_str().unwrap().to_string()).collect::<Vec<_>>()
        };
        assert_eq!(ligne(r"C:\Mes outils\references-style.exe"), ["-NoProfile", "-NonInteractive", "-Command", r"Start-Process -FilePath 'C:\Mes outils\references-style.exe'"]);
        assert_eq!(ligne(r"C:\Chez l'ami\references-style.exe")[3], r"Start-Process -FilePath 'C:\Chez l''ami\references-style.exe'");
    }
}
