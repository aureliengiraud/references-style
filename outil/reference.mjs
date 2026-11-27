#!/usr/bin/env node
// Outil « reference » : un lien YouTube ou Instagram devient une référence de style.
// La vidéo reste sur le PC ; la fiche, le transcript et dix images au plus vont dans ce dépôt.
// Node seul, aucune dépendance. Briques appelées : yt-dlp (Unlicense), Deno (MIT, pour YouTube), ffmpeg.
// Usage privé : on s'inspire d'un style, on ne republie pas la vidéo.

import { spawn } from 'node:child_process';
import { copyFileSync, createReadStream, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { homedir } from 'node:os';
import { basename, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

/** Le dépôt (léger, dans Git) et le dossier des vidéos (lourd, sur le PC seulement). */
const DEPOT = process.env.REFERENCES_DEPOT ?? fileURLToPath(new URL('..', import.meta.url));
const VIDEOS = process.env.REFERENCES_VIDEOS ?? join(homedir(), 'Parallaxes', 'references');
const YT_DLP = process.env.YT_DLP ?? 'yt-dlp';
const FFMPEG = process.env.FFMPEG ?? 'ffmpeg';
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

/** Un nom de dossier : minuscules, chiffres et tirets, 60 caractères au plus. */
export function slug(texte) {
  const s = String(texte ?? '').normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase()
    .replace(/[^a-z0-9]+/g, '-').slice(0, 60).replace(/^-+|-+$/g, '');
  return s || 'reference';
}

/** La ligne de commande yt-dlp : une seule vidéo, en MKV, ses sous-titres et sa fiche ; la configuration du PC est ignorée. */
export function argumentsYtDlp(lien, dir, hauteurMax = 1080) {
  return [
    '--ignore-config', '--no-playlist', '--no-progress',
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
  if (dit(/Sign in to confirm|HTTP Error 429|Too Many Requests|rate-limit|login required|HTTP Error 403/i))
    return new Souci('La plateforme bloque le téléchargement : elle demande une connexion ou limite les robots.',
      "Réessaie dans une heure. En attendant, l'extension « Transcript YouTube en un clic » copie le transcript sans rien télécharger.");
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
};

/** Lance un programme sans passer par un shell (aucun argument n'est réinterprété) et rend son code et tout ce qu'il a écrit. */
function lancer(programme, args, { quoi = programme, cwd, surLigne } = {}) {
  return new Promise((ok, ko) => {
    const p = spawn(programme, args, { cwd, windowsHide: true });
    let sortie = '';
    for (const flux of [p.stdout, p.stderr]) flux.setEncoding('utf8').on('data', (d) => {
      sortie += d;
      if (surLigne) for (const l of d.split(/\r?\n/)) if (l.trim()) surLigne(l.trim());
    });
    p.on('error', () => ko(new Souci(`${quoi} introuvable (${programme}).`, INSTALLER[quoi] ?? '')));
    p.on('close', (code) => ok({ code, sortie }));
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

/** Récupère la vidéo dans dir avec yt-dlp (ses sous-titres et sa fiche arrivent à côté) ; rend son chemin et de quoi remplir la fiche. */
export async function telecharger(lien, dir, { ytDlp = YT_DLP, dire = () => {} } = {}) {
  const { code, sortie } = await lancer(ytDlp, argumentsYtDlp(lien, dir), {
    quoi: 'yt-dlp', surLigne: (l) => { if (/^(WARNING|ERROR)|^\[(download|Merger|VideoRemuxer)\]/.test(l)) dire(l); },
  });
  const video = join(dir, 'video.mkv');
  if (!existsSync(video)) throw erreurYtDlp(code, sortie.split(/\r?\n/).filter((l) => l.trim()).slice(-30));
  const fiche = lireJson(join(dir, 'video.info.json')) ?? {};
  return { video, titre: fiche.title ?? '', auteur: fiche.uploader ?? fiche.channel ?? '', duree: Math.round(fiche.duration ?? 0) };
}

/** Les meilleurs sous-titres rapportés par yt-dlp : ceux de la langue de la vidéo (les autres sont des traductions automatiques), puis français, puis anglais. */
function sousTitres(dir) {
  const langue = lireJson(join(dir, 'video.info.json'))?.language;
  const rang = (f) => (langue && f.startsWith(`video.${langue}`) ? 0 : f.includes('-orig') ? 1 : f.startsWith('video.fr') ? 2 : f.startsWith('video.en') ? 3 : 4);
  const choix = readdirSync(dir).filter((f) => /^video\..+\.vtt$/.test(f)).sort((a, b) => rang(a) - rang(b) || a.length - b.length)[0];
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

/** Renomme un dossier. Sous Windows, l'antivirus tient parfois un fichier tout neuf une seconde : on réessaie avant d'abandonner. */
async function renommer(de, vers) {
  for (let essai = 1; ; essai++) {
    try { return renameSync(de, vers); } catch (e) {
      if (essai === 10 || !['EPERM', 'EBUSY', 'EACCES'].includes(e.code)) throw e;
      await new Promise((ok) => setTimeout(ok, 300));
    }
  }
}

/** Le parcours complet : un lien devient une référence (vidéo sur le PC ; fiche, transcript et images dans le dépôt). */
export async function ajouter(lien, { nom, pourquoi = '', depot = DEPOT, videos = VIDEOS, outils = {}, dire = () => {} } = {}) {
  lien = String(lien ?? '').trim();
  const site = plateforme(lien);
  const deja = references(depot).find((r) => r.url === lien);
  if (deja) throw new Souci(`Déjà dans la bibliothèque : ${deja.nom}`, 'Pour refaire ses images : la commande « decouper ».');
  const pris = (n) => existsSync(join(depot, 'references', n)) || existsSync(join(videos, n));
  if (nom && pris(slug(nom))) throw new Souci(`Une référence porte déjà ce nom : ${slug(nom)}`, 'Donne un autre nom.');

  // La vidéo arrive dans un dossier provisoire : son titre, qui peut donner le nom, n'est connu qu'après.
  mkdirSync(videos, { recursive: true });
  const provisoire = mkdtempSync(join(videos, '.en-cours-'));
  let t;
  try {
    dire('Je récupère la vidéo (yt-dlp)…');
    t = await telecharger(lien, provisoire, { ytDlp: outils.ytDlp, dire });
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
  const fiche = { url: lien, plateforme: site, titre, auteur: t.auteur, duree: t.duree, ajoute_le: new Date().toLocaleDateString('sv'), pourquoi };
  writeFileSync(join(ref, 'reference.json'), `${JSON.stringify(fiche, null, 2)}\n`);
  const modele = join(depot, 'references', '_modele', 'style.md');
  if (existsSync(modele)) writeFileSync(join(ref, 'style.md'), readFileSync(modele, 'utf8').replace('Titre de la vidéo', titre));

  dire(`Fiche écrite : references/${nom}`);

  // Une transcription impossible n'annule pas la référence : le transcript dit quoi faire, « transcrire » le refait.
  const lignes = await transcrit(nom, { depot, videos, outils, dire }).catch((e) => {
    if (!(e instanceof Souci)) throw e;
    ecrireTranscript(ref, `Pas encore de transcript : ${e.message} ${e.geste}`);
    dire(`Pas encore de transcript : ${e.message} ${e.geste}`);
    return 0;
  });

  const { plans, images } = await decoupe(nom, { depot, videos, outils, dire });
  return { nom, titre, video: join(videos, nom, 'video.mkv'), dossier: ref, plans, images, lignes };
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

/** Envoie un fichier, en entier ou par morceau (Range) : le lecteur vidéo en a besoin pour se déplacer dans la vidéo. */
function envoyer(req, res, chemin, type) {
  const taille = statSync(chemin, { throwIfNoEntry: false })?.size;
  if (taille === undefined) return void res.writeHead(404).end();
  const morceau = req.headers.range?.match(/^bytes=(\d+)-(\d*)$/);
  const debut = morceau ? Number(morceau[1]) : 0;
  const fin = morceau?.[2] ? Math.min(Number(morceau[2]), taille - 1) : taille - 1;
  if (debut > fin) return void res.writeHead(416, { 'content-range': `bytes */${taille}` }).end();
  res.writeHead(morceau ? 206 : 200, { 'content-type': type, 'accept-ranges': 'bytes', 'content-length': fin - debut + 1, 'cache-control': 'no-store', ...(morceau && { 'content-range': `bytes ${debut}-${fin}/${taille}` }) });
  createReadStream(chemin, { start: debut, end: fin }).pipe(res);
}

/**
 * La page locale : coller un lien, lire la vidéo, choisir les images. Elle appelle les mêmes fonctions que la commande.
 * À lancer sur 127.0.0.1 seulement. Elle refuse ce qui vient d'un autre site : un autre nom d'hôte (DNS rebinding),
 * une autre origine, ou une écriture qui n'est pas du JSON (un formulaire d'un autre site ne peut pas en envoyer).
 */
export function serveur({ depot = DEPOT, videos = VIDEOS, outils = {} } = {}) {
  const ou = { depot, videos, outils };
  const images = (dir) => (existsSync(dir) ? readdirSync(dir).filter((f) => Number.isFinite(secondes(f))).sort() : []);
  const fiche = (nom) => {
    const ref = dossier(depot, nom);
    const gardees = images(join(ref, 'images'));
    const texte = join(ref, 'transcript.md');
    return {
      ...lireJson(join(ref, 'reference.json')), nom, images: gardees, plans: [...new Set([...images(join(videos, nom, 'plans')), ...gardees])].sort(),
      transcript: existsSync(texte) ? readFileSync(texte, 'utf8') : '', video: existsSync(join(videos, nom, 'video.mkv')),
    };
  };
  const corps = async (req) => {
    let texte = '';
    for await (const morceau of req) if ((texte += morceau).length > 65536) throw new Souci('Demande trop longue.');
    return JSON.parse(texte || '{}');
  };

  async function repondre(req, res) {
    const json = (objet, statut = 200) => void res.writeHead(statut, { 'content-type': 'application/json; charset=utf-8', 'cache-control': 'no-store' }).end(JSON.stringify(objet));
    const [a, b, nom, action] = new URL(req.url, 'http://x').pathname.split('/').slice(1).map(decodeURIComponent);
    const api = a === 'api' && b === 'references';

    if (req.method === 'GET') {
      if (!a) return envoyer(req, res, fileURLToPath(new URL('./page.html', import.meta.url)), 'text/html; charset=utf-8');
      if (a === 'video' && b && !nom) return envoyer(req, res, join(videos, basename(dossier(depot, b)), 'video.mkv'), 'video/webm');
      if (a === 'image' && nom && !action) {
        const ref = dossier(depot, b);
        if (!Number.isFinite(secondes(nom))) throw new Souci(`Image inconnue : ${nom}`, '', 404);
        const plan = join(videos, b, 'plans', nom);
        return envoyer(req, res, existsSync(plan) ? plan : join(ref, 'images', nom), 'image/jpeg');
      }
      if (a === 'api' && b === 'etat' && !nom) return json(await etat(ou));
      if (api && !nom) return json(references(depot).filter((r) => r.url && slug(r.nom) === r.nom).map((r) => fiche(r.nom)));
      if (api && !action) return json(fiche(nom));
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
  const [ytDlp, deno, version, filtres] = await Promise.all([
    dit('yt-dlp', outils.ytDlp ?? YT_DLP, ['--version']), dit('deno', 'deno', ['--version']), dit('ffmpeg', ffmpeg, ['-version']), dit('ffmpeg', ffmpeg, ['-hide_banner', '-filters']),
  ]);
  const { modeles, modele } = modeleWhisper(videos);
  const ligne = (quoi, trouve, geste, facultatif = false) => ({ quoi, ok: !!trouve, detail: trouve ? trouve.split('\n')[0] : 'manque', geste, facultatif });
  return [
    ligne('yt-dlp (récupérer la vidéo)', ytDlp, 'winget install yt-dlp.yt-dlp'),
    ligne('Deno (demandé par YouTube)', deno, 'winget install DenoLand.Deno'),
    ligne('ffmpeg (découper les images)', version, 'winget install Gyan.FFmpeg'),
    ligne('Whisper dans ffmpeg (transcrire sans sous-titres)', / whisper /.test(filtres) && 'présent', 'winget install Gyan.FFmpeg (version complète, 8 ou plus)', true),
    ligne('Modèle Whisper', modele && existsSync(modele) && modele, `poser un fichier ggml-*.bin de whisper.cpp dans ${modeles}`, true),
  ];
}

/** De quoi ouvrir la page dans sa propre fenêtre, sans barre d'adresse, comme une application : Edge, livré avec Windows, en mode « app ». */
export function fenetre(url, plateforme = process.platform) {
  return plateforme === 'win32' ? ['cmd', ['/c', 'start', '', 'msedge', `--app=${url}`]] : null;
}

const MODE_D_EMPLOI = `Références de style : un lien YouTube ou Instagram devient une fiche, un transcript et des images.

  node outil/reference.mjs ajouter <lien> [--nom vox-cartes] [--pourquoi "ce que j'aime"]
      récupère la vidéo (elle reste sur le PC), écrit la fiche et le transcript, découpe une image par plan
  node outil/reference.mjs decouper <nom> [--seuil 0.3]
      refait les images ; un seuil plus bas donne plus d'images, plus haut en donne moins
  node outil/reference.mjs transcrire <nom>
      refait le transcript (sous-titres de la vidéo, sinon Whisper)
  node outil/reference.mjs liste
  node outil/reference.mjs etat
      ce qui est installé, ce qui manque
  node outil/reference.mjs ui [--port 5199]
      la page, dans sa propre fenêtre : coller un lien, lire la vidéo, choisir les images à garder

Vidéos : ${VIDEOS}
Dépôt  : ${DEPOT}`;

async function main() {
  const { values, positionals: [commande, cible] } = parseArgs({
    allowPositionals: true,
    options: { nom: { type: 'string' }, pourquoi: { type: 'string' }, seuil: { type: 'string' }, port: { type: 'string' } },
  });
  const dire = (l) => console.log(l);
  if (commande === 'ajouter') {
    const r = await ajouter(cible, { nom: values.nom, pourquoi: values.pourquoi, dire });
    dire(`\nRéférence prête : ${r.dossier}\n  fiche, transcript (${r.lignes} lignes), ${r.images.length} images gardées sur ${r.plans.length} découpées\n  vidéo : ${r.video}`);
  } else if (commande === 'decouper') {
    await decoupe(cible, { seuil: values.seuil === undefined ? undefined : Number(values.seuil), dire });
  } else if (commande === 'transcrire') {
    await transcrit(cible, { dire });
  } else if (commande === 'liste') {
    for (const r of references()) dire(`${r.nom}\t${r.titre ?? ''}\t${r.auteur ?? ''}\t${r.url ?? ''}`);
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
