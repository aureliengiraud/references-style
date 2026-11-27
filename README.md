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

Le plus simple : double-cliquer `ouvrir-la-page.cmd`. La page s'ouvre dans le navigateur : coller un lien, attendre,
puis lire la vidéo, capturer ou décocher des images, enregistrer.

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

## Garde-fou

`node verifier.mjs` refuse une vidéo, un fichier de plus de 2 Mo et une référence sans lien.
Il tourne sur GitHub à chaque push. Pour qu'il tourne aussi avant chaque commit sur le PC, une fois par clone :

    git config core.hooksPath hooks

Tests : `node --test test/verifier.test.mjs test/reference.test.mjs` (il faut ffmpeg ; rien n'est téléchargé, yt-dlp est joué par un faux).
