#!/usr/bin/env node
// Outil « reference » : un lien YouTube ou Instagram devient une référence de style.
// La vidéo reste sur le PC ; la fiche, le transcript et dix images au plus vont dans ce dépôt.
// Node seul, aucune dépendance. Briques appelées : yt-dlp (Unlicense), Deno (MIT, pour YouTube), ffmpeg.
// Usage privé : on s'inspire d'un style, on ne republie pas la vidéo.

import { spawn } from 'node:child_process';
import { copyFileSync, createReadStream, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { homedir, tmpdir } from 'node:os';
import { basename, extname, join, relative, resolve } from 'node:path';
import { pipeline } from 'node:stream';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

/** Le dépôt (léger, dans Git) et le dossier des vidéos (lourd, sur le PC seulement). */
const DEPOT = process.env.REFERENCES_DEPOT ?? fileURLToPath(new URL('..', import.meta.url));
const VIDEOS = process.env.REFERENCES_VIDEOS ?? join(homedir(), 'Parallaxes', 'references');
const YT_DLP = process.env.YT_DLP ?? 'yt-dlp';
const GALLERY_DL = process.env.GALLERY_DL ?? 'gallery-dl';
const FFMPEG = process.env.FFMPEG ?? 'ffmpeg';
const COMMONS = process.env.COMMONS ?? 'https://commons.wikimedia.org/w/api.php';
// Wikimedia demande aux outils de se nommer (un nom à eux, pas celui d'un navigateur). Aucun détail personnel ici :
// si Commons réclame un contact, REFERENCES_AGENT permet d'en donner un sans toucher au code.
const AGENT = process.env.REFERENCES_AGENT ?? 'references-style/1.0 (outil personnel de planches de reference)';
const MAX_IMAGES = 10;

/** Une panne dite simplement, avec le geste qui la répare. */
export class Souci extends Error {
  constructor(message, geste = '', statut = 400) {
    super(message);
    this.geste = geste;
    this.statut = statut; // pour la page locale : 404 quand la chose demandée n'existe pas
  }
}

const YOUTUBE = ['youtu.be', 'youtube.com', 'www.youtube.com', 'm.youtube.com'];
const INSTAGRAM = ['instagram.com', 'www.instagram.com'];

/** « youtube » ou « instagram » pour un lien https vers l'un des deux ; tout le reste est refusé. */
export function plateforme(lien) {
  const l = String(lien ?? '').trim();
  const u = /\s/.test(l) ? null : URL.parse(l);
  if (u?.protocol === 'https:' && !u.port && !u.username && !u.password) {
    if (YOUTUBE.includes(u.hostname)) return 'youtube';
    if (INSTAGRAM.includes(u.hostname)) return 'instagram';
  }
  throw new Souci(`Lien refusé : ${l}`, 'Donne un seul lien https vers une vidéo YouTube (youtube.com, youtu.be) ou Instagram (instagram.com).');
}

const sansAccent = (texte) => String(texte ?? '').normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/** Un nom de dossier : minuscules, chiffres et tirets, 60 caractères au plus. */
export function slug(texte) {
  const s = sansAccent(texte).replace(/[^a-z0-9]+/g, '-').slice(0, 60).replace(/^-+|-+$/g, '');
  return s || 'reference';
}

/** La ligne de commande yt-dlp : une seule vidéo, en MKV, ses sous-titres et sa fiche ; la configuration du PC est ignorée. « textes » : sans la vidéo. */
export function argumentsYtDlp(lien, dir, hauteurMax = 1080, { textes = false } = {}) {
  return [
    '--ignore-config', '--no-playlist', '--no-progress', ...(textes ? ['--skip-download'] : []),
    '--ignore-errors', // des sous-titres refusés ne font pas perdre la vidéo ; la réussite se juge au fichier
    '-S', `res:${hauteurMax}`, '--merge-output-format', 'mkv', '--remux-video', 'mkv',
    '--write-subs', '--write-auto-subs', '--sub-langs', 'fr.*,en.*', '--sub-format', 'vtt',
    '--write-info-json', '-o', `${dir}/video.%(ext)s`,
    '--', lien, // après « -- », yt-dlp ne lit plus d'option : un lien ne peut pas en glisser une
  ];
}

/** Ce que yt-dlp a dit en échouant, traduit. Deno d'abord : sans lui, YouTube refuse pour d'autres raisons apparentes. */
export function erreurYtDlp(code, lignes) {
  const dit = (motif) => motif.test(lignes.join('\n'));
  if (dit(/No supported JavaScript runtime/i))
    return new Souci("yt-dlp n'a pas trouvé Deno, le petit moteur JavaScript dont YouTube a besoin.", 'Installe-le : winget install DenoLand.Deno, puis rouvre le terminal.');
  if (dit(/ffmpeg (is )?not (installed|found)|ffprobe and ffmpeg not found/i))
    return new Souci("yt-dlp n'a pas trouvé ffmpeg pour assembler la vidéo.", 'Installe-le : winget install Gyan.FFmpeg, puis rouvre le terminal.');
  if (dit(/Private video|video is private/i))
    return new Souci('La vidéo est privée : seuls son auteur et ses invités peuvent la lire.', 'Choisis une autre vidéo.');
  // Avant le blocage : une vidéo réservée le restera, réessayer plus tard n'y change rien.
  if (dit(/members-only|Join this channel|confirm your age|age-restricted/i))
    return new Souci('La vidéo est réservée aux membres de la chaîne ou à un public connecté.', 'Choisis une autre vidéo.');
  if (dit(/Sign in to confirm|HTTP Error 429|Too Many Requests|rate-limit|login required|HTTP Error 403/i))
    return new Souci('La plateforme bloque le téléchargement : elle demande une connexion ou limite les robots.',
      "Réessaie dans une heure. En attendant, l'extension « Transcript YouTube en un clic » copie le transcript sans rien télécharger.", 429); // 429 : c'est ce qui arrête un lot
  if (dit(/Video unavailable|has been removed|does not exist|HTTP Error 404/i))
    return new Souci('Vidéo introuvable ou retirée par son auteur.', 'Vérifie le lien dans le navigateur.');
  const derniere = lignes.findLast((l) => l.startsWith('ERROR')) ?? lignes.at(-1) ?? 'aucun message';
  return new Souci(`yt-dlp a échoué (code ${code}) : ${derniere}`, 'Mets yt-dlp à jour (winget upgrade yt-dlp.yt-dlp) : YouTube change souvent et une ancienne version casse.');
}

const ENTITES = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ' };
const sansEntites = (s) => s.replace(/&(#x?[0-9a-f]+|\w+);/gi, (tout, e) =>
  e[0] !== '#' ? ENTITES[e.toLowerCase()] ?? tout : String.fromCodePoint(e[1].toLowerCase() === 'x' ? parseInt(e.slice(2), 16) : Number(e.slice(1))));

/** Des sous-titres (WebVTT ou SRT) deviennent des lignes { t, texte } : sans en-tête ni balises ; une phrase répétée n'est gardée qu'une fois. */
export function transcript(sousTitres) {
  const brutes = String(sousTitres).split(/\r?\n/).map((l) => l.trim());
  const lignes = [];
  let t = 0;
  brutes.forEach((l, i) => {
    const debut = l.match(/^(?:(\d+):)?(\d\d):(\d\d)[.,](\d+)\s+-->/);
    if (debut) { t = Number(debut[1] ?? 0) * 3600 + Number(debut[2]) * 60 + Number(`${debut[3]}.${debut[4]}`); return; }
    if (!l || l.startsWith('WEBVTT') || /^(Kind|Language):/.test(l)) return;
    if (/^\d+$/.test(l) && brutes[i + 1]?.includes('-->')) return; // le numéro d'un bloc SRT
    const texte = sansEntites(l.replace(/<[^>]+>/g, '')).replace(/\s+/g, ' ').trim();
    if (texte && lignes.at(-1)?.texte !== texte) lignes.push({ t, texte });
  });
  return lignes;
}

/** Le transcript prêt pour Markdown : un paragraphe par minute, la minute en gras devant. */
export function parMinute(lignes) {
  const minutes = Map.groupBy(lignes, (l) => Math.floor(l.t / 60));
  return [...minutes].map(([m, ls]) => `**${m}:00** ${ls.map((l) => l.texte).join(' ')}`);
}

/** Les secondes des images gardées, lues dans le journal de ffmpeg (filtre showinfo). */
export function tempsDesPlans(journal) {
  return [...String(journal).matchAll(/showinfo.*pts_time:([\d.]+)/g)].map((m) => Number(m[1]));
}

/** Le nom d'une image dit où elle est dans la vidéo : 62 min 05 s donne 062m05s.jpg. */
export function nomImage(t) {
  const s = Math.floor(t);
  return `${String(Math.floor(s / 60)).padStart(3, '0')}m${String(s % 60).padStart(2, '0')}s.jpg`;
}

export function secondes(nom) {
  const [, m, s] = nom.match(/^(\d+)m(\d\d)s\.jpg$/) ?? [];
  return Number(m) * 60 + Number(s);
}

/** Au plus max éléments, pris à intervalles réguliers, le premier et le dernier compris. */
export function repartir(liste, max) {
  if (liste.length <= max) return [...liste];
  return Array.from({ length: max }, (_, i) => liste[Math.round((i * (liste.length - 1)) / (max - 1))]);
}

const INSTALLER = {
  ffmpeg: 'Installe-le : winget install Gyan.FFmpeg, puis rouvre le terminal.',
  'yt-dlp': 'Installe yt-dlp et Deno : winget install yt-dlp.yt-dlp puis winget install DenoLand.Deno, et rouvre le terminal.',
  'gallery-dl': 'Installe-le : winget install mikf.gallery-dl, puis rouvre le terminal et relance la page.',
};

/** Lance un programme sans passer par un shell (aucun argument n'est réinterprété) et rend son code et tout ce qu'il a écrit (stdout : sans ses avertissements). */
function lancer(programme, args, { quoi = programme, cwd, surLigne } = {}) {
  return new Promise((ok, ko) => {
    const p = spawn(programme, args, { cwd, windowsHide: true });
    let sortie = '', stdout = '';
    for (const flux of [p.stdout, p.stderr]) flux.setEncoding('utf8').on('data', (d) => {
      sortie += d;
      if (flux === p.stdout) stdout += d;
      if (surLigne) for (const l of d.split(/\r?\n/)) if (l.trim()) surLigne(l.trim());
    });
    p.on('error', () => ko(new Souci(`${quoi} introuvable (${programme}).`, INSTALLER[quoi] ?? '')));
    p.on('close', (code) => ok({ code, sortie, stdout }));
  });
}

/**
 * Découpe la vidéo en images dans dir : la première image, puis une à chaque changement de plan, et au moins une
 * toutes les 30 secondes quand le plan ne change pas. Jamais deux images dans la même seconde. Rend les noms, triés.
 */
export async function decouper(video, dir, { ffmpeg = FFMPEG, seuil = 0.3 } = {}) {
  if (!(Number(seuil) > 0)) throw new Souci(`Seuil refusé : ${seuil}`, 'Donne un nombre entre 0.05 et 1 ; 0.3 convient à la plupart des vidéos.');
  seuil = Number(seuil); // il entre dans une expression de ffmpeg : un nombre, rien d'autre
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  const choix = `eq(n,0)+gt(scene,${seuil})*gte(t-prev_selected_t,1)+gte(t-prev_selected_t,30)`;
  const { code, sortie } = await lancer(ffmpeg, ['-hide_banner', '-nostats', '-i', video, '-an',
    '-vf', `select='${choix}',showinfo,scale=-2:'min(720,ih)'`, '-fps_mode', 'vfr', '-q:v', '3', join(dir, 'plan-%05d.jpg')], { quoi: 'ffmpeg' });
  const temps = tempsDesPlans(sortie);
  if (code !== 0 || !temps.length) throw new Souci(`ffmpeg n'a pas pu découper ${video} : ${sortie.trim().split('\n').at(-1)}`, 'Vérifie que la vidéo se lit, puis relance.');
  // ponytail: l'image est la première du plan, parfois en plein fondu ; viser le milieu du plan si ça gêne.
  return temps.map((t, i) => {
    renameSync(join(dir, `plan-${String(i + 1).padStart(5, '0')}.jpg`), join(dir, nomImage(t)));
    return nomImage(t);
  });
}

const lireJson = (fichier) => { try { return JSON.parse(readFileSync(fichier, 'utf8')); } catch { return null; } };

/** Les références du dépôt, avec leur fiche ; le modèle n'en est pas une. */
export function references(depot = DEPOT) {
  const dir = join(depot, 'references');
  return readdirSync(dir, { withFileTypes: true }).filter((d) => d.isDirectory() && d.name !== '_modele')
    .map((d) => ({ ...lireJson(join(dir, d.name, 'reference.json')), nom: d.name }));
}

/** Récupère la vidéo dans dir avec yt-dlp (ses sous-titres et sa fiche arrivent à côté) ; rend son chemin et de quoi remplir la fiche. « textes » : les sous-titres et la fiche, sans la vidéo. */
export async function telecharger(lien, dir, { ytDlp = YT_DLP, ffmpeg = FFMPEG, dire = () => {}, textes = false } = {}) {
  const { code, sortie } = await lancer(ytDlp, argumentsYtDlp(lien, dir, 1080, { textes }), {
    quoi: 'yt-dlp', surLigne: (l) => { if (/^(WARNING|ERROR)|^\[(download|Merger|VideoRemuxer)\]/.test(l)) dire(l); },
  });
  const video = join(dir, 'video.mkv');
  // En textes seulement, la plateforme laisse parfois passer la fiche et refuse les sous-titres : c'est un blocage, pas une vidéo muette.
  const refuses = textes && !sousTitres(dir) && /HTTP Error 429|Too Many Requests/i.test(sortie);
  if (!existsSync(textes ? join(dir, 'video.info.json') : video) || refuses) throw erreurYtDlp(code, sortie.split(/\r?\n/).filter((l) => l.trim()).slice(-30));
  const fiche = lireJson(join(dir, 'video.info.json')) ?? {};
  // Instagram ne donne pas de titre (« Video by compte ») : le début de la légende en tient lieu.
  const legende = String(fiche.description ?? '').split('\n').map((l) => l.trim()).find(Boolean);
  const titre = /^Video by /.test(fiche.title ?? '') && legende ? legende.slice(0, 80) : fiche.title ?? '';
  // « page » : l'adresse que la plateforme donne à cette vidéo, quelle que soit la forme du lien reçu.
  return { video, titre, auteur: fiche.uploader ?? fiche.channel ?? '', duree: Math.round(fiche.duration ?? (textes ? 0 : await duree(video, ffmpeg))), page: fiche.webpage_url };
}

/** La durée d'une vidéo en secondes, lue par ffmpeg quand la plateforme ne la donne pas ; 0 s'il ne la dit pas non plus. */
async function duree(video, ffmpeg) {
  const { sortie } = await lancer(ffmpeg, ['-hide_banner', '-i', video], { quoi: 'ffmpeg' }).catch(() => ({ sortie: '' }));
  const [, h, m, s] = sortie.match(/Duration: (\d+):(\d\d):(\d\d(?:\.\d+)?)/) ?? [];
  return h === undefined ? 0 : h * 3600 + m * 60 + Number(s);
}

/** Les meilleurs sous-titres rapportés par yt-dlp : ceux de la langue de la vidéo (les autres sont des traductions automatiques), puis français, puis anglais. */
function sousTitres(dir) {
  const langue = lireJson(join(dir, 'video.info.json'))?.language;
  const rang = (f) => (langue && f.startsWith(`video.${langue}`) ? 0 : f.includes('-orig') ? 1 : f.startsWith('video.fr') ? 2 : f.startsWith('video.en') ? 3 : 4);
  const choix = (existsSync(dir) ? readdirSync(dir) : []).filter((f) => /^video\..+\.vtt$/.test(f)).sort((a, b) => rang(a) - rang(b) || a.length - b.length)[0];
  return choix && join(dir, choix);
}

/** Le modèle Whisper : un fichier ggml-*.bin de whisper.cpp dans le dossier « modeles », à côté de celui des vidéos. */
function modeleWhisper(videos) {
  const modeles = join(videos, '..', 'modeles');
  const trouve = existsSync(modeles) ? readdirSync(modeles).find((f) => /^ggml-.+\.bin$/.test(f)) : undefined;
  return { modeles, modele: process.env.WHISPER_MODELE ?? (trouve && join(modeles, trouve)) };
}

/**
 * Transcrit l'audio avec Whisper, le filtre de ffmpeg (depuis ffmpeg 8, dans la version complète « Gyan.FFmpeg »).
 * Le modèle est un fichier ggml de whisper.cpp posé dans le dossier « modeles », à côté de celui des vidéos. Rend le SRT écrit.
 */
async function ecouter(nom, { videos, ffmpeg = FFMPEG, dire }) {
  const dir = join(videos, nom);
  const { modeles, modele } = modeleWhisper(videos);
  if (!modele) throw new Souci("la vidéo n'a pas de sous-titres, et il n'y a pas de modèle Whisper pour transcrire l'audio.",
    `Pose un modèle ggml de whisper.cpp (par exemple ggml-large-v3-turbo-q5_0.bin, environ 550 Mo, sur https://huggingface.co/ggerganov/whisper.cpp) dans ${modeles}, puis lance : transcrire ${nom}`);
  // Dans un filtre ffmpeg, « : » et « \ » ont un sens : les chemins sont donc relatifs au dossier de la vidéo, avec des « / ».
  const relatif = relative(dir, modele).replaceAll('\\', '/');
  if (/[:']/.test(relatif)) throw new Souci(`le modèle Whisper doit être sur le même disque que les vidéos, sans apostrophe dans son chemin : ${modele}`, `Déplace-le dans ${modeles}.`);
  const langue = lireJson(join(dir, 'video.info.json'))?.language?.match(/^[a-z]{2}/)?.[0] ?? 'auto';
  dire(`Pas de sous-titres : je transcris l'audio (Whisper, ${basename(modele)}). Compte quelques minutes…`);
  rmSync(join(dir, 'video.whisper.srt'), { force: true });
  const { code, sortie } = await lancer(ffmpeg, ['-hide_banner', '-nostats', '-i', 'video.mkv', '-vn',
    '-af', `whisper=model='${relatif}':language=${langue}:queue=20:destination='video.whisper.srt':format=srt`, '-f', 'null', '-'], { quoi: 'ffmpeg', cwd: dir });
  if (/No such filter: '?whisper/.test(sortie)) throw new Souci("ce ffmpeg ne sait pas transcrire : Whisper n'est pas dedans.", 'Installe la version complète : winget install Gyan.FFmpeg (version 8 ou plus), puis rouvre le terminal.');
  if (/does not contain any stream/.test(sortie)) throw new Souci("la vidéo n'a ni sous-titres ni son : il n'y a pas de son à transcrire.", 'Rien à faire : cette référence vaut pour ses images.');
  if (code !== 0) throw new Souci(`la transcription a échoué : ${sortie.trim().split('\n').at(-1)}`, 'Vérifie le modèle Whisper, puis relance.');
  return join(dir, 'video.whisper.srt');
}

/** (Ré)écrit transcript.md : depuis les sous-titres de la vidéo s'il y en a, sinon en transcrivant l'audio. Rend le nombre de lignes. */
export async function transcrit(nom, { depot = DEPOT, videos = VIDEOS, outils = {}, dire = () => {} } = {}) {
  const ref = dossier(depot, nom);
  const source = sousTitres(join(videos, nom)) ?? await ecouter(nom, { videos, ffmpeg: outils.ffmpeg, dire });
  const lignes = transcript(readFileSync(source, 'utf8'));
  ecrireTranscript(ref, parMinute(lignes).join('\n\n') || 'Aucune parole dans cette vidéo.');
  dire(`Transcript écrit (${lignes.length} lignes).`);
  return lignes.length;
}

function ecrireTranscript(ref, texte) {
  const { titre, url } = lireJson(join(ref, 'reference.json'));
  writeFileSync(join(ref, 'transcript.md'), `# Transcript : ${titre}\n\n${url}\n\n${texte}\n`);
}

/** Le dossier d'une référence dans le dépôt ; un nom inconnu ou tordu est refusé. */
function dossier(depot, nom) {
  const dir = join(depot, 'references', String(nom));
  if (slug(nom) !== nom || !existsSync(join(dir, 'reference.json'))) throw new Souci(`Référence inconnue : ${nom}`, 'Les références sont listées par la commande « liste ».', 404);
  return dir;
}

/** Les images de la référence dans le dépôt deviennent exactement celles-ci (dix au plus), copiées depuis les plans du PC. */
export function garder(nom, fichiers, { depot = DEPOT, videos = VIDEOS } = {}) {
  const images = join(dossier(depot, nom), 'images');
  if (fichiers.length > MAX_IMAGES) throw new Souci(`${fichiers.length} images choisies : c'est ${MAX_IMAGES} au plus par référence.`, 'Décoches-en quelques-unes.');
  const mauvaise = fichiers.find((f) => !Number.isFinite(secondes(f)) || !existsSync(join(videos, nom, 'plans', f)));
  if (mauvaise !== undefined) throw new Souci(`Image inconnue : ${mauvaise}`, 'Choisis parmi les images découpées.');
  mkdirSync(images, { recursive: true });
  // Seules les images posées par l'outil sont retirées ; un fichier déposé à la main reste.
  for (const f of readdirSync(images)) if (Number.isFinite(secondes(f)) && !fichiers.includes(f)) rmSync(join(images, f));
  for (const f of fichiers) copyFileSync(join(videos, nom, 'plans', f), join(images, f));
  return [...fichiers].sort();
}

/** (Re)découpe la vidéo d'une référence en images sur le PC, puis en garde dix au plus, réparties, dans le dépôt. */
export async function decoupe(nom, { depot = DEPOT, videos = VIDEOS, outils = {}, seuil, dire = () => {} } = {}) {
  dossier(depot, nom);
  dire('Je découpe la vidéo en images (ffmpeg)…');
  const plans = await decouper(join(videos, nom, 'video.mkv'), join(videos, nom, 'plans'), { ffmpeg: outils.ffmpeg, seuil });
  const images = garder(nom, repartir(plans, MAX_IMAGES), { depot, videos });
  dire(`${plans.length} images découpées, ${images.length} gardées dans le dépôt.`);
  return { plans, images };
}

/** Renomme un dossier ou un fichier. Sous Windows, l'antivirus tient parfois un fichier tout neuf une seconde : on réessaie avant d'abandonner. */
async function renommer(de, vers) {
  for (let essai = 1; ; essai++) {
    try { return renameSync(de, vers); } catch (e) {
      if (essai === 10 || !['EPERM', 'EBUSY', 'EACCES'].includes(e.code)) throw e;
      await new Promise((ok) => setTimeout(ok, 300));
    }
  }
}

/** L'identifiant d'une vidéo, quelle que soit la forme de son lien : « youtube abc », « instagram abc ». Rien pour un lien qui n'en montre pas. */
function idVideo(lien) {
  const u = URL.parse(String(lien ?? ''));
  const dans = (forme) => u.pathname.match(forme)?.[1];
  if (u && YOUTUBE.includes(u.hostname)) {
    const id = u.hostname === 'youtu.be' ? dans(/^\/([^/]+)/) : u.searchParams.get('v') ?? dans(/^\/(?:shorts|embed|live)\/([^/]+)/);
    return id ? `youtube ${id}` : undefined;
  }
  if (u && INSTAGRAM.includes(u.hostname)) {
    // Un reel ou une publication : /reel/abc/, /reels/abc/, /p/abc/, /tv/abc/, avec ou sans le nom du compte devant.
    const id = dans(/^\/(?:[^/]+\/)?(?:reels?|p|tv)\/([^/]+)/);
    return id ? `instagram ${id}` : undefined;
  }
  return undefined;
}
const memeVideo = (a, b) => a === b || (idVideo(a) !== undefined && idVideo(a) === idVideo(b));

/** Le transcript qui dit pourquoi il manque et quoi faire. */
function pasEncore(ref, message, geste, dire) {
  ecrireTranscript(ref, `Pas encore de transcript : ${message} ${geste}`);
  dire(`Pas encore de transcript : ${message} ${geste}`);
  return 0;
}

/** Écrit le transcript. Une transcription impossible n'annule pas la référence : le transcript dit quoi faire, « transcrire » le refait. */
function transcritOuDit(nom, ref, ou) {
  return transcrit(nom, ou).catch((e) => {
    if (!(e instanceof Souci)) throw e;
    return pasEncore(ref, e.message, e.geste, ou.dire);
  });
}

/** Fait venir la vidéo d'une référence qui n'avait que ses textes, puis découpe ses images. La fiche reste, un transcript déjà écrit aussi. */
async function completer(r, { depot, videos, outils, dire }) {
  const ref = join(depot, 'references', r.nom), dir = join(videos, r.nom);
  mkdirSync(dir, { recursive: true });
  dire('Je récupère la vidéo (yt-dlp)…');
  await telecharger(r.url, dir, { ytDlp: outils.ytDlp, ffmpeg: outils.ffmpeg, dire });
  const manque = !existsSync(join(ref, 'transcript.md')) || /Pas encore de transcript|No transcript yet/.test(readFileSync(join(ref, 'transcript.md'), 'utf8'));
  const lignes = manque ? await transcritOuDit(r.nom, ref, { depot, videos, outils, dire }) : undefined;
  const { plans, images } = await decoupe(r.nom, { depot, videos, outils, dire });
  return { nom: r.nom, titre: r.titre, video: join(dir, 'video.mkv'), dossier: ref, plans, images, lignes };
}

/**
 * Le parcours complet : un lien devient une référence (vidéo sur le PC ; fiche, transcript et images dans le dépôt).
 * « textes » : la fiche et le transcript seulement, sans la vidéo ni ses images ; redonner le lien sans « textes » fait venir la vidéo.
 */
export async function ajouter(lien, { nom, pourquoi = '', serie = '', textes = false, depot = DEPOT, videos = VIDEOS, outils = {}, dire = () => {} } = {}) {
  lien = String(lien ?? '').trim();
  const site = plateforme(lien);
  const deja = references(depot).find((r) => r.url && memeVideo(r.url, lien));
  if (deja && (textes || existsSync(join(videos, deja.nom, 'video.mkv')))) throw new Souci(`Déjà dans la bibliothèque : ${deja.nom}`, 'Pour refaire ses images : la commande « decouper ».');
  if (deja) return completer(deja, { depot, videos, outils, dire });
  const pris = (n) => existsSync(join(depot, 'references', n)) || existsSync(join(videos, n));
  if (nom && pris(slug(nom))) throw new Souci(`Une référence porte déjà ce nom : ${slug(nom)}`, 'Donne un autre nom.');

  // La vidéo arrive dans un dossier provisoire : son titre, qui peut donner le nom, n'est connu qu'après.
  mkdirSync(videos, { recursive: true });
  const provisoire = mkdtempSync(join(videos, '.en-cours-'));
  let t;
  try {
    dire(textes ? 'Je récupère les textes de la vidéo (yt-dlp)…' : 'Je récupère la vidéo (yt-dlp)…');
    t = await telecharger(lien, provisoire, { ytDlp: outils.ytDlp, ffmpeg: outils.ffmpeg, dire, textes });
    // La plateforme dit de quelle vidéo il s'agit : un lien d'une forme que l'outil ne sait pas lire, ou un deuxième ajout
    // lancé pendant que le premier téléchargeait encore, s'arrête ici, et rien ne reste de cet essai.
    // ponytail: deux ajouts de la même vidéo qui finissent au même instant passent tous les deux ; un verrou par vidéo si ça arrive.
    const jumelle = t.page && references(depot).find((r) => r.url && memeVideo(r.url, t.page));
    if (jumelle) throw new Souci(`Déjà dans la bibliothèque : ${jumelle.nom}`, 'Pour refaire ses images : la commande « decouper ».');
    nom = slug(nom || t.titre);
    for (let i = 2; pris(nom); i++) nom = `${slug(t.titre)}-${i}`;
    await renommer(provisoire, join(videos, nom));
  } catch (e) {
    rmSync(provisoire, { recursive: true, force: true });
    throw e;
  }

  const titre = t.titre || nom;
  const ref = join(depot, 'references', nom);
  mkdirSync(ref, { recursive: true });
  serie = String(serie ?? '').trim().slice(0, 80); // la série : ce qui range ensemble les vidéos d'une même chaîne
  const fiche = { url: lien, plateforme: site, titre, auteur: t.auteur, duree: t.duree, ajoute_le: new Date().toLocaleDateString('sv'), pourquoi, ...(serie && { serie }) };
  writeFileSync(join(ref, 'reference.json'), `${JSON.stringify(fiche, null, 2)}\n`);
  const modele = join(depot, 'references', '_modele', 'style.md');
  if (existsSync(modele)) writeFileSync(join(ref, 'style.md'), readFileSync(modele, 'utf8').replace('Titre de la vidéo', titre));

  dire(`Fiche écrite : references/${nom}`);

  // Sans la vidéo, il n'y a pas d'audio à écouter : seuls les sous-titres peuvent donner le texte.
  const lignes = textes && !sousTitres(join(videos, nom))
    ? pasEncore(ref, "cette vidéo n'a pas de sous-titres.", `Pour transcrire son audio, fais venir la vidéo : ajouter ${lien}`, dire)
    : await transcritOuDit(nom, ref, { depot, videos, outils, dire });
  if (textes) return { nom, titre, video: null, dossier: ref, plans: [], images: [], lignes };

  const { plans, images } = await decoupe(nom, { depot, videos, outils, dire });
  return { nom, titre, video: join(videos, nom, 'video.mkv'), dossier: ref, plans, images, lignes };
}

const CHAINE = /^\/(?:@[^/]+|(?:channel|c|user)\/[^/]+)\/?$/;

/** Les vidéos d'une chaîne ou d'une liste de lecture YouTube, sans rien télécharger. « mots » ne garde que les titres qui en contiennent un. */
export async function lister(source, { mots = [], outils = {} } = {}) {
  source = String(source ?? '').trim();
  if (plateforme(source) !== 'youtube') throw new Souci(`Lien refusé : ${source}`, "Donne le lien d'une chaîne ou d'une liste de lecture YouTube.");
  const u = new URL(source);
  if (CHAINE.test(u.pathname)) u.pathname = `${u.pathname.replace(/\/$/, '')}/videos`; // l'onglet « Vidéos » : sans les Shorts ni les directs
  const { code, sortie, stdout } = await lancer(outils.ytDlp ?? YT_DLP,
    ['--ignore-config', '--flat-playlist', '--no-warnings', '--encoding', 'utf-8', '--print', '%(id)s\t%(title)s', '--', u.href], { quoi: 'yt-dlp' });
  const videos = stdout.split(/\r?\n/).map((l) => l.match(/^([\w-]{11})\t(.*)$/)).filter(Boolean)
    .map(([, id, titre]) => ({ id, titre, lien: `https://www.youtube.com/watch?v=${id}` }));
  if (!videos.length && code !== 0) throw erreurYtDlp(code, sortie.split(/\r?\n/).filter((l) => l.trim()).slice(-30));
  if (!videos.length) throw new Souci('Aucune vidéo trouvée à cette adresse.', 'Vérifie le lien de la chaîne dans le navigateur.');
  const cherches = [mots ?? []].flat().map(sansAccent).filter(Boolean);
  return cherches.length ? videos.filter((v) => cherches.some((m) => sansAccent(v.titre).includes(m))) : videos;
}

/**
 * Une chaîne (ou une liste de lecture) par lots : au plus « max » vidéos par passage, et ce qui est déjà là n'est pas refait,
 * donc relancer la même commande reprend où le lot s'est arrêté. Une vidéo en panne est notée et le lot continue.
 * Une plateforme qui bloque arrête le lot : on n'insiste pas, on revient plus tard.
 */
export async function lot(source, { mots, max = 20, textes = false, serie = '', pause = 10, depot = DEPOT, videos = VIDEOS, outils = {}, dire = () => {} } = {}) {
  if (!Number.isInteger(max) || max < 0) throw new Souci(`Nombre refusé : ${max}`, 'Donne le nombre de vidéos à prendre dans ce passage, par exemple 20 ; 0 compte sans rien prendre.');
  const trouvees = await lister(source, { mots, outils });
  const la = references(depot).filter((r) => r.url);
  // Faite : la référence existe, avec sa vidéo sur le PC quand c'est la vidéo qu'on demande.
  const faite = (v) => la.some((r) => memeVideo(r.url, v.lien) && (textes || existsSync(join(videos, r.nom, 'video.mkv'))));
  const aFaire = trouvees.filter((v) => !faite(v)), passage = aFaire.slice(0, max);
  const ajoutees = [], erreurs = [];
  let arret;
  for (const [i, v] of passage.entries()) {
    if (i && pause > 0) await new Promise((ok) => setTimeout(ok, pause * 1000)); // on laisse souffler la plateforme entre deux vidéos
    try {
      ajoutees.push((await ajouter(v.lien, { serie, textes, depot, videos, outils })).nom);
      dire(`${i + 1}/${passage.length} ${ajoutees.at(-1)}`);
    } catch (e) {
      if (!(e instanceof Souci)) throw e;
      // ponytail: une vidéo que la plateforme bloque à chaque fois arrête chaque passage au même endroit ; ajouter « --sauter » si ça arrive.
      if (e.statut === 429) { arret = `${v.titre} : ${e.message} ${e.geste}`; break; }
      erreurs.push({ lien: v.lien, titre: v.titre, raison: e.message });
      dire(`${i + 1}/${passage.length} en panne : ${v.titre} (${e.message})`);
    }
  }
  return { trouvees: trouvees.length, deja: trouvees.length - aFaire.length, ajoutees, erreurs, restent: aFaire.length - ajoutees.length - erreurs.length, arret };
}

/** Ajoute aux plans l'image de la seconde t (celle que le lecteur montre) ; rend son nom. */
export async function capturer(nom, t, { depot = DEPOT, videos = VIDEOS, outils = {} } = {}) {
  dossier(depot, nom);
  if (!(Number(t) >= 0)) throw new Souci(`Seconde refusée : ${t}`, 'Donne un nombre de secondes.');
  const plans = join(videos, nom, 'plans');
  mkdirSync(plans, { recursive: true });
  const fichier = nomImage(Number(t));
  const { code, sortie } = await lancer(outils.ffmpeg ?? FFMPEG, ['-hide_banner', '-nostats', '-ss', String(Number(t)), '-i', join(videos, nom, 'video.mkv'),
    '-frames:v', '1', '-vf', "scale=-2:'min(720,ih)'", '-q:v', '3', '-y', join(plans, fichier)], { quoi: 'ffmpeg' });
  if (code !== 0 || !existsSync(join(plans, fichier))) throw new Souci(`ffmpeg n'a pas pu capturer l'image : ${sortie.trim().split('\n').at(-1)}`, 'Vérifie que la vidéo est bien sur ce PC.');
  return fichier;
}

// ---- La bibliothèque : des images importées, un texte par image, des groupes, la recherche ----

export const SOURCES = ['pinterest', 'midjourney', 'web', 'fichier'];
const A_IMPORTER = /\.(jpe?g|png|webp)$/i;
const DU_WEB = /^https?:\/\//i;
const TYPES_IMAGE = { 'image/jpeg': '.jpg', 'image/png': '.png', 'image/webp': '.webp' };
const MAX_OCTETS = 30e6;

/** Télécharge dans dir l'image qu'une adresse du web désigne et rend son chemin. Ce qui n'est pas une image est refusé, avec la raison. */
async function telechargerImage(adresse, dir, agent = 'Mozilla/5.0 (references-style)') {
  const r = await fetch(adresse, { signal: AbortSignal.timeout(20000), headers: { 'user-agent': agent } }).catch(() => { throw new Souci("l'adresse ne répond pas"); });
  const ext = r.ok && TYPES_IMAGE[(r.headers.get('content-type') ?? '').split(';')[0].trim().toLowerCase()];
  const lourde = Number(r.headers.get('content-length')) > MAX_OCTETS;
  if (!ext || lourde) {
    await r.body?.cancel().catch(() => {});
    throw new Souci(ext ? 'elle pèse plus de 30 Mo' : "ce n'est pas une image jpg, png ou webp");
  }
  // ponytail: sans taille annoncée, l'image est lue en entier avant d'être pesée ; la lire par morceaux si un jour ça gêne.
  const octets = Buffer.from(await r.arrayBuffer().catch(() => { throw new Souci("l'adresse ne répond pas"); }));
  if (octets.length > MAX_OCTETS) throw new Souci('elle pèse plus de 30 Mo');
  let nom = basename(new URL(adresse).pathname);
  try { nom = decodeURIComponent(nom); } catch { /* un nom mal encodé reste tel quel */ }
  mkdirSync(dir, { recursive: true });
  const chemin = join(dir, `${slug(nom.replace(/\.[a-z0-9]+$/i, ''))}${ext}`);
  writeFileSync(chemin, octets);
  return chemin;
}

/**
 * Des images (fichiers ou dossiers ; sans chemin, le dossier « _a-trier » du PC) entrent dans une collection : un JPEG léger
 * dans le dépôt, l'original sur le PC. La collection est créée au besoin. Rend les images ajoutées et les fichiers refusés.
 * Le nom d'une vidéo déjà là : ce sont des photos choisies qui entrent dans sa fiche, à côté de ses images de plan.
 * Une adresse http(s) désigne une image choisie sur le web : elle est téléchargée, et l'adresse devient son lien d'origine
 * (ou la page que « origines » donne pour cette adresse : celle de l'épingle, par exemple).
 * « element » : dans une planche, l'élément où ces images se rangent.
 */
export async function importer(chemins, { nom, source = 'fichier', auteur = '', origines = {}, element, depot = DEPOT, videos = VIDEOS, outils = {} } = {}) {
  const titre = String(nom ?? '').trim();
  if (!titre) throw new Souci('Il manque le nom de la collection.', 'Ajoute --nom "Jamie Jones" (un artiste ou un thème).');
  if (!SOURCES.includes(source)) throw new Souci(`Source inconnue : ${source}`, `Choisis parmi : ${SOURCES.join(', ')}.`);
  const cle = slug(titre);
  if (element !== undefined) elementDe(depot, cle, element); // un élément inconnu est refusé avant de rien importer
  const ref = join(depot, 'references', cle), fiche = join(ref, 'reference.json'), originaux = join(videos, cle, 'originaux');
  const neuve = !existsSync(ref), neuveSurPc = !existsSync(join(videos, cle));
  const connue = lireJson(fiche), video = !!connue && connue.plateforme !== 'images';

  const aTrier = join(videos, '_a-trier');
  const deplacer = !chemins.length; // ce qui attend dans le dossier à trier le quitte ; un fichier désigné est seulement copié
  if (deplacer) mkdirSync(aTrier, { recursive: true });
  const fichiers = (deplacer ? [aTrier] : chemins).flatMap((c) => (statSync(c, { throwIfNoEntry: false })?.isDirectory()
    ? readdirSync(c).filter((f) => A_IMPORTER.test(f)).sort().map((f) => join(c, f)) : [c]));

  const images = [], refusees = [], liens = [];
  const provisoire = fichiers.some((f) => DU_WEB.test(f)) ? mkdtempSync(join(tmpdir(), 'image-')) : null;
  mkdirSync(join(ref, 'images'), { recursive: true });
  mkdirSync(originaux, { recursive: true });
  for (const [rang, donne] of fichiers.entries()) {
    let f = donne;
    if (DU_WEB.test(donne)) {
      try { f = await telechargerImage(donne, join(provisoire, String(rang))); } catch (e) {
        if (!(e instanceof Souci)) throw e;
        refusees.push({ fichier: donne, raison: e.message });
        continue;
      }
    }
    const brut = slug(basename(f, extname(f)));
    const base = video && Number.isFinite(secondes(`${brut}.jpg`)) ? `photo-${brut}` : brut; // dans une vidéo, un nom de plan (003m12s) est réservé aux plans
    let image = `${base}.jpg`;
    for (let i = 2; existsSync(join(ref, 'images', image)); i++) image = `${base}-${i}.jpg`;
    const legere = join(ref, 'images', image);
    // Seul un vrai fichier du PC est confié à ffmpeg : il sait aussi ouvrir des adresses, et ce n'est pas à lui d'aller sur le réseau.
    const raison = !A_IMPORTER.test(f) ? "ce n'est pas une image jpg, png ou webp" : !statSync(f, { throwIfNoEntry: false })?.isFile() ? 'fichier introuvable'
      : (await lancer(outils.ffmpeg ?? FFMPEG, ['-hide_banner', '-nostats', '-i', f, '-frames:v', '1', '-vf', "scale=-2:'min(720,ih)'", '-q:v', '3', '-y', legere], { quoi: 'ffmpeg' })).code === 0
        && existsSync(legere) ? '' : "ffmpeg n'a pas pu la lire";
    if (raison) { refusees.push({ fichier: DU_WEB.test(donne) ? donne : basename(f), raison }); continue; }
    const original = join(originaux, existsSync(join(originaux, basename(f))) ? basename(image, '.jpg') + extname(f) : basename(f));
    if (deplacer) await renommer(f, original); else copyFileSync(f, original);
    images.push(image);
    if (DU_WEB.test(donne)) liens.push([image, origines[donne] ?? donne]);
  }
  if (provisoire) rmSync(provisoire, { recursive: true, force: true });

  if (!images.length) {
    if (neuve) rmSync(ref, { recursive: true, force: true });
    if (neuveSurPc) rmSync(join(videos, cle), { recursive: true, force: true });
    throw Object.assign(new Souci(`Aucune image importée${refusees.length ? ` (${refusees.map((r) => `${r.fichier} : ${r.raison}`).join(' ; ')})` : ''}.`,
      deplacer ? `Pose des images (jpg, png, webp) dans ${aTrier}, puis relance.` : 'Donne des fichiers jpg, png ou webp, ou un dossier qui en contient.'), { refusees });
  }
  if (!existsSync(fiche)) writeFileSync(fiche, `${JSON.stringify({ plateforme: 'images', titre, auteur, source, ajoute_le: new Date().toLocaleDateString('sv'), pourquoi: '' }, null, 2)}\n`);
  // Une collection a une seule source ; dans la fiche d'une vidéo, chaque photo note la sienne.
  if (video) { const f = lireJson(fiche); ecrireJson(fiche, { ...f, photos: { ...f.photos, ...Object.fromEntries(images.map((i) => [i, source])) } }); }
  for (const [image, lien] of liens) decrire(`${cle}/${image}`, { lien }, { depot });
  if (element !== undefined) ranger(cle, element, images.sort(), { depot });
  return { nom: cle, images: images.sort(), refusees };
}

const TABLEAU = /^https:\/\/(?:[a-z]+\.)?pinterest\.(?:com|[a-z]{2,3}|co\.[a-z]{2})\/(?!(?:pin|search|ideas)\/)([^/?#]+\/[^/?#]+)\/?(?:[?#].*)?$/i;

/** Lie un tableau Pinterest à une référence : c'est de lui que viendront ses épingles. Les épingles déjà prises restent notées. */
export function lier(nom, adresse, { depot = DEPOT } = {}) {
  const fichier = join(dossier(depot, nom), 'pinterest.json');
  const vu = TABLEAU.exec(String(adresse ?? '').trim());
  if (!vu) throw new Souci(`Ce n'est pas l'adresse d'un tableau Pinterest : ${adresse ?? ''}`, 'Elle ressemble à https://www.pinterest.com/<compte>/<tableau>/');
  const tableau = `${new URL(vu[0]).origin}/${vu[1]}/`;
  ecrireJson(fichier, { tableau, epingles: lireJson(fichier)?.epingles ?? [] });
  return { nom, tableau };
}

/**
 * Range dans la référence les épingles pas encore prises : [{ id, image, lien }], l'image étant son adresse http(s),
 * le lien la page de l'épingle (déduite du numéro s'il manque).
 * Le numéro d'une épingle prise reste noté dans pinterest.json, même si son image est retirée ensuite : elle ne revient pas.
 */
export async function epingler(nom, epingles, { depot = DEPOT, videos = VIDEOS, outils = {} } = {}) {
  const fichier = join(dossier(depot, nom), 'pinterest.json');
  const etat = lireJson(fichier) ?? {}, prises = new Set(etat.epingles ?? []), refusees = [], aPrendre = new Map();
  for (const { id, image, lien } of epingles) {
    if (!/^[A-Za-z0-9_-]{1,80}$/.test(String(id))) refusees.push({ id, raison: "ce n'est pas un numéro d'épingle" });
    else if (prises.has(String(id)) || aPrendre.has(String(id))) continue;
    else if (!DU_WEB.test(String(image))) refusees.push({ id, raison: "ce n'est pas une adresse http ou https" }); // jamais un chemin du PC
    else aPrendre.set(String(id), { image: String(image), lien: DU_WEB.test(String(lien)) ? String(lien) : `https://www.pinterest.com/pin/${id}/` });
  }
  const deja = new Set(epingles.map((e) => String(e.id)).filter((id) => prises.has(id))).size;
  if (!aPrendre.size) return { nom, nouvelles: [], deja, refusees };

  const origines = Object.fromEntries([...aPrendre.values()].map(({ image, lien }) => [image, lien]));
  const r = await importer(Object.keys(origines), { nom, source: 'pinterest', origines, depot, videos, outils })
    .catch((e) => { if (!e.refusees) throw e; return { images: [], refusees: e.refusees }; });
  const ratees = new Map(r.refusees.map((x) => [x.fichier, x.raison]));
  for (const [id, { image }] of aPrendre) if (ratees.has(image)) refusees.push({ id, raison: ratees.get(image) }); else prises.add(id);
  ecrireJson(fichier, { ...etat, epingles: [...prises] });
  return { nom, nouvelles: r.images, deja, refusees };
}

/**
 * Prend les nouvelles épingles du tableau lié à la référence. gallery-dl lit le tableau (ses sections comprises) sans rien
 * télécharger ; l'outil ne télécharge ensuite que les images pas encore prises. Vidéos, sons et textes d'épingles sont ignorés.
 */
export async function synchroniser(nom, { depot = DEPOT, videos = VIDEOS, outils = {} } = {}) {
  const tableau = lireJson(join(dossier(depot, nom), 'pinterest.json'))?.tableau;
  if (!tableau) throw new Souci(`Aucun tableau Pinterest n'est lié à ${nom}.`, `Lie-le d'abord : node outil/reference.mjs lier ${nom} https://www.pinterest.com/<compte>/<tableau>/`);
  const { code, stdout, sortie } = await lancer(outils.galleryDl ?? GALLERY_DL, ['-J', tableau], { quoi: 'gallery-dl' });
  let lus = null;
  try { lus = JSON.parse(stdout); } catch { /* dit juste après */ }
  const panne = Array.isArray(lus) ? lus.find((m) => m[0] === -1)?.[1] : null;
  if (code !== 0 || !Array.isArray(lus) || panne) {
    throw new Souci(`gallery-dl n'a pas pu lire le tableau ${tableau} : ${panne ? `${panne.error} ${panne.message}` : sortie.trim().split('\n').at(-1) || 'aucun message'}`,
      "Le tableau doit être public (visible sans être connecté à Pinterest). S'il l'est, mets gallery-dl à jour.");
  }
  const fichiers = lus.filter((m) => m[0] === 3); // 3 : un fichier d'épingle, avec son adresse et sa fiche
  const epingles = fichiers.filter(([, adresse]) => DU_WEB.test(adresse) && A_IMPORTER.test(new URL(adresse).pathname))
    .map(([, image, e]) => ({ id: [e.id, e.media_id || e.page_id].filter(Boolean).join('_'), image, lien: `https://www.pinterest.com/pin/${e.id}/` }));
  return { tableau, ...await epingler(nom, epingles, { depot, videos, outils }), ignorees: fichiers.length - epingles.length };
}

export const CATEGORIES = ['style', 'composition', 'art-digital'];
export const USAGES = ['storyboard', 'parallaxe', 'texte-video'];
const IMAGE = /^[a-z0-9-]+\.jpg$/; // une image du dépôt : celle d'une vidéo (003m12s.jpg) comme une image importée
const ecrireJson = (fichier, objet) => writeFileSync(fichier, `${JSON.stringify(objet, null, 2)}\n`);
const court = (texte) => String(texte ?? '').trim().slice(0, 4000);

/** Une liste de catégories ou d'usages, sans doublon ; une valeur hors de la liste permise est refusée. */
function parmi(valeurs, permises, quoi) {
  const liste = [...new Set([valeurs].flat().filter(Boolean).map(String))];
  const inconnue = liste.find((v) => !permises.includes(v));
  if (inconnue !== undefined) throw new Souci(`${quoi} : ${inconnue}`, `Choisis parmi : ${permises.join(', ')}.`);
  return liste;
}

/** « reference/image.jpg » désigne une image du dépôt ; un chemin tordu ou une image absente sont refusés. */
function imageDe(id, depot) {
  const [ref, fichier, ...reste] = String(id).split('/');
  const dir = dossier(depot, ref);
  if (reste.length || !IMAGE.test(fichier ?? '') || !existsSync(join(dir, 'images', fichier)))
    throw new Souci(`Image inconnue : ${id}`, 'Une image se désigne par « reference/image.jpg » ; la commande « chercher » les liste.', 404);
  return { fichier, dir };
}

/** Écrit ou retouche le texte d'une image (sujet, composition, style, art digital), ses catégories, ses usages. Rend le texte complet. */
export function decrire(id, champs = {}, { depot = DEPOT } = {}) {
  const { fichier, dir } = imageDe(id, depot);
  const textes = lireJson(join(dir, 'textes.json')) ?? {};
  const t = { sujet: '', composition: '', style: '', art: '', categories: [], pour: [], lien: '', relu: false, ...textes[fichier] };
  // « auteur » et « licence » : ceux d'une photo de Wikimedia Commons, pour ses crédits.
  for (const partie of ['sujet', 'composition', 'style', 'art', 'lien', 'auteur', 'licence']) if (champs[partie] !== undefined) t[partie] = court(champs[partie]);
  if (t.lien && !/^https?:\/\//.test(t.lien)) throw new Souci(`Lien refusé : ${t.lien}`, "Donne l'adresse http ou https de la page d'où vient l'image.");
  if (champs.categories !== undefined) t.categories = parmi(champs.categories, CATEGORIES, 'Catégorie inconnue');
  if (champs.pour !== undefined) t.pour = parmi(champs.pour, USAGES, 'Usage inconnu');
  if (champs.relu !== undefined) t.relu = champs.relu === true;
  ecrireJson(join(dir, 'textes.json'), { ...textes, [fichier]: t });
  return t;
}

/** Les groupes du dépôt : un fichier par groupe dans « groupes/ ». */
export function groupes(depot = DEPOT) {
  const dir = join(depot, 'groupes');
  return existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith('.json')).sort().map((f) => ({ nom: f.slice(0, -5), ...lireJson(join(dir, f)) })) : [];
}

/**
 * Crée ou complète un groupe : des images et un texte qui vont ensemble (sans image, c'est un thème).
 * Le refaire ajoute des images et retouche ce qui est donné ; « remplacer » fait de la liste d'images la liste exacte.
 */
export function grouper(titre, champs = {}, { depot = DEPOT } = {}) {
  titre = String(titre ?? '').trim();
  if (!titre) throw new Souci('Il manque le titre du groupe.', 'Donne un titre court, par exemple « Contre-jour doré ».');
  const nom = slug(titre), fichier = join(depot, 'groupes', `${nom}.json`);
  const g = { titre, categorie: '', pour: [], texte: '', images: [], ...lireJson(fichier) };
  if (champs.categorie !== undefined) g.categorie = parmi(champs.categorie, CATEGORIES, 'Catégorie inconnue')[0] ?? '';
  if (champs.pour !== undefined) g.pour = parmi(champs.pour, USAGES, 'Usage inconnu');
  if (champs.texte !== undefined) g.texte = court(champs.texte);
  if (champs.images !== undefined) {
    const donnees = [champs.images].flat().map(String);
    for (const id of donnees) imageDe(id, depot);
    g.images = [...new Set([...(champs.remplacer ? [] : g.images), ...donnees])];
  }
  mkdirSync(join(depot, 'groupes'), { recursive: true });
  ecrireJson(fichier, g);
  return { nom, ...g };
}

/** Retire un groupe ; ses images et leurs textes restent. */
export function retirerGroupe(nom, { depot = DEPOT } = {}) {
  const fichier = join(depot, 'groupes', `${nom}.json`);
  if (slug(nom) !== nom || !existsSync(fichier)) throw new Souci(`Groupe inconnu : ${nom}`, 'Les groupes sont listés par la commande « groupes ».', 404);
  rmSync(fichier);
}

/** Retire une image de sa référence : le fichier léger du dépôt, son texte, sa place dans les groupes. L'original reste sur le PC. */
export function retirer(id, { depot = DEPOT } = {}) {
  const { fichier, dir } = imageDe(id, depot);
  const cle = `${basename(dir)}/${fichier}`, textes = lireJson(join(dir, 'textes.json')), fiche = lireJson(join(dir, 'reference.json'));
  rmSync(join(dir, 'images', fichier));
  if (textes?.[fichier]) { delete textes[fichier]; ecrireJson(join(dir, 'textes.json'), textes); }
  if (fiche?.photos?.[fichier]) { delete fiche.photos[fichier]; ecrireJson(join(dir, 'reference.json'), fiche); }
  if (fiche?.elements?.some((e) => e.images.includes(fichier))) ecrireJson(join(dir, 'reference.json'), { ...fiche, elements: fiche.elements.map((e) => ({ ...e, images: e.images.filter((f) => f !== fichier) })) });
  for (const { nom, ...g } of groupes(depot)) if (g.images.includes(cle)) ecrireJson(join(depot, 'groupes', `${nom}.json`), { ...g, images: g.images.filter((i) => i !== cle) });
}

/**
 * Donne un nouveau titre à une référence. Son dossier prend le nom tiré du titre, dans le dépôt comme sur le PC, et les
 * groupes qui citent ses images suivent. Le tout premier titre reste noté dans la fiche (titre_origine).
 */
export async function renommerReference(nom, titre, { depot = DEPOT, videos = VIDEOS } = {}) {
  const ancien = dossier(depot, nom);
  titre = String(titre ?? '').trim().slice(0, 200);
  if (!titre) throw new Souci('Il manque le nouveau titre.', 'Par exemple : renommer vox-cartes "Vox · cartes animées".');
  const cle = slug(titre), nouveau = join(depot, 'references', cle);
  if (cle !== nom) {
    if (existsSync(nouveau) || existsSync(join(videos, cle))) throw new Souci(`Le nom ${cle} est déjà pris.`, 'Donne un autre titre.');
    const occupe = (e) => new Souci(`Le dossier de ${nom} est occupé : il n'a pas pu être renommé (${e.code ?? e.message}).`, "Ferme la vidéo ou la fenêtre qui s'en sert, puis recommence.");
    // Le dossier du PC d'abord : c'est lui qu'un lecteur peut tenir. S'il refuse, rien n'a bougé ; si le dépôt refuse ensuite, il revient.
    if (existsSync(join(videos, nom))) await renommer(join(videos, nom), join(videos, cle)).catch((e) => { throw occupe(e); });
    try { await renommer(ancien, nouveau); } catch (e) {
      if (existsSync(join(videos, cle))) await renommer(join(videos, cle), join(videos, nom));
      throw occupe(e);
    }
    for (const { nom: groupe, ...g } of groupes(depot)) {
      if (g.images.some((i) => i.startsWith(`${nom}/`))) ecrireJson(join(depot, 'groupes', `${groupe}.json`), { ...g, images: g.images.map((i) => (i.startsWith(`${nom}/`) ? `${cle}/${i.slice(nom.length + 1)}` : i)) });
    }
  }
  const fiche = lireJson(join(nouveau, 'reference.json')) ?? {};
  ecrireJson(join(nouveau, 'reference.json'), { ...fiche, titre, titre_origine: fiche.titre_origine ?? fiche.titre ?? nom });
  return { nom: cle, titre };
}

/**
 * Toute la bibliothèque, filtrée : les images (avec leur texte et leurs groupes) et les groupes.
 * q : tous les mots doivent se trouver, sans accent ni majuscule, dans le texte de l'image, le titre ou l'auteur de sa
 * référence, ou le titre d'un de ses groupes. Une image hérite de la catégorie et des usages de ses groupes.
 */
export function bibliotheque({ q = '', categorie, pour, source, groupe, ref } = {}, { depot = DEPOT } = {}) {
  const mots = sansAccent(q).split(/\s+/).filter(Boolean);
  const dit = (...textes) => { const foin = sansAccent(textes.join(' ')); return mots.every((m) => foin.includes(m)); };
  const tous = groupes(depot);
  // ponytail: tout est relu à chaque recherche ; un index en mémoire si la bibliothèque dépasse quelques milliers d'images.
  const images = references(depot).filter((r) => r.plateforme && slug(r.nom) === r.nom && (!ref || r.nom === ref)).flatMap((r) => {
    const dir = join(depot, 'references', r.nom);
    const textes = lireJson(join(dir, 'textes.json')) ?? {};
    const fichiers = existsSync(join(dir, 'images')) ? readdirSync(join(dir, 'images')).filter((f) => IMAGE.test(f)) : [];
    return fichiers.map((fichier) => ({
      id: `${r.nom}/${fichier}`, ref: r.nom, fichier, titre: r.titre ?? r.nom, auteur: r.auteur ?? '', source: r.plateforme === 'images' ? r.source ?? 'fichier' : r.photos?.[fichier] ?? 'video',
      sujet: '', composition: '', style: '', art: '', categories: [], pour: [], lien: '', relu: false, ...textes[fichier],
      groupes: tous.filter((g) => g.images.includes(`${r.nom}/${fichier}`)).map((g) => g.nom),
    }));
  }).filter((i) => {
    const siens = tous.filter((g) => i.groupes.includes(g.nom));
    return (!source || i.source === source) && (!groupe || i.groupes.includes(groupe))
      && (!categorie || i.categories.includes(categorie) || siens.some((g) => g.categorie === categorie))
      && (!pour || i.pour.includes(pour) || siens.some((g) => g.pour.includes(pour)))
      && dit(i.titre, i.auteur, i.sujet, i.composition, i.style, i.art, ...siens.map((g) => g.titre));
  }).sort((a, b) => (a.id < b.id ? -1 : 1));
  return {
    images,
    groupes: tous.filter((g) => (!groupe || g.nom === groupe) && (!categorie || g.categorie === categorie) && (!pour || g.pour.includes(pour)) && dit(g.titre, g.texte)),
  };
}

// ---- La planche de référence : les éléments d'une vidéo (un lieu, un bâtiment, un objet), chacun avec ses photos ----

/** La fiche d'une planche et, s'il est nommé, l'un de ses éléments (aux accents et aux majuscules près). */
function elementDe(depot, nom, element) {
  const fichier = join(dossier(depot, nom), 'reference.json'), fiche = lireJson(fichier);
  if (!Array.isArray(fiche.elements)) throw new Souci(`${nom} n'est pas une planche.`, 'Une planche se crée avec la commande « planche ».');
  const e = element === undefined ? undefined : fiche.elements.find((x) => slug(x.nom) === slug(element));
  if (element !== undefined && !e) throw new Souci(`Élément inconnu : ${element}`, `Les éléments de ${nom} : ${fiche.elements.map((x) => x.nom).join(', ') || 'aucun pour le moment'}.`, 404);
  return { fichier, fiche, e };
}

/**
 * Crée une planche (une collection d'images rangée par éléments) ou la complète : un élément nouveau s'ajoute, un élément connu
 * change de mots cherchés. Un élément se donne par son nom, ou par { nom, mots }. Un élément retiré laisse ses images dans la planche.
 */
export function planche(titre, elements = [], { retirer: aRetirer = [], depot = DEPOT, videos = VIDEOS } = {}) {
  titre = String(titre ?? '').trim().slice(0, 200);
  if (!titre) throw new Souci('Il manque le titre de la planche.', 'Par exemple : planche "Port de Brume" "Le phare" "Les barques".');
  const nom = slug(titre), ref = join(depot, 'references', nom), fichier = join(ref, 'reference.json');
  const fiche = lireJson(fichier) ?? { plateforme: 'images', titre, auteur: '', source: 'web', ajoute_le: new Date().toLocaleDateString('sv'), pourquoi: '' };
  if (fiche.plateforme !== 'images') throw new Souci(`${nom} est une vidéo, pas une planche.`, 'Donne un autre titre à la planche.');
  const liste = [...(fiche.elements ?? [])];
  const rang = (n) => liste.findIndex((x) => slug(x.nom) === slug(n));
  for (const donne of elements) {
    const e = typeof donne === 'string' ? { nom: donne } : donne ?? {};
    const n = String(e.nom ?? '').trim().slice(0, 80), mots = String(e.mots ?? '').trim().slice(0, 200);
    if (!n) throw new Souci("Il manque le nom d'un élément.", 'Un élément est un lieu, un bâtiment ou un objet de la vidéo : « Le phare », « Les barques ».');
    if (rang(n) < 0) liste.push({ nom: n, mots: mots || n, images: [] });
    else if (mots) liste[rang(n)] = { ...liste[rang(n)], mots };
  }
  for (const r of aRetirer) {
    if (rang(r) < 0) throw new Souci(`Élément inconnu : ${r}`, `Les éléments de ${nom} : ${liste.map((x) => x.nom).join(', ') || 'aucun'}.`, 404);
    liste.splice(rang(r), 1);
  }
  mkdirSync(join(ref, 'images'), { recursive: true });
  mkdirSync(join(videos, nom, 'originaux'), { recursive: true });
  ecrireJson(fichier, { ...fiche, elements: liste });
  return { nom, titre: fiche.titre, elements: liste };
}

/** Range des images de la planche dans un élément ; elles quittent celui où elles étaient. Rend l'élément. */
export function ranger(nom, element, images, { depot = DEPOT } = {}) {
  const { fichier, fiche, e } = elementDe(depot, nom, String(element));
  const mauvaise = images.find((f) => !IMAGE.test(String(f)) || !existsSync(join(depot, 'references', nom, 'images', f)));
  if (mauvaise !== undefined) throw new Souci(`Image inconnue : ${mauvaise}`, 'Choisis parmi les images de la planche.', 404);
  for (const x of fiche.elements) x.images = x === e ? [...new Set([...x.images, ...images])] : x.images.filter((f) => !images.includes(f));
  ecrireJson(fichier, fiche);
  return e;
}

const sansBalises = (html) => sansEntites(String(html ?? '').replace(/<[^>]+>/g, '')).replace(/\s+/g, ' ').trim();

/**
 * Interroge Wikimedia Commons (l'API de MediaWiki, sans clé) et rend ses fichiers dans l'ordre de la recherche, avec une image
 * réduite à « largeur ». Ce qui n'est pas une image (un PDF, un film, un son) porte une « raison » au lieu d'une adresse.
 */
async function commons(params, largeur, api = COMMONS) {
  const u = new URL(api);
  u.search = new URLSearchParams({ action: 'query', format: 'json', formatversion: '2', prop: 'imageinfo', iiprop: 'url|size|mime|extmetadata',
    iiextmetadatafilter: 'Artist|LicenseShortName', iiurlwidth: String(largeur), ...params });
  const r = await fetch(u, { signal: AbortSignal.timeout(20000), headers: { 'user-agent': AGENT } }).catch(() => null);
  const j = r?.ok ? await r.json().catch(() => null) : null;
  if (!j || j.error) {
    throw new Souci(`Wikimedia Commons ne répond pas${j?.error?.info ? ` (${j.error.info})` : r ? ` (code ${r.status})` : ''}.`,
      r?.status === 403 ? "Commons refuse l'outil : il réclame sans doute un contact dans son nom. On peut lui en donner un avec la variable REFERENCES_AGENT." : 'Réessaie dans un moment.');
  }
  return Object.values(j.query?.pages ?? {}).sort((a, b) => (a.index ?? 0) - (b.index ?? 0)).map((p) => {
    const i = p.imageinfo?.[0], m = i?.extmetadata ?? {};
    if (!i) return { id: p.pageid, titre: String(p.pageid), raison: 'introuvable sur Commons' };
    const titre = String(p.title ?? p.pageid).replace(/^File:/, '').replace(/\.[a-z0-9]+$/i, '').slice(0, 200);
    if (!/^image\//.test(i.mime ?? '') || !DU_WEB.test(i.thumburl ?? '') || !DU_WEB.test(i.descriptionurl ?? '')) return { id: p.pageid, titre, raison: "ce n'est pas une image" };
    return { id: p.pageid, titre, auteur: sansBalises(m.Artist?.value) || 'auteur inconnu', licence: sansBalises(m.LicenseShortName?.value) || 'licence à vérifier',
      largeur: i.width, hauteur: i.height, vignette: i.thumburl, page: i.descriptionurl };
  });
}

/** Les pages d'origine des images déjà dans la planche : une photo de Commons ne se prend qu'une fois. */
const pagesDe = (depot, nom) => new Set(Object.values(lireJson(join(depot, 'references', nom, 'textes.json')) ?? {}).map((t) => t.lien).filter(Boolean));

/** Cherche sur Wikimedia Commons des photos pour un élément de la planche : avec ses mots cherchés, ou d'autres le temps d'une recherche. */
export async function chercherCommons(nom, element, { mots, depot = DEPOT, outils = {} } = {}) {
  const { e } = elementDe(depot, nom, String(element));
  mots = String(mots ?? '').trim().slice(0, 200) || e.mots;
  const la = pagesDe(depot, nom);
  // ponytail: les vingt premiers résultats seulement, films et PDF écartés après coup ; paginer (gsroffset) si vingt ne suffisent pas.
  const trouvees = await commons({ generator: 'search', gsrsearch: mots, gsrnamespace: '6', gsrlimit: '20' }, 330, outils.commons);
  return { nom, element: e.nom, mots, photos: trouvees.filter((p) => !p.raison).map((p) => ({ ...p, deja: la.has(p.page) })) };
}

/**
 * Les photos cochées entrent dans l'élément. Seuls leurs numéros sont donnés : l'adresse, l'auteur, la licence et la page d'origine
 * viennent de Commons. C'est l'image réduite à 1920 de large qui est gardée (un original peut peser 50 Mo, ou être un TIFF).
 * Une photo déjà dans la planche n'est pas reprise.
 */
export async function prendreCommons(nom, element, ids, { depot = DEPOT, videos = VIDEOS, outils = {} } = {}) {
  const { e } = elementDe(depot, nom, String(element));
  ids = Array.isArray(ids) ? ids.map(String) : [];
  if (!ids.length) throw new Souci('Aucune photo cochée.', 'Coche des photos dans la grille, ou donne leurs numéros : --prendre 123,456.');
  if (ids.length > 20) throw new Souci(`${ids.length} photos cochées : c'est 20 photos au plus à la fois.`, 'Ajoute-les en deux fois.');
  const numeros = ids.filter((id) => /^\d{1,12}$/.test(id));
  const fiches = new Map(numeros.length ? (await commons({ pageids: numeros.join('|') }, 1920, outils.commons)).map((p) => [String(p.id), p]) : []);
  const la = pagesDe(depot, nom), images = [], refusees = [], tmp = mkdtempSync(join(tmpdir(), 'commons-'));
  let deja = 0;
  try {
    for (const [rang, id] of ids.entries()) {
      const p = fiches.get(id);
      const refuser = (raison) => refusees.push({ photo: p?.titre ?? id, raison });
      if (!p) refuser(numeros.includes(id) ? 'introuvable sur Commons' : "ce n'est pas un numéro de Commons");
      else if (p.raison) refuser(p.raison);
      else if (la.has(p.page)) deja++;
      else {
        try {
          const recu = await telechargerImage(p.vignette, join(tmp, String(rang)), AGENT);
          const fichier = join(tmp, String(rang), `${slug(p.titre)}${extname(recu)}`); // l'image porte le titre de la photo, pas « 1920px-… »
          renameSync(recu, fichier);
          const { images: [image] } = await importer([fichier], { nom, depot, videos, outils });
          decrire(`${nom}/${image}`, { sujet: p.titre, lien: p.page, auteur: p.auteur, licence: p.licence }, { depot });
          la.add(p.page);
          images.push(image);
        } catch (x) {
          if (!(x instanceof Souci)) throw x;
          refuser(x.refusees?.[0]?.raison ?? x.message);
        }
      }
    }
  } finally { rmSync(tmp, { recursive: true, force: true }); }
  if (images.length) ranger(nom, e.nom, images, { depot });
  return { nom, element: e.nom, images, deja, refusees };
}

/** Les crédits d'une planche : une ligne par photo de Wikimedia Commons, à mettre sous la vidéo. Une image prise sur le web n'en a pas : c'est un modèle. */
export function credits(nom, { depot = DEPOT } = {}) {
  const { fiche } = elementDe(depot, nom);
  const textes = lireJson(join(depot, 'references', nom, 'textes.json')) ?? {};
  const rangees = fiche.elements.flatMap((e) => e.images);
  const lignes = [...rangees, ...Object.keys(textes).filter((f) => !rangees.includes(f))].map((f) => textes[f]).filter((t) => t?.licence)
    .map((t) => `« ${t.sujet} », ${t.auteur}, ${t.licence}, ${t.lien}`);
  return { photos: lignes.length, texte: lignes.length ? ['Photos : Wikimedia Commons', ...lignes].join('\n') : '' };
}

/** La recherche Google Images d'un élément : une adresse à ouvrir, rien de plus. C'est lui qui choisit et prend les images. */
const adresseGoogle = (mots) => `https://www.google.com/search?udm=2&q=${encodeURIComponent(mots)}`;

// Les extraits animés : un passage d'une vidéo, cadré, gardé comme modèle (un ouvrier en trois dessins, une roue qui tourne).
// Tout reste sur le PC, à côté de la vidéo : extraits/<nom>/{clip.mkv, poses/01.png…, extrait.json}.
// ponytail: rien ne va dans le dépôt Git ; y copier la fiche (extrait.json) le jour où un extrait doit survivre au PC.
export const GENRES = ['boucle', 'rotation', 'deplacement', 'effet'];
const UN_DESSIN = ['rotation', 'deplacement']; // un seul dessin qui tourne ou qui glisse : pas de poses à chercher
const SENS = ['allerRetour', 'rond'];
const MAX_EXTRAIT = 20, MAX_POSES = 24, GRILLE = 32;
const PATIENT = { maxRetries: 5, retryDelay: 100 }; // sous Windows, un lecteur qui vient de lâcher le clip le tient encore un instant

const virgule = (n) => String(Math.round(n * 10) / 10).replace('.', ',');
const enListe = (mots) => (mots.length > 1 ? `${mots.slice(0, -1).join(', ')} et ${mots.at(-1)}` : mots[0] ?? '');

/** Le dossier d'un extrait sur le PC ; un nom inconnu ou tordu est refusé. */
function dossierExtrait(nom, extrait, { depot, videos }) {
  dossier(depot, nom);
  extrait = String(extrait);
  const dir = join(videos, nom, 'extraits', extrait);
  if (slug(extrait) !== extrait || !existsSync(join(dir, 'extrait.json'))) throw new Souci(`Extrait inconnu : ${extrait}`, "Les extraits d'une vidéo sont listés par la commande « extraits ».", 404);
  return dir;
}

/** L'ordre dans lequel défilent les poses gardées : en rond (1, 2, 3), ou en aller et retour (1, 2, 3, 2). */
function ordreDe(poses, sens) {
  const gardees = poses.flatMap((p, i) => (p.gardee ? [i + 1] : []));
  return sens === 'allerRetour' ? [...gardees, ...gardees.slice(1, -1).reverse()] : gardees;
}

/** Les demandes prêtes à coller dans les autres outils (image, motion, rotoscopie), écrites depuis la fiche : un gabarit, pas une IA. */
function demandes(e, dir) {
  const gardees = e.poses.flatMap((p) => (p.gardee ? [p.fichier.slice(0, 2)] : []));
  const n = gardees.length, duree = e.fin - e.debut, secondes = `${virgule(duree)} seconde${duree >= 2 ? 's' : ''}`;
  const dessins = `${n} dessin${n > 1 ? 's' : ''}`, cadence = `${e.cadence} dessin${e.cadence > 1 ? 's' : ''} par seconde`;
  const seul = !e.cadence || UN_DESSIN.includes(e.genre);
  const image = seul
    ? `Dessine ma version de « ${e.element} » en une seule image, sur fond uni. Suis le modèle 01. Garde mon style, pas celui du modèle.`
    : `Dessine ma version de « ${e.element} » en ${n} image${n > 1 ? 's' : ''}, une par pose, sur fond uni. Même taille et même cadrage dans chaque image. `
      + `Suis les poses des modèles ${enListe(gardees)}. Garde mon style, pas celui des modèles.`;
  const motion = seul
    ? `Pose mon dessin de « ${e.element} » sur mon fond et fais-le ${e.genre === 'rotation' ? 'tourner' : 'glisser'} comme dans le modèle clip.mkv (${secondes}).`
    : e.genre === 'effet'
      ? `Pose mes ${dessins} de « ${e.element} » par-dessus mon image, dans l'ordre, ${cadence}, une seule fois.`
      : `Pose mes ${dessins} de « ${e.element} » au même endroit sur mon fond. Fais-les défiler ${e.sens === 'allerRetour' ? 'en aller et retour' : 'en rond'} `
        + `(ordre ${e.ordre.join(', ')}), ${cadence}, pendant ${secondes}, puis recommence.`;
  const rotoscopie = `Détoure « ${e.element} » dans clip.mkv et rends une image par pose, sur fond transparent.`;
  const pied = `\nDossier du modèle : ${dir}`;
  return { image: image + pied, motion: motion + pied, rotoscopie: rotoscopie + pied };
}

/** Un extrait tel qu'on le lit : sa fiche, son dossier, son résumé en une ligne et ses demandes. */
function lireExtrait(dir) {
  const e = lireJson(join(dir, 'extrait.json'));
  const n = e.poses.filter((p) => p.gardee).length, duree = `${virgule(e.fin - e.debut)} s`;
  const detail = !e.cadence || UN_DESSIN.includes(e.genre) ? `1 dessin · ${duree}`
    : `${n} pose${n > 1 ? 's' : ''} · ${e.cadence} dessin${e.cadence > 1 ? 's' : ''} par seconde · ${duree}`;
  return { nom: basename(dir), ...e, dossier: dir, detail, demandes: demandes(e, dir) };
}

const IPS = /, (\d+(?:\.\d+)?) fps/;
/** Le nombre d'images par seconde d'une vidéo, lu par ffmpeg ; null si elle n'est pas sur ce PC. */
async function imagesParSeconde(video, outils = {}) {
  if (!existsSync(video)) return null;
  return Number((await lancer(outils.ffmpeg ?? FFMPEG, ['-hide_banner', '-i', video], { quoi: 'ffmpeg' })).sortie.match(IPS)?.[1]) || 25;
}

/** Les extraits d'une vidéo, dans l'ordre du film. */
export function extraits(nom, { depot = DEPOT, videos = VIDEOS } = {}) {
  dossier(depot, nom);
  const dir = join(videos, nom, 'extraits');
  return (existsSync(dir) ? readdirSync(dir) : []).filter((d) => slug(d) === d && existsSync(join(dir, d, 'extrait.json')))
    .map((d) => lireExtrait(join(dir, d))).sort((a, b) => a.debut - b.debut);
}

/**
 * Découpe un passage de la vidéo (de « debut » à « fin », en secondes) dans un cadre, et le garde comme modèle :
 * clip.mkv, un dessin par pose (les images où le dessin change, les mêmes poses reconnues d'un tour à l'autre) et la fiche.
 * La cadence et le sens de la boucle sont mesurés. Une rotation ou un déplacement ne garde qu'un dessin, le premier.
 * « seuil » : l'écart (0 à 255) au-delà duquel deux images sont deux poses ; plus bas, plus de poses.
 */
export async function extraire(nom, { element, genre = 'boucle', debut, fin, cadre, remplacer = false } = {}, { depot = DEPOT, videos = VIDEOS, outils = {}, seuil = 14 } = {}) {
  const ref = dossier(depot, nom);
  element = String(element ?? '').trim().slice(0, 80);
  if (!element) throw new Souci("Il manque le nom de l'élément.", "Donne un nom court, par exemple « L'ouvrier à la pioche ».");
  parmi(genre, GENRES, 'Genre inconnu');
  debut = Number(debut);
  fin = Number(fin);
  if (!(debut >= 0) || !(fin > debut)) throw new Souci(`Passage refusé : de ${debut} à ${fin}.`, 'Donne un début et une fin en secondes, la fin après le début.');
  const duree = fin - debut;
  if (duree > MAX_EXTRAIT) throw new Souci(`Un extrait dure ${MAX_EXTRAIT} secondes au plus ; celui-ci en ferait ${virgule(duree)}.`, 'Rapproche le début et la fin.');
  if (!(seuil >= 0 && seuil <= 255)) throw new Souci(`Seuil refusé : ${seuil}`, 'Donne un nombre de 0 à 255 : plus bas, plus de poses.');
  if (cadre) {
    // Des nombres entiers, rien d'autre : ils entrent dans un filtre de ffmpeg. Largeur et hauteur paires, pour l'encodeur.
    cadre = { x: Number(cadre.x), y: Number(cadre.y), l: Number(cadre.l) - (Number(cadre.l) % 2), h: Number(cadre.h) - (Number(cadre.h) % 2) };
    if (!Object.values(cadre).every(Number.isInteger) || cadre.x < 0 || cadre.y < 0 || cadre.l < 16 || cadre.h < 16)
      throw new Souci('Cadre refusé.', 'Dessine un cadre de 16 pixels de côté au moins, dans l\'image.');
  }
  const video = join(videos, nom, 'video.mkv');
  if (!existsSync(video)) throw new Souci(`La vidéo de ${nom} n'est pas sur ce PC.`, `Fais-la venir : ajouter ${lireJson(join(ref, 'reference.json')).url}`);
  const cle = slug(element), dir = join(videos, nom, 'extraits', cle);
  if (existsSync(dir) && !remplacer) throw new Souci(`Un extrait porte déjà ce nom : ${cle}`, 'Donne un autre nom, ou remplace-le.');

  // Tout se fabrique dans un dossier provisoire : un échec ne laisse rien, un remplacement ne casse pas l'ancien avant d'avoir le nouveau.
  const travail = mkdtempSync(join(videos, nom, '.extrait-'));
  try {
    mkdirSync(join(travail, 'poses'));
    const tri = UN_DESSIN.includes(genre) ? "select='eq(n,0)'" : 'mpdecimate'; // ponytail: réglages par défaut de mpdecimate ; les exposer si une vidéo très compressée donne trop de poses
    const graphe = `[0:v]${cadre ? `crop=${cadre.l}:${cadre.h}:${cadre.x}:${cadre.y},` : ''}split[c][d];[d]${tri},showinfo,split[p][q];[q]scale=${GRILLE}:${GRILLE},format=gray[s]`;
    const { code, sortie } = await lancer(outils.ffmpeg ?? FFMPEG, ['-hide_banner', '-nostats', '-ss', String(debut), '-t', String(duree), '-i', video, '-filter_complex', graphe,
      '-map', '[c]', '-an', '-c:v', 'libx264', '-crf', '16', '-preset', 'veryfast', '-pix_fmt', 'yuv420p', join(travail, 'clip.mkv'),
      '-map', '[p]', '-fps_mode', 'vfr', join(travail, 'poses', 'brut-%03d.png'),
      '-map', '[s]', '-fps_mode', 'vfr', '-f', 'rawvideo', join(travail, 'signes.bin')], { quoi: 'ffmpeg' });
    // ffmpeg recale sans rien dire un cadre qui dépasse : on le refuse, pour ne pas garder autre chose que ce qui a été dessiné.
    const [, largeur, hauteur] = sortie.match(/Stream #0:\d+.*Video:.*?(\d{2,5})x(\d{2,5})/) ?? [];
    if (cadre && largeur && (cadre.x + cadre.l > largeur || cadre.y + cadre.h > hauteur)) throw new Souci(`Le cadre sort de l'image (${largeur} × ${hauteur}).`, 'Redessine-le dans l\'image.');
    const temps = tempsDesPlans(sortie);
    if (code !== 0 || !temps.length) throw new Souci(`ffmpeg n'a pas pu découper l'extrait : ${sortie.trim().split('\n').at(-1)}`, 'Vérifie que le passage est bien dans la vidéo et le cadre dans l\'image.');

    // Deux images qui se ressemblent sur une grille de 32 × 32 sont la même pose : un ouvrier qui revient à sa première position n'en fait pas une quatrième.
    const signes = readFileSync(join(travail, 'signes.bin')), taille = GRILLE * GRILLE;
    const ecart = (a, b) => a.reduce((max, v, i) => Math.max(max, Math.abs(v - b[i])), 0);
    const ips = Number(sortie.match(IPS)?.[1]) || 25;
    let modeles = [], suite = [];
    temps.slice(0, Math.floor(signes.length / taille)).forEach((t, i) => {
      const signe = signes.subarray(i * taille, (i + 1) * taille), tenue = ((temps[i + 1] ?? duree) - t) * ips;
      let k = modeles.findIndex((m) => ecart(m.signe, signe) <= seuil);
      if (k < 0) k = modeles.push({ signe, brut: i + 1, tenues: [] }) - 1;
      // La même pose qui continue (une image presque pareille, le grain de la vidéo) n'est pas un nouveau dessin : sa tenue s'allonge.
      if (suite.at(-1) === k + 1) modeles[k].tenues[modeles[k].tenues.length - 1] += tenue;
      else { modeles[k].tenues.push(tenue); suite.push(k + 1); }
    });
    // ponytail: au-delà de 24 poses (un effet long, un mouvement continu), on en garde 24 réparties et l'ordre mesuré est perdu.
    if (modeles.length > MAX_POSES) { modeles = repartir(modeles, MAX_POSES); suite = modeles.map((_, k) => k + 1); }
    // Un aller et retour pris en plein élan (milieu, droite, milieu, gauche) : les poses sont numérotées d'un bout à l'autre du geste,
    // pour que « 1, 2, 3, 2 » soit bien le mouvement de la vidéo. Le premier bout : une pose entourée deux fois de la même.
    // ponytail: un geste plus tordu (un huit, deux boucles mêlées) garde l'ordre de première apparition ; son ordre se corrige dans extrait.json.
    const bout = suite.findIndex((p, i) => i > 0 && suite[i - 1] === suite[i + 1] && p !== suite[i - 1]);
    if (bout > 0 && new Set(suite.slice(0, bout + 1)).size < modeles.length) {
      const suivant = suite.findIndex((p, i) => i > bout && (i === suite.length - 1 || suite[i - 1] === suite[i + 1]));
      const rangs = [...new Set([...suite.slice(bout, suivant + 1), ...suite])];
      modeles = rangs.map((n) => modeles[n - 1]);
      suite = suite.map((n) => rangs.indexOf(n) + 1);
    }
    const poses = modeles.map((m, k) => {
      const fichier = `${String(k + 1).padStart(2, '0')}.png`;
      renameSync(join(travail, 'poses', `brut-${String(m.brut).padStart(3, '0')}.png`), join(travail, 'poses', fichier));
      return { fichier, tenue: Math.max(1, Math.round(m.tenues.reduce((a, b) => a + b, 0) / m.tenues.length)), gardee: true };
    });
    for (const f of readdirSync(join(travail, 'poses'))) if (f.startsWith('brut-')) rmSync(join(travail, 'poses', f));
    rmSync(join(travail, 'signes.bin'));

    // Aller et retour : la boucle repasse par une pose qu'elle vient de quitter (1, 2, 3, 2).
    const sens = modeles.length >= 3 && suite.some((p, i) => p === suite[i + 2] && p !== suite[i + 1]) ? 'allerRetour' : 'rond';
    const cadence = UN_DESSIN.includes(genre) ? 0 : Math.max(1, Math.round(suite.length / duree));
    ecrireJson(join(travail, 'extrait.json'), { element, genre, debut, fin, cadre: cadre ?? null, images_par_seconde: ips, poses, suite, cadence, sens,
      ordre: ordreDe(poses, sens), note: '', cree_le: new Date().toLocaleDateString('sv') });
    rmSync(dir, { recursive: true, force: true, ...PATIENT });
    mkdirSync(join(videos, nom, 'extraits'), { recursive: true });
    await renommer(travail, dir);
  } catch (e) {
    rmSync(travail, { recursive: true, force: true });
    throw e;
  }
  return lireExtrait(dir);
}

/** Règle un extrait : les poses gardées, la cadence, le sens de la boucle, le genre, la note. L'ordre des poses suit. */
export function reglerExtrait(nom, extrait, champs = {}, { depot = DEPOT, videos = VIDEOS } = {}) {
  const dir = dossierExtrait(nom, extrait, { depot, videos }), e = lireJson(join(dir, 'extrait.json'));
  if (champs.gardees !== undefined) {
    const gardees = [champs.gardees].flat().map(String);
    const inconnue = gardees.find((f) => !e.poses.some((p) => p.fichier === f));
    if (inconnue !== undefined) throw new Souci(`Pose inconnue : ${inconnue}`, 'Choisis parmi les poses de cet extrait.');
    if (!gardees.length) throw new Souci('Garde au moins une pose.', 'Coche celle que tu veux garder.');
    for (const p of e.poses) p.gardee = gardees.includes(p.fichier);
  }
  if (champs.cadence !== undefined) {
    if (!Number.isInteger(Number(champs.cadence)) || champs.cadence < 1 || champs.cadence > 30) throw new Souci(`Cadence refusée : ${champs.cadence}`, 'Donne un nombre de dessins par seconde, de 1 à 30.');
    e.cadence = Number(champs.cadence);
  }
  if (champs.sens !== undefined) e.sens = parmi(champs.sens, SENS, 'Sens inconnu')[0] ?? e.sens;
  if (champs.genre !== undefined) e.genre = parmi(champs.genre, GENRES, 'Genre inconnu')[0] ?? e.genre;
  if (champs.note !== undefined) e.note = court(champs.note);
  if (champs.element !== undefined) {
    // Le dossier garde son premier nom : les chemins déjà donnés aux autres outils tiennent.
    e.element = String(champs.element).trim().slice(0, 80);
    if (!e.element) throw new Souci("Il manque le nom de l'élément.", "Donne un nom court, par exemple « L'ouvrier à la pioche ».");
  }
  e.ordre = ordreDe(e.poses, e.sens);
  ecrireJson(join(dir, 'extrait.json'), e);
  return lireExtrait(dir);
}

/** Retire un extrait : son dossier part, la vidéo reste. */
export function retirerExtrait(nom, extrait, { depot = DEPOT, videos = VIDEOS } = {}) {
  rmSync(dossierExtrait(nom, extrait, { depot, videos }), { recursive: true, ...PATIENT });
}

/** Envoie un fichier, en entier ou par morceau (Range) : le lecteur vidéo en a besoin pour se déplacer dans la vidéo. */
function envoyer(req, res, chemin, type) {
  const taille = statSync(chemin, { throwIfNoEntry: false })?.size;
  if (taille === undefined) return void res.writeHead(404).end();
  const morceau = req.headers.range?.match(/^bytes=(\d+)-(\d*)$/);
  const debut = morceau ? Number(morceau[1]) : 0;
  const fin = morceau?.[2] ? Math.min(Number(morceau[2]), taille - 1) : taille - 1;
  if (debut > fin) return void res.writeHead(416, { 'content-range': `bytes */${taille}` }).end();
  res.writeHead(morceau ? 206 : 200, { 'content-type': type, 'accept-ranges': 'bytes', 'content-length': fin - debut + 1, 'cache-control': 'no-store', ...(morceau && { 'content-range': `bytes ${debut}-${fin}/${taille}` }) });
  // pipeline referme le fichier dès que le lecteur s'en va : sous Windows, un fichier resté ouvert empêche de renommer son dossier.
  pipeline(createReadStream(chemin, { start: debut, end: fin }), res, () => {});
}

/**
 * La page locale : coller un lien, lire la vidéo, choisir les images. Elle appelle les mêmes fonctions que la commande.
 * À lancer sur 127.0.0.1 seulement. Elle refuse ce qui vient d'un autre site : un autre nom d'hôte (DNS rebinding),
 * une autre origine, ou une écriture qui n'est pas du JSON (un formulaire d'un autre site ne peut pas en envoyer).
 */
export function serveur({ depot = DEPOT, videos = VIDEOS, outils = {}, ouvrir = ouvrirDossier, naviguer = ouvrirAdresse } = {}) {
  const ou = { depot, videos, outils };
  const fiche = (nom) => {
    const ref = dossier(depot, nom);
    const donnees = lireJson(join(ref, 'reference.json'));
    // Une vidéo ne montre que ses images nommées par leur seconde ; une collection montre toutes les siennes.
    const images = (dir) => (existsSync(dir) ? readdirSync(dir).filter((f) => (donnees.plateforme === 'images' ? IMAGE.test(f) : Number.isFinite(secondes(f)))).sort() : []);
    const gardees = images(join(ref, 'images'));
    const texte = join(ref, 'transcript.md');
    // Les photos choisies d'une vidéo : ce qui, dans ses images, n'est pas un plan.
    const photos = donnees.plateforme === 'images' || !existsSync(join(ref, 'images')) ? [] : readdirSync(join(ref, 'images')).filter((f) => IMAGE.test(f) && !gardees.includes(f)).sort();
    const lie = lireJson(join(ref, 'pinterest.json'));
    // Une planche : ses éléments avec leur recherche Google Images, et d'où vient chaque photo (Commons : auteur et licence).
    const textes = donnees.elements ? lireJson(join(ref, 'textes.json')) ?? {} : null;
    return {
      ...donnees, nom, images: gardees, photos, plans: [...new Set([...images(join(videos, nom, 'plans')), ...gardees])].sort(),
      ...(textes && { elements: donnees.elements.map((e) => ({ ...e, cle: slug(e.nom), google: adresseGoogle(e.mots) })),
        provenances: Object.fromEntries(Object.entries(textes).map(([f, t]) => [f, { lien: t.lien || undefined, auteur: t.auteur, licence: t.licence }])) }),
      pinterest: lie?.tableau ? { tableau: lie.tableau, prises: lie.epingles?.length ?? 0 } : null,
      transcript: existsSync(texte) ? readFileSync(texte, 'utf8') : '', video: existsSync(join(videos, nom, 'video.mkv')),
    };
  };
  const corps = async (req, max = 65536) => {
    let texte = '';
    for await (const morceau of req) if ((texte += morceau).length > max) throw new Souci('Demande trop longue.');
    return JSON.parse(texte || '{}');
  };

  async function repondre(req, res) {
    const json = (objet, statut = 200) => void res.writeHead(statut, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }).end(JSON.stringify(objet));
    const adresse = new URL(req.url, 'http://x');
    const [a, b, nom, action] = adresse.pathname.split('/').slice(1).map(decodeURIComponent);
    const api = a === 'api' && b === 'references';
    const groupe = a === 'api' && b === 'groupes' && !action;

    if (req.method === 'GET') {
      if (!a) return envoyer(req, res, fileURLToPath(new URL('./page.html', import.meta.url)), 'text/html; charset=utf-8');
      if (a === 'video' && b && !nom) return envoyer(req, res, join(videos, basename(dossier(depot, b)), 'video.mkv'), 'video/webm');
      if (a === 'image' && nom && !action) {
        const ref = dossier(depot, b);
        if (!IMAGE.test(nom)) throw new Souci(`Image inconnue : ${nom}`, '', 404);
        const plan = join(videos, b, 'plans', nom);
        return envoyer(req, res, existsSync(plan) ? plan : join(ref, 'images', nom), 'image/jpeg');
      }
      // Les fichiers d'un extrait : son clip et ses poses, rien d'autre.
      if (a === 'extrait' && action) {
        const dir = dossierExtrait(b, nom, ou);
        if (action === 'clip.mkv') return envoyer(req, res, join(dir, 'clip.mkv'), 'video/webm');
        if (!/^\d\d\.png$/.test(action)) throw new Souci(`Fichier inconnu : ${action}`, '', 404);
        return envoyer(req, res, join(dir, 'poses', action), 'image/png');
      }
      if (a === 'api' && b === 'extraits' && nom && !action) {
        const ref = dossier(depot, nom);
        return json({ titre: lireJson(join(ref, 'reference.json')).titre ?? nom, ips: await imagesParSeconde(join(videos, nom, 'video.mkv'), outils), extraits: extraits(nom, ou) });
      }
      if (a === 'api' && b === 'etat' && !nom) return json(await etat(ou));
      if (a === 'api' && b === 'bibliotheque' && !nom) return json(bibliotheque(Object.fromEntries(adresse.searchParams), ou));
      if (groupe && !nom) return json(groupes(depot));
      if (a === 'api' && b === 'import' && !nom) {
        const aTrier = join(videos, '_a-trier');
        return json({ dossier: aTrier, attente: existsSync(aTrier) ? readdirSync(aTrier).filter((f) => A_IMPORTER.test(f)).length : 0 });
      }
      if (api && !nom) return json(references(depot).filter((r) => (r.url || r.plateforme === 'images') && slug(r.nom) === r.nom).map((r) => fiche(r.nom)));
      if (api && action === 'commons') return json(await chercherCommons(nom, adresse.searchParams.get('element') ?? '', { ...ou, mots: adresse.searchParams.get('mots') ?? undefined }));
      if (api && action === 'credits') return json(credits(nom, ou));
      if (api && !action) return json(fiche(nom));
    } else if (a === 'api' && b === 'extraits' && nom) {
      // Un extrait animé : le découper (POST), le régler (PUT), le retirer (DELETE). Seuls des noms et des nombres viennent du navigateur.
      if (req.method === 'POST' && !action) return json(await extraire(nom, await corps(req), ou));
      if (req.method === 'PUT' && action) return json(reglerExtrait(nom, action, await corps(req), ou));
      if (req.method === 'DELETE' && action) return json(retirerExtrait(nom, action, ou) ?? {});
    } else if (a === 'api' && b === 'planches' && req.method === 'POST' && !nom) {
      const { titre, elements } = await corps(req);
      return json(planche(titre, Array.isArray(elements) ? elements : [], ou));
    } else if (api && req.method === 'POST' && action === 'elements') {
      dossier(depot, nom); // cette route complète une planche : elle n'en crée pas
      const { nom: element, mots, retirer: aRetirer } = await corps(req);
      return json(planche(nom, element === undefined ? [] : [{ nom: element, mots }], { ...ou, retirer: aRetirer === undefined ? [] : [String(aRetirer)] }));
    } else if (api && req.method === 'POST' && action === 'commons') {
      // Les photos cochées : seuls leurs numéros viennent du navigateur ; le reste est redemandé à Commons.
      const { element, ids } = await corps(req);
      return json(await prendreCommons(nom, element, ids, ou));
    } else if (api && req.method === 'POST' && action === 'recherches') {
      // Une recherche Google Images par élément s'ouvre dans le navigateur habituel du PC. L'adresse se déduit des mots enregistrés : rien ne vient du navigateur.
      const adresses = elementDe(depot, nom).fiche.elements.map((e) => adresseGoogle(e.mots));
      return json({ ouvert: adresses.map((x) => !!naviguer(x)).every(Boolean) && adresses.length > 0, adresses });
    } else if (api && req.method === 'POST' && !nom) {
      // L'ajout dure (téléchargement, découpage) : l'avancement part ligne par ligne, la dernière ligne est le résultat en JSON.
      const { lien, nom: voulu, pourquoi } = await corps(req);
      res.writeHead(200, { 'content-type': 'text/plain; charset=utf-8', 'cache-control': 'no-store' });
      const fin = await ajouter(lien, { ...ou, nom: voulu || undefined, pourquoi: String(pourquoi ?? ''), dire: (l) => res.write(`${l}\n`) })
        .then((r) => ({ nom: r.nom }), (e) => { if (!(e instanceof Souci)) console.error(e); return { erreur: e.message, geste: e.geste ?? '' }; });
      return void res.end(`${JSON.stringify(fin)}\n`);
    } else if (api && req.method === 'PUT' && !action) {
      const ref = dossier(depot, nom);
      const { pourquoi } = await corps(req);
      writeFileSync(join(ref, 'reference.json'), `${JSON.stringify({ ...lireJson(join(ref, 'reference.json')), pourquoi: String(pourquoi ?? '').slice(0, 2000) }, null, 2)}\n`);
      return json(fiche(nom));
    } else if (api && req.method === 'PUT' && action === 'images') {
      const { images: choisies } = await corps(req);
      garder(nom, Array.isArray(choisies) ? choisies.map(String) : [], ou);
      return json(fiche(nom));
    } else if (api && req.method === 'POST' && action === 'capture') {
      return json({ fichier: await capturer(nom, (await corps(req)).t, ou) });
    } else if (api && req.method === 'POST' && action === 'decoupe') {
      const { seuil } = await corps(req);
      await decoupe(nom, { ...ou, seuil: Number(seuil) > 0 ? Number(seuil) : undefined });
      return json(fiche(nom));
    } else if (api && req.method === 'POST' && action === 'transcript') {
      await transcrit(nom, ou);
      return json(fiche(nom));
    } else if (api && req.method === 'POST' && action === 'pinterest') {
      return json(lier(nom, (await corps(req)).tableau, ou));
    } else if (api && req.method === 'POST' && action === 'epingles') {
      return json(await synchroniser(nom, ou));
    } else if (api && req.method === 'POST' && action === 'titre') {
      return json(await renommerReference(nom, (await corps(req)).titre, ou));
    } else if (api && req.method === 'POST' && action === 'photos') {
      // Une photo choisie dans la page arrive en octets (base64, 30 Mo au plus), jamais comme un chemin du PC ; de son nom, seul un nom propre est gardé.
      dossier(depot, nom);
      const { nom: fichier, donnees, url, lien, source, element: voulu } = await corps(req, 40e6);
      const element = voulu === undefined ? undefined : String(voulu); // dans une planche : l'élément en cours, où va l'image
      // Une image glissée depuis une page web arrive par son adresse (url) ; une image copiée arrive en octets, avec l'adresse d'où elle vient (lien).
      // Rien d'autre qu'une adresse http(s) : jamais un chemin du PC.
      for (const adresse of [url, lien]) if (adresse !== undefined && !DU_WEB.test(String(adresse))) throw new Souci(`Adresse refusée : ${adresse}`, "Seule l'adresse http ou https d'une image est acceptée.");
      if (url !== undefined) return json(await importer([String(url)], { ...ou, nom, source: source || undefined, element }));
      const ext = extname(String(fichier ?? '')).toLowerCase();
      if (!A_IMPORTER.test(ext)) throw new Souci(`${fichier} n'est pas une image jpg, png ou webp.`);
      const tmp = mkdtempSync(join(tmpdir(), 'photo-'));
      try {
        const chemin = join(tmp, `${slug(basename(String(fichier), extname(String(fichier))))}${ext}`);
        writeFileSync(chemin, Buffer.from(String(donnees ?? ''), 'base64'));
        const r = await importer([chemin], { ...ou, nom, source: source || undefined, element });
        if (lien) decrire(`${r.nom}/${r.images[0]}`, { lien: String(lien) }, ou);
        return json(r);
      } finally { rmSync(tmp, { recursive: true, force: true }); }
    } else if (a === 'api' && b === 'images' && req.method === 'DELETE' && action) {
      retirer(`${nom}/${action}`, ou);
      return json({});
    } else if (a === 'api' && b === 'textes' && req.method === 'PUT' && action) {
      return json(decrire(`${nom}/${action}`, await corps(req), ou));
    } else if (groupe && req.method === 'POST' && !nom) {
      const champs = await corps(req);
      return json(grouper(champs.titre, champs, ou));
    } else if (groupe && req.method === 'PUT' && nom) {
      const connu = groupes(depot).find((g) => g.nom === nom);
      if (!connu) throw new Souci(`Groupe inconnu : ${nom}`, '', 404);
      return json(grouper(connu.titre, { ...await corps(req), remplacer: true }, ou));
    } else if (groupe && req.method === 'DELETE' && nom) {
      retirerGroupe(nom, ou);
      return json({});
    } else if (a === 'api' && b === 'dossier' && req.method === 'POST' && !nom) {
      // Le dossier s'ouvre sur le PC. Son chemin se déduit d'un nom de référence vérifié, ou c'est le dossier à trier : aucun chemin ne vient du navigateur.
      // « depot » : le dossier de la référence dans le dépôt (sa fiche, ses textes, ses images légères), ou celui de toutes les références.
      // « extrait » : le dossier d'un extrait animé de la référence, ou (true) celui de tous ses extraits.
      const { nom: voulu, depot: fiches, extrait } = await corps(req);
      const dir = extrait === true ? join(videos, basename(dossier(depot, voulu)), 'extraits') : extrait !== undefined ? dossierExtrait(voulu, extrait, ou)
        : fiches ? (voulu == null ? join(depot, 'references') : dossier(depot, voulu)) : join(videos, voulu == null ? '_a-trier' : basename(dossier(depot, voulu)));
      if (!fiches && voulu == null) mkdirSync(dir, { recursive: true });
      else if (!existsSync(dir)) throw new Souci(`Ce dossier n'est pas sur ce PC : ${dir}`, '', 404);
      return json({ dossier: dir, ouvert: !!ouvrir(dir) });
    } else if (a === 'api' && b === 'import' && req.method === 'POST' && !nom) {
      // La page n'importe que le dossier à trier du PC : aucun chemin ne vient du navigateur.
      const { nom: collection, source, auteur } = await corps(req);
      return json(await importer([], { ...ou, nom: collection, source: source || undefined, auteur: String(auteur ?? '') }));
    }
    json({ erreur: 'Rien à cette adresse.' }, 404);
  }

  return createServer((req, res) => {
    const hote = req.headers.host ?? '';
    if (!/^(127\.0\.0\.1|localhost)(:\d+)?$/.test(hote)) return void res.writeHead(403).end();
    if (req.method !== 'GET') {
      if (!/^application\/json\b/.test(req.headers['content-type'] ?? '')) return void res.writeHead(415).end();
      if (req.headers.origin && req.headers.origin !== `http://${hote}`) return void res.writeHead(403).end();
    }
    repondre(req, res).catch((e) => {
      const connu = e instanceof Souci || e instanceof SyntaxError || e instanceof URIError;
      if (!connu) console.error(e);
      if (res.headersSent) return void res.end();
      res.writeHead(e.statut ?? (connu ? 400 : 500), { 'content-type': 'application/json; charset=utf-8' }).end(JSON.stringify({ erreur: e.message, geste: e.geste ?? '' }));
    });
  });
}

/** Ce qui est installé sur ce PC et ce qui manque, avec le geste. Les deux dernières lignes ne servent qu'aux vidéos sans sous-titres. */
export async function etat({ videos = VIDEOS, outils = {} } = {}) {
  const ffmpeg = outils.ffmpeg ?? FFMPEG;
  const dit = (quoi, programme, args) => lancer(programme, args, { quoi }).then(({ code, sortie }) => (code === 0 ? sortie.trim() : ''), () => '');
  const [ytDlp, deno, version, filtres, galleryDl] = await Promise.all([
    dit('yt-dlp', outils.ytDlp ?? YT_DLP, ['--version']), dit('deno', 'deno', ['--version']), dit('ffmpeg', ffmpeg, ['-version']), dit('ffmpeg', ffmpeg, ['-hide_banner', '-filters']),
    dit('gallery-dl', outils.galleryDl ?? GALLERY_DL, ['--version']),
  ]);
  const { modeles, modele } = modeleWhisper(videos);
  const ligne = (quoi, trouve, geste, facultatif = false) => ({ quoi, ok: !!trouve, detail: trouve ? trouve.split('\n')[0] : 'manque', geste, facultatif });
  return [
    ligne('yt-dlp (récupérer la vidéo)', ytDlp, 'winget install yt-dlp.yt-dlp'),
    ligne('Deno (demandé par YouTube)', deno, 'winget install DenoLand.Deno'),
    ligne('ffmpeg (découper les images)', version, 'winget install Gyan.FFmpeg'),
    ligne('Whisper dans ffmpeg (transcrire sans sous-titres)', / whisper /.test(filtres) && 'présent', 'winget install Gyan.FFmpeg (version complète, 8 ou plus)', true),
    ligne('Modèle Whisper', modele && existsSync(modele) && modele, `poser un fichier ggml-*.bin de whisper.cpp dans ${modeles}`, true),
    ligne('gallery-dl (lire un tableau Pinterest lié)', galleryDl, 'winget install mikf.gallery-dl', true),
  ];
}

/** De quoi ouvrir la page dans sa propre fenêtre, sans barre d'adresse, comme une application : Edge, livré avec Windows, en mode « app ». */
export function fenetre(url, plateforme = process.platform) {
  return plateforme === 'win32' ? ['cmd', ['/c', 'start', '', 'msedge', `--app=${url}`]] : null;
}

/** De quoi ouvrir un dossier du PC : l'Explorateur de Windows. Ailleurs rien n'est lancé, la page montre le chemin. */
export function explorateur(dossier, plateforme = process.platform) {
  return plateforme === 'win32' ? ['explorer.exe', [dossier]] : null;
}
/** De quoi ouvrir une adresse dans le navigateur habituel du PC, sans shell (une adresse contient des « & »). Ailleurs rien n'est lancé. */
export function navigateur(adresse, plateforme = process.platform) {
  return plateforme === 'win32' ? ['rundll32', ['url.dll,FileProtocolHandler', adresse]] : null;
}
function detacher(quoi) {
  const [programme, args] = quoi ?? [];
  if (programme) spawn(programme, args, { detached: true, stdio: 'ignore' }).on('error', () => {}).unref();
  return !!programme;
}
function ouvrirDossier(dossier) { return detacher(explorateur(dossier)); }
function ouvrirAdresse(adresse) { return detacher(navigateur(adresse)); }

const MODE_D_EMPLOI = `Références de style : un lien YouTube ou Instagram devient une fiche, un transcript et des images.

  node outil/reference.mjs ajouter <lien> [--nom vox-cartes] [--pourquoi "ce que j'aime"] [--textes]
      récupère la vidéo (elle reste sur le PC), écrit la fiche et le transcript, découpe une image par plan
      --textes : la fiche et le transcript seulement ; redonner le lien sans --textes fait venir la vidéo et ses images
  node outil/reference.mjs lot <lien d'une chaîne ou d'une liste de lecture YouTube> [--mots map,geolayers] [--textes] [--max 20] [--serie "Tutoriels de cartes"] [--pause 10]
      ajoute les vidéos d'une chaîne par passages de 20 au plus ; ce qui est déjà là n'est pas refait : relancer reprend la suite
      --mots : seulement les titres qui contiennent un de ces mots ; --max 0 : compte sans rien prendre ; --pause : secondes entre deux vidéos
      si la plateforme bloque, le lot s'arrête : relance plus tard, pas en boucle
  node outil/reference.mjs decouper <nom> [--seuil 0.3]
      refait les images ; un seuil plus bas donne plus d'images, plus haut en donne moins
  node outil/reference.mjs transcrire <nom>
      refait le transcript (sous-titres de la vidéo, sinon Whisper)
  node outil/reference.mjs extraire <nom> "<élément>" --debut 134 --fin 136.5 [--cadre x,y,largeur,hauteur] [--genre boucle|rotation|deplacement|effet] [--seuil 14] [--remplacer]
      garde un passage animé de la vidéo comme modèle (20 secondes au plus) : clip.mkv, un dessin par pose, la cadence et le sens mesurés
      rotation, deplacement : un seul dessin ; --seuil (0 à 255) : plus bas donne plus de poses, plus haut en donne moins
      --retirer <extrait> à la place de l'élément : retire l'extrait
  node outil/reference.mjs regler <nom> <extrait> [--poses 01,03] [--cadence 4] [--sens allerRetour|rond] [--genre …] [--note "…"]
      règle un extrait : les poses gardées, le nombre de dessins par seconde, le sens de la boucle
  node outil/reference.mjs extraits <nom> [extrait]
      une ligne par extrait ; avec un extrait : les demandes prêtes à coller dans Studio Image, Studio Motion et la rotoscopie
  node outil/reference.mjs importer [fichiers, dossiers ou adresses https://…] --nom "Jamie Jones" [--source pinterest|midjourney|web|fichier] [--auteur "…"]
      range des images dans une collection (un artiste, un thème) ; sans chemin, prend celles du dossier _a-trier
      une adresse d'image est téléchargée et devient le lien d'origine de l'image
      avec le nom d'une vidéo, ce sont des photos choisies qui entrent dans sa fiche
      avec le nom d'une planche et --element "Les barques", les images se rangent dans cet élément
  node outil/reference.mjs planche "<titre>" ["Élément" ou "Élément=mots cherchés"…] [--retirer "Élément"]
      crée ou complète une planche : les éléments d'une vidéo (un lieu, un bâtiment, un objet), chacun avec ses photos
  node outil/reference.mjs commons <planche> "<élément>" [mots…]
      cherche des photos libres sur Wikimedia Commons ; une ligne par photo : numéro, titre, auteur, licence, taille
  node outil/reference.mjs commons <planche> "<élément>" --prendre 123,456
      range ces photos dans l'élément, avec leur auteur, leur licence et leur page d'origine
  node outil/reference.mjs credits <planche>
      le texte des crédits à mettre sous la vidéo : une ligne par photo de Commons
  node outil/reference.mjs retirer <reference/image.jpg>
      retire une image de sa référence, de ses textes et des groupes ; l'original reste sur le PC
  node outil/reference.mjs renommer <nom> "<nouveau titre>"
      change le titre ; le dossier (dépôt et PC), les textes et les groupes suivent le nouveau nom
  node outil/reference.mjs lier <nom> https://www.pinterest.com/<compte>/<tableau>/
      lie un tableau Pinterest à la référence : seules ses épingles pas encore prises y entreront
  node outil/reference.mjs synchroniser [nom…]
      prend les nouvelles images des tableaux liés (gallery-dl lit le tableau, qui doit être public) ; une ligne par référence
  node outil/reference.mjs decrire <reference/image.jpg> [--sujet "…"] [--composition "…"] [--style "…"] [--art "…"]
        [--categorie style,composition,art-digital] [--pour storyboard,parallaxe,texte-video] [--lien https://…] [--relu]
      écrit ou retouche le texte d'une image
  node outil/reference.mjs grouper "<titre>" [reference/image.jpg…] [--categorie style] [--pour parallaxe] [--texte "…"] [--remplacer]
      crée ou complète un groupe : des images et un texte qui vont ensemble (sans image, c'est un thème)
  node outil/reference.mjs chercher [mots…] [--categorie …] [--pour …] [--source video|pinterest|…]
      une ligne par image ou par groupe trouvé
  node outil/reference.mjs groupes
  node outil/reference.mjs liste
  node outil/reference.mjs etat
      ce qui est installé, ce qui manque
  node outil/reference.mjs ui [--port 5199]
      la page, dans sa propre fenêtre : coller un lien, lire la vidéo, choisir les images à garder

Vidéos : ${VIDEOS}
Dépôt  : ${DEPOT}`;

async function main() {
  const texte = { type: 'string' }, oui = { type: 'boolean' };
  const { values, positionals: [commande, ...cibles] } = parseArgs({
    allowPositionals: true,
    options: { nom: texte, pourquoi: texte, seuil: texte, port: texte, source: texte, auteur: texte, sujet: texte, composition: texte, style: texte, art: texte,
      categorie: texte, pour: texte, texte, lien: texte, relu: oui, remplacer: oui, element: texte, prendre: texte, retirer: texte,
      textes: oui, serie: texte, mots: texte, max: texte, pause: texte, debut: texte, fin: texte, cadre: texte, genre: texte, poses: texte, cadence: texte, sens: texte, note: texte },
  });
  const [cible, ...autres] = cibles;
  const dire = (l) => console.log(l);
  const liste = (v) => v?.split(',').map((x) => x.trim()).filter(Boolean);
  const pluriel = (n, mot) => `${n} ${mot}${n > 1 ? 's' : ''}`;
  if (commande === 'ajouter') {
    const r = await ajouter(cible, { nom: values.nom, pourquoi: values.pourquoi, serie: values.serie, textes: values.textes, dire });
    const transcrit = r.lignes === undefined ? 'transcript gardé' : `transcript (${r.lignes} lignes)`;
    dire(`\nRéférence prête : ${r.dossier}\n  fiche, ${transcrit}, ${r.video ? `${r.images.length} images gardées sur ${r.plans.length} découpées\n  vidéo : ${r.video}` : "textes seulement : la vidéo n'est pas sur ce PC"}`);
  } else if (commande === 'lot') {
    const s = (n) => (n > 1 ? 's' : '');
    const r = await lot(cible, { mots: liste(values.mots), max: Number(values.max ?? 20), textes: values.textes, serie: values.serie, pause: Number(values.pause ?? 10), dire });
    dire(`${r.trouvees} vidéo${s(r.trouvees)} trouvée${s(r.trouvees)}, ${r.ajoutees.length} ajoutée${s(r.ajoutees.length)}, ${r.deja} déjà là, `
      + `${r.restent} reste${r.restent > 1 ? 'nt' : ''} à prendre${r.restent ? ' : relance la même commande.' : '.'}`);
    if (r.arret) { dire(`Arrêt : ${r.arret}`); process.exitCode = 1; }
  } else if (commande === 'extraire') {
    if (values.retirer !== undefined) {
      retirerExtrait(cible, values.retirer);
      dire(`Extrait retiré : ${values.retirer}`);
    } else {
      const [x, y, l, h] = liste(values.cadre)?.map(Number) ?? [];
      const e = await extraire(cible, { element: autres.join(' '), genre: values.genre, debut: values.debut, fin: values.fin, cadre: values.cadre === undefined ? undefined : { x, y, l, h }, remplacer: values.remplacer },
        { seuil: values.seuil === undefined ? undefined : Number(values.seuil) });
      dire(`Extrait prêt : ${e.nom} (${e.detail})\n  dossier : ${e.dossier}`);
    }
  } else if (commande === 'regler') {
    // « --poses 1,03 » : les poses gardées, par leur numéro.
    const e = reglerExtrait(cible, autres[0], { gardees: liste(values.poses)?.map((n) => `${n.replace(/\.png$/, '').padStart(2, '0')}.png`),
      cadence: values.cadence, sens: values.sens, genre: values.genre, note: values.note });
    dire(`${e.nom} : ${e.detail}, ordre ${e.ordre.join(', ')}`);
  } else if (commande === 'extraits') {
    const tous = extraits(cible);
    if (autres.length) {
      const e = tous.find((x) => x.nom === autres[0]);
      if (!e) throw new Souci(`Extrait inconnu : ${autres[0]}`, "Les extraits d'une vidéo sont listés par la commande « extraits ».");
      dire(`Studio Image :\n${e.demandes.image}\n\nStudio Motion :\n${e.demandes.motion}\n\nRotoscopie, seulement si besoin :\n${e.demandes.rotoscopie}`);
    } else dire(tous.map((e) => [e.nom, e.genre, e.detail, e.dossier].join('\t')).join('\n') || 'Aucun extrait.');
  } else if (commande === 'decouper') {
    await decoupe(cible, { seuil: values.seuil === undefined ? undefined : Number(values.seuil), dire });
  } else if (commande === 'transcrire') {
    await transcrit(cible, { dire });
  } else if (commande === 'importer') {
    const r = await importer(cibles, { nom: values.nom, source: values.source, auteur: values.auteur, element: values.element });
    dire(`${r.nom} : ${pluriel(r.images.length, 'image')} ajoutée${r.images.length > 1 ? 's' : ''} (${r.images.join(', ')})`);
    for (const x of r.refusees) dire(`refusée : ${x.fichier} (${x.raison})`);
  } else if (commande === 'planche') {
    // « Le phare=phare des Sablons » : l'élément et ses mots cherchés.
    const r = planche(cible, autres.map((a) => ({ nom: a.split('=')[0], mots: a.split('=').slice(1).join('=') })), { retirer: values.retirer === undefined ? [] : [values.retirer] });
    dire(`${r.nom} : ${pluriel(r.elements.length, 'élément')}${r.elements.length ? ` (${r.elements.map((e) => e.nom).join(', ')})` : ''}`);
  } else if (commande === 'commons') {
    const [element, ...mots] = autres;
    if (values.prendre === undefined) {
      const r = await chercherCommons(cible, element, { mots: mots.join(' ') });
      dire(r.photos.map((p) => [p.id, p.titre, p.auteur, p.licence, `${p.largeur}x${p.hauteur}`, ...(p.deja ? ['déjà dans la planche'] : [])].join('\t')).join('\n') || 'Rien trouvé.');
    } else {
      const r = await prendreCommons(cible, element, liste(values.prendre));
      dire(`${r.nom}, ${r.element} : ${pluriel(r.images.length, 'photo')} ajoutée${r.images.length > 1 ? 's' : ''}${r.images.length ? ` (${r.images.join(', ')})` : ''}${r.deja ? `, ${r.deja} déjà dans la planche` : ''}`);
      for (const x of r.refusees) dire(`refusée : ${x.photo} (${x.raison})`);
    }
  } else if (commande === 'credits') {
    dire(credits(cible).texte || 'Aucune photo de Commons dans cette planche : rien à créditer.');
  } else if (commande === 'retirer') {
    retirer(cible);
    dire(`Image retirée : ${cible}`);
  } else if (commande === 'lier') {
    const r = lier(cibles[0] ?? '', cibles[1]);
    console.log(`Tableau Pinterest lié à ${r.nom} : ${r.tableau}`);
  } else if (commande === 'synchroniser') {
    // Sans nom : toutes les références qui ont un tableau lié.
    const noms = cibles.length ? cibles : readdirSync(join(DEPOT, 'references')).filter((n) => lireJson(join(DEPOT, 'references', n, 'pinterest.json'))?.tableau);
    const s = (n) => (n > 1 ? 's' : '');
    for (const n of noms) {
      const r = await synchroniser(n);
      console.log(`${r.nom} : ${r.nouvelles.length} nouvelle${s(r.nouvelles.length)} image${s(r.nouvelles.length)}, ${r.deja} déjà prise${s(r.deja)}`
        + (r.refusees.length ? `, ${r.refusees.length} refusée${s(r.refusees.length)} (${[...new Set(r.refusees.map((x) => x.raison))].join(' ; ')})` : '')
        + (r.ignorees ? `, ${r.ignorees} ignorée${s(r.ignorees)} (pas des images)` : ''));
    }
  } else if (commande === 'renommer') {
    const r = await renommerReference(cible, autres.join(' '));
    dire(`${cible} devient ${r.nom} : ${r.titre}`);
  } else if (commande === 'decrire') {
    decrire(cible, { sujet: values.sujet, composition: values.composition, style: values.style, art: values.art, lien: values.lien,
      categories: liste(values.categorie), pour: liste(values.pour), relu: values.relu });
    dire(`Texte écrit : ${cible}`);
  } else if (commande === 'grouper') {
    const g = grouper(cible, { categorie: values.categorie, pour: liste(values.pour), texte: values.texte, images: autres.length ? autres : undefined, remplacer: values.remplacer });
    dire(`${g.nom} : ${pluriel(g.images.length, 'image')}`);
  } else if (commande === 'chercher' || commande === 'groupes') {
    const r = bibliotheque(commande === 'groupes' ? {} : { q: cibles.join(' '), categorie: values.categorie, pour: values.pour, source: values.source });
    const lignes = [...(commande === 'groupes' ? [] : r.images.map((i) => `image\t${i.id}\t${i.sujet}`)), ...r.groupes.map((g) => `groupe\t${g.nom}\t${g.titre}\t${pluriel(g.images.length, 'image')}`)];
    dire(lignes.join('\n') || 'Rien trouvé.');
  } else if (commande === 'liste') {
    for (const r of references()) dire(`${r.nom}\t${r.titre ?? ''}\t${r.auteur ?? ''}\t${r.url ?? ''}${r.serie ? `\t${r.serie}` : ''}`);
  } else if (commande === 'etat') {
    const lignes = await etat();
    for (const l of lignes) dire(`${l.ok ? 'ok    ' : 'manque'}  ${l.quoi} : ${l.ok ? l.detail : `manque, ${l.geste}`}`);
    if (lignes.some((l) => !l.ok && !l.facultatif)) process.exitCode = 1;
  } else if (commande === 'ui') {
    const url = `http://127.0.0.1:${Number(values.port ?? 5199)}`;
    serveur().on('error', (e) => { console.error(e.code === 'EADDRINUSE' ? `${url} est déjà pris : la page tourne sans doute déjà.` : e); process.exitCode = 1; })
      .listen(Number(values.port ?? 5199), '127.0.0.1', () => {
        dire(`La page est ouverte sur ${url} (Ctrl+C pour l'arrêter).`);
        const [programme, args] = fenetre(url) ?? [];
        if (programme) spawn(programme, args, { detached: true, stdio: 'ignore', windowsHide: true }).unref();
      });
  } else {
    dire(MODE_D_EMPLOI);
  }
}

if (resolve(process.argv[1] ?? '').toLowerCase() === fileURLToPath(import.meta.url).toLowerCase()) {
  main().catch((e) => {
    console.error(e instanceof Souci ? `${e.message}\n${e.geste}` : e);
    process.exitCode = 1;
  });
}
