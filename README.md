# Références de style

Les vidéos YouTube et Instagram, et les images (Pinterest, Midjourney, recherche d'un artiste), dont le style sert de
référence pour Studio Vidéo. Dépôt privé : tout appartient à ses auteurs, on s'inspire d'un style, on ne republie rien.

## Ce qui est ici, ce qui n'y est pas

| Ici (léger) | Sur le PC seulement (lourd) |
|---|---|
| `references/<nom>/reference.json` : lien, auteur, plateforme, date, pourquoi | `C:\Users\Aurelien\Parallaxes\references\<nom>\video.mkv` |
| `references/<nom>/transcript.md` | |
| `references/<nom>/style.md` : la fiche de style | |
| `references/<nom>/images/` : dix images clés au plus pour une vidéo, en JPEG | |
| `references/<nom>/textes.json` : le texte de chaque image (sujet, composition, style, art digital), ses catégories, ses usages | |
| `references/<collection>/` : une collection d'images (`plateforme: "images"`), en JPEG de 720 de haut au plus | `...\references\<collection>\originaux\` : les images d'origine |
| `groupes/<nom>.json` : un groupe, des images et un texte qui vont ensemble | `...\references\_a-trier\` : les images qui attendent d'être rangées |

Le lien de `reference.json` permet de retélécharger la vidéo.

## Ajouter une référence

Le plus simple : double-cliquer `ouvrir-la-page.cmd`. La page s'ouvre dans le navigateur : coller un lien, attendre,
puis lire la vidéo, capturer ou décocher des images, enregistrer. Sous Windows, des boutons montrent les dossiers dans
l'Explorateur : « Ouvrir le dossier du PC » (la vidéo, les plans, les originaux), « Ouvrir le dossier du dépôt » (la
fiche, les textes, les images légères), sur une fiche comme sur une collection ; à l'accueil, « Ouvrir le dossier à
trier » (où déposer des images) et « Ouvrir le dépôt » (toutes les références).

La même chose en ligne de commande (c'est ce qu'une IA lance, voir `.claude/skills/reference-style/SKILL.md`) :

    node outil/reference.mjs ajouter "https://www.youtube.com/watch?v=..." --pourquoi "ce que j'aime"
    node outil/reference.mjs            (le mode d'emploi)

Ce que fait `ajouter` :

1. Vérifie le lien : YouTube ou Instagram, en https, rien d'autre.
2. Récupère la vidéo avec yt-dlp, en MKV, dans `Parallaxes\references\<nom>\` (jamais dans ce dépôt).
3. Écrit `reference.json` et `transcript.md` : les sous-titres de la vidéo, sinon l'audio transcrit par Whisper.
4. Découpe une image par plan avec ffmpeg (et au moins une toutes les 30 secondes) dans `Parallaxes\references\<nom>\plans\`.
5. Copie dix images au plus dans `images/`. Leur nom dit l'instant : `003m12s.jpg` est à 3 min 12 s.

Reste à faire à la main ou par une IA : remplir `style.md`, puis commit et push.

### Les textes seulement, et une chaîne entière par lots

Pour un tutoriel, le texte suffit souvent. `--textes` écrit la fiche et le transcript sans télécharger la vidéo ;
redonner le même lien sans `--textes` fait venir la vidéo et ses images, sans toucher à la fiche ni à un transcript
déjà écrit :

    node outil/reference.mjs ajouter "https://www.youtube.com/watch?v=..." --textes

`lot` prend les vidéos d'une chaîne YouTube (son onglet « Vidéos », sans les Shorts) ou d'une liste de lecture :

    node outil/reference.mjs lot "https://www.youtube.com/@chaine" --mots map,geolayers --textes --serie "Tutoriels de cartes"

- `--mots` ne garde que les titres qui contiennent un de ces mots ; `--max 0` compte sans rien prendre.
- Un passage prend vingt vidéos au plus (`--max`), avec dix secondes entre deux (`--pause`). Ce qui est déjà là n'est
  pas refait : relancer la même commande reprend la suite. Sans `--textes`, les références qui n'avaient que leurs
  textes reçoivent leur vidéo.
- `--serie` range ces vidéos ensemble : le mot est écrit dans chaque fiche, et `liste` le montre.
- Une vidéo en panne (retirée, réservée aux membres) est notée et le lot continue. Si la plateforme bloque, le lot
  s'arrête : on relance plus tard, à la main, jamais en boucle.

Une plateforme n'autorise pas forcément qu'on télécharge ses vidéos : c'est à toi de décider ce que tu prends. L'usage
reste privé, on s'inspire, on ne republie rien.

## Les extraits animés : garder ce qui bouge comme modèle

Dans une vidéo de référence, un personnage en trois dessins, une roue qui tourne, de la fumée posée par-dessus : un
extrait animé garde ce passage comme modèle, pour refaire le mouvement avec tes propres dessins. Dans la page, la fiche
d'une vidéo mène à **Extraits animés** :

1. **Choisir le passage et le cadrer** : un début, une fin (20 secondes au plus), un cadre dessiné à la souris autour
   de ce qui bouge, un nom, un genre (boucle de poses, rotation, déplacement, effet ajouté).
2. **Garder les bonnes poses** : l'outil lit le passage et ne garde que les images où le dessin change ; une pose qui
   revient n'est comptée qu'une fois. Tu décoches, tu règles la cadence et le sens de la boucle, tu notes.
3. **La liste des extraits**, avec pour chacun une demande prête à coller dans Studio Image (dessiner ton personnage
   dans les mêmes poses), Studio Motion (poser tes dessins et les faire bouger) et la rotoscopie (seulement si besoin).

En commande :

    node outil/reference.mjs extraire <nom> "Le meunier et son sac" --debut 134 --fin 136.5 --cadre 730,150,460,780
    node outil/reference.mjs regler <nom> le-meunier-et-son-sac --poses 01,03 --cadence 4 --sens rond
    node outil/reference.mjs extraits <nom> [le-meunier-et-son-sac]

Un extrait est un dossier à côté de la vidéo, sur le PC : `extraits/<nom de l'extrait>/` avec `clip.mkv` (le passage
découpé et recadré), `poses/01.png…` (un dessin par pose trouvée) et `extrait.json` (le genre, les poses gardées, la
cadence, le sens, le cadre, le moment). Rien ne va dans le dépôt. C'est un modèle : les images de la vidéo d'origine ne
vont pas dans ton film.

## La bibliothèque : images, textes, groupes

Dans la page : **Bibliothèque** (chercher, filtrer, choisir des images, les regrouper), **Groupes** (rangés par
catégorie), et la fiche d'une image (son texte en quatre parties, le prompt prêt à copier).

    node outil/reference.mjs importer image1.png dossier/ --nom "Jamie Jones" --source web --auteur "Jamie Jones"
    node outil/reference.mjs importer --nom "Brume" --source midjourney       (prend le dossier _a-trier et le vide)
    node outil/reference.mjs decrire jamie-jones/halo.jpg --sujet "…" --composition "…" --style "…" --art "…" --categorie style --pour parallaxe
    node outil/reference.mjs grouper "Contre-jour doré" jamie-jones/halo.jpg --categorie style --pour parallaxe --texte "…"
    node outil/reference.mjs chercher contre-jour --pour parallaxe
    node outil/reference.mjs importer photo.png --nom vox-cartes --source pinterest   (le nom d'une vidéo : des photos choisies dans sa fiche)
    node outil/reference.mjs retirer vox-cartes/photo.jpg
    node outil/reference.mjs renommer vox-cartes "Vox · cartes animées"

- Catégories : `style`, `composition`, `art-digital`. Usages : `storyboard`, `parallaxe`, `texte-video`.
- Sources d'une collection : `pinterest`, `midjourney`, `web`, `fichier`. Les images d'une vidéo ont la source `video`.
- La fiche d'une vidéo reçoit aussi des photos choisies (dans la page : « Ajouter des photos », ou le dossier à trier) ;
  chacune note sa source dans `reference.json` (`photos`), à côté des images de plan.
- Une image vue sur le web entre sans passer par un fichier : dans la fiche, la glisser depuis l'autre onglet, ou
  « Copier l'image » puis Ctrl+V. En ligne de commande, `importer https://…/image.jpg --nom …`. L'adresse devient le
  lien d'origine de l'image. L'outil ne cherche rien lui-même : il ne télécharge que l'image désignée (jpg, png ou
  webp, 30 Mo au plus).
- Un tableau Pinterest se lie à une référence : `lier <nom> https://www.pinterest.com/<compte>/<tableau>/` (ou, dans
  la fiche, « Lier le tableau »). Ensuite `synchroniser [nom…]` (dans la fiche : « Prendre les nouvelles épingles »)
  ne prend que les images pas encore prises. Leur numéro reste noté dans `pinterest.json` : une image retirée ne
  revient pas. C'est [gallery-dl](https://github.com/mikf/gallery-dl) qui lit le tableau (`winget install
  mikf.gallery-dl`), sans connexion : le tableau doit être public. À savoir : les conditions de Pinterest n'autorisent
  pas la collecte automatique sans son accord ; c'est un usage privé, à la demande, sur ses propres tableaux.
- `retirer` ôte une image du dépôt, de ses textes et des groupes ; l'original reste sur le PC.
- `renommer` change le titre ; le dossier (dépôt et PC) prend le nom tiré du titre, les groupes suivent, le premier
  titre reste noté (`titre_origine`). Sous Windows, fermer la vidéo avant : un dossier occupé ne se renomme pas.
- Un groupe sans image est un thème : un texte rangé par catégorie et par usage.
- Une image hérite de la catégorie et des usages de ses groupes ; la recherche ignore accents et majuscules.
- L'outil ne génère aucune image, et ne cherche en ligne que sur Wikimedia Commons, pour une planche (voir plus bas).
  Ailleurs, la page ouvre la recherche dans le navigateur (Google Images, Pinterest, ArtStation), Aurelien enregistre
  ce qui lui plaît dans `_a-trier` ou le glisse dans la page, l'outil range.

## La planche de référence : les éléments d'une vidéo

Une planche réunit ce qu'une vidéo montre (un lieu, un bâtiment, un objet : ses **éléments**) et, pour chacun, des
photos. C'est une collection d'images rangée par éléments ; ses images se cherchent et se décrivent comme les autres.
Dans la page : la rubrique **Planches**.

    node outil/reference.mjs planche "Port de Brume" "Le phare=phare des Sablons" "Les barques"
    node outil/reference.mjs commons port-de-brume "Le phare"                  (une ligne par photo : numéro, titre, auteur, licence, taille)
    node outil/reference.mjs commons port-de-brume "Le phare" --prendre 123,456
    node outil/reference.mjs importer https://…/image.jpg --nom "Port de Brume" --element "Les barques"
    node outil/reference.mjs credits port-de-brume

- Deux façons de trouver des photos, qui vont ensemble :
  - **Wikimedia Commons**, automatique : l'outil cherche avec les mots de l'élément, montre une grille, on coche,
    il télécharge. Sans clé ni compte. Ces photos sont sous licence libre : la planche garde l'auteur, la licence et
    la page d'origine, et `credits` (dans la page : « Copier les crédits ») donne le texte à mettre sous la vidéo.
  - **Google Images**, à la main : « Ouvrir Google Images » ouvre la recherche d'un élément, « Ouvrir toutes les
    recherches » en ouvre une par élément dans le navigateur habituel. On glisse l'image dans la planche, ou on la
    copie et Ctrl+V : elle va dans l'**élément en cours**. L'outil n'y prend rien lui-même (Google ne le permet
    pas). Ces images sont des modèles pour dessiner, à ne pas montrer telles quelles.
- De Commons, c'est l'image réduite à 1920 de large qui est gardée (un original peut peser 50 Mo). Une photo déjà dans
  la planche n'est pas reprise.
- L'outil se nomme auprès de Wikimedia (`references-style/1.0`), sans aucun détail personnel. Si Commons réclame un
  contact, la variable `REFERENCES_AGENT` permet d'en donner un.
- Les éléments sont notés dans `reference.json` (`elements` : nom, mots cherchés, images). Retirer un élément laisse
  ses images dans la planche.

### À installer une fois sur le PC

    winget install yt-dlp.yt-dlp
    winget install DenoLand.Deno
    winget install Gyan.FFmpeg

`node outil/reference.mjs etat` dit ce qui manque. yt-dlp se met à jour avec `winget upgrade yt-dlp.yt-dlp` : YouTube
change souvent, une vieille version casse.

Pour les vidéos sans sous-titres (Instagram surtout), Whisper est déjà dans la version complète de ffmpeg (8 ou plus).
Il lui faut un modèle : un fichier `ggml-*.bin` de whisper.cpp, à poser dans `Parallaxes\modeles\`.

### Briques

| Brique | Rôle | Licence |
|---|---|---|
| yt-dlp | récupérer la vidéo et ses sous-titres | Unlicense |
| Deno | demandé par yt-dlp pour YouTube | MIT |
| FFmpeg | découper les images, transcrire (filtre whisper) | LGPL / GPL |
| whisper.cpp | le moteur de transcription, dans ffmpeg | MIT |

L'outil lui-même n'a aucune dépendance : Node seul. La page n'écoute que ce PC (`127.0.0.1`).

## La version Rust, en cours

L'outil passe en Rust, avec une interface Angular Material, étape par étape (plan C240 à C265). L'outil Node ci-dessus reste celui qui sert, jusqu'à ce que chaque commande soit passée et essayée sur une copie de la bibliothèque. Les deux lisent et écrivent les mêmes fichiers. Toutes ses commandes sont passées ; il reste les écrans de la page.

Déjà en Rust (`crates/coeur` pour les règles, `crates/commande` pour la commande `reference`) :

```
cargo run -q -p commande -- list [--in "Catégorie[/Dossier]" | --unsorted]
cargo run -q -p commande -- sort <nom…> [--series "<série>"] --in "Catégorie[/Dossier]"
cargo run -q -p commande -- categories
cargo run -q -p commande -- category "Catégorie[/Dossier]" [--title "<titre>"] [--thumbnail <reference/image.jpg>] [--remove]
cargo run -q -p commande -- images [--in "Catégorie[/Dossier]"] [--source pinterest|video|moi|midjourney|web|fichier]
cargo run -q -p commande -- provenance <collection | reference/image.jpg …> --source pinterest|midjourney|web|fichier|moi
cargo run -q -p commande -- show <nom> [--title "<nouveau titre>"] [--why "<ce que tu aimes dans ce style>"] [--images 000m04s.jpg,002m14s.jpg]
cargo run -q -p commande -- rename <code> --title "<nouveau titre>"
cargo run -q -p commande -- rate <nom> --score 4 --why "<ce qu'on peut en apprendre>"
cargo run -q -p commande -- cut <nom> [--threshold 0.3]
cargo run -q -p commande -- capture <nom> --second 134.5
cargo run -q -p commande -- transcribe <nom>
cargo run -q -p commande -- add <lien> [--name <nom>] [--why "<ce que tu aimes dans ce style>"] [--series "<série>"] [--text-only]
cargo run -q -p commande -- import [fichiers, dossiers ou adresses https://…] --name "Jamie Jones" [--source pinterest|midjourney|web|fichier|moi] [--author "…"] [--element "Les barques"]
cargo run -q -p commande -- batch <lien d'une chaîne ou d'une liste de lecture YouTube> [--words map,carte] [--max 20] [--text-only] [--series "<série>"] [--pause 10]
cargo run -q -p commande -- describe <reference/image.jpg> [--subject "…"] [--composition "…"] [--style "…"] [--art "…"] [--categories style,composition,art-digital] [--use storyboard,parallaxe,texte-video] [--link https://…] [--reviewed]
cargo run -q -p commande -- group "<titre>" [--images reference/image.jpg,…] [--category style] [--use parallaxe] [--text "…"] [--replace]
cargo run -q -p commande -- search [mots…] [--category style|composition|art-digital] [--use storyboard|parallaxe|texte-video] [--source video|pinterest|…]
cargo run -q -p commande -- groups
cargo run -q -p commande -- remove [reference/image.jpg] [--group <nom>]
cargo run -q -p commande -- link <nom> --pinterest https://www.pinterest.com/<compte>/<tableau>/
cargo run -q -p commande -- sync [nom…]
cargo run -q -p commande -- board "<titre>" [--elements "Le phare=phare des Sablons,Les barques"] [--remove "Élément"] [--element "Les barques" --images coque.jpg,jetee.jpg] [--styles un-trait-epais,RS-P07] [--origin SC-P03]
cargo run -q -p commande -- commons <planche> --element "Le phare" [--words "lanterne rouge"]
cargo run -q -p commande -- take <planche> --element "Le phare" --photos 123,456
cargo run -q -p commande -- credits <planche>
cargo run -q -p commande -- extract <nom> --element "L'ouvrier à la pioche" --start 134 --end 136.5 [--crop x,y,largeur,hauteur] [--kind boucle|rotation|deplacement|effet] [--threshold 14] [--replace]
cargo run -q -p commande -- tune <nom> --clip <extrait> [--poses 1,3] [--rate 4] [--direction allerRetour|rond] [--kind …] [--note "…"] [--element "…"]
cargo run -q -p commande -- clips <nom> [--clip <extrait>] [--remove <extrait>]
cargo run -q -p commande -- status
```

Les mots à taper sont en anglais (règle commune de la suite Studio, 30 novembre 2026). L'ancien mot français passe encore, en silence : il n'est plus montré nulle part (aide, schéma, refus, journal relu), et il ne sera retiré que sur le mot de la personne. Dits ensemble, le mot anglais gagne. Ce qui ne change pas : les clés des réponses, les fichiers écrits et les valeurs rangées (`parallaxe`, `moi`, `boucle`…). Le journal n'est jamais réécrit : ses anciennes lignes sont traduites à la lecture.

| Quoi | Ancien mot → mot anglais |
|---|---|
| Commandes | `liste` → `list`, `ranger` → `sort`, `categorie` → `category`, `fiche` → `show`, `decouper` → `cut`, `capturer` → `capture`, `transcrire` → `transcribe`, `ajouter` → `add`, `importer` → `import`, `lot` → `batch`, `decrire` → `describe`, `grouper` → `group`, `groupes` → `groups`, `chercher` → `search`, `retirer` → `remove`, `lier` → `link`, `synchroniser` → `sync`, `planche` → `board`, `prendre` → `take`, `extraire` → `extract`, `regler` → `tune`, `extraits` → `clips`, `etat` → `status`, `appels` → `calls`, `aide` → `help` |
| Options | `--a-ranger` → `--unsorted`, `--auteur` → `--author`, `--cadence` → `--rate`, `--cadre` → `--crop`, `--categorie` → `--category`, `--chemin` → `--path`, `--chemins` → `--paths`, `--cibles` → `--targets`, `--dans` → `--in`, `--debut` → `--start`, `--depuis` → `--since`, `--extrait` → `--clip`, `--fin` → `--end`, `--genre` → `--kind`, `--groupe` → `--group`, `--lien` → `--link`, `--miniature` → `--thumbnail`, `--mots` → `--words`, `--nom` → `--name`, `--noms` → `--names`, `--origine` → `--origin`, `--planche` → `--board`, `--pour` → `--use`, `--pourquoi` → `--why`, `--relu` → `--reviewed`, `--remplacer` → `--replace`, `--retirer` → `--remove`, `--seconde` → `--second`, `--sens` → `--direction`, `--serie` → `--series`, `--seuil` → `--threshold`, `--sujet` → `--subject`, `--tableau` → `--pinterest`, `--texte` → `--text`, `--textes` → `--text-only`, `--titre` → `--title` |
| Se présenter | `--ia` → `--ai`, `--pour` → `--for`, `--raison` → `--reason` ; les variables suivent (`SUITE_IA` → `SUITE_AI`, `SUITE_POUR` → `SUITE_FOR`, `SUITE_RAISON` → `SUITE_REASON`) |
| Rôles | `lecture` → `read`, `parallaxe` → `parallax`, `carte` → `map`, `pilote` → `pilot` |
| Catégories de commandes | `lire` → `read`, `proposer` → `propose`, `deposer` → `deposit`, `monter` → `edit` |
| Outils du MCP | `chercher` → `search` (`mots` → `words`), `appeler` → `call` (`appels` → `calls`, `commande` → `command`) |

L'ancien `--pour` garde ses deux sens : il dit l'outil servi (`--for`), sauf après `describe`, `group` ou `search`, où il dit l'usage (`--use`).

`rename <code> --title "<nouveau titre>"` renomme un projet par son code (`reference rename RS-P12 --title "Le long du canal"`). C'est la forme commune à tous les outils de la suite : le lanceur est le juge de paix du nom d'un film, `suite films` dit quel projet porte un autre nom et écrit la ligne à lancer. Seul le titre change, jamais le code ; le dossier suit le titre, comme avec `show <nom> --title`, qui passe toujours ; `projets.json` est republié aussitôt. Dans le journal : `rename`, catégorie `edit`, donc le rôle `pilot` seulement.

`rate <nom> --score 1-5 --why "…"` donne la note d'intérêt d'une référence : de 1 (pour plus tard) à 5 (à travailler d'abord), et pourquoi en une phrase. Elle s'écrit dans `reference.json` (`interet` : `note`, `pourquoi`, `relu`) et `show` la montre. Une note écrite par une IA reste « à relire » ; `--reviewed` est le geste de la personne, aucun rôle ne l'ouvre, et une note relue ne se change pas sans le redonner. Catégorie `propose` : l'assistant peut proposer une note (C380).

`add` note aussi, quand la plateforme les donne, le jour de la vidéo (`date_video`, « 2023-11-05 ») et sa description entière (`description`) ; rien n'est écrit quand ils manquent (C381). Chaque fois que les images gardées changent (`add`, `cut`, `show --images`), `apercu.jpg` les met côte à côte en une seule image, cinq par ligne, 320 de haut : la vidéo se voit d'un coup d'œil, et une IA la lit en une image au lieu de dix. `show` dit où le lire (`apercu`). Un aperçu raté n'arrête rien (C382).

Les réponses de la commande et ses phrases d'erreur sont en anglais d'abord. `--fr`, où l'on veut sur la ligne, rend le français, mot pour mot comme avant (`reference list --fr`, `reference mcp --fr`). La page, elle, dit sa langue à chaque appel (l'en-tête `X-Langue: fr` ou `en`, posé par le bouton « Français » / « English ») ; sans lui, c'est la langue du lancement. Ce qui ne suit pas la langue : les clés des réponses JSON, les fichiers écrits, les valeurs rangées, et les descriptions du schéma, qui sont en anglais pour tout le monde.

Deux cas à connaître. Le journal des appels s'écrit toujours en anglais (« 2 references », « nothing: closed to role read »), quelle que soit la langue de l'appel ; `calls` et l'écran « Code mode » le relisent dans la langue de qui lit, anciennes lignes françaises comprises, sans jamais le réécrire. Et la phrase posée dans `transcript.md` quand le texte manque est celle de l'appel (« Pas encore de transcript : … » ou « No transcript yet: … ») : les deux outils, le Rust et l'ancien Node, lisent les deux.

Dans le code, une phrase a ses deux langues au même endroit : `dire!("english", "français", …)` rend un texte, `mot!("english", "français")` un mot fixe (`crates/coeur/src/langue.rs`). Un essai refuse toute phrase française restée seule ; une ligne qui doit garder du français (une valeur rangée, le nom d'un outil) le dit par `// fr: pourquoi`. Les essais du banc lancent la commande avec `--fr`, sauf ceux qui demandent l'anglais.

Les catégories rangent les références sans rien déplacer : la fiche d'une référence note `categorie` et `dossier`, et `categories.json`, à la racine, garde l'ordre, les titres et les miniatures. `--in ""` remet une référence à ranger. Une catégorie sans miniature choisie montre la première image de ses références.

Pour une IA qui écrit un petit programme au lieu d'appeler les commandes une par une (le « code mode ») : `--json` sur chaque commande rend la réponse en JSON, toujours de la même forme, et `schema [commande]` décrit ce que chacune attend et ce qu'elle rend. Les réponses restent courtes : des noms, des nombres, jamais une image.

Pour une appli sans terminal (Claude Desktop, Codex, Studio Vidéo), `reference mcp` est un serveur MCP. Il parle par l'entrée et la sortie du programme, donc il n'ouvre aucune porte réseau. Deux outils seulement : `search` (quelles commandes ton rôle ouvre, ce qu'elles attendent et rendent) et `call` (une ou plusieurs commandes en un seul envoi, arrêt à la première panne). Tout se commande par lui comme par la commande : c'est le rôle donné à l'outil en le branchant qui ouvre ou ferme.

### Le « Code mode » : qui appelle, par quel rôle, et le journal

C'est la convention de la suite Studio (version 0.2), la même dans tous les outils. Le code de cet outil est `RS`.

Une IA ou un autre outil se présente en quatre mots, par des options ou par des variables (l'option gagne) :

| Option | Variable | Ce qu'elle dit | Exemple |
|---|---|---|---|
| `--ai` | `SUITE_AI` | quelle IA appelle | `claude-code` |
| `--for` | `SUITE_FOR` | pour quel outil, par son code | `SM` |
| `--role` | `SUITE_ROLE` | le rôle demandé | `parallax` |
| `--reason` | `SUITE_REASON` | pourquoi, en une phrase | `Choisir un style` |

    reference --ai claude-code --for SM --role parallax --reason "Choisir un style" list
    reference mcp --role parallax --for SM --reason "Choisir un style"

Les options se donnent avant ou après le nom de la commande. `--for` dit toujours l'outil servi ; l'usage d'une image ou d'un groupe se dit `--use` (dans `describe`, `group` et `search`). Avec le MCP, l'IA est le nom que l'appli branchée donne d'elle, si `--ai` ne l'a pas dit.

Chaque commande a une catégorie, et chaque rôle ouvre des catégories :

| Catégorie | Commandes |
|---|---|
| `read` | `list`, `categories`, `images`, `show`, `groups`, `search`, `credits`, `clips`, `status`, `calls`, `roles` |
| `propose` | `describe`, `group`, `board`, `commons` |
| `deposit` | `add`, `import`, `batch`, `sync`, `take` |
| `edit` | `sort`, `category`, `provenance`, `cut`, `capture`, `transcribe`, `remove`, `link`, `extract`, `tune` |

| Rôle | Ce qu'il ouvre |
|---|---|
| `read`, `parallax`, `animation`, `map`, `images` | `read` |
| `assistant` | `read`, `propose`, `deposit` |
| `pilot` | tout |

- Sans rôle dit, l'appelant est un `assistant`.
- Une commande qui lit ou propose passe dans `edit` dès qu'on lui donne de quoi effacer ou réécrire : `show --title`, `show --why`, `show --images`, `group --text`, `group --replace`, `board --remove`, `clips --remove`, `category --remove`.
- Dire qu'un texte est relu (`describe --reviewed`) reste le geste de la personne : aucun rôle ne l'ouvre.
- Qui ne dit rien de lui, par la commande, est la personne dans son terminal : rien ne lui est fermé et rien n'est noté. Par le MCP, ce n'est jamais elle.
- `schema` et l'outil `search` du MCP ne montrent que les commandes que le rôle ouvre.

Chaque appel d'une IA ou d'un autre outil laisse une ligne dans `appels.jsonl`, réussi, refusé ou en panne. Le fichier est dans le dossier des vidéos du PC (`Parallaxes\references`, ou le dossier de `REFERENCES_JOURNAL`) : il ne va jamais dans Git et rien n'en sort. Le numéro (`RS-000124`) se prend sous un verrou (`appels.verrou`), parce qu'avec une commande chaque appel est un programme à part.

    {"id":"RS-000124","quand":"2026-11-29T22:10:04Z","outil":"RS","projet":null,"ia":"claude-code","pour":"SM","role":"parallax","raison":"Choisir un style","commande":"list","categorie":"read","resultat":"ok","pris":"36 references","nombre":36,"ms":12,"t":1795990204,"recu":41,"rendu":2980,"images":0,"images_octets":0}

Les quatre derniers nombres disent ce qui est passé par l'appel (règle commune de la suite, 30 novembre 2026), pour voir ce qui pèse le plus chez une IA :

- `recu` : le texte reçu, en octets. Par la commande, ses mots tels qu'ils sont tapés ; par le MCP, la part de l'envoi qui revient à cette commande (`{ command, arguments }`), ou les arguments de `search`.
- `rendu` : le texte rendu, en octets. Par la commande, ce qu'elle a dit (sa sortie, ou la phrase du refus ou de la panne) ; par le MCP, la part de la réponse qui revient à cette commande. Les phrases pèsent bien moins que `--json`, et `schema` sans nom de commande est le plus gros texte de l'outil.
- `images` et `images_octets` : les images qu'une commande faite pour en montrer donne à regarder, et leur poids additionné. Ces commandes sont `show`, `search`, `images`, `cut`, `capture`, `clips`, `extract`, `tune` et `board`. Sont comptés les fichiers image que la réponse nomme et qui sont là, chacun une fois : par son chemin entier, par « reference/image.jpg » (elle est dans le dépôt), ou par son nom à côté du dossier que la même réponse donne (`dossier_images` d'une fiche, `dossier` d'un extrait et ses `poses`). C'est ce qu'une IA peut ouvrir, pas ce qu'elle ouvre. Une commande qui ne fait que nommer une image, comme `list` (une par référence), n'en compte aucune.

L'outil ne compte que des octets et des images, jamais de jetons : c'est le lanceur qui estime (`suite tokens`). Une ancienne ligne, sans ces nombres, reste telle quelle. Rien ici ne coupe un appel : la pause sera un geste dans la fenêtre du lanceur.

Dans cet outil, le « projet » de la convention est une référence (une vidéo, une collection, une planche). Chacune a un code, donné une fois, dans l'ordre où elles sont arrivées : `RS-P01`, `RS-P02`… Il ne change plus quand la référence est renommée, et le numéro d'une référence partie ne se redonne pas. Le code se donne à la place du nom (`reference show RS-P03`), et `RS-P03/000m04s.jpg` désigne une de ses images. `list --json` et `show --json` le donnent dans `code`. Le journal le note dans `projet` quand un appel vise une seule référence. Les codes sont gardés à côté du journal, dans `projets.json` : aucune fiche ne change.

Rien de privé n'y entre : ni titre, ni texte, ni nom de dossier, ni chemin. Seulement des comptes et des noms de commandes. Ce que l'appelant dit de lui est mis sur une ligne, 200 caractères au plus. Les gestes faits dans la page ne sont pas notés.

`reference calls` relit ce journal : c'est le tableau de bord, en chiffres. Une ligne de chiffres (appels, IA différentes, outils servis, éléments pris, fichiers déposés, propositions, refus), puis une ligne par appel, le dernier d'abord, cinquante au plus. `--json` dit aussi qui est venu (une carte par outil servi et par IA, avec le rôle et la raison de son dernier passage) et les appels par référence, avec son code et son titre. `--since` ne garde que les appels depuis un instant, en secondes depuis 1970 ; `total` reste le nombre d'appels de tout le journal. Ce qui compte comme « pris » : ce qui a été lu, et les photos trouvées sur Commons. L'aide (`schema`, `help`, `roles`) et le tableau de bord lui-même ne comptent pas. Le journal est relu en entier à chaque fois.

`reference roles` donne de quoi brancher un autre outil : ce que chaque rôle ouvre, les autres outils de la suite avec le rôle qui leur va d'habitude ici (ils viennent chercher un style : ils lisent), les commandes de chaque catégorie, et le chemin complet du programme. La ligne à donner à l'outil est `"<programme>" mcp --role images --for SI`. Elle marche d'où qu'on la lance : sans `REFERENCES_DEPOT`, la bibliothèque est celle du dossier courant quand c'en est une, sinon celle du dépôt où le programme est posé (à sa racine, ou dans `target\release`).

`show` dit tout ce qu'il faut pour montrer une référence : ses images gardées, ses photos ajoutées avec leur provenance, les images découpées qui attendent sur le PC, où lire son texte (le texte lui-même ne voyage pas dans la réponse), le tableau Pinterest lié. `--title` la renomme comme le faisait `renommer` : son dossier prend le nom tiré du titre, dans le dépôt et sur le PC, les groupes et les miniatures qui citent ses images suivent, et le tout premier titre reste noté (`titre_origine`). `--why` note ce que tu aimes dans ce style. `--images` choisit les images gardées d'une vidéo : elles deviennent exactement celles données (dix au plus), copiées depuis les images découpées du PC ; une image écartée quitte le dépôt et reste sur le PC, une photo ajoutée n'est jamais touchée. Par le MCP, une IA lit la fiche ; elle ne la change pas.

`cut` redécoupe la vidéo en images sur le PC (une image par plan, au moins une toutes les 30 secondes) et en garde dix au plus, réparties, dans le dépôt ; `capture` ajoute l'image d'une seconde précise, qui attend sur le PC jusqu'à ce que `show --images` la garde. Les deux lancent ffmpeg (son nom se change par la variable `FFMPEG`). Un découpage se fait à côté des images d'avant : s'il rate, elles sont toujours là. `transcribe` refait `transcript.md` : depuis les sous-titres rapportés avec la vidéo (ceux de sa langue d'abord), sinon en transcrivant son audio avec Whisper, le filtre de ffmpeg (le modèle se pose dans `modeles`, à côté du dossier des vidéos ; `WHISPER_MODELE` en désigne un autre). Le fichier est le même, à la lettre, que celui de l'outil Node. Ces trois commandes lancent un programme sur le PC : le MCP ne les annonce pas et ne les lance pas.

`add` fait d'un lien YouTube ou Instagram une référence, comme la commande `ajouter` de l'outil Node : la vidéo vient sur le PC en MKV avec yt-dlp (son nom se change par la variable `YT_DLP`), la fiche, `style.md`, le texte et dix images au plus vont dans le dépôt, et les fichiers écrits sont les mêmes, à la lettre. `--text-only` ne prend que la fiche et le texte ; redonner le même lien sans `--text-only` fait venir la vidéo, sans toucher à la fiche ni à un texte déjà écrit. La même vidéo n'entre jamais deux fois, dans les deux outils. Avant tout téléchargement, le lien est comparé à ceux de la bibliothèque par le numéro de la vidéo, pas par l'adresse : `youtu.be/…`, `watch?v=…`, `/shorts/…`, `/live/…` pour YouTube ; `/reel/…`, `/reels/…`, `/p/…`, `/tv/…`, avec ou sans le nom du compte, pour Instagram ; ce qui suit le « ? » ne compte pas. Après le téléchargement, un deuxième contrôle compare l'adresse que la plateforme donne elle-même à la vidéo : un lien d'une forme inconnue, ou un deuxième ajout lancé pendant que le premier téléchargeait encore, s'arrête là, et rien ne reste de cet essai. La réponse est alors « Déjà dans la bibliothèque : <nom> ». Le lien est vérifié avant tout : `https`, un des sites permis écrit exactement, rien d'autre ; yt-dlp ne lit ni option glissée dans le lien ni la configuration du PC. Ce qui diffère de l'outil Node : le lien d'une chaîne ou d'une liste YouTube est refusé (yt-dlp irait lire toutes ses vidéos, l'une écrasant l'autre), un « pourquoi » trop long est refusé au lieu d'être coupé, et le jour noté dans `ajoute_le` est compté en temps universel. La commande dit où elle en est sur la sortie d'erreur ; sa réponse reste de trois lignes. Télécharger se décide lien par lien : le MCP ne l'annonce pas et ne le lance pas.

`import` fait entrer des images du PC (jpg, png, webp, ou des dossiers qui en contiennent) dans une collection, créée au besoin, comme la commande `importer` de l'outil Node : une copie légère (un JPEG de 720 de haut au plus) va dans le dépôt, l'original va dans `originaux`, sur le PC. Sans chemin, ce sont les images du dossier `_a-trier` qui entrent, et elles le quittent. Avec le nom d'une vidéo déjà là, les images deviennent ses photos ajoutées, et sa fiche note la provenance de chacune. Ce qui n'est pas une image est refusé sans arrêter les autres. Ce qui diffère de l'outil Node : `--source moi` est accepté, un original déjà là sous le même nom n'est jamais écrasé, une image que le PC ne laisse pas déplacer (ouverte ailleurs) est refusée au lieu d'arrêter l'import, et une fiche illisible ne reçoit rien. La copie légère ne garde pas les données cachées de la photo (appareil, lieu) : un essai le vérifie avec le ffmpeg de la machine. Par la page, aucun chemin ne passe : elle ne fait entrer que le dossier à trier. Le MCP n'annonce pas cette commande et ne la lance pas.

Une image choisie sur le web entre par son adresse `http` ou `https`, donnée à `import` à la place d'un fichier : elle est téléchargée, rangée comme les autres, et l'adresse devient son lien d'origine dans `textes.json`. Vingt secondes au plus, 30 Mo au plus, et seulement ce que le site annonce comme une image jpg, png ou webp ; le reste est refusé avec la raison, sans arrêter les autres. Le téléchargement est fait par le programme lui-même, avec la bibliothèque `ureq` (github.com/algesten/ureq, licence MIT ou Apache 2.0) : ni curl ni ffmpeg ne vont sur le réseau. Ce qui est reçu attend dans `_recu`, à côté de `originaux`, le temps d'être rangé, puis ce dossier disparaît. Une adresse se donne à la main : la page n'en transmet pas encore.

`batch` prend les vidéos d'une chaîne YouTube (son onglet « Vidéos », sans les Shorts ni les directs) ou d'une liste de lecture, par passages, comme la commande `lot` de l'outil Node : vingt vidéos au plus à la fois (`--max`), dix secondes entre deux (`--pause`), chacune ajoutée comme le fait `add`. Ce qui est déjà là n'est pas refait : relancer la même commande reprend où le lot s'est arrêté. `--max 0` compte sans rien prendre, `--words` ne garde que les titres qui portent un de ces mots, `--text-only` ne prend que les fiches et les textes ; le même lot sans `--text-only` fait ensuite venir les vidéos dans les mêmes références. Une vidéo en panne (retirée, réservée aux membres) est notée et le lot continue. Si la plateforme bloque, le lot s'arrête là et la commande finit en échec : on revient plus tard, on n'insiste pas. Ce qui diffère de l'outil Node : la commande dit où elle en est sur la sortie d'erreur, sa réponse est une ligne de bilan, plus une ligne par vidéo en panne et la raison de l'arrêt ; un `--max` qui n'est pas un nombre entier est refusé. Un lot se lance à la main : le MCP ne l'annonce pas et ne le lance pas.

`describe`, `group`, `search`, `groups` et `remove` sont la bibliothèque de l'outil Node, avec les mêmes fichiers, à la lettre : `textes.json` dans la référence (un texte par image : sujet, composition, style, art digital, catégories, usages, lien, relu) et un fichier par groupe dans `groupes/`. `describe` sans rien donner rend le texte tel qu'il est. `group` crée ou complète un groupe (sans image, c'est un thème) ; un titre écrit autrement désigne le même groupe. `search` trouve les images et les groupes qui portent tous les mots, sans tenir compte des majuscules ni des accents, et croise catégorie, usage et provenance. `remove` sort une image de sa référence, de ses textes, de la fiche et des groupes (l'original reste sur le PC), ou retire un groupe avec `--group` (ses images restent). Ce qui diffère de l'outil Node : les catégories d'un texte se donnent par `--categories`, les images d'un groupe par `--images a,b` ; un texte trop long est refusé au lieu d'être coupé ; un filtre de recherche inconnu est refusé avec la liste des choix ; un `textes.json` ou un groupe illisible n'est jamais réécrit ; un texte relu ne se change pas sans redonner `--reviewed`, pour qu'une IA qui écrit des textes par lot ne passe pas sur ceux déjà relus. Par le MCP, une IA cherche, écrit le texte d'une image pas encore relu et ajoute des images à un groupe ; elle ne dit pas un texte relu, n'écrit pas les mots d'un groupe, n'en sort pas d'image et ne retire rien.

`link` et `sync` sont le tableau Pinterest de l'outil Node, avec le même fichier, à la lettre : `pinterest.json` dans la référence garde l'adresse du tableau et les épingles déjà prises. `link` range l'adresse sans ce qui suit le nom du tableau, et refuse ce qui n'est pas un tableau (une épingle, une recherche, un autre site). `sync` fait lire le tableau par gallery-dl (son nom se change par la variable `GALLERY_DL`), qui ne télécharge rien ; le programme prend ensuite seulement les images des épingles pas encore prises, une fois chacune, comme le fait `import` : provenance `pinterest`, lien d'origine la page de l'épingle. Une épingle prise reste notée : si son image est retirée, elle ne revient pas. Une épingle refusée (image perdue, trop lourde) n'est pas notée : elle sera retentée. Vidéos, sons et textes d'épingles sont ignorés. Sans nom, tous les tableaux liés sont lus, une ligne par référence. Tout est vérifié avant de rien lancer, et un tableau mal lu arrête la suite : on revient plus tard, on n'insiste pas. Ce qui diffère de l'outil Node : l'adresse du tableau se donne par `--pinterest` ; ce qui est noté dans `pinterest.json` ne part vers gallery-dl que si c'est l'adresse d'un tableau Pinterest ; un `pinterest.json` illisible n'est jamais réécrit. Le MCP n'annonce pas ces deux commandes et ne les lance pas.

`board`, `commons`, `take` et `credits` sont la planche de référence de l'outil Node, avec les mêmes fichiers, à la lettre : la fiche de la planche porte `elements` (le nom de l'élément, ses mots cherchés, ses images), et une photo de Wikimedia Commons garde son titre, son auteur, sa licence et sa page d'origine dans `textes.json`. `board` crée la planche ou la complète (un élément connu change de mots, un nouveau s'ajoute, `--remove` en enlève un et laisse ses images dans la planche) ; une collection d'images déjà là devient une planche sans rien perdre de sa fiche. `--element` et `--images` rangent des images de la planche dans un élément : elles quittent celui où elles étaient. `import --element` range ce qui entre. `commons` cherche pour un élément, avec ses mots ou d'autres le temps d'une recherche : vingt photos au plus, ce qui n'est pas une image est écarté, rien n'est téléchargé. `take` range les photos cochées, par leurs numéros, vingt au plus : c'est l'image réduite à 1920 de large qui vient, une photo déjà dans la planche n'est pas reprise, et ce que Commons donne n'entre que si c'est une image lisible venue d'une adresse `http` ou `https`. `credits` rend le texte à mettre sous la vidéo. `show` montre les éléments d'une planche, chacun avec l'adresse de sa recherche Google Images, à ouvrir soi-même : l'outil n'y prend rien. L'outil se nomme auprès de Wikimedia (`references-style/1.0`, sans détail personnel ; la variable `REFERENCES_AGENT` permet d'y mettre un contact si Commons le réclame), et l'adresse de Commons se change par la variable `COMMONS` (les essais y mettent un faux, sur la machine). Ce qui diffère de l'outil Node : les éléments se donnent par `--elements`, l'élément par `--element`, les photos par `take --photos` ; un nom ou des mots trop longs sont refusés au lieu d'être coupés ; une fiche illisible, ou dont les éléments ont été retouchés à la main, n'est jamais réécrite. Par le MCP comme par la commande, c'est le rôle de l'appelant qui ouvre ou ferme : un `assistant` crée une planche, lui ajoute des éléments, cherche sur Commons et prend des photos ; retirer un élément demande le rôle `pilot`.

### Pour le lanceur de la suite : ce que l'outil publie

Le Lanceur Studio montre tous les outils de la suite sur une carte. Il n'appelle aucun outil : chaque outil dépose quelques petits fichiers dans un dossier commun, et le lanceur vient les lire. Aucun port, rien sur le réseau, et ça marche que le lanceur soit ouvert ou non. Cet outil écrit seulement dans son sous-dossier, `RS` :

| Fichier | Ce qu'il dit | Quand il est écrit |
|---|---|---|
| `fiche.json` | « je suis installé » : le code `RS`, le nom, la version, la commande (`reference`), le MCP (`reference mcp`), et l'adresse d'appli (`references-style:`) une fois qu'elle est inscrite | à chaque lancement du programme |
| `notice.md` | la notice pour une IA : les commandes par catégorie, les rôles, en anglais, la même sur tous les PC | à chaque lancement |
| `vivant.json` | « je tourne » : le numéro du processus de la fenêtre et depuis quand | quand la fenêtre s'ouvre ; retiré quand on la ferme |
| `attente.json` | ce qui attend ta décision : les références à ranger, puis, par référence, les textes d'images proposés et pas encore relus | à chaque lancement, et après tout appel qui change quelque chose |
| `projets.json` | le code et le titre des planches (le projet d'un film, avec son code d'origine) et des références que le journal cite | pareil, et après un appel noté qui vise une référence |
| `appels.jsonl` | le journal des appels, ligne pour ligne | une ligne à chaque appel noté |

Le dossier commun est celui de la variable `SUITE_DOSSIER` si elle existe, sinon `Suite Studio` dans le dossier des applis de Windows (`%LOCALAPPDATA%`), sinon `Suite Studio` chez toi : la même règle que le lanceur. Un fichier n'est réécrit que si son contenu change, par un fichier provisoire puis un renommage : le lanceur ne lit jamais un fichier à moitié écrit. Dans `attente.json`, la date `maj` ne bouge que si la liste change.

Rien de privé n'y entre : des comptes, des codes, des noms de commandes. Le titre d'un projet est le seul texte à toi qui y soit. Toute la bibliothèque n'est pas publiée : des centaines de vidéos noieraient la vue « par projet » du lanceur.

Le journal du dossier commun n'est qu'une copie : le vrai reste à côté des vidéos, avec le compteur des numéros. Si tu vides le dossier commun, tout se refait au lancement suivant, et les numéros ne repartent pas en arrière. Hors d'une bibliothèque, le programme dépose seulement sa fiche et sa notice, et laisse ce qui attend tel quel. Un dossier commun où rien ne peut s'écrire ne fait échouer aucun appel. La licence n'est pas publiée : elle n'est pas décidée, et le lanceur accepte qu'elle manque. Les essais et la preuve écrivent dans un dossier commun jetable, jamais dans le vrai.

Limite connue : un seul journal par dossier commun. Deux bibliothèques sur le même PC, avec deux journaux, se disputeraient la copie.

#### L'adresse d'appli : le bouton du lanceur

Pour que le bouton du lanceur ouvre l'outil, Windows doit savoir quel programme lancer pour l'adresse `references-style:`. La fenêtre l'inscrit elle-même à chaque ouverture, pour ton compte Windows seulement (`HKCU\Software\Classes\references-style`), sans droits d'administrateur, avec le `reg.exe` de Windows : aucune bibliothèque de plus. Une fois l'adresse inscrite, la fiche la publie (`"lancer": "references-style:"`) et la garde, fenêtre fermée ou non.

Quand le lanceur ouvre cette adresse, Windows lance la fenêtre (`references-style.exe`). Il n'y en a jamais deux : si elle est déjà ouverte, la seconde s'arrête aussitôt et la première revient devant. `reference open` fait la même chose depuis un terminal.

- **La sécurité, en mots simples** : n'importe quel programme ou page web peut envoyer une adresse `references-style:…`. La fenêtre ne prend donc rien de ce qu'elle reçoit, et `reference open` non plus : elle s'ouvre toujours sur son accueil, jamais sur un chemin, un site ni une commande.
- **Pour la retirer** : `reg delete HKCU\Software\Classes\references-style /f`, puis supprime `fiche.json` du dossier commun. La fenêtre la réinscrit à sa prochaine ouverture.

### Pour un autre outil de la suite : ce qu'il y a à créer, et dans quel style

Une planche est le projet d'un film dans cet outil. `show <planche> --json` donne en un appel ce qu'un autre outil (Studio Image, Studio Motion) vient chercher :

- `elements` : ce qu'il y a à créer, un élément par chose, avec ses photos. Sans photo, on part de rien ; avec, on part d'elles.
- `dossier_images` : le dossier des images sur ce PC, en entier. Chaque image s'y trouve sous son nom.
- `styles` : les références dont la planche reproduit le style, chacune avec ce que tu aimes (`pourquoi`), sa fiche de style écrite (`style`), son dossier et ses images.
- `origine` : le code du projet chez l'outil d'où vient le film.

`board "<titre>" --styles un-trait-epais,RS-P07` donne les styles, par le nom ou le code de leurs références : c'est la liste exacte, et vide, elle est retirée. `board "<titre>" --origin SC-P03` note le code que l'outil d'où vient le film lui a donné : la planche se trouve ensuite par lui (`reference show SC-P03`), et un code mène à une seule planche. Les deux sont le choix de la personne : il faut le rôle `pilot`, ou être dans son terminal. Une référence de style renommée reste le style des planches qui la citent.

Pour toute référence, `show <nom> --json` rend aussi `style` : sa fiche `style.md`, telle qu'elle est écrite (palette, cadrage, rythme, ce qu'on garde). Celle que l'ajout pose n'est que le modèle : tant qu'elle n'est pas écrite, `style` est vide.

`extract`, `tune` et `clips` sont les extraits animés de l'outil Node, avec les mêmes fichiers, à la lettre : un mouvement de la vidéo gardé comme modèle (un personnage en quelques dessins, une roue qui tourne, de la fumée). Tout reste sur le PC, à côté de la vidéo, dans `extraits/<nom de l'extrait>/` : `clip.mkv` (le passage, recadré si un cadre est donné), `poses/01.png…` (un dessin par pose) et `extrait.json` (le passage, le cadre, les poses avec le nombre d'images où chacune tient, la suite que montre la vidéo, la cadence, le sens, l'ordre où défilent les poses gardées, la note). `extract` lance ffmpeg : vingt secondes au plus ; deux images qui diffèrent de moins que le seuil sont la même pose ; au-delà de vingt-quatre poses, elles sont réparties ; `rotation` et `deplacement` ne gardent qu'un dessin. Un extrait se fabrique à côté : s'il rate, rien ne reste, et avec `--replace` l'ancien n'est retiré qu'une fois le nouveau fait. `tune` change les poses gardées, la cadence (1 à 30 dessins par seconde), le sens de la boucle, le genre, la note et le nom affiché (le dossier garde son premier nom, pour que les chemins déjà donnés tiennent). `clips` liste les extraits d'une vidéo dans l'ordre du film ; avec `--clip`, il rend les trois demandes prêtes à coller (Studio Image, Studio Motion, et la rotoscopie si besoin) ; `--remove` ôte le dossier de l'extrait, la vidéo reste. Ce qui diffère de l'outil Node : l'élément se donne par `--element`, l'extrait par `--clip`, et un extrait se retire par `clips --remove` ; un nom ou une note trop longs sont refusés au lieu d'être coupés ; l'ordre des poses, corrigé à la main dans `extrait.json`, n'est recalculé que si les poses ou le sens changent ; un `extrait.json` illisible n'est jamais réécrit (l'extrait se retire ou se refait). Par le MCP, une IA lit les extraits et leurs demandes ; elle n'en découpe pas, n'en règle pas et n'en retire pas.

`status` dit ce qui est installé sur le PC et ce qui manque, avec la commande qui l'installe : yt-dlp, Deno et ffmpeg, qu'il faut pour ajouter une vidéo ; puis Whisper dans ffmpeg, son modèle et gallery-dl, qui ne servent qu'aux vidéos sans sous-titres et aux tableaux Pinterest. S'il manque de quoi ajouter une vidéo, la commande finit en échec. Un programme qui répond par un échec, ou qui ne répond rien, compte pour absent. Les lignes sont celles de l'outil Node, à la lettre. Ce qui diffère : le nom de Deno se change par la variable `DENO`, comme celui des autres programmes. Regarder ce qui est installé lance ces programmes sur le PC : le MCP n'annonce pas cette commande et ne la lance pas.

`images` range les images d'un dossier par provenance : Pinterest, autres vidéos (les images d'une vidéo de référence), mon parcours. La provenance est celle déjà notée par l'outil Node (la `source` d'une collection, les `photos` d'une vidéo) ; `provenance … --source moi` marque tes propres photos.

### La fenêtre

L'outil n'ouvre aucun port et ne lance aucun serveur (décision du 30 novembre 2026 : fonctionner dès maintenant comme l'appli du Windows Store). Son écran, en Angular Material (`web/`), vit dans une fenêtre : le programme `references-style`, posé à côté de `reference`. `reference open`, `ouvrir-la-nouvelle-page.cmd` ou le bouton du lanceur l'ouvrent ; une seule à la fois. La commande `reference ui` et son port 5200 n'existent plus. L'ancienne page (l'outil Node, port 5199) continue de tourner à côté tant qu'elle n'est pas retirée : les écrans pas encore refaits y mènent, et s'ouvrent dans ton navigateur, pas dans la fenêtre.

Déjà refaits : l'accueil par catégories (une carte par catégorie avec sa miniature, « À ranger », créer et renommer une catégorie), l'intérieur d'une catégorie (chercher, filtrer, cocher et déplacer, choisir la miniature, créer un dossier) et le dossier (ses vidéos, puis ses images rangées par provenance, à déplacer d'un rang à l'autre).

L'écran « Code mode » (dernière rubrique de la barre, adresse `#/code-mode`) est le tableau de bord du journal des appels : qui est venu se servir ici, pour quel outil, par quel rôle, et ce qu'il a pris. Trois périodes (aujourd'hui, 7 jours, tout), six chiffres, une carte par outil servi et par IA (« Qui est venu »), les appels par référence, puis le fil des cinquante derniers appels. Il se relit tout seul toutes les cinq secondes. Il ne montre que ce que le journal contient : des comptes, des codes et des noms de commandes ; le titre d'une référence est lu dans la bibliothèque. Le bouton « Brancher un outil » ouvre quatre étapes : quel outil se branche, son rôle (celui qui lui va d'habitude est déjà choisi), ce que ce rôle ouvre et ferme, et la ligne à copier, telle quelle ou toute prête pour Claude Code (`claude mcp add …`). L'écran dit aussi ce que le rôle choisi laisse sortir du PC : rien pour un rôle qui ne fait que lire ; des vidéos et des images venues d'Internet pour un rôle qui propose. Tout vient de `reference calls` et de `reference roles` : l'écran ne sait rien que la commande ne dise.

L'écran s'ouvre en anglais. Un bouton, au bout de la barre du haut, le passe en français et retour (« Français » / « English ») ; le choix est gardé sur ce PC. Les mots des deux langues sont dans `web/src/app/mots.ts` : le français donne la forme, l'anglais doit la remplir en entier, sinon l'écran ne se construit pas. Ce que le moteur dit lui-même (une panne, la phrase après un geste, ce que le journal raconte) suit la langue de l'écran.

Comment c'est fait (`crates/fenetre`, Tauri 2) :

- **Le canal** : l'écran appelle le cœur par le canal interne de la fenêtre (`appeler` : une commande, ses arguments, sa langue), jamais par une adresse. C'est la même porte que la commande et le MCP, avec une règle de plus : aucun chemin de ce PC ne vient de l'écran (`coeur::appeler_de_l_ecran`). Les gestes dans la fenêtre ne sont pas notés au journal des appels.
- **Les images** : la fenêtre les sert elle-même, à une adresse qu'elle seule comprend (`image://…`, sous Windows `http://image.localhost/…`, qui n'est pas un port : la demande ne sort pas de la fenêtre). Seulement les images de la bibliothèque.
- **Rien d'Internet** : l'écran est rangé dans le programme ; la fenêtre ne charge que ses propres fichiers (ses règles sont dans `crates/fenetre/tauri.conf.json`). Un lien vers dehors (l'ancienne page, la vidéo d'origine) s'ouvre dans ton navigateur ; tout autre lien ne mène nulle part.
- **Une seule fenêtre** : le module « single instance » de Tauri. Ce qui relance la fenêtre ne lui passe rien.
- **Pour le lanceur** : à l'ouverture elle publie sa fiche, inscrit son adresse d'appli et dit « je tourne » ; fermée, elle le retire.

Sur le PC, deux façons d'avoir les deux programmes, puis `ouvrir-la-nouvelle-page.cmd` ouvre la fenêtre :

- le PC les fabrique (il faut Rust et Node) : dans `web/`, `npm ci` puis `npm run build` ; à la racine, `cargo build --release -p commande -p fenetre`. L'écran se construit d'abord : la fenêtre l'embarque quand elle se compile. Sous Windows il n'y a rien d'autre à installer (le moteur d'affichage, WebView2, vient avec Windows 11) ;
- ou GitHub les fabrique : l'envoi « Programme pour Windows » (onglet Actions, à lancer à la demande) donne un paquet à déposer tel quel à la racine du dépôt (`reference.exe` et `references-style.exe`). Git ignore ces fichiers.

Les essais :

- `cargo test --workspace` : le cœur, la commande, et la fenêtre sans écran (son canal, ses images, ses liens, « je tourne »). Il faut l'écran construit (`npm run build` dans `web/`). Sous Linux, compiler la fenêtre demande `libwebkit2gtk-4.1-dev` et `libgtk-3-dev`.
- `dbus-run-session -- xvfb-run -a cargo test -p fenetre -- --ignored` (Linux) : la vraie fenêtre, lancée pour de bon sur un écran virtuel. Elle ne tient aucun port à l'écoute, inscrit son adresse (par un faux `reg`), dit « je tourne », et une seconde fenêtre s'arrête aussitôt (`tests/fumee.rs`). Un lien vers l'ancienne page part au navigateur (un faux), et la fenêtre reste sur son écran (`tests/liens.rs`).
- `npm run e2e` dans `web/` : les écrans dans un vrai navigateur, contre le vrai cœur. Le navigateur n'a pas de fenêtre Tauri : le banc d'essai la joue (`web/e2e/banc.ts`) et mène son canal à `crates/commande/examples/banc_page.rs`, un petit serveur qui n'existe que pour ces essais. Il n'est pas dans le programme livré, ses bibliothèques (axum, tokio) non plus : un essai le vérifie.
- Ce qu'aucun essai ne voit : la fenêtre sous Windows. Elle est compilée et essayée sous Linux, où le moteur d'affichage n'est pas le même. Le premier essai sous Windows se fait à la main : ouvrir la fenêtre, voir les catégories et leurs miniatures, cliquer « Open » dans le lanceur (elle revient devant), et vérifier qu'aucun port n'est ouvert : `Get-NetTCPConnection -State Listen -OwningProcess (Get-Process references-style).Id` ne doit rien rendre.

La preuve avant la bascule : `node preuve.mjs` compare l'ancien outil et la nouvelle commande sur une copie de la bibliothèque (les fiches, les textes, les groupes ; les vidéos restent où elles sont, elles ne sont que lues). Elle passe `list`, `groups`, douze recherches, les extraits de chaque vidéo et leurs demandes, les crédits de chaque planche et `status`, puis fait lire chaque fiche par la nouvelle commande. Elle montre la première ligne qui diffère, vérifie qu'aucun fichier n'a été ajouté, retiré ou changé, et retire sa copie. Il lui faut le programme Rust : `reference.exe` à la racine ou dans `target/release`, ou `--programme <chemin>`.

Tant que l'outil Node existe, `cargo test --workspace` compare les deux sur les mêmes dossiers (mêmes lignes pour `list`, mêmes noms de dossier pour un même titre).

## Garde-fou

`node verifier.mjs` refuse une vidéo, un fichier de plus de 2 Mo et une vidéo de référence sans lien.
Il tourne sur GitHub à chaque push. Pour qu'il tourne aussi avant chaque commit sur le PC, une fois par clone :

    git config core.hooksPath hooks

Tests : `node --test "test/*.test.mjs"` (il faut ffmpeg ; rien n'est téléchargé, yt-dlp est joué par un faux ; les tests
dans le navigateur ne tournent que si Playwright est installé).
