Library of style references: videos, image collections and reference boards (a board is the board of one
film: the things to create, with starting photos, and the styles to reproduce). Each reference has its kept
images, its transcript and a written style sheet. Other tools come here to fetch a style or what to create.

Calling: reference <command> [arguments] --json answers in JSON, always in the same shape. "reference schema"
gives the exact input and output of every command your role opens. Over MCP there are two tools: "search"
finds commands, "call" runs one or several. The command works whether or not the page of the tool is open.
Say who you are, before or after the command name: --ai <you> --for <code of the tool you work for>
--role <role> --reason "<why, one sentence>". --for always names the tool you serve; --use says what an image
or a group is useful for (describe, group, search). The words you type are English; answers are JSON whose
keys and stored values keep their French names (nom, titre, parallaxe...): read them as they come.
Sentences and errors are in English; --fr, anywhere on the line, gives them in French.

A question for another tool goes through the launcher: suite ask --from RS --to <code> --title "..." "...".
At the start of a session, read what waits for this tool: suite inbox --for RS
Before creating a board for a film, ask the launcher whether the film is already known:
suite film find "<words of the title>". Once the board exists, tie it to its film: suite film link <film code> <board code>

A project here is a reference. Each has a code (RS-P07) that never changes and works wherever a name is asked;
RS-P07/003m12s.jpg names one of its images. A board also answers to the code its film has in the tool it
comes from (SC-P03). For another tool, one call gives everything about a film:
reference show <board or code> --json
It returns "elements" (what to create, each with its photos), "styles" (the references whose style the film
reproduces, each with its style sheet, its images and their folder) and "dossier_images" (where the images are
on this PC). Hand the style sheet and the images to the other tool, never the video.

Roles: read, parallax, animation, map and images read. assistant also proposes and deposits. pilot also
changes the library. With no role you are an assistant. A refused call says which role it needs.
You propose, the person decides: a text you write stays "not reviewed" until the person reviews it, and no role
can mark it reviewed (describe --reviewed). An argument that removes or rewrites something needs pilot:
show --title, show --why, show --images, group --text, group --replace, board --remove,
board --styles, board --origin, clips --remove.
References are private inspiration: nothing is republished. Videos, images and pins come from the Internet
only when the person points at them; if a platform blocks, stop and say so, never retry in a loop.

read (every role)
  list [--in "Category/Folder" | --unsorted]
      the references: name, code, title, author, link, series
  categories
      the categories and their folders, with counts, and how many references wait to be sorted
  images [--in "Category/Folder"] [--source pinterest|video|moi|midjourney|web|fichier]
      the images of a folder by origin: Pinterest, other videos, the person's own photos
  show <name or code>
      one reference in full: kept images, added photos, where its transcript is, its style sheet;
      for a board, its elements, its styles and its origin code
  groups
      the groups and themes: title, text, images
  search [words] [--category style|composition|art-digital] [--use storyboard|parallaxe|texte-video] [--source ...]
      images and groups whose text holds every word; read these lines rather than the files
  credits <board>
      the credit lines to show under the video for photos taken from Wikimedia Commons
  clips <name> [--clip <clip>]
      the animated clips kept from a video as motion models, with ready requests for Studio Image and Studio Motion
  status
      what is installed on this PC for adding videos, and what is missing
  calls [--since <seconds since 1970>]
      the Code mode dashboard: who came, for which tool, on which references, what was taken
  roles
      what each role opens, the tools of the suite, and the line that plugs a tool in

propose (assistant, pilot)
  rate <name> [--score 1-5] [--why "..."]
      proposes the interest score of a reference, 1 (for later) to 5 (to work on first); stays "to review" until the person reviews it
  describe <reference/image.jpg> [--subject "..."] [--composition "..."] [--style "..."] [--art "..."] [--categories a,b] [--use a,b]
      writes the text of one image in four short parts; with the image alone, reads it
  group "<title>" [--images reference/image.jpg,...] [--category style] [--use parallaxe]
      creates a group (images and a text that go together) or adds images to it
  board "<title>" [--elements "Lighthouse=search words,Boats"] [--element "Boats" --images a.jpg,b.jpg]
      creates or completes a reference board, and files its images under an element
  commons <board> --element "<element>" [--words "other words"]
      searches Wikimedia Commons for free photos: number, title, author, licence; nothing is downloaded

deposit (assistant, pilot)
  add <link> [--why "what the person likes"] [--text-only]
      one YouTube or Instagram video becomes a reference; a video already in the library is never added twice
  import [files or image addresses] --name "<collection>" [--source ...] [--element "<element>"]
      images enter a collection, the added photos of a video, or an element of a board
  batch <channel or playlist link> [--words a,b] [--max 20] [--text-only]
      the videos of a channel, in passes of twenty at most; only on the person's word
  sync [names]
      takes the new pins of the Pinterest boards the person linked, once each
  take <board> --element "<element>" --photos 123,456
      files the Commons photos the person chose, with author, licence and source page

edit (changes the library: pilot only)
  sort <names> [--series "<series>"] --in "Category/Folder"
      files references in a category or a folder; no file moves
  category "Category/Folder" [--title "..."] [--thumbnail reference/image.jpg] [--remove]
      creates a category or a folder, changes its title or thumbnail, removes it when empty
  provenance <collection or reference/image.jpg> --source pinterest|midjourney|web|fichier|moi
      says where a collection or an added photo comes from
  rename <code> --title "<new title>"
      renames a project (a board or a reference) by its code: only its title changes, never its code
  cut <name> [--threshold 0.3]
      cuts the video into images again on this PC and keeps ten at most
  capture <name> --second 134.5
      adds the image of one exact second of the video
  transcribe <name>
      writes the transcript again, from the subtitles or by transcribing the audio on this PC
  remove [reference/image.jpg] [--group <group>]
      removes an image from its reference, or removes a group; originals stay on this PC
  link <name> --pinterest <address of a public Pinterest board>
      links a Pinterest board to a reference
  extract <name> --element "<what moves>" --start 134 --end 136.5 [--crop x,y,w,h] [--kind boucle|rotation|deplacement|effet]
      keeps a passage of the video as an animated model: a clip, one drawing per pose, its rhythm
  tune <name> --clip <clip> [--poses 1,3] [--rate 4] [--direction allerRetour|rond] [--note "..."]
      tunes an animated clip: kept poses, drawings per second, direction of the loop
