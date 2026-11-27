---
name: reference-style
description: Ajoute une vidéo YouTube ou Instagram à la bibliothèque de références de style (fiche, transcript, images clés), ou relit une référence pour en décrire ou en reprendre le style. À utiliser quand Aurelien donne le lien d'une vidéo dont il aime le style, ou demande de s'inspirer d'une référence.
---

# Références de style

Tout passe par une commande, lancée à la racine de ce dépôt. Elle ne demande que Node.

## Ajouter une vidéo

    node outil/reference.mjs ajouter "<lien>" --pourquoi "<ce qu'Aurelien aime, s'il l'a dit>"

Elle récupère la vidéo (yt-dlp), écrit la fiche et le transcript, découpe une image par plan (ffmpeg) et en garde dix.
La dernière ligne donne le dossier de la référence. En cas de panne, elle dit le geste à faire : le répéter à Aurelien tel quel.

## Lire une référence

`node outil/reference.mjs liste` donne les noms. Dans `references/<nom>/` :

- `reference.json` : lien, auteur, durée, et `pourquoi` (ce qu'Aurelien aime : c'est la consigne la plus importante).
- `transcript.md` : le texte, un paragraphe par minute (`**3:00**`).
- `images/` : dix images au plus. Le nom dit l'instant : `003m12s.jpg` est à 3 min 12 s. Les regarder avec le transcript de la même minute.
- `style.md` : la fiche de style. Si elle n'est encore que le modèle, la remplir à partir des images et du transcript (palette en codes hexadécimaux, typo, cadrage, rythme, son, idées à reprendre).

Pour reprendre un style ailleurs, donner à l'autre outil `style.md` et les images, pas la vidéo.

## Économiser les tokens

- Lire `style.md` d'abord. N'ouvrir les images et le transcript que si la fiche est encore le modèle, ou s'il faut un détail qu'elle ne donne pas : regarder dix images coûte bien plus cher que lire la fiche.
- Plusieurs liens : les traiter dans un seul programme qui boucle sur la commande et ne rend qu'un résumé (nom, nombre de lignes, nombre d'images, pannes), au lieu de lire la sortie de chaque appel. Les fonctions s'importent aussi : `import { ajouter, references } from './outil/reference.mjs'`.
- Un ajout peut dépasser dix minutes (longue vidéo, transcription Whisper) : le lancer en arrière-plan plutôt que d'attendre.

## Autres commandes

- `node outil/reference.mjs decouper <nom> --seuil 0.2` : refaire les images (seuil plus bas, plus d'images).
- `node outil/reference.mjs transcrire <nom>` : refaire le transcript (sous-titres, sinon Whisper).
- `node outil/reference.mjs etat` : ce qui est installé, ce qui manque.
- `node outil/reference.mjs ui` : la page où Aurelien lit la vidéo et choisit lui-même les images. S'il a choisi, ne pas redécouper sans qu'il le demande.

## Règles

- La vidéo reste sur le PC (`Parallaxes\references\<nom>\`), jamais dans Git : `node verifier.mjs` le refuse.
- Usage privé : on s'inspire d'un style, on ne republie ni la vidéo ni ses images.
- Rien ne s'installe sur le PC (yt-dlp, Deno, ffmpeg, modèle Whisper) sans le mot d'Aurelien.
- Après un ajout : `node verifier.mjs`, puis un commit en français. Le push attend son accord.
