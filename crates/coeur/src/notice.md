Library of style references: videos, image collections and reference boards (a "planche" is the board of one
film: the things to create, with starting photos, and the styles to reproduce). Each reference has its kept
images, its transcript and a written style sheet. Other tools come here to fetch a style or what to create.

Calling: reference <command> [arguments] --json answers in JSON, always in the same shape. "reference schema"
gives the exact input and output of every command your role opens. Over MCP there are two tools: "chercher"
finds commands, "appeler" runs one. The command works whether or not the page of the tool is open.
Say who you are before the command name: after it, --pour means "useful for" in decrire, grouper, chercher.

A project here is a reference. Each has a code (RS-P07) that never changes and works wherever a name is asked;
RS-P07/003m12s.jpg names one of its images. A planche also answers to the code its film has in the tool it
comes from (SC-P03). For another tool, one call gives everything about a film:
reference fiche <planche or code> --json
It returns "elements" (what to create, each with its photos), "styles" (the references whose style the film
reproduces, each with its style sheet, its images and their folder) and "dossier_images" (where the images are
on this PC). Hand the style sheet and the images to the other tool, never the video.

Roles: lecture, parallaxe, animation, carte and images read. assistant also proposes and deposits. pilote also
changes the library. With no role you are an assistant. A refused call says which role it needs.
You propose, the person decides: a text you write stays "not reviewed" until the person reviews it, and no role
can mark it reviewed (decrire --relu). An argument that removes or rewrites something needs pilote:
fiche --titre, fiche --pourquoi, fiche --images, grouper --texte, grouper --remplacer, planche --retirer,
planche --styles, planche --origine, extraits --retirer.
References are private inspiration: nothing is republished. Videos, images and pins come from the Internet
only when the person points at them; if a platform blocks, stop and say so, never retry in a loop.

lire (read: every role)
  liste [--dans "Category/Folder" | --a-ranger]
      the references: name, code, title, author, link, series
  categories
      the categories and their folders, with counts, and how many references wait to be sorted
  images [--dans "Category/Folder"] [--source pinterest|video|moi|midjourney|web|fichier]
      the images of a folder by origin: Pinterest, other videos, the person's own photos
  fiche <name or code>
      one reference in full: kept images, added photos, where its transcript is, its style sheet;
      for a planche, its elements, its styles and its origin code
  groupes
      the groups and themes: title, text, images
  chercher [words] [--categorie style|composition|art-digital] [--pour storyboard|parallaxe|texte-video] [--source ...]
      images and groups whose text holds every word; read these lines rather than the files
  credits <planche>
      the credit lines to show under the video for photos taken from Wikimedia Commons
  extraits <name> [--extrait <clip>]
      the animated clips kept from a video as motion models, with ready requests for Studio Image and Studio Motion
  etat
      what is installed on this PC for adding videos, and what is missing
  appels [--depuis <seconds since 1970>]
      the Code mode dashboard: who came, for which tool, on which references, what was taken
  roles
      what each role opens, the tools of the suite, and the line that plugs a tool in

proposer (propose: assistant, pilote)
  decrire <reference/image.jpg> [--sujet "..."] [--composition "..."] [--style "..."] [--art "..."] [--categories a,b] [--pour a,b]
      writes the text of one image in four short parts; with the image alone, reads it
  grouper "<title>" [--images reference/image.jpg,...] [--categorie style] [--pour parallaxe]
      creates a group (images and a text that go together) or adds images to it
  planche "<title>" [--elements "Lighthouse=search words,Boats"] [--element "Boats" --images a.jpg,b.jpg]
      creates or completes a reference board, and files its images under an element
  commons <planche> --element "<element>" [--mots "other words"]
      searches Wikimedia Commons for free photos: number, title, author, licence; nothing is downloaded

deposer (deposit: assistant, pilote)
  ajouter <link> [--pourquoi "what the person likes"] [--textes]
      one YouTube or Instagram video becomes a reference; a video already in the library is never added twice
  importer [files or image addresses] --nom "<collection>" [--source ...] [--element "<element>"]
      images enter a collection, the added photos of a video, or an element of a planche
  lot <channel or playlist link> [--mots a,b] [--max 20] [--textes]
      the videos of a channel, in passes of twenty at most; only on the person's word
  synchroniser [names]
      takes the new pins of the Pinterest boards the person linked, once each
  prendre <planche> --element "<element>" --photos 123,456
      files the Commons photos the person chose, with author, licence and source page

monter (change the library: pilote only)
  ranger <names> [--serie "<series>"] --dans "Category/Folder"
      files references in a category or a folder; no file moves
  categorie "Category/Folder" [--titre "..."] [--miniature reference/image.jpg] [--retirer]
      creates a category or a folder, changes its title or thumbnail, removes it when empty
  provenance <collection or reference/image.jpg> --source pinterest|midjourney|web|fichier|moi
      says where a collection or an added photo comes from
  decouper <name> [--seuil 0.3]
      cuts the video into images again on this PC and keeps ten at most
  capturer <name> --seconde 134.5
      adds the image of one exact second of the video
  transcrire <name>
      writes the transcript again, from the subtitles or by transcribing the audio on this PC
  retirer [reference/image.jpg] [--groupe <group>]
      removes an image from its reference, or removes a group; originals stay on this PC
  lier <name> --tableau <address of a public Pinterest board>
      links a Pinterest board to a reference
  extraire <name> --element "<what moves>" --debut 134 --fin 136.5 [--cadre x,y,w,h] [--genre boucle|rotation|deplacement|effet]
      keeps a passage of the video as an animated model: a clip, one drawing per pose, its rhythm
  regler <name> --extrait <clip> [--poses 1,3] [--cadence 4] [--sens allerRetour|rond] [--note "..."]
      tunes an animated clip: kept poses, drawings per second, direction of the loop
