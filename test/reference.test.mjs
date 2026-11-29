// L'outil « reference » : ce qui se décide sans réseau, puis le découpage avec le vrai ffmpeg,
// puis le parcours complet avec un faux yt-dlp (rien n'est téléchargé pendant les tests).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import http from 'node:http';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as outil from '../outil/reference.mjs';

const ici = () => mkdtempSync(join(tmpdir(), 'ref-'));

/** Un petit film d'essai fabriqué par ffmpeg : des sources lavfi mises bout à bout, avec un son (sauf muet). */
function film(sources, { muet = false, video = 'mpeg4', audio = 'aac' } = {}) {
  const fichier = join(ici(), 'video.mkv');
  const entrees = sources.flatMap((s) => ['-f', 'lavfi', '-i', s]);
  const son = muet ? [] : ['-f', 'lavfi', '-i', 'sine=frequency=440', '-map', `${sources.length}:a`, '-shortest', '-c:a', audio];
  const r = spawnSync('ffmpeg', ['-v', 'error', ...entrees, ...son, '-filter_complex', `concat=n=${sources.length}[v]`, '-map', '[v]', '-c:v', video, '-y', fichier], { encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
  return fichier;
}
const TROIS_PLANS = ['color=black:s=320x240:r=10:d=2', 'color=white:s=320x240:r=10:d=2', 'smptebars=s=320x240:r=10:d=2'];

test('un lien YouTube ou Instagram est accepté', () => {
  assert.equal(outil.plateforme('https://www.youtube.com/watch?v=abc'), 'youtube');
  assert.equal(outil.plateforme(' https://youtu.be/abc '), 'youtube');
  assert.equal(outil.plateforme('https://m.youtube.com/shorts/abc'), 'youtube');
  assert.equal(outil.plateforme('https://www.instagram.com/reel/abc/'), 'instagram');
});

test('tout autre lien est refusé', () => {
  const refuses = [
    'http://www.youtube.com/watch?v=abc', // pas https
    'https://exemple.fr/watch?v=abc', // autre site
    'https://youtube.com.exemple.fr/watch', // faux nez
    'https://moi@www.youtube.com/watch', // identifiant glissé dans le lien
    'https://www.youtube.com:8443/watch', // autre porte
    'https://127.0.0.1/watch', // réseau local
    'https://www.youtube.com/watch?v=a b', // deux mots
    '--exec=calc', // une option à la place du lien
    'file:///etc/passwd',
    '',
  ];
  for (const lien of refuses) assert.throws(() => outil.plateforme(lien), /Lien refusé/, lien);
});

test('un titre devient un nom de dossier court et sans accent', () => {
  assert.equal(outil.slug('Vox : les cartes ! ÉTÉ 2026'), 'vox-les-cartes-ete-2026');
  assert.equal(outil.slug('../../etc'), 'etc');
  assert.equal(outil.slug('  '), 'reference');
  assert.ok(outil.slug('a'.repeat(200)).length <= 60);
});

test('la commande yt-dlp : une vidéo, en MKV, avec sous-titres, le lien après « -- »', () => {
  const args = outil.argumentsYtDlp('https://youtu.be/abc', '/tmp/ici');
  assert.deepEqual(args.slice(-2), ['--', 'https://youtu.be/abc']);
  for (const a of ['--ignore-config', '--no-playlist', '--write-subs', '--write-auto-subs', '--write-info-json']) assert.ok(args.includes(a), a);
  const apres = (cle) => args[args.indexOf(cle) + 1];
  assert.equal(apres('-S'), 'res:1080');
  assert.equal(apres('--merge-output-format'), 'mkv');
  assert.equal(apres('--remux-video'), 'mkv');
  assert.match(apres('-o'), /ici[\\/]video\.%\(ext\)s$/);
});

test("une panne de yt-dlp est traduite en message et en geste", () => {
  const deno = outil.erreurYtDlp(1, ['WARNING: No supported JavaScript runtime could be found', 'ERROR: Sign in to confirm']);
  assert.match(deno.message, /Deno/);
  assert.match(deno.geste, /winget install DenoLand\.Deno/);
  assert.match(outil.erreurYtDlp(1, ['ERROR: [youtube] abc: Sign in to confirm you’re not a bot']).message, /bloque/);
  assert.match(outil.erreurYtDlp(1, ['ERROR: [youtube] abc: Private video']).message, /privée/);
  assert.match(outil.erreurYtDlp(1, ['ERROR: [youtube] abc: Video unavailable']).message, /introuvable/);
  const autre = outil.erreurYtDlp(2, ['[youtube] abc', 'ERROR: quelque chose de neuf']);
  assert.match(autre.message, /code 2.*quelque chose de neuf/);
  assert.match(autre.geste, /winget upgrade yt-dlp\.yt-dlp/);
});

test('des sous-titres automatiques YouTube deviennent un texte sans doublon, avec ses minutes', () => {
  const vtt = [
    'WEBVTT', 'Kind: captions', 'Language: fr', '',
    '00:00:00.160 --> 00:00:02.230 align:start position:0%', ' ', 'bonjour<00:00:00.480><c> à</c><00:00:00.880><c> tous</c>', '',
    '00:00:02.230 --> 00:00:02.240 align:start position:0%', 'bonjour à tous', ' ', '',
    '00:01:05.000 --> 00:01:07.000 align:start position:0%', 'bonjour à tous', "l&#39;été<00:01:05.500><c> arrive</c>", '',
  ].join('\n');
  assert.deepEqual(outil.transcript(vtt), [
    { t: 0.16, texte: 'bonjour à tous' },
    { t: 65, texte: "l'été arrive" },
  ]);
});

test('des sous-titres SRT se lisent aussi (numéros de bloc ignorés, pas les nombres dits)', () => {
  const srt = '1\n00:00:01,500 --> 00:00:03,000\nEn\n2025\n\n2\n00:00:03,000 --> 00:00:05,000\non roule\n';
  assert.deepEqual(outil.transcript(srt), [
    { t: 1.5, texte: 'En' },
    { t: 1.5, texte: '2025' },
    { t: 3, texte: 'on roule' },
  ]);
});

test('le transcript en Markdown : un paragraphe par minute', () => {
  const md = outil.parMinute([{ t: 0.2, texte: 'bonjour' }, { t: 12, texte: 'à tous' }, { t: 65, texte: 'la suite' }, { t: 3725, texte: 'la fin' }]);
  assert.deepEqual(md, ['**0:00** bonjour à tous', '**1:00** la suite', '**62:00** la fin']);
});

test('le journal de ffmpeg donne la seconde de chaque plan', () => {
  const journal = [
    '[Parsed_showinfo_1 @ 0x55] n:   0 pts:      0 pts_time:0       duration:  512 fmt:yuv420p',
    'frame=    1 fps=0.0 q=3.0 size=N/A',
    '[Parsed_showinfo_1 @ 0x55] n:   1 pts:  25600 pts_time:2       duration:  512',
    '[Parsed_showinfo_1 @ 0x55] n:   2 pts:  54272 pts_time:4.24    duration:  512',
  ].join('\n');
  assert.deepEqual(outil.tempsDesPlans(journal), [0, 2, 4.24]);
});

test("une image porte sa minute et sa seconde dans son nom", () => {
  assert.equal(outil.nomImage(42.7), '000m42s.jpg');
  assert.equal(outil.nomImage(3725), '062m05s.jpg');
  assert.equal(outil.secondes('062m05s.jpg'), 3725);
});

test('dix images au plus, réparties sur toute la vidéo', () => {
  const tout = Array.from({ length: 25 }, (_, i) => i);
  const dix = outil.repartir(tout, 10);
  assert.equal(dix.length, 10);
  assert.equal(new Set(dix).size, 10);
  assert.equal(dix[0], 0);
  assert.equal(dix.at(-1), 24);
  assert.deepEqual(outil.repartir([1, 2, 3], 10), [1, 2, 3]);
});

test('le découpage sort une image par plan, nommée par sa seconde', async () => {
  const dir = join(ici(), 'plans');
  const images = await outil.decouper(film(TROIS_PLANS), dir);
  assert.deepEqual(images, ['000m00s.jpg', '000m02s.jpg', '000m04s.jpg']);
  assert.deepEqual(readdirSync(dir).sort(), images);
  assert.deepEqual([...readFileSync(join(dir, images[1])).subarray(0, 2)], [0xff, 0xd8]); // un vrai JPEG
});

test('un plan fixe très long donne quand même une image toutes les 30 secondes', async () => {
  const images = await outil.decouper(film(['color=gray:s=160x120:r=2:d=70']), join(ici(), 'plans'));
  assert.deepEqual(images, ['000m00s.jpg', '000m30s.jpg', '001m00s.jpg']);
});

test('ffmpeg absent : le message dit comment l\'installer', async () => {
  await assert.rejects(outil.decouper('video.mkv', join(ici(), 'plans'), { ffmpeg: 'ffmpeg-absent' }), (e) => /ffmpeg-absent/.test(e.message) && /winget install Gyan\.FFmpeg/.test(e.geste));
});

// Le parcours complet, avec un faux yt-dlp (un script shell : ces tests sautent sous Windows).
const UNIX = { skip: process.platform === 'win32' };
const FAUX = fileURLToPath(new URL('./faux/yt-dlp', import.meta.url));
const MODELE = fileURLToPath(new URL('../references/_modele', import.meta.url));
const LIEN = 'https://www.youtube.com/watch?v=abc';

/** Un dépôt et un dossier de vidéos jetables, et le faux yt-dlp réglé pour ce cas. */
function banc(faux = {}) {
  const depot = ici();
  cpSync(MODELE, join(depot, 'references/_modele'), { recursive: true });
  for (const cle of ['FAUX_ERREUR', 'FAUX_SANS_SOUS_TITRES', 'FAUX_FICHE']) delete process.env[cle];
  Object.assign(process.env, { FAUX_FILM: film(TROIS_PLANS) }, faux);
  return { depot, videos: join(ici(), 'references'), outils: { ytDlp: FAUX } };
}
const lire = (...chemin) => readFileSync(join(...chemin), 'utf8');

test('ajouter : la vidéo reste sur le PC ; la fiche, le transcript et les images vont dans le dépôt', UNIX, async () => {
  const b = banc();
  const r = await outil.ajouter(LIEN, { ...b, pourquoi: 'Les cartes animées' });
  assert.equal(r.nom, 'comment-les-cartes-mentent');

  assert.ok(existsSync(join(b.videos, r.nom, 'video.mkv')));
  assert.deepEqual(readdirSync(join(b.videos, r.nom, 'plans')), ['000m00s.jpg', '000m02s.jpg', '000m04s.jpg']);
  assert.deepEqual(readdirSync(b.videos), [r.nom]); // pas de dossier temporaire oublié

  const ref = join(b.depot, 'references', r.nom);
  assert.deepEqual(readdirSync(ref).sort(), ['images', 'reference.json', 'style.md', 'transcript.md']);
  assert.deepEqual(JSON.parse(lire(ref, 'reference.json')), {
    url: LIEN, plateforme: 'youtube', titre: 'Comment les cartes mentent', auteur: 'Vox', duree: 6,
    ajoute_le: new Date().toLocaleDateString('sv'), pourquoi: 'Les cartes animées',
  });
  assert.deepEqual(readdirSync(join(ref, 'images')), ['000m00s.jpg', '000m02s.jpg', '000m04s.jpg']);
  assert.match(lire(ref, 'style.md'), /^# Style : Comment les cartes mentent/);
});

test('ajouter : le transcript prend les sous-titres dans la langue de la vidéo', UNIX, async () => {
  const b = banc();
  const r = await outil.ajouter(LIEN, b);
  assert.equal(lire(b.depot, 'references', r.nom, 'transcript.md'),
    `# Transcript : Comment les cartes mentent\n\n${LIEN}\n\n**0:00** hello everyone\n\n**1:00** maps lie\n`);
});

test('ajouter : le même lien une deuxième fois est refusé avant tout téléchargement', UNIX, async () => {
  const b = banc();
  await outil.ajouter(LIEN, b);
  process.env.FAUX_ERREUR = 'ERROR: yt-dlp ne devait pas être relancé';
  await assert.rejects(outil.ajouter(LIEN, b), /Déjà dans la bibliothèque : comment-les-cartes-mentent/);
});

test('ajouter : un nom déjà pris est refusé, un titre déjà pris reçoit un numéro', UNIX, async () => {
  const b = banc();
  await outil.ajouter(LIEN, { ...b, nom: 'Vox cartes' });
  await assert.rejects(outil.ajouter('https://youtu.be/autre', { ...b, nom: 'vox-cartes' }), /porte déjà ce nom/);
  assert.equal((await outil.ajouter('https://youtu.be/autre', b)).nom, 'comment-les-cartes-mentent');
  assert.equal((await outil.ajouter('https://youtu.be/encore', b)).nom, 'comment-les-cartes-mentent-2');
});

test('ajouter : un reel Instagram sans vrai titre prend le début de sa légende ; une durée absente est lue dans la vidéo', UNIX, async () => {
  const b = banc({ FAUX_FICHE: JSON.stringify({ id: 'x', title: 'Video by harvath.art', uploader: 'Logan Harvath', description: '\nThis artist uses hundred-year-old painting techniques in Photoshop.\n\n#art #conceptart' }) });
  const r = await outil.ajouter('https://www.instagram.com/reel/abc/', b);
  assert.equal(r.nom, 'this-artist-uses-hundred-year-old-painting-techniques-in-pho');
  const fiche = JSON.parse(lire(r.dossier, 'reference.json'));
  assert.deepEqual([fiche.titre, fiche.auteur, fiche.duree], ['This artist uses hundred-year-old painting techniques in Photoshop.', 'Logan Harvath', 6]);
});

test('ajouter : quand yt-dlp échoue, le message est traduit et rien ne reste', UNIX, async () => {
  const b = banc({ FAUX_ERREUR: 'ERROR: [youtube] abc: Private video' });
  await assert.rejects(outil.ajouter(LIEN, b), /privée/);
  assert.deepEqual(readdirSync(b.videos), []);
  assert.deepEqual(readdirSync(join(b.depot, 'references')), ['_modele']);
});

test('ajouter : yt-dlp absent, le message dit comment l\'installer', async () => {
  const b = banc();
  await assert.rejects(outil.ajouter(LIEN, { ...b, outils: { ytDlp: 'yt-dlp-absent' } }), (e) => /yt-dlp introuvable/.test(e.message) && /winget install yt-dlp\.yt-dlp/.test(e.geste));
  assert.deepEqual(readdirSync(b.videos), []);
});

// La transcription : sans sous-titres, l'audio passe par Whisper, le filtre de ffmpeg (joué ici par un faux ffmpeg).
const FAUX_FFMPEG = fileURLToPath(new URL('./faux/ffmpeg', import.meta.url));
const SANS_WHISPER = !spawnSync('ffmpeg', ['-hide_banner', '-filters'], { encoding: 'utf8' }).stdout.includes(' whisper ');
function modele(b) {
  mkdirSync(join(b.videos, '../modeles'), { recursive: true });
  writeFileSync(join(b.videos, '../modeles/ggml-essai.bin'), 'faux modèle');
}

test("sans sous-titres, l'audio est transcrit par Whisper", UNIX, async () => {
  const b = banc({ FAUX_SANS_SOUS_TITRES: '1' });
  modele(b);
  const r = await outil.ajouter(LIEN, { ...b, outils: { ytDlp: FAUX, ffmpeg: FAUX_FFMPEG } });
  assert.match(lire(r.dossier, 'transcript.md'), /\*\*0:00\*\* Bonjour à tous\.\n\n\*\*1:00\*\* On roule\.\n$/);
  const commande = lire(b.videos, r.nom, 'commande-whisper.txt').split('\n');
  assert.ok(commande.includes('-vn'));
  assert.ok(commande.some((a) => a.startsWith("whisper=model='../../modeles/ggml-essai.bin':") && a.includes(':language=en:') && a.includes(':format=srt')), commande.join(' '));
});

test('sans sous-titres ni modèle Whisper, la référence est créée et le transcript dit quoi faire ; « transcrire » le refait ensuite', UNIX, async () => {
  const b = banc({ FAUX_SANS_SOUS_TITRES: '1' });
  const outils = { ytDlp: FAUX, ffmpeg: FAUX_FFMPEG };
  const r = await outil.ajouter(LIEN, { ...b, outils });
  assert.equal(r.lignes, 0);
  assert.equal(r.images.length, 3);
  assert.match(lire(r.dossier, 'transcript.md'), /Pas encore de transcript.*modèle Whisper.*ggml.*transcrire comment-les-cartes-mentent/s);

  modele(b);
  assert.equal(await outil.transcrit(r.nom, { ...b, outils }), 2);
  assert.match(lire(r.dossier, 'transcript.md'), /Bonjour à tous/);
});

test('un ffmpeg sans Whisper est dit clairement', { skip: UNIX.skip || !SANS_WHISPER }, async () => {
  const b = banc({ FAUX_SANS_SOUS_TITRES: '1' });
  modele(b);
  const r = await outil.ajouter(LIEN, b);
  await assert.rejects(outil.transcrit(r.nom, b), (e) => /Whisper/.test(e.message) && /winget install Gyan\.FFmpeg/.test(e.geste));
});

test("une vidéo sans son et sans sous-titres : le message le dit", UNIX, async () => {
  const b = banc({ FAUX_SANS_SOUS_TITRES: '1', FAUX_FILM: film(TROIS_PLANS, { muet: true }) });
  modele(b);
  const r = await outil.ajouter(LIEN, b);
  await assert.rejects(outil.transcrit(r.nom, b), /pas de son/);
});

// La commande, lancée comme le fera Aurelien ou une IA : node outil/reference.mjs <commande>.
const OUTIL = fileURLToPath(new URL('../outil/reference.mjs', import.meta.url));
function commande(b, ...args) {
  const env = { ...process.env, REFERENCES_DEPOT: b.depot, REFERENCES_VIDEOS: b.videos, YT_DLP: b.outils.ytDlp, FFMPEG: b.outils.ffmpeg ?? 'ffmpeg' };
  return spawnSync('node', [OUTIL, ...args], { encoding: 'utf8', env });
}

test('commande « ajouter » puis « liste » : la référence est créée et listée', UNIX, () => {
  const b = banc();
  const r = commande(b, 'ajouter', LIEN, '--pourquoi', 'Les cartes animées');
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /references[\\/]comment-les-cartes-mentent/);
  assert.equal(JSON.parse(lire(b.depot, 'references/comment-les-cartes-mentent/reference.json')).pourquoi, 'Les cartes animées');
  assert.match(commande(b, 'liste').stdout, /comment-les-cartes-mentent.*Comment les cartes mentent.*Vox/);
});

test('commande : un lien refusé sort en erreur, avec le geste', () => {
  const r = commande(banc(), 'ajouter', 'https://exemple.fr/video');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /Lien refusé.*\n.*YouTube/);
});

test('commande « decouper » : un autre seuil redécoupe les images', UNIX, () => {
  const b = banc();
  commande(b, 'ajouter', LIEN);
  const r = commande(b, 'decouper', 'comment-les-cartes-mentent', '--seuil', '1.1'); // seuil inatteignable : seule la première image reste
  assert.equal(r.status, 0, r.stderr);
  assert.deepEqual(readdirSync(join(b.depot, 'references/comment-les-cartes-mentent/images')), ['000m00s.jpg']);
});

test('commande sans rien : le mode d\'emploi', () => {
  const r = commande(banc());
  assert.equal(r.status, 0);
  for (const mot of ['ajouter', 'decouper', 'transcrire', 'liste', 'etat', 'ui']) assert.match(r.stdout, new RegExp(`\\b${mot}\\b`), mot);
});

test('commande « etat » : dit ce qui manque et comment l\'installer', () => {
  const b = banc();
  const r = commande({ ...b, outils: { ytDlp: 'yt-dlp-absent', ffmpeg: 'ffmpeg-absent' } }, 'etat');
  assert.equal(r.status, 1);
  assert.match(r.stdout, /yt-dlp.*manque.*winget install yt-dlp\.yt-dlp/);
  assert.match(r.stdout, /ffmpeg.*manque.*winget install Gyan\.FFmpeg/);
  assert.match(r.stdout, /gallery-dl.*manque.*winget install mikf\.gallery-dl/); // facultatif : pour les tableaux Pinterest
});

// La page locale : un petit serveur sur 127.0.0.1 qui appelle les mêmes fonctions que la commande.
const NOM = 'comment-les-cartes-mentent';
async function page(t, b = banc(), { vide = false } = {}) {
  const s = outil.serveur(b);
  await new Promise((ok) => s.listen(0, '127.0.0.1', ok));
  t.after(() => { s.closeAllConnections(); s.close(); });
  const url = `http://127.0.0.1:${s.address().port}`;
  const json = (methode, chemin, corps) => fetch(url + chemin, { method: methode, headers: { 'content-type': 'application/json' }, body: JSON.stringify(corps) });
  const lignes = vide ? [] : (await (await json('POST', '/api/references', { lien: LIEN, pourquoi: 'Les cartes' })).text()).trim().split('\n');
  return { b, url, json, lignes };
}

test('page : coller un lien crée la référence, l\'avancement arrive ligne par ligne', UNIX, async (t) => {
  const { url, lignes } = await page(t);
  assert.ok(lignes.length > 2, lignes.join(' | '));
  assert.deepEqual(JSON.parse(lignes.at(-1)), { nom: NOM });
  const liste = await (await fetch(`${url}/api/references`)).json();
  assert.deepEqual(liste.map((r) => [r.nom, r.titre, r.images]), [[NOM, 'Comment les cartes mentent', ['000m00s.jpg', '000m02s.jpg', '000m04s.jpg']]]);
  assert.match(await (await fetch(url)).text(), /<title>Références de style<\/title>/);
});

test('page : un lien refusé revient en erreur avec le geste', async (t) => {
  const { json } = await page(t);
  const fin = JSON.parse((await (await json('POST', '/api/references', { lien: 'https://exemple.fr/v' })).text()).trim().split('\n').at(-1));
  assert.match(fin.erreur, /Lien refusé/);
  assert.match(fin.geste, /YouTube/);
});

test('page : la fiche donne le transcript, les plans, les images gardées, et se corrige', UNIX, async (t) => {
  const { b, url, json } = await page(t);
  const fiche = await (await fetch(`${url}/api/references/${NOM}`)).json();
  assert.equal(fiche.pourquoi, 'Les cartes');
  assert.match(fiche.transcript, /\*\*0:00\*\* hello everyone/);
  assert.deepEqual(fiche.plans, ['000m00s.jpg', '000m02s.jpg', '000m04s.jpg']);
  assert.equal(fiche.video, true);

  assert.equal((await json('PUT', `/api/references/${NOM}`, { pourquoi: 'Le rythme des cartes' })).status, 200);
  assert.equal(JSON.parse(lire(b.depot, 'references', NOM, 'reference.json')).pourquoi, 'Le rythme des cartes');
});

test('page : choisir les images remplace celles du dépôt ; plus de dix est refusé', UNIX, async (t) => {
  const { b, json } = await page(t);
  assert.equal((await json('PUT', `/api/references/${NOM}/images`, { images: ['000m02s.jpg'] })).status, 200);
  assert.deepEqual(readdirSync(join(b.depot, 'references', NOM, 'images')), ['000m02s.jpg']);
  const trop = await json('PUT', `/api/references/${NOM}/images`, { images: Array(11).fill('000m02s.jpg') });
  assert.equal(trop.status, 400);
  assert.match((await trop.json()).erreur, /10 au plus/);
});

test('page : capturer l\'image en cours de lecture ajoute un plan', UNIX, async (t) => {
  const { b, url, json } = await page(t);
  assert.deepEqual(await (await json('POST', `/api/references/${NOM}/capture`, { t: 3.4 })).json(), { fichier: '000m03s.jpg' });
  const image = await fetch(`${url}/image/${NOM}/000m03s.jpg`);
  assert.equal(image.headers.get('content-type'), 'image/jpeg');
  assert.deepEqual([...new Uint8Array(await image.arrayBuffer()).subarray(0, 2)], [0xff, 0xd8]);
  assert.ok(existsSync(join(b.videos, NOM, 'plans/000m03s.jpg')));
});

test('page : la vidéo se lit par morceaux', UNIX, async (t) => {
  const { url } = await page(t);
  const r = await fetch(`${url}/video/${NOM}`, { headers: { range: 'bytes=10-109' } });
  assert.equal(r.status, 206);
  assert.match(r.headers.get('content-range'), /^bytes 10-109\/\d+$/);
  assert.equal((await r.arrayBuffer()).byteLength, 100);
});

test('page : fermée aux autres sites et aux chemins tordus', UNIX, async (t) => {
  const { url, json } = await page(t);
  const statut = (chemin, options = {}) => new Promise((ok) => http.request(url + chemin, options, (r) => { r.resume(); ok(r.statusCode); }).end(options.body));
  assert.equal(await statut('/api/references', { headers: { host: 'pirate.exemple' } }), 403); // un autre nom qui pointe ici (DNS rebinding)
  assert.equal(await statut('/api/references', { method: 'POST', headers: { 'content-type': 'text/plain' }, body: '{}' }), 415); // un formulaire d'un autre site
  assert.equal(await statut('/api/references', { method: 'POST', headers: { 'content-type': 'application/json', origin: 'https://pirate.exemple' }, body: '{}' }), 403);
  assert.equal(await statut(`/image/${NOM}/..%2F..%2Fvideo.mkv`), 404);
  assert.equal(await statut('/video/..%2F..%2Fetc'), 404);
  assert.equal(await statut('/api/references/_modele'), 404);
  assert.equal((await json('PUT', '/api/references/..%2Fpirate', { pourquoi: 'x' })).status, 404);
});

// La page dans un vrai navigateur (Playwright, s'il est installé sur la machine ; sinon ce test saute).
const playwright = (() => { try { return createRequire(import.meta.url)('playwright'); } catch { return null; } })();

test('page dans le navigateur : coller un lien, lire, capturer une image, choisir, enregistrer', { skip: UNIX.skip || !playwright }, async (t) => {
  const b = banc({ FAUX_FILM: film(TROIS_PLANS, { video: 'libvpx', audio: 'libopus' }) }); // des codecs que Chromium sait lire
  const ouverts = [];
  b.ouvrir = (dossier) => ouverts.push(dossier) > 0;
  const { url } = await page(t, b, { vide: true });
  const navigateur = await playwright.chromium.launch();
  t.after(() => navigateur.close());
  const p = await navigateur.newPage();
  const erreurs = [];
  p.on('pageerror', (e) => erreurs.push(e.message));
  await p.goto(url);

  await p.getByLabel('Lien de la vidéo').fill(LIEN);
  await p.getByLabel('Pourquoi cette vidéo').fill('Les cartes animées');
  await p.getByRole('button', { name: 'Ajouter' }).click();
  await p.getByRole('heading', { name: 'Comment les cartes mentent' }).waitFor();
  assert.equal(await p.getByLabel("Ce que j'aime dans ce style").inputValue(), 'Les cartes animées');
  assert.match(await p.getByRole('region', { name: 'Transcript' }).innerText(), /hello everyone/);
  const cases = p.getByRole('checkbox', { name: /^Garder l'image/ });
  await p.getByText('3 images gardées sur 10').waitFor();
  assert.equal(await cases.count(), 3);

  // La vidéo est sur le PC : un bouton ouvre son dossier.
  await p.getByRole('button', { name: 'Ouvrir le dossier du PC' }).click();
  await p.getByText(`Dossier ouvert : ${join(b.videos, NOM)}`).waitFor();
  assert.deepEqual(ouverts, [join(b.videos, NOM)]);

  // Cliquer une image amène le lecteur à sa seconde ; capturer ajoute l'image que le lecteur montre.
  await p.getByRole('button', { name: 'Aller à 0:04' }).click();
  await p.waitForFunction(() => document.querySelector('video').currentTime === 4);
  await p.evaluate(() => { document.querySelector('video').currentTime = 3; });
  await p.getByRole('button', { name: 'Capturer cette image' }).click();
  await p.getByRole('checkbox', { name: "Garder l'image 0:03" }).waitFor();
  await p.getByText('4 images gardées sur 10').waitFor();

  await p.getByRole('checkbox', { name: "Garder l'image 0:02" }).uncheck();
  await p.getByRole('button', { name: 'Enregistrer les images' }).click();
  await p.getByText('Images enregistrées').waitFor();
  assert.deepEqual(readdirSync(join(b.depot, 'references', NOM, 'images')), ['000m00s.jpg', '000m03s.jpg', '000m04s.jpg']);

  await p.getByRole('link', { name: 'Toutes les références' }).click();
  await p.getByRole('link', { name: /Comment les cartes mentent/ }).waitFor();
  assert.deepEqual(erreurs, []);
});

test("un seuil de découpage qui n'est pas un nombre est refusé avant de lancer ffmpeg", async () => {
  for (const seuil of ['0.3)+1', NaN, 0, -1]) await assert.rejects(outil.decouper('video.mkv', join(ici(), 'plans'), { seuil }), /Seuil refusé/, String(seuil));
});

test("sous Windows la page s'ouvre dans sa propre fenêtre, comme une application ; ailleurs rien n'est lancé", () => {
  assert.deepEqual(outil.fenetre('http://127.0.0.1:5199', 'win32'), ['cmd', ['/c', 'start', '', 'msedge', '--app=http://127.0.0.1:5199']]);
  assert.equal(outil.fenetre('http://127.0.0.1:5199', 'linux'), null);
});

test("sous Windows un dossier s'ouvre dans l'Explorateur ; ailleurs rien n'est lancé", () => {
  assert.deepEqual(outil.explorateur('C:\\Users\\x\\Parallaxes\\references\\vox', 'win32'), ['explorer.exe', ['C:\\Users\\x\\Parallaxes\\references\\vox']]);
  assert.equal(outil.explorateur('/tmp/vox', 'linux'), null);
});
