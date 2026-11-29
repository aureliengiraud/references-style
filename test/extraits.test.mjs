// Les extraits animés : un passage d'une vidéo, cadré, gardé comme modèle avec ses poses.
// Lancer : node --test "test/*.test.mjs"
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as outil from '../outil/reference.mjs';

const ici = () => mkdtempSync(join(tmpdir(), 'ext-'));
const MODELE = fileURLToPath(new URL('../references/_modele', import.meta.url));
const json = (...chemin) => JSON.parse(readFileSync(join(...chemin), 'utf8'));
const REF = 'les-moulins';

/**
 * Un film d'essai de 4 secondes à 12 images par seconde : sur fond noir, un carré blanc tenu 4 images à gauche,
 * 4 au milieu, 4 à droite, 4 au milieu, et on recommence. Trois poses, en aller et retour, 3 dessins par seconde.
 */
const films = {};
function filmAnime(codec = ['libx264']) {
  if (films[codec[0]]) return films[codec[0]];
  const fichier = join(ici(), 'video.mkv');
  // Le temps, pas le numéro d'image : dans « overlay », n vaut 1 à la première image, et la première tenue ne ferait que 3 images.
  const tenue = 'mod(t*3+0.01,4)'; // une tenue dure un tiers de seconde
  const x = `if(lt(${tenue},1),40,if(lt(${tenue},2),120,if(lt(${tenue},3),200,120)))`;
  const r = spawnSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', 'color=black:s=320x240:r=12:d=4', '-f', 'lavfi', '-i', 'color=white:s=40x40:r=12:d=4',
    '-filter_complex', `[0][1]overlay=x='${x}':y=100`, '-c:v', ...codec, '-pix_fmt', 'yuv420p', '-y', fichier], { encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
  return (films[codec[0]] = fichier);
}

/** Un dépôt et un dossier de vidéos jetables, avec une référence dont la vidéo est sur le PC. */
function banc(codec) {
  const depot = ici(), videos = join(ici(), 'references');
  cpSync(MODELE, join(depot, 'references/_modele'), { recursive: true });
  mkdirSync(join(depot, 'references', REF), { recursive: true });
  writeFileSync(join(depot, 'references', REF, 'reference.json'), JSON.stringify({ url: 'https://www.youtube.com/watch?v=moulins0001', plateforme: 'youtube', titre: 'Les moulins de Valombre' }));
  mkdirSync(join(videos, REF), { recursive: true });
  cpSync(filmAnime(codec), join(videos, REF, 'video.mkv'));
  return { depot, videos };
}
const CADRE = { x: 20, y: 80, l: 240, h: 80 };
const MEUNIER = { element: 'Le meunier et son sac', debut: 0, fin: 2.6, cadre: CADRE };
const taille = (fichier) => spawnSync('ffprobe', ['-v', 'error', '-show_entries', 'stream=width,height', '-of', 'csv=p=0', fichier], { encoding: 'utf8' }).stdout.trim();

test('extraire une boucle : le passage cadré, un dessin par pose, la cadence et le sens mesurés', async () => {
  const b = banc();
  const e = await outil.extraire(REF, MEUNIER, b);
  const dossier = join(b.videos, REF, 'extraits', 'le-meunier-et-son-sac');
  assert.equal(e.nom, 'le-meunier-et-son-sac');
  assert.equal(e.dossier, dossier);
  assert.deepEqual(readdirSync(dossier).sort(), ['clip.mkv', 'extrait.json', 'poses']);
  assert.deepEqual(readdirSync(join(dossier, 'poses')), ['01.png', '02.png', '03.png']);
  assert.equal(taille(join(dossier, 'clip.mkv')), '240,80');
  assert.equal(taille(join(dossier, 'poses', '01.png')), '240,80');
  assert.deepEqual(e.poses, [{ fichier: '01.png', tenue: 4, gardee: true }, { fichier: '02.png', tenue: 4, gardee: true }, { fichier: '03.png', tenue: 4, gardee: true }]);
  assert.deepEqual(e.suite, [1, 2, 3, 2, 1, 2, 3, 2]);
  assert.deepEqual([e.images_par_seconde, e.cadence, e.sens, e.ordre], [12, 3, 'allerRetour', [1, 2, 3, 2]]);
  assert.equal(e.detail, '3 poses · 3 dessins par seconde · 2,6 s');
  assert.deepEqual(json(dossier, 'extrait.json'), {
    element: 'Le meunier et son sac', genre: 'boucle', debut: 0, fin: 2.6, cadre: CADRE, images_par_seconde: 12,
    poses: e.poses, suite: e.suite, cadence: 3, sens: 'allerRetour', ordre: [1, 2, 3, 2], note: '', cree_le: new Date().toLocaleDateString('sv'),
  });
  assert.ok(existsSync(join(b.videos, REF, 'video.mkv'))); // la vidéo d'origine n'est pas touchée
});

test("extraire depuis le milieu de la vidéo, sans cadre : toute l'image, à partir du bon instant", async () => {
  const b = banc();
  const e = await outil.extraire(REF, { element: 'Plein cadre', debut: 1.7, fin: 3 }, b); // l'image 21 est dans la tenue « milieu » (20 à 23)
  assert.equal(taille(join(e.dossier, 'clip.mkv')), '320,240');
  assert.deepEqual(e.cadre, null);
  // Le passage commence en plein élan : milieu, droite, milieu, gauche. Les poses sont numérotées d'un bout à l'autre du geste
  // (droite, milieu, gauche), pour que l'aller et retour « 1, 2, 3, 2 » soit bien le mouvement de la vidéo.
  assert.deepEqual([e.suite.slice(0, 4), e.sens, e.ordre], [[2, 1, 2, 3], 'allerRetour', [1, 2, 3, 2]]); // selon l'arrondi, la toute fin peut reprendre le milieu
  const blanc = (pose) => spawnSync('ffmpeg', ['-v', 'error', '-i', join(e.dossier, 'poses', pose), '-vf', 'crop=40:40:200:100,scale=1:1', '-f', 'rawvideo', '-pix_fmt', 'gray', '-'], { encoding: 'buffer' }).stdout[0];
  assert.ok(blanc('01.png') > 200 && blanc('02.png') < 50, 'la pose 1 est le carré à droite'); // à droite, le carré est en x = 200
});

test('extraire : deux images presque pareilles sont la même pose, qui dure ; le seuil règle ce « presque »', async () => {
  const b = banc();
  const e = await outil.extraire(REF, MEUNIER, { ...b, seuil: 255 }); // tout se ressemble : une seule pose, tenue tout le passage
  assert.deepEqual([e.poses, e.suite, e.cadence], [[{ fichier: '01.png', tenue: 31, gardee: true }], [1], 1]);
  await assert.rejects(outil.extraire(REF, { ...MEUNIER, remplacer: true }, { ...b, seuil: 300 }), /Seuil refusé/);
});

test('extraire une rotation ou un déplacement : un seul dessin, le premier', async () => {
  const b = banc();
  const e = await outil.extraire(REF, { ...MEUNIER, element: 'Les ailes du moulin', genre: 'rotation' }, b);
  assert.deepEqual(readdirSync(join(e.dossier, 'poses')), ['01.png']);
  assert.deepEqual([e.poses.length, e.suite, e.cadence, e.ordre], [1, [1], 0, [1]]);
  assert.equal(e.detail, '1 dessin · 2,6 s');
});

test('extraire : ce qui est refusé', async () => {
  const b = banc();
  await assert.rejects(outil.extraire('inconnue', MEUNIER, b), (e) => /Référence inconnue/.test(e.message) && e.statut === 404);
  await assert.rejects(outil.extraire(REF, { ...MEUNIER, element: ' ' }, b), /Il manque le nom/);
  await assert.rejects(outil.extraire(REF, { ...MEUNIER, genre: 'danse' }, b), /Genre inconnu : danse/);
  await assert.rejects(outil.extraire(REF, { ...MEUNIER, fin: 0 }, b), /Passage refusé/);
  await assert.rejects(outil.extraire(REF, { ...MEUNIER, debut: 'x' }, b), /Passage refusé/);
  await assert.rejects(outil.extraire(REF, { ...MEUNIER, fin: 25 }, b), /20 secondes au plus/);
  await assert.rejects(outil.extraire(REF, { ...MEUNIER, cadre: { x: 0, y: 0, l: 8, h: 80 } }, b), /Cadre refusé/);
  await assert.rejects(outil.extraire(REF, { ...MEUNIER, cadre: { x: -4, y: 0, l: 80, h: 80 } }, b), /Cadre refusé/);
  await assert.rejects(outil.extraire(REF, { ...MEUNIER, cadre: { x: 300, y: 0, l: 200, h: 80 } }, b), /Le cadre sort de l'image \(320 × 240\)/);
  await assert.rejects(outil.extraire(REF, { ...MEUNIER, cadre: { x: 0, y: 0, l: 400, h: 80 } }, b), /Le cadre sort de l'image|n'a pas pu découper/);
  assert.ok(!existsSync(join(b.videos, REF, 'extraits', 'le-meunier-et-son-sac'))); // un échec ne laisse rien

  await outil.extraire(REF, MEUNIER, b);
  await assert.rejects(outil.extraire(REF, MEUNIER, b), /Un extrait porte déjà ce nom : le-meunier-et-son-sac/);
  assert.equal((await outil.extraire(REF, { ...MEUNIER, fin: 1.3, remplacer: true }, b)).suite.length, 4);

  // Une référence qui n'a que ses textes : pas de vidéo à découper.
  mkdirSync(join(b.depot, 'references/textes-seuls'));
  writeFileSync(join(b.depot, 'references/textes-seuls/reference.json'), JSON.stringify({ url: 'https://youtu.be/textes00001', titre: 'Textes' }));
  await assert.rejects(outil.extraire('textes-seuls', MEUNIER, b), (e) => /n'est pas sur ce PC/.test(e.message) && /ajouter https:\/\/youtu\.be\/textes00001/.test(e.geste));
});

test("régler un extrait : les poses gardées, la cadence, le sens, la note ; l'ordre suit", async () => {
  const b = banc();
  await outil.extraire(REF, MEUNIER, b);
  const nom = 'le-meunier-et-son-sac';
  const e = outil.reglerExtrait(REF, nom, { gardees: ['03.png', '01.png'], cadence: 6, sens: 'rond', note: '  Deux dessins suffisent.  ' }, b);
  assert.deepEqual(e.poses.map((p) => p.gardee), [true, false, true]);
  assert.deepEqual([e.cadence, e.sens, e.ordre, e.note], [6, 'rond', [1, 3], 'Deux dessins suffisent.']);
  assert.equal(e.detail, '2 poses · 6 dessins par seconde · 2,6 s');
  assert.deepEqual(json(e.dossier, 'extrait.json').ordre, [1, 3]);
  assert.deepEqual(outil.reglerExtrait(REF, nom, { gardees: ['01.png', '02.png', '03.png'], sens: 'allerRetour' }, b).ordre, [1, 2, 3, 2]);
  assert.equal(outil.reglerExtrait(REF, nom, { genre: 'effet' }, b).genre, 'effet');
  // Le nom affiché se corrige ; le dossier garde son premier nom, pour que les chemins déjà donnés aux autres outils tiennent.
  assert.deepEqual([outil.reglerExtrait(REF, nom, { element: '  Le meunier  ' }, b).element, outil.extraits(REF, b)[0].nom], ['Le meunier', nom]);
  assert.throws(() => outil.reglerExtrait(REF, nom, { element: ' ' }, b), /Il manque le nom/);

  assert.throws(() => outil.reglerExtrait(REF, nom, { gardees: [] }, b), /Garde au moins une pose/);
  assert.throws(() => outil.reglerExtrait(REF, nom, { gardees: ['09.png'] }, b), /Pose inconnue : 09\.png/);
  assert.throws(() => outil.reglerExtrait(REF, nom, { cadence: 0 }, b), /Cadence refusée/);
  assert.throws(() => outil.reglerExtrait(REF, nom, { sens: 'zigzag' }, b), /Sens inconnu/);
  assert.throws(() => outil.reglerExtrait(REF, 'absent', { cadence: 4 }, b), (x) => /Extrait inconnu : absent/.test(x.message) && x.statut === 404);
  assert.throws(() => outil.reglerExtrait(REF, '../ailleurs', { cadence: 4 }, b), /Extrait inconnu/);
});

test("les extraits d'une vidéo : dans l'ordre du film, chacun avec ses demandes pour les autres outils", async () => {
  const b = banc();
  assert.deepEqual(outil.extraits(REF, b), []);
  await outil.extraire(REF, { ...MEUNIER, element: 'La farine qui vole', genre: 'effet', debut: 1.4, fin: 2.6 }, b);
  await outil.extraire(REF, { ...MEUNIER, element: 'Les ailes du moulin', genre: 'rotation', debut: 2, fin: 3 }, b);
  const meunier = await outil.extraire(REF, MEUNIER, b);
  const liste = outil.extraits(REF, b);
  assert.deepEqual(liste.map((e) => [e.nom, e.genre]), [['le-meunier-et-son-sac', 'boucle'], ['la-farine-qui-vole', 'effet'], ['les-ailes-du-moulin', 'rotation']]);

  const d = liste[0].demandes;
  assert.equal(d.image, `Dessine ma version de « Le meunier et son sac » en 3 images, une par pose, sur fond uni. Même taille et même cadrage dans chaque image. Suis les poses des modèles 01, 02 et 03. Garde mon style, pas celui des modèles.\nDossier du modèle : ${meunier.dossier}`);
  assert.equal(d.motion, `Pose mes 3 dessins de « Le meunier et son sac » au même endroit sur mon fond. Fais-les défiler en aller et retour (ordre 1, 2, 3, 2), 3 dessins par seconde, pendant 2,6 secondes, puis recommence.\nDossier du modèle : ${meunier.dossier}`);
  assert.equal(d.rotoscopie, `Détoure « Le meunier et son sac » dans clip.mkv et rends une image par pose, sur fond transparent.\nDossier du modèle : ${meunier.dossier}`);
  assert.match(liste[1].demandes.motion, /^Pose mes \d+ dessins de « La farine qui vole » par-dessus mon image, dans l'ordre, \d+ dessins par seconde, une seule fois\./);
  assert.match(liste[2].demandes.image, /^Dessine ma version de « Les ailes du moulin » en une seule image, sur fond uni\. Suis le modèle 01\./);
  assert.match(liste[2].demandes.motion, /^Pose mon dessin de « Les ailes du moulin » sur mon fond et fais-le tourner comme dans le modèle clip\.mkv \(1 seconde\)\./);

  outil.reglerExtrait(REF, 'le-meunier-et-son-sac', { gardees: ['01.png', '03.png'], sens: 'rond', cadence: 4 }, b);
  assert.match(outil.extraits(REF, b)[0].demandes.motion, /^Pose mes 2 dessins .* en rond \(ordre 1, 3\), 4 dessins par seconde/);
  assert.match(outil.extraits(REF, b)[0].demandes.image, /en 2 images, .* modèles 01 et 03\./);
});

test('retirer un extrait : son dossier part, la vidéo reste', async () => {
  const b = banc();
  const e = await outil.extraire(REF, MEUNIER, b);
  outil.retirerExtrait(REF, e.nom, b);
  assert.ok(!existsSync(e.dossier));
  assert.ok(existsSync(join(b.videos, REF, 'video.mkv')));
  assert.throws(() => outil.retirerExtrait(REF, e.nom, b), /Extrait inconnu/);
});

// La commande, lancée comme le fera Aurelien ou une IA : une ligne par travail.
const OUTIL = fileURLToPath(new URL('../outil/reference.mjs', import.meta.url));
const commande = (b, ...args) => spawnSync('node', [OUTIL, ...args], { encoding: 'utf8', env: { ...process.env, REFERENCES_DEPOT: b.depot, REFERENCES_VIDEOS: b.videos } });

test('commandes « extraire », « regler », « extraits » : un extrait se fait, se règle, se lit et se retire', () => {
  const b = banc(), nom = 'le-meunier-et-son-sac';
  const dossier = join(b.videos, REF, 'extraits', nom);
  let r = commande(b, 'extraire', REF, 'Le meunier et son sac', '--debut', '0', '--fin', '2.6', '--cadre', '20,80,240,80');
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, `Extrait prêt : ${nom} (3 poses · 3 dessins par seconde · 2,6 s)\n  dossier : ${dossier}\n`);

  r = commande(b, 'regler', REF, nom, '--poses', '1,03', '--cadence', '4', '--sens', 'rond', '--note', 'Deux dessins suffisent.');
  assert.equal(r.stdout, `${nom} : 2 poses · 4 dessins par seconde · 2,6 s, ordre 1, 3\n`, r.stderr);
  assert.equal(json(dossier, 'extrait.json').note, 'Deux dessins suffisent.');
  assert.equal(commande(b, 'extraits', REF).stdout, `${nom}\tboucle\t2 poses · 4 dessins par seconde · 2,6 s\t${dossier}\n`);

  r = commande(b, 'extraits', REF, nom); // les demandes pour les autres outils, prêtes à coller
  assert.match(r.stdout, /^Studio Image :\nDessine ma version de « Le meunier et son sac » en 2 images/);
  assert.match(r.stdout, /\n\nStudio Motion :\nPose mes 2 dessins .* en rond \(ordre 1, 3\), 4 dessins par seconde/);
  assert.match(r.stdout, /\n\nRotoscopie, seulement si besoin :\nDétoure « Le meunier et son sac » dans clip\.mkv/);

  r = commande(b, 'extraire', REF, 'Le meunier et son sac', '--debut', '0', '--fin', '2.6');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /Un extrait porte déjà ce nom/);
  assert.match(commande(b, 'extraire', REF, 'Cadre incomplet', '--debut', '0', '--fin', '1', '--cadre', '20,80').stderr, /Cadre refusé/);
  // Le seuil : l'écart au-delà duquel deux images sont deux poses. Très haut, tout est la même pose.
  assert.match(commande(b, 'extraire', REF, 'Tout pareil', '--debut', '0', '--fin', '2.6', '--seuil', '255').stdout, /^Extrait prêt : tout-pareil \(1 pose · 1 dessin par seconde · 2,6 s\)/);
  assert.equal(commande(b, 'extraire', REF, '--retirer', 'tout-pareil').status, 0);

  assert.equal(commande(b, 'extraire', REF, '--retirer', nom).stdout, `Extrait retiré : ${nom}\n`);
  assert.equal(commande(b, 'extraits', REF).stdout, 'Aucun extrait.\n');
  assert.match(commande(b).stdout, /extraire <nom> "<élément>" --debut/);
});

// La page locale : les mêmes fonctions, par le petit serveur sur 127.0.0.1.
async function page(t, b) {
  const s = outil.serveur(b);
  await new Promise((ok) => s.listen(0, '127.0.0.1', ok));
  t.after(() => { s.closeAllConnections(); s.close(); });
  const url = `http://127.0.0.1:${s.address().port}`;
  const envoyer = (methode, chemin, corps) => fetch(url + chemin, { method: methode, headers: { 'content-type': 'application/json' }, body: JSON.stringify(corps ?? {}) });
  return { url, envoyer };
}

test('page : découper un extrait, lire ses poses et son clip, le régler, ouvrir son dossier, le retirer', async (t) => {
  const b = banc(), ouverts = [], nom = 'le-meunier-et-son-sac';
  b.ouvrir = (d) => ouverts.push(d) > 0;
  const { url, envoyer } = await page(t, b);
  const lire = async (chemin) => (await fetch(url + chemin)).json();
  assert.deepEqual(await lire(`/api/extraits/${REF}`), { titre: 'Les moulins de Valombre', ips: 12, extraits: [] });

  const cree = await envoyer('POST', `/api/extraits/${REF}`, MEUNIER);
  assert.equal(cree.status, 200);
  assert.equal((await cree.json()).nom, nom);
  const double = await envoyer('POST', `/api/extraits/${REF}`, MEUNIER);
  assert.equal(double.status, 400);
  assert.match((await double.json()).erreur, /déjà ce nom/);

  // Les fichiers d'un extrait : son clip et ses poses, rien d'autre, et jamais par un chemin tordu.
  const pose = await fetch(`${url}/extrait/${REF}/${nom}/01.png`);
  assert.equal(pose.headers.get('content-type'), 'image/png');
  assert.deepEqual([...new Uint8Array(await pose.arrayBuffer()).subarray(1, 4)], [0x50, 0x4e, 0x47]);
  const clip = await fetch(`${url}/extrait/${REF}/${nom}/clip.mkv`, { headers: { range: 'bytes=0-9' } });
  assert.equal(clip.status, 206);
  assert.equal((await clip.arrayBuffer()).byteLength, 10);
  for (const tordu of [`/extrait/${REF}/${nom}/extrait.json`, `/extrait/${REF}/${nom}/..%2Fclip.mkv`, `/extrait/${REF}/..%2F..%2F${REF}/01.png`, `/extrait/${REF}/absent/01.png`, `/extrait/inconnue/${nom}/01.png`])
    assert.equal((await fetch(url + tordu)).status, 404, tordu);

  const regle = await (await envoyer('PUT', `/api/extraits/${REF}/${nom}`, { gardees: ['01.png', '03.png'], sens: 'rond', cadence: 4, note: 'Deux dessins.', element: 'Le meunier' })).json();
  assert.deepEqual([regle.element, regle.ordre, regle.cadence, regle.note], ['Le meunier', [1, 3], 4, 'Deux dessins.']);
  const liste = await lire(`/api/extraits/${REF}`);
  assert.deepEqual(liste.extraits.map((e) => [e.nom, e.element, e.detail]), [[nom, 'Le meunier', '2 poses · 4 dessins par seconde · 2,6 s']]);
  assert.match(liste.extraits[0].demandes.motion, /^Pose mes 2 dessins de « Le meunier »/);

  // Le dossier s'ouvre sur le PC : son chemin se déduit de deux noms vérifiés.
  const dossier = join(b.videos, REF, 'extraits', nom);
  assert.deepEqual(await (await envoyer('POST', '/api/dossier', { nom: REF, extrait: nom })).json(), { dossier, ouvert: true });
  assert.deepEqual(await (await envoyer('POST', '/api/dossier', { nom: REF, extrait: true })).json(), { dossier: join(b.videos, REF, 'extraits'), ouvert: true });
  assert.deepEqual(ouverts, [dossier, join(b.videos, REF, 'extraits')]);
  assert.equal((await envoyer('POST', '/api/dossier', { nom: REF, extrait: '../..' })).status, 404);

  assert.equal((await envoyer('DELETE', `/api/extraits/${REF}/${nom}`)).status, 200);
  assert.equal((await envoyer('DELETE', `/api/extraits/${REF}/${nom}`)).status, 404);
  assert.deepEqual((await lire(`/api/extraits/${REF}`)).extraits, []);

  // Une référence qui n'a que ses textes : pas de vidéo à mesurer.
  mkdirSync(join(b.depot, 'references/textes-seuls'));
  writeFileSync(join(b.depot, 'references/textes-seuls/reference.json'), JSON.stringify({ url: 'https://youtu.be/textes00001', titre: 'Textes' }));
  assert.deepEqual(await lire('/api/extraits/textes-seuls'), { titre: 'Textes', ips: null, extraits: [] });
});

// La page dans un vrai navigateur (Playwright, s'il est installé sur la machine ; sinon ce test saute).
const playwright = (() => { try { return createRequire(import.meta.url)('playwright'); } catch { return null; } })();

test('page dans le navigateur : cadrer un passage à la souris, le découper, garder les poses, copier les demandes, recadrer, retirer', { skip: !playwright }, async (t) => {
  const b = banc(['libvpx-vp9', '-lossless', '1']), ouverts = [], nom = 'le-meunier-et-son-sac'; // un codec que Chromium sait lire, sans perte pour que les poses restent nettes
  b.ouvrir = (d) => ouverts.push(d) > 0;
  const { url } = await page(t, b);
  const navigateur = await playwright.chromium.launch();
  t.after(() => navigateur.close());
  const p = await navigateur.newPage({ viewport: { width: 1280, height: 900 } });
  const erreurs = [];
  p.on('pageerror', (e) => erreurs.push(e.message));
  const fichier = () => json(b.videos, REF, 'extraits', nom, 'extrait.json');

  // Depuis la fiche de la vidéo : ses extraits, puis un nouvel extrait.
  await p.goto(`${url}/#${REF}`);
  await p.getByRole('link', { name: 'Extraits animés' }).click();
  await p.getByRole('heading', { name: 'Extraits animés' }).waitFor();
  await p.getByText('Aucun extrait pour cette vidéo.').waitFor();
  await p.getByRole('link', { name: 'Nouvel extrait animé' }).click();
  await p.getByRole('heading', { name: 'Nouvel extrait animé' }).waitFor();
  await p.getByText('Étape 1 sur 2 : choisir le passage et le cadrer').waitFor();
  await p.getByText("Cadre : toute l'image (320 × 240).").waitFor();

  // Le passage : image par image, un début marqué, une fin écrite.
  await p.getByRole('button', { name: 'Image suivante' }).click();
  await p.waitForFunction(() => Math.abs(document.querySelector('#extrait-video').currentTime - 1 / 12) < 0.01);
  await p.getByRole('button', { name: 'Image précédente' }).click();
  await p.waitForFunction(() => document.querySelector('#extrait-video').currentTime < 0.01);
  await p.getByRole('button', { name: 'Marquer le début ici' }).click();
  assert.equal(await p.getByLabel('Début').inputValue(), '00:00,0');
  await p.getByLabel('Fin', { exact: true }).fill('00:02,6');
  await p.getByLabel('Fin', { exact: true }).press('Tab');
  await p.getByText('Passage choisi : 2,6 s, soit 31 images').waitFor();

  // Le cadre, dessiné à la souris autour de ce qui bouge : de (20, 80) à (260, 160) dans l'image de la vidéo.
  const zone = await p.getByLabel("Cadre de l'extrait").boundingBox(), k = zone.width / 320;
  await p.mouse.move(zone.x + 20 * k, zone.y + 80 * k);
  await p.mouse.down();
  await p.mouse.move(zone.x + 150 * k, zone.y + 120 * k);
  await p.mouse.move(zone.x + 260 * k, zone.y + 160 * k);
  await p.mouse.up();
  await p.getByText('Cadre : 240 × 80 px, dans une image de 320 × 240.').waitFor();

  await p.getByRole('textbox', { name: "Nom de l'élément" }).fill('Le meunier et son sac');
  assert.ok(await p.getByRole('radio', { name: /^Boucle de poses/ }).isChecked());
  await p.getByRole('button', { name: "Découper l'extrait" }).click();

  // Étape 2 : les poses trouvées, la boucle, la fiche.
  await p.getByRole('heading', { name: 'Le meunier et son sac' }).waitFor();
  await p.getByText('Étape 2 sur 2 : garder les bonnes poses · Extrait de 2,6 s, 31 images').waitFor();
  await p.getByText('3 poses gardées sur 3').first().waitFor();
  assert.equal(await p.getByRole('checkbox', { name: /^Pose \d/ }).count(), 3);
  await p.getByText('Ordre des poses : 1, 2, 3, 2, puis on recommence.').waitFor();
  await p.getByText('3 dessins par seconde', { exact: true }).waitFor();
  await p.getByText('Mesuré dans la vidéo : un nouveau dessin toutes les 4 images, soit 3 par seconde.').waitFor();
  assert.deepEqual(fichier().cadre, { x: 20, y: 80, l: 240, h: 80 });

  await p.getByRole('checkbox', { name: 'Pose 2' }).uncheck();
  await p.getByText('2 poses gardées sur 3').first().waitFor();
  await p.getByRole('radio', { name: 'En rond' }).check();
  await p.getByText('Ordre des poses : 1, 3, puis on recommence.').waitFor();
  await p.getByRole('button', { name: 'Accélérer' }).click();
  await p.getByText('4 dessins par seconde', { exact: true }).waitFor();
  await p.getByRole('button', { name: 'Lire la boucle' }).click();
  await p.getByText('Pose 3 à l\'écran').waitFor();
  await p.getByText('Pose 1 à l\'écran').waitFor();
  await p.getByRole('button', { name: 'Mettre en pause' }).click();
  await p.getByLabel('Ta note').fill('Deux dessins suffisent.');
  await p.getByRole('button', { name: "Enregistrer l'extrait" }).click();

  // La liste des extraits : la carte, et les demandes prêtes pour les autres outils.
  await p.getByRole('heading', { name: 'Extraits animés' }).waitFor();
  await p.getByText('2 poses · 4 dessins par seconde · 2,6 s').waitFor();
  await p.getByText('À 00:00 dans la vidéo').waitFor();
  assert.deepEqual([fichier().poses.map((x) => x.gardee), fichier().cadence, fichier().sens, fichier().ordre, fichier().note], [[true, false, true], 4, 'rond', [1, 3], 'Deux dessins suffisent.']);
  await p.getByRole('heading', { name: 'Passer « Le meunier et son sac » à tes autres outils' }).waitFor();
  await p.getByText(/^Pose mes 2 dessins de « Le meunier et son sac » au même endroit sur mon fond\. Fais-les défiler en rond \(ordre 1, 3\), 4 dessins par seconde/).waitFor();
  await p.getByText(/^Dessine ma version de « Le meunier et son sac » en 2 images/).waitFor();
  await p.getByRole('button', { name: 'Copier la demande pour Studio Motion' }).click();
  await p.getByText(/Demande copiée|Voici la demande, à copier/).waitFor();
  const dossier = join(b.videos, REF, 'extraits', nom);
  await p.getByRole('button', { name: 'Ouvrir le dossier', exact: true }).click();
  await p.getByText(`Dossier ouvert : ${dossier}`).waitFor();
  await p.getByRole('button', { name: 'Ouvrir le dossier des extraits' }).click();
  await p.getByText(`Dossier ouvert : ${join(b.videos, REF, 'extraits')}`).waitFor();
  assert.deepEqual(ouverts, [dossier, join(b.videos, REF, 'extraits')]);

  // Revoir les poses, recadrer le passage : l'étape 1 revient remplie, et redécouper remplace l'extrait.
  await p.getByRole('link', { name: 'Revoir les poses' }).click();
  await p.getByText('2 poses gardées sur 3').first().waitFor();
  // Le PC peut répondre lentement : en attendant, l'écran ne montre pas le cadre d'avant (sinon un clic pressé agit sur un écran pas encore prêt).
  await p.route('**/api/extraits/**', async (route) => { await new Promise((ok) => setTimeout(ok, 400)); await route.continue(); });
  await p.getByRole('link', { name: 'Recadrer le passage' }).click();
  await p.waitForFunction(() => document.querySelector('#cadre-texte').textContent === '', null, { timeout: 3000 });
  await p.getByText('Cadre : 240 × 80 px, dans une image de 320 × 240.').waitFor();
  await p.unroute('**/api/extraits/**');
  assert.deepEqual([await p.getByRole('textbox', { name: "Nom de l'élément" }).inputValue(), await p.getByLabel('Début').inputValue(), await p.getByLabel('Fin', { exact: true }).inputValue()], ['Le meunier et son sac', '00:00,0', '00:02,6']);
  await p.getByRole('button', { name: "Prendre toute l'image" }).click();
  await p.getByText("Cadre : toute l'image (320 × 240).").waitFor();
  await p.getByRole('radio', { name: /^Rotation/ }).check();
  await p.getByRole('button', { name: "Découper l'extrait" }).click();
  // Une rotation : un seul dessin ; l'aperçu est le passage lui-même, sans réglage de boucle.
  await p.getByText("Une rotation ou un déplacement n'a qu'un dessin : le premier du passage.").waitFor();
  await p.getByText('1 pose gardée sur 1').first().waitFor();
  assert.deepEqual([fichier().cadre, fichier().genre, fichier().poses.length], [null, 'rotation', 1]);
  assert.match(await p.locator('#extrait-clip').getAttribute('src'), new RegExp(`/extrait/${REF}/${nom}/clip\\.mkv$`));
  assert.ok(await p.locator('#extrait-clip').isVisible());
  assert.ok(await p.getByRole('button', { name: 'Lire la boucle' }).isHidden());

  await p.getByRole('button', { name: "Retirer l'extrait" }).click();
  await p.getByText('Aucun extrait pour cette vidéo.').waitFor();
  assert.ok(!existsSync(dossier));
  assert.deepEqual(erreurs, []);
});
