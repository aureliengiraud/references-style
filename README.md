# Références de style

Les vidéos YouTube et Instagram dont le style sert de référence pour Studio Vidéo.
Dépôt privé : les vidéos appartiennent à leurs auteurs, on s'inspire d'un style, on ne republie rien.

## Ce qui est ici, ce qui n'y est pas

| Ici (léger) | Sur le PC seulement (lourd) |
|---|---|
| `references/<nom>/reference.json` : lien, auteur, plateforme, date, pourquoi | `C:\Users\Aurelien\Parallaxes\references\<nom>\video.mkv` |
| `references/<nom>/transcript.md` | |
| `references/<nom>/style.md` : la fiche de style | |
| `references/<nom>/images/` : dix images clés au plus, en JPEG | |

Le lien de `reference.json` permet de retélécharger la vidéo.

## Ajouter une référence

1. Copier `references/_modele` sous un nom court en minuscules, par exemple `references/vox-cartes`.
2. Remplir `reference.json`, coller le transcript, déposer les images, écrire `style.md`.
3. Commit, push.

## Garde-fou

`node verifier.mjs` refuse une vidéo, un fichier de plus de 2 Mo et une référence sans lien.
Il tourne sur GitHub à chaque push. Pour qu'il tourne aussi avant chaque commit sur le PC, une fois par clone :

    git config core.hooksPath hooks

Tests du garde-fou : `node --test test/verifier.test.mjs`.
