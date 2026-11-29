---
name: reference-style
description: Ajoute une vidéo YouTube ou Instagram à la bibliothèque de références de style (fiche, transcript, images clés) ou les vidéos d'une chaîne YouTube par lots (textes seuls ou vidéos), range des images dans une collection (un artiste, Pinterest, Midjourney, une image envoyée), garde un extrait animé d'une vidéo comme modèle (ses poses, sa cadence, les demandes pour Studio Image et Studio Motion), tient une planche de référence (les éléments d'une vidéo et leurs photos, Wikimedia Commons), écrit le texte d'une image, crée des groupes et des thèmes, cherche dans la bibliothèque. À utiliser quand Aurelien donne le lien d'une vidéo ou une image dont il aime le style, nomme un artiste, veut des photos d'un lieu ou d'un objet pour une vidéo, ou demande de s'inspirer d'une référence.
---

# Références de style

Tout passe par une commande, lancée à la racine de ce dépôt. Elle ne demande que Node.

## Ajouter une vidéo

    node outil/reference.mjs ajouter "<lien>" --pourquoi "<ce qu'Aurelien aime, s'il l'a dit>"

Elle récupère la vidéo (yt-dlp), écrit la fiche et le transcript, découpe une image par plan (ffmpeg) et en garde dix.
La dernière ligne donne le dossier de la référence. En cas de panne, elle dit le geste à faire : le répéter à Aurelien tel quel.
Une vidéo déjà là est refusée (« Déjà dans la bibliothèque : <nom> »), quelle que soit la forme du lien : ne pas contourner, lui dire où elle est.

## Les textes seulement, une chaîne par lots

    node outil/reference.mjs ajouter "<lien>" --textes
    node outil/reference.mjs lot "<lien d'une chaîne ou d'une liste de lecture YouTube>" [--mots map,geolayers] [--textes] [--max 20] [--serie "<nom de la série>"]

- `--textes` : la fiche et le transcript, sans la vidéo ni ses images. Redonner le lien sans `--textes` fait venir la vidéo.
- `lot` rend une ligne par vidéo prise, puis un bilan : trouvées, ajoutées, déjà là, restent à prendre. Ce qui est déjà là
  n'est pas refait : relancer la même commande reprend la suite. `--max 0` compte sans rien prendre.
- Un lot ne se lance que sur le mot d'Aurelien, qui dit ce qu'il prend (les textes ou les vidéos, quelle chaîne, quels mots).
- La ligne « Arrêt » veut dire que la plateforme bloque : s'arrêter, le lui dire, ne pas relancer tout seul et ne
  rien essayer d'autre (ni autre outil, ni cookies, ni session de navigateur).

## Lire une référence

`node outil/reference.mjs liste` donne les noms. Dans `references/<nom>/` :

- `reference.json` : lien, auteur, durée, et `pourquoi` (ce qu'Aurelien aime : c'est la consigne la plus importante).
- `transcript.md` : le texte, un paragraphe par minute (`**3:00**`).
- `images/` : dix images au plus. Le nom dit l'instant : `003m12s.jpg` est à 3 min 12 s. Les regarder avec le transcript de la même minute.
- `style.md` : la fiche de style. Si elle n'est encore que le modèle, la remplir à partir des images et du transcript (palette en codes hexadécimaux, typo, cadrage, rythme, son, idées à reprendre).

Pour reprendre un style ailleurs, donner à l'autre outil `style.md` et les images, pas la vidéo.

## Ranger des images : la collection

    node outil/reference.mjs importer <fichiers ou dossiers> --nom "Jamie Jones" --source web --auteur "Jamie Jones"

Sources : `pinterest`, `midjourney`, `web`, `fichier`. Sans chemin, la commande prend les images du dossier
`Parallaxes\references\_a-trier\` et le vide. Le dépôt reçoit un JPEG léger, l'original reste sur le PC.
Une image qu'Aurelien envoie se range ainsi, dans la collection qu'il nomme (lui demander laquelle s'il ne le dit pas).
L'outil ne cherche aucune image en ligne (sauf sur Wikimedia Commons, pour une planche) : c'est Aurelien qui choisit. Une adresse `https://…` d'image qu'il donne
se passe à la place d'un fichier : l'image est téléchargée (jpg, png ou webp, 30 Mo au plus) et l'adresse devient son
lien d'origine. Dans la page, il peut aussi glisser une image du web dans une fiche, ou la copier et faire Ctrl+V.

Un tableau Pinterest d'Aurelien se lie à une référence, puis une commande prend ses nouvelles images, jamais deux fois
la même (une ligne par référence ; sans nom, tous les tableaux liés) :

    node outil/reference.mjs lier <nom> https://www.pinterest.com/<compte>/<tableau>/
    node outil/reference.mjs synchroniser [nom…]

gallery-dl lit le tableau, qui doit être public. Ne lier que les tableaux qu'il désigne ; ne rien lancer en boucle.

Avec le nom d'une vidéo (`--nom <nom de la vidéo>`), les images entrent dans sa fiche comme photos choisies.

    node outil/reference.mjs retirer <reference/image.jpg>
    node outil/reference.mjs renommer <nom> "<nouveau titre>"

`retirer` ôte l'image du dépôt, de ses textes et des groupes (l'original reste sur le PC). `renommer` change le titre
et le nom du dossier, les groupes suivent : ne jamais renommer un dossier à la main, les liens des groupes casseraient.
Le titre est le choix d'Aurelien : proposer, ne renommer que s'il le demande.

## Les extraits animés : un mouvement gardé comme modèle

Quand Aurelien veut garder ce qui bouge dans une vidéo de référence (un personnage en quelques dessins, une roue qui
tourne, de la fumée ajoutée) pour le refaire avec ses dessins :

    node outil/reference.mjs extraire <nom> "<élément>" --debut 134 --fin 136.5 [--cadre x,y,largeur,hauteur] [--genre boucle|rotation|deplacement|effet]
    node outil/reference.mjs regler <nom> <extrait> [--poses 01,03] [--cadence 4] [--sens allerRetour|rond] [--note "…"]
    node outil/reference.mjs extraits <nom> [extrait]

- `extraire` rend une ligne (le nombre de poses, la cadence, la durée) et le dossier de l'extrait, sur le PC, à côté
  de la vidéo : `clip.mkv`, `poses/01.png…`, `extrait.json`. La vidéo doit être sur le PC ; 20 secondes au plus.
- `rotation` et `deplacement` ne gardent qu'un dessin. `--remplacer` refait un extrait du même nom ;
  `extraire <nom> --retirer <extrait>` le retire.
- `extraits <nom> <extrait>` rend les demandes prêtes pour Studio Image, Studio Motion et la rotoscopie : les donner
  telles quelles à Aurelien, c'est lui qui les colle dans ses outils. La rotoscopie ne sert que s'il veut détourer le modèle.
- Le cadre et le passage se choisissent mieux à l'œil : dans la page, la fiche de la vidéo mène à « Extraits animés ».
- Un extrait est un modèle : les images de la vidéo d'origine ne vont jamais dans son film.

## La planche de référence : les éléments d'une vidéo

Quand Aurelien veut réunir des photos de ce qu'une vidéo montre (un lieu, un bâtiment, un objet), c'est une planche,
pas une collection de style. Une ligne ou quelques lignes par commande :

    node outil/reference.mjs planche "<titre>" "Élément" "Élément=mots cherchés"…      (crée ou complète ; --retirer "Élément")
    node outil/reference.mjs commons <planche> "<élément>" [autres mots…]               (numéro, titre, auteur, licence, taille)
    node outil/reference.mjs commons <planche> "<élément>" --prendre 123,456            (20 photos au plus à la fois)
    node outil/reference.mjs importer <fichier ou https://…> --nom "<titre>" --element "<élément>"
    node outil/reference.mjs credits <planche>

- `commons` cherche sur Wikimedia Commons : photos sous licence libre, auteur et licence gardés. Lire les lignes,
  proposer des numéros à Aurelien ; ne prendre (`--prendre`) que ce qu'il a choisi. Dans la page, il coche lui-même.
- Google Images : l'outil n'y cherche rien et n'y prend rien. La page ouvre les recherches ; Aurelien glisse ou colle
  l'image, qui va dans l'élément en cours. Une image qu'il envoie se range avec `importer … --element`.
- Les photos de Commons se montrent dans la vidéo avec leurs crédits (`credits`). Celles du web sont des modèles.

## Le texte d'une image, les groupes, la recherche

    node outil/reference.mjs decrire <reference/image.jpg> --sujet "…" --composition "…" --style "…" --art "…" --categorie style,composition --pour parallaxe
    node outil/reference.mjs grouper "<titre>" <reference/image.jpg…> --categorie style --pour storyboard --texte "…"
    node outil/reference.mjs chercher <mots> [--categorie …] [--pour …] [--source …]
    node outil/reference.mjs groupes

- Le texte d'une image a quatre parties : `sujet` (ce qu'on voit), `composition` (cadrage, plans, lignes), `style`
  (lumière, couleurs, ambiance), `art` (la technique : photo, peinture numérique, 3D, trait…). Une phrase courte chacune.
- Catégories : `style`, `composition`, `art-digital`. Usages : `storyboard`, `parallaxe`, `texte-video`.
- Un groupe relie des images et un texte ; sans image, c'est un thème tiré d'un transcript. Un thème par idée, rangé
  dans une catégorie, avec le ou les usages auxquels il sert.
- Ne jamais passer `--relu` : c'est la marque d'Aurelien, qu'il met lui-même dans la page. L'IA propose, il décide.
- `chercher` rend une ligne par image (`image`, son nom, son sujet) ou par groupe : lire ces lignes, pas les fichiers.

## Économiser les tokens

- Lire `style.md` d'abord. N'ouvrir les images et le transcript que si la fiche est encore le modèle, ou s'il faut un détail qu'elle ne donne pas : regarder dix images coûte bien plus cher que lire la fiche.
- Plusieurs images à décrire ou plusieurs groupes : un seul programme qui importe `decrire`, `grouper`, `bibliotheque`
  depuis `./outil/reference.mjs`, boucle, et ne rend qu'un compte (tant d'images décrites, tant de groupes).
- Toute une chaîne : la commande `lot`, pas une boucle écrite à la main.
- Plusieurs liens : les traiter dans un seul programme qui boucle sur la commande et ne rend qu'un résumé (nom, nombre de lignes, nombre d'images, pannes), au lieu de lire la sortie de chaque appel. Les fonctions s'importent aussi : `import { ajouter, references } from './outil/reference.mjs'`.
- Un ajout peut dépasser dix minutes (longue vidéo, transcription Whisper) : le lancer en arrière-plan plutôt que d'attendre.

## Autres commandes

- `node outil/reference.mjs decouper <nom> --seuil 0.2` : refaire les images (seuil plus bas, plus d'images).
- `node outil/reference.mjs transcrire <nom>` : refaire le transcript (sous-titres, sinon Whisper).
- `node outil/reference.mjs etat` : ce qui est installé, ce qui manque.
- `node outil/reference.mjs ui` : la page où Aurelien lit la vidéo, choisit lui-même les images, cherche, regroupe et relit les textes. S'il a choisi des images, ne pas redécouper sans qu'il le demande ; s'il a relu un texte, ne pas le réécrire.

## Règles

- La vidéo reste sur le PC (`Parallaxes\references\<nom>\`), jamais dans Git : `node verifier.mjs` le refuse.
- Usage privé : on s'inspire d'un style, on ne republie ni la vidéo ni ses images.
- Rien ne s'installe sur le PC (yt-dlp, Deno, ffmpeg, modèle Whisper) sans le mot d'Aurelien.
- Après un ajout : `node verifier.mjs`, puis un commit en français. Le push attend son accord.
