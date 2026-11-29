// La bibliothèque : des images importées (collections), un texte par image, des groupes, la recherche.
// Le vrai ffmpeg allège les images ; rien ne vient du réseau.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import * as outil from '../outil/reference.mjs';

const ici = () => mkdtempSync(join(tmpdir(), 'bib-'));
const MODELE = fileURLToPath(new URL('../references/_modele', import.meta.url));
const AUJOURDHUI = new Date().toLocaleDateString('sv');
const lire = (...chemin) => readFileSync(join(...chemin), 'utf8');
const json = (...chemin) => JSON.parse(lire(...chemin));

/** Un dépôt et un dossier d'images jetables. */
function banc() {
  const depot = ici();
  cpSync(MODELE, join(depot, 'references/_modele'), { recursive: true });
  return { depot, videos: join(ici(), 'references') };
}

/** Une image d'essai fabriquée par ffmpeg, dans le dossier donné (ou un dossier jetable). */
function image(nom, { taille = '320x200', couleur = 'red', dir = ici() } = {}) {
  mkdirSync(dir, { recursive: true });
  const r = spawnSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', `color=${couleur}:s=${taille}`, '-frames:v', '1', '-y', join(dir, nom)], { encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
  return join(dir, nom);
}
const hauteur = (fichier) => Number(spawnSync('ffprobe', ['-v', 'error', '-show_entries', 'stream=height', '-of', 'csv=p=0', fichier], { encoding: 'utf8' }).stdout);

test('importer : des images deviennent une collection, légères dans le dépôt, les originaux sur le PC', async () => {
  const b = banc();
  const r = await outil.importer([image('Halo Concept 01.png', { taille: '640x1080' }), image('désert.png')], { ...b, nom: 'Jamie Jones', source: 'web', auteur: 'Jamie Jones' });
  assert.deepEqual(r, { nom: 'jamie-jones', images: ['desert.jpg', 'halo-concept-01.jpg'], refusees: [] });

  const ref = join(b.depot, 'references/jamie-jones');
  assert.deepEqual(json(ref, 'reference.json'), { plateforme: 'images', titre: 'Jamie Jones', auteur: 'Jamie Jones', source: 'web', ajoute_le: AUJOURDHUI, pourquoi: '' });
  assert.deepEqual(readdirSync(join(ref, 'images')), ['desert.jpg', 'halo-concept-01.jpg']);
  assert.deepEqual([...readFileSync(join(ref, 'images/desert.jpg')).subarray(0, 2)], [0xff, 0xd8]); // un JPEG
  assert.equal(hauteur(join(ref, 'images/halo-concept-01.jpg')), 720); // 720 de haut au plus
  assert.equal(hauteur(join(ref, 'images/desert.jpg')), 200); // une petite image n'est pas agrandie
  assert.deepEqual(readdirSync(join(b.videos, 'jamie-jones/originaux')).sort(), ['Halo Concept 01.png', 'désert.png']);
});

test("importer : une deuxième fois, les images s'ajoutent ; un nom d'image déjà pris reçoit un numéro, la fiche ne bouge pas", async () => {
  const b = banc();
  await outil.importer([image('halo.png')], { ...b, nom: 'Jamie Jones', source: 'web' });
  const fiche = join(b.depot, 'references/jamie-jones/reference.json');
  writeFileSync(fiche, JSON.stringify({ ...json(fiche), pourquoi: 'Ses grandes formes' }));
  const r = await outil.importer([image('halo.png', { couleur: 'blue' })], { ...b, nom: 'jamie jones', source: 'pinterest' });
  assert.deepEqual(r.images, ['halo-2.jpg']);
  assert.deepEqual(readdirSync(join(b.depot, 'references/jamie-jones/images')), ['halo-2.jpg', 'halo.jpg']);
  assert.equal(json(fiche).pourquoi, 'Ses grandes formes');
  assert.equal(json(fiche).source, 'web');
});

test('importer : sans chemin, les images du dossier « _a-trier » passent dans la collection et le dossier se vide', async () => {
  const b = banc();
  const aTrier = join(b.videos, '_a-trier');
  image('brume 1.png', { dir: aTrier });
  image('brume 2.jpg', { dir: aTrier });
  writeFileSync(join(aTrier, 'notes.txt'), 'pas une image');
  const r = await outil.importer([], { ...b, nom: 'Brume', source: 'midjourney' });
  assert.deepEqual(r, { nom: 'brume', images: ['brume-1.jpg', 'brume-2.jpg'], refusees: [] });
  assert.deepEqual(readdirSync(aTrier), ['notes.txt']);
  assert.deepEqual(readdirSync(join(b.videos, 'brume/originaux')).sort(), ['brume 1.png', 'brume 2.jpg']);
});

test("importer : ce qui n'est pas une image est refusé sans arrêter les autres ; rien d'importable ne crée rien", async () => {
  const b = banc();
  const faux = join(ici(), 'faux.png');
  writeFileSync(faux, 'du texte déguisé en image');
  const texte = join(ici(), 'notes.txt');
  writeFileSync(texte, 'x');
  const r = await outil.importer([faux, texte, image('vraie.png')], { ...b, nom: 'Essai' });
  assert.deepEqual(r.images, ['vraie.jpg']);
  assert.deepEqual(r.refusees.map((x) => x.fichier), ['faux.png', 'notes.txt']);
  assert.equal(json(b.depot, 'references/essai/reference.json').source, 'fichier');

  await assert.rejects(outil.importer([faux], { ...b, nom: 'Vide' }), /Aucune image/);
  assert.ok(!existsSync(join(b.depot, 'references/vide')));
  await assert.rejects(outil.importer([], { ...b, nom: 'Vide' }), (e) => /Aucune image/.test(e.message) && e.geste.includes('_a-trier'));
});

test('importer : il faut un nom et une source connue', async () => {
  const b = banc();
  const f = image('a.png');
  await assert.rejects(outil.importer([f], b), /nom/i);
  await assert.rejects(outil.importer([f], { ...b, nom: 'Essai', source: 'ailleurs' }), /Source inconnue/);
});

/** Une collection de trois images, pour les essais de texte, de groupes et de recherche. */
async function collection(b = banc()) {
  await outil.importer([image('digue.png'), image('canal.png'), image('craie.png')], { ...b, nom: 'Essai', source: 'pinterest', auteur: 'Ana Lune' });
  return b;
}

test("decrire : le texte d'une image en quatre parties, ses catégories et ses usages ; une retouche garde le reste", async () => {
  const b = await collection();
  const texte = { sujet: 'Un cycliste sur une digue', composition: 'Plan large, horizon bas', style: 'Lumière dorée', art: 'Photo, léger grain', categories: ['style', 'composition'], pour: ['parallaxe'], lien: 'https://exemple.fr/epingle/1' };
  assert.deepEqual(outil.decrire('essai/digue.jpg', texte, b), { ...texte, relu: false });
  assert.deepEqual(json(b.depot, 'references/essai/textes.json'), { 'digue.jpg': { ...texte, relu: false } });

  const retouche = outil.decrire('essai/digue.jpg', { style: 'Contre-jour', relu: true }, b);
  assert.deepEqual(retouche, { ...texte, style: 'Contre-jour', relu: true });
  assert.deepEqual(outil.decrire('essai/canal.jpg', { sujet: 'Un canal' }, b), { sujet: 'Un canal', composition: '', style: '', art: '', categories: [], pour: [], lien: '', relu: false });
  assert.deepEqual(Object.keys(json(b.depot, 'references/essai/textes.json')), ['digue.jpg', 'canal.jpg']);
});

test('decrire : une image inconnue, une catégorie ou un usage inconnus sont refusés', async () => {
  const b = await collection();
  assert.throws(() => outil.decrire('essai/absente.jpg', { sujet: 'x' }, b), /Image inconnue/);
  assert.throws(() => outil.decrire('essai/../../etc.jpg', { sujet: 'x' }, b), /Image inconnue/);
  assert.throws(() => outil.decrire('ailleurs/digue.jpg', { sujet: 'x' }, b), /Référence inconnue/);
  assert.throws(() => outil.decrire('essai/digue.jpg', { categories: ['couleur'] }, b), /Catégorie inconnue : couleur/);
  assert.throws(() => outil.decrire('essai/digue.jpg', { pour: ['affiche'] }, b), /Usage inconnu : affiche/);
  assert.throws(() => outil.decrire('essai/digue.jpg', { lien: 'javascript:alert(1)' }, b), /Lien refusé/); // il sera cliquable dans la page
  assert.ok(!existsSync(join(b.depot, 'references/essai/textes.json')));
});

test('grouper : un groupe relie des images et un texte ; le refaire complète sans rien perdre', async () => {
  const b = await collection();
  const groupe = { titre: 'Contre-jour doré', categorie: 'style', pour: ['parallaxe'], texte: 'Lumière basse, ombres longues.', images: ['essai/digue.jpg'] };
  assert.deepEqual(outil.grouper('Contre-jour doré', groupe, b), { nom: 'contre-jour-dore', ...groupe });
  assert.deepEqual(json(b.depot, 'groupes/contre-jour-dore.json'), groupe);

  const complete = outil.grouper('Contre-jour doré', { images: ['essai/canal.jpg', 'essai/digue.jpg'] }, b);
  assert.deepEqual(complete, { nom: 'contre-jour-dore', ...groupe, images: ['essai/digue.jpg', 'essai/canal.jpg'] });
  const remplace = outil.grouper('Contre-jour doré', { images: ['essai/craie.jpg'], texte: 'Autre', remplacer: true }, b);
  assert.deepEqual(remplace, { nom: 'contre-jour-dore', ...groupe, texte: 'Autre', images: ['essai/craie.jpg'] });
  assert.deepEqual(outil.groupes(b.depot), [remplace]);
});

test("grouper : un groupe peut n'être qu'un texte (un thème) ; un titre vide, une image, une catégorie ou un usage inconnus sont refusés", async () => {
  const b = await collection();
  assert.deepEqual(outil.grouper('Lisibilité de la silhouette', { categorie: 'composition', pour: ['storyboard'], texte: "Elle se lit d'un coup d'œil." }, b),
    { nom: 'lisibilite-de-la-silhouette', titre: 'Lisibilité de la silhouette', categorie: 'composition', pour: ['storyboard'], texte: "Elle se lit d'un coup d'œil.", images: [] });
  assert.throws(() => outil.grouper('  ', {}, b), /titre/);
  assert.throws(() => outil.grouper('X', { images: ['essai/absente.jpg'] }, b), /Image inconnue/);
  assert.throws(() => outil.grouper('X', { categorie: 'couleur' }, b), /Catégorie inconnue/);
  assert.throws(() => outil.grouper('X', { pour: ['affiche'] }, b), /Usage inconnu/);
  assert.ok(!existsSync(join(b.depot, 'groupes/x.json')));
});

test('retirerGroupe : le groupe disparaît, ses images restent', async () => {
  const b = await collection();
  outil.grouper('Brume', { images: ['essai/digue.jpg'] }, b);
  outil.retirerGroupe('brume', b);
  assert.deepEqual(outil.groupes(b.depot), []);
  assert.ok(existsSync(join(b.depot, 'references/essai/images/digue.jpg')));
  assert.throws(() => outil.retirerGroupe('brume', b), /Groupe inconnu/);
  assert.throws(() => outil.retirerGroupe('../references/essai/reference', b), /Groupe inconnu/);
});

test('bibliotheque : la recherche ignore accents et majuscules, et croise catégorie, usage, source, groupe', async () => {
  const b = await collection();
  mkdirSync(join(b.depot, 'references/vox/images'), { recursive: true });
  writeFileSync(join(b.depot, 'references/vox/reference.json'), JSON.stringify({ url: 'https://youtu.be/abc', plateforme: 'youtube', titre: 'Comment les cartes mentent', auteur: 'Vox' }));
  writeFileSync(join(b.depot, 'references/vox/images/000m02s.jpg'), 'x');
  outil.decrire('essai/digue.jpg', { sujet: 'Un cycliste sur une digue', style: 'Lumière dorée', categories: ['style'], pour: ['parallaxe'] }, b);
  outil.decrire('essai/craie.jpg', { sujet: 'Titre écrit à la craie', art: 'Lettres dessinées à la main', categories: ['art-digital'], pour: ['texte-video'] }, b);
  outil.grouper('Contre-jour doré', { categorie: 'style', pour: ['parallaxe'], texte: 'Lumière basse.', images: ['essai/digue.jpg', 'essai/canal.jpg'] }, b);
  outil.grouper('Lisibilité', { categorie: 'composition', pour: ['storyboard'], texte: "Une silhouette qui se lit d'un coup d'œil." }, b);
  const images = (filtres) => outil.bibliotheque(filtres, b).images.map((i) => i.id);
  const groupes = (filtres) => outil.bibliotheque(filtres, b).groupes.map((g) => g.nom);

  const tout = outil.bibliotheque({}, b);
  assert.deepEqual(tout.images.map((i) => i.id), ['essai/canal.jpg', 'essai/craie.jpg', 'essai/digue.jpg', 'vox/000m02s.jpg']);
  assert.deepEqual(tout.groupes.map((g) => g.nom), ['contre-jour-dore', 'lisibilite']);
  assert.deepEqual(tout.images[2], {
    id: 'essai/digue.jpg', ref: 'essai', fichier: 'digue.jpg', titre: 'Essai', auteur: 'Ana Lune', source: 'pinterest',
    sujet: 'Un cycliste sur une digue', composition: '', style: 'Lumière dorée', art: '', categories: ['style'], pour: ['parallaxe'], lien: '', relu: false, groupes: ['contre-jour-dore'],
  });
  assert.equal(tout.images[3].source, 'video');

  assert.deepEqual(images({ q: 'DOREE cycliste' }), ['essai/digue.jpg']); // tous les mots, sans accent ni majuscule
  assert.deepEqual(images({ q: 'contre-jour' }), ['essai/canal.jpg', 'essai/digue.jpg']); // le titre de son groupe compte
  assert.deepEqual(images({ q: 'cartes' }), ['vox/000m02s.jpg']); // le titre de la référence aussi
  assert.deepEqual(images({ q: 'ana lune craie' }), ['essai/craie.jpg']); // et l'auteur
  assert.deepEqual(groupes({ q: 'silhouette' }), ['lisibilite']);
  assert.deepEqual(images({ categorie: 'art-digital' }), ['essai/craie.jpg']);
  assert.deepEqual(images({ categorie: 'style' }), ['essai/canal.jpg', 'essai/digue.jpg']); // canal hérite de son groupe
  assert.deepEqual(groupes({ categorie: 'style' }), ['contre-jour-dore']);
  assert.deepEqual(images({ pour: 'texte-video' }), ['essai/craie.jpg']);
  assert.deepEqual(images({ pour: 'parallaxe' }), ['essai/canal.jpg', 'essai/digue.jpg']);
  assert.deepEqual(groupes({ pour: 'storyboard' }), ['lisibilite']);
  assert.deepEqual(images({ source: 'video' }), ['vox/000m02s.jpg']);
  assert.deepEqual(images({ source: 'pinterest', q: 'craie' }), ['essai/craie.jpg']);
  assert.deepEqual(images({ groupe: 'contre-jour-dore' }), ['essai/canal.jpg', 'essai/digue.jpg']);
  assert.deepEqual(groupes({ groupe: 'contre-jour-dore' }), ['contre-jour-dore']);
  assert.deepEqual(images({ ref: 'vox' }), ['vox/000m02s.jpg']);
  assert.deepEqual(images({ q: 'cycliste', categorie: 'composition' }), []);
});

// La commande, lancée comme le fera Aurelien ou une IA : node outil/reference.mjs <commande>.
const OUTIL = fileURLToPath(new URL('../outil/reference.mjs', import.meta.url));
const commande = (b, ...args) => spawnSync('node', [OUTIL, ...args], { encoding: 'utf8', env: { ...process.env, REFERENCES_DEPOT: b.depot, REFERENCES_VIDEOS: b.videos } });

test("commandes « importer », « decrire », « grouper » : puis « chercher » retrouve l'image et le groupe en deux lignes", () => {
  const b = banc();
  let r = commande(b, 'importer', image('digue.png'), image('canal.png'), '--nom', 'Jamie Jones', '--source', 'web', '--auteur', 'Jamie Jones');
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /^jamie-jones : 2 images ajoutées \(canal\.jpg, digue\.jpg\)\n$/);
  assert.equal(json(b.depot, 'references/jamie-jones/reference.json').auteur, 'Jamie Jones');

  r = commande(b, 'decrire', 'jamie-jones/digue.jpg', '--sujet', 'Un cycliste sur une digue', '--style', 'Lumière dorée', '--categorie', 'style,composition', '--pour', 'parallaxe', '--relu');
  assert.equal(r.status, 0, r.stderr);
  assert.deepEqual(json(b.depot, 'references/jamie-jones/textes.json')['digue.jpg'],
    { sujet: 'Un cycliste sur une digue', composition: '', style: 'Lumière dorée', art: '', categories: ['style', 'composition'], pour: ['parallaxe'], lien: '', relu: true });

  r = commande(b, 'grouper', 'Contre-jour doré', 'jamie-jones/digue.jpg', 'jamie-jones/canal.jpg', '--categorie', 'style', '--pour', 'parallaxe', '--texte', 'Lumière basse.');
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, 'contre-jour-dore : 2 images\n');
  assert.equal(json(b.depot, 'groupes/contre-jour-dore.json').texte, 'Lumière basse.');

  assert.equal(commande(b, 'chercher', 'dore', '--pour', 'parallaxe').stdout,
    'image\tjamie-jones/canal.jpg\t\nimage\tjamie-jones/digue.jpg\tUn cycliste sur une digue\ngroupe\tcontre-jour-dore\tContre-jour doré\t2 images\n');
  assert.equal(commande(b, 'chercher', 'cycliste', '--categorie', 'composition').stdout, 'image\tjamie-jones/digue.jpg\tUn cycliste sur une digue\n');
  assert.equal(commande(b, 'chercher', 'licorne').stdout, 'Rien trouvé.\n');
  assert.equal(commande(b, 'groupes').stdout, 'groupe\tcontre-jour-dore\tContre-jour doré\t2 images\n');
});

test('commandes : une image inconnue sort en erreur avec le geste ; le mode d\'emploi cite les nouvelles commandes', () => {
  const b = banc();
  const r = commande(b, 'decrire', 'ailleurs/absente.jpg', '--sujet', 'x');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /Référence inconnue/);
  const aide = commande(b).stdout;
  for (const mot of ['importer', 'decrire', 'grouper', 'groupes', 'chercher', '_a-trier']) assert.ok(aide.includes(mot), mot);
});

/** Une vidéo déjà dans la bibliothèque, sans passer par yt-dlp : sa fiche, une image de plan gardée, son dossier sur le PC. */
function video(b, nom = 'cartes-qui-mentent') {
  const ref = join(b.depot, 'references', nom);
  mkdirSync(join(ref, 'images'), { recursive: true });
  writeFileSync(join(ref, 'reference.json'), JSON.stringify({ url: 'https://www.youtube.com/watch?v=abc', plateforme: 'youtube', titre: 'Cartes qui mentent', auteur: 'Vox', ajoute_le: AUJOURDHUI, pourquoi: '' }));
  cpSync(image('000m03s.jpg'), join(ref, 'images/000m03s.jpg'));
  mkdirSync(join(b.videos, nom, 'plans'), { recursive: true });
  cpSync(join(ref, 'images/000m03s.jpg'), join(b.videos, nom, 'plans/000m03s.jpg'));
  return nom;
}

test("importer : des photos choisies entrent dans la fiche d'une vidéo, à côté de ses images de plan", async () => {
  const b = banc();
  const nom = video(b);
  const r = await outil.importer([image('Affiche gare.png'), image('000m07s.png')], { ...b, nom, source: 'pinterest' });
  assert.deepEqual(r, { nom, images: ['affiche-gare.jpg', 'photo-000m07s.jpg'], refusees: [] }); // un nom de plan ne se confond pas avec un plan

  const fiche = json(b.depot, 'references', nom, 'reference.json');
  assert.deepEqual([fiche.plateforme, fiche.titre], ['youtube', 'Cartes qui mentent']); // la fiche reste celle de la vidéo
  assert.deepEqual(fiche.photos, { 'affiche-gare.jpg': 'pinterest', 'photo-000m07s.jpg': 'pinterest' }); // et note d'où vient chaque photo
  assert.deepEqual(readdirSync(join(b.videos, nom, 'originaux')).sort(), ['000m07s.png', 'Affiche gare.png']);

  // Dans la bibliothèque, une photo porte sa source ; une image de plan reste « video ».
  assert.deepEqual(outil.bibliotheque({ ref: nom }, b).images.map((i) => [i.fichier, i.source]),
    [['000m03s.jpg', 'video'], ['affiche-gare.jpg', 'pinterest'], ['photo-000m07s.jpg', 'pinterest']]);
  assert.equal(outil.bibliotheque({ source: 'pinterest' }, b).images.length, 2);

  // Choisir d'autres images de plan ne retire pas les photos.
  outil.garder(nom, [], b);
  assert.deepEqual(readdirSync(join(b.depot, 'references', nom, 'images')), ['affiche-gare.jpg', 'photo-000m07s.jpg']);
});

test("retirer : une image quitte sa référence, son texte et ses groupes ; l'original reste sur le PC", async () => {
  const b = await collection();
  outil.decrire('essai/digue.jpg', { sujet: 'Un cycliste' }, b);
  outil.decrire('essai/canal.jpg', { sujet: 'Un canal' }, b);
  outil.grouper('Contre-jour', { images: ['essai/digue.jpg', 'essai/canal.jpg'] }, b);
  outil.retirer('essai/digue.jpg', b);
  assert.deepEqual(readdirSync(join(b.depot, 'references/essai/images')), ['canal.jpg', 'craie.jpg']);
  assert.deepEqual(Object.keys(json(b.depot, 'references/essai/textes.json')), ['canal.jpg']);
  assert.deepEqual(json(b.depot, 'groupes/contre-jour.json').images, ['essai/canal.jpg']);
  assert.ok(existsSync(join(b.videos, 'essai/originaux/digue.png')));
  assert.throws(() => outil.retirer('essai/digue.jpg', b), /Image inconnue/);
  assert.throws(() => outil.retirer('essai/../reference.json', b), /Image inconnue/);

  // Une photo retirée de la fiche d'une vidéo quitte aussi la note de ses sources.
  const nom = video(b);
  await outil.importer([image('affiche.png')], { ...b, nom, source: 'web' });
  outil.retirer(`${nom}/affiche.jpg`, b);
  assert.deepEqual(json(b.depot, 'references', nom, 'reference.json').photos, {});
});

test('renommer : la fiche prend un nouveau titre ; son dossier, ses textes et ses groupes suivent', async () => {
  const b = await collection();
  outil.decrire('essai/digue.jpg', { sujet: 'Un cycliste' }, b);
  outil.grouper('Contre-jour', { images: ['essai/digue.jpg'] }, b);
  outil.grouper('Autre', { texte: 'Un thème sans image' }, b);
  const r = await outil.renommerReference('essai', 'Ana Lune · décors façon affiche', b);
  assert.deepEqual(r, { nom: 'ana-lune-decors-facon-affiche', titre: 'Ana Lune · décors façon affiche' });
  assert.ok(!existsSync(join(b.depot, 'references/essai')));
  assert.ok(!existsSync(join(b.videos, 'essai')));

  const fiche = () => json(b.depot, 'references', r.nom, 'reference.json');
  assert.deepEqual([fiche().titre, fiche().titre_origine, fiche().auteur], ['Ana Lune · décors façon affiche', 'Essai', 'Ana Lune']);
  assert.equal(json(b.depot, 'references', r.nom, 'textes.json')['digue.jpg'].sujet, 'Un cycliste');
  assert.deepEqual(readdirSync(join(b.videos, r.nom, 'originaux')).sort(), ['canal.png', 'craie.png', 'digue.png']);
  assert.deepEqual(json(b.depot, 'groupes/contre-jour.json'), { titre: 'Contre-jour', categorie: '', pour: [], texte: '', images: [`${r.nom}/digue.jpg`] });
  assert.deepEqual(json(b.depot, 'groupes/autre.json').images, []);
  assert.deepEqual(outil.bibliotheque({ q: 'cycliste' }, b).images.map((i) => [i.id, i.groupes]), [[`${r.nom}/digue.jpg`, ['contre-jour']]]);

  // Une retouche qui donne le même dossier ne déplace rien ; le titre d'origine reste le tout premier.
  assert.equal((await outil.renommerReference(r.nom, 'Ana Lune : décors façon affiche', b)).nom, r.nom);
  assert.deepEqual([fiche().titre, fiche().titre_origine], ['Ana Lune : décors façon affiche', 'Essai']);
});

test('renommer : un titre vide, un nom déjà pris ou une référence inconnue sont refusés, et rien ne bouge', async () => {
  const b = await collection();
  video(b);
  await assert.rejects(outil.renommerReference('essai', '  ', b), /Il manque le nouveau titre/);
  await assert.rejects(outil.renommerReference('essai', 'Cartes qui mentent', b), /déjà pris/);
  await assert.rejects(outil.renommerReference('absente', 'Ana Lune', b), /Référence inconnue/);
  await assert.rejects(outil.renommerReference('../essai', 'Ana Lune', b), /Référence inconnue/);
  assert.equal(json(b.depot, 'references/essai/reference.json').titre, 'Essai');
  assert.ok(existsSync(join(b.videos, 'essai/originaux')));
});

test('commandes « renommer » et « retirer » : une ligne chacune ; sans titre, une erreur', async () => {
  const b = await collection();
  let r = commande(b, 'renommer', 'essai', 'Ana Lune');
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, 'essai devient ana-lune : Ana Lune\n');
  r = commande(b, 'retirer', 'ana-lune/digue.jpg');
  assert.equal(r.stdout, 'Image retirée : ana-lune/digue.jpg\n');
  assert.deepEqual(readdirSync(join(b.depot, 'references/ana-lune/images')), ['canal.jpg', 'craie.jpg']);
  r = commande(b, 'renommer', 'ana-lune');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /Il manque le nouveau titre/);
  const aide = commande(b).stdout;
  for (const mot of ['renommer', 'retirer']) assert.ok(aide.includes(mot), mot);
});

/** Un petit site d'essai : des images, une image annoncée trop lourde, une page qui n'est pas une image. */
async function site(t) {
  const png = readFileSync(image('source.png'));
  const s = createServer((req, res) => {
    if (req.url.startsWith('/images/')) return void res.writeHead(200, { 'content-type': 'image/png' }).end(png);
    if (req.url === '/lourde.png') return void res.writeHead(200, { 'content-type': 'image/png', 'content-length': 50e6 }).write('x');
    res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' }).end('<p>une page</p>');
  });
  await new Promise((ok) => s.listen(0, '127.0.0.1', ok));
  t.after(() => { s.closeAllConnections(); s.close(); });
  return `http://127.0.0.1:${s.address().port}`;
}

test("importer : l'adresse d'une image choisie sur le web est téléchargée et rangée ; elle devient son lien d'origine", async (t) => {
  const b = banc();
  const nom = video(b);
  const web = await site(t);
  const adresse = `${web}/images/Affiche%20gare.png?taille=grande`;
  const r = await outil.importer([adresse, `${web}/page.html`, `${web}/lourde.png`, 'http://127.0.0.1:1/absente.png', `${web}/images/Affiche%20gare.png`, `ftp://127.0.0.1/x.png`], { ...b, nom, source: 'web' });
  assert.deepEqual(r, { nom, images: ['affiche-gare-2.jpg', 'affiche-gare.jpg'], refusees: [
    { fichier: `${web}/page.html`, raison: "ce n'est pas une image jpg, png ou webp" },
    { fichier: `${web}/lourde.png`, raison: 'elle pèse plus de 30 Mo' },
    { fichier: 'http://127.0.0.1:1/absente.png', raison: "l'adresse ne répond pas" },
    { fichier: 'x.png', raison: 'fichier introuvable' }, // ni http ni fichier du PC : jamais confié à ffmpeg, qui sait ouvrir des adresses
  ] });
  assert.equal(json(b.depot, 'references', nom, 'textes.json')['affiche-gare.jpg'].lien, adresse);
  assert.equal(json(b.depot, 'references', nom, 'reference.json').photos['affiche-gare.jpg'], 'web');
  assert.deepEqual(readdirSync(join(b.videos, nom, 'originaux')), ['affiche-gare-2.png', 'affiche-gare.png']); // l'original garde le format reçu
});

// La page locale : les mêmes fonctions, appelées par le navigateur.
async function page(t, b) {
  const s = outil.serveur(b);
  await new Promise((ok) => s.listen(0, '127.0.0.1', ok));
  t.after(() => { s.closeAllConnections(); s.close(); });
  const url = `http://127.0.0.1:${s.address().port}`;
  const appel = async (methode, chemin, corps) => {
    const r = await fetch(url + chemin, { method: methode, headers: { 'content-type': 'application/json' }, body: methode === 'GET' ? undefined : JSON.stringify(corps ?? {}) });
    return { statut: r.status, corps: await r.json() };
  };
  return { url, appel };
}

// Un tableau Pinterest lié à une référence : seules les épingles pas encore prises entrent.
const TABLEAU = 'https://www.pinterest.com/ana-lune/affiches-anciennes/';

test("lier : un tableau Pinterest est lié à une référence ; ce qui n'est pas l'adresse d'un tableau est refusé", () => {
  const b = banc();
  const nom = video(b);
  assert.deepEqual(outil.lier(nom, TABLEAU, b), { nom, tableau: TABLEAU });
  assert.deepEqual(json(b.depot, `references/${nom}/pinterest.json`), { tableau: TABLEAU, epingles: [] });
  // L'adresse est rangée proprement : sans ce qui suit le nom du tableau.
  assert.equal(outil.lier(nom, ' https://fr.pinterest.com/ana-lune/affiches-anciennes?invite=1#haut ', b).tableau, 'https://fr.pinterest.com/ana-lune/affiches-anciennes/');
  for (const refusee of ['', 'https://www.pinterest.com/ana-lune/', 'https://www.pinterest.com/pin/123/', 'https://www.pinterest.com/search/pins/', 'http://www.pinterest.com/ana-lune/affiches/',
    'https://pinterest.com.exemple.fr/ana-lune/affiches/', 'https://exemple.fr/ana-lune/affiches/', 'C:\\Users\\ana\\affiches']) {
    assert.throws(() => outil.lier(nom, refusee, b), /tableau Pinterest/, refusee);
  }
  assert.throws(() => outil.lier('absente', TABLEAU, b), /Référence inconnue/);
  assert.equal(json(b.depot, `references/${nom}/pinterest.json`).tableau, 'https://fr.pinterest.com/ana-lune/affiches-anciennes/');
});

test('epingler : seules les épingles pas encore prises entrent ; une épingle retirée ne revient pas', async (t) => {
  const b = banc();
  const nom = video(b);
  const web = await site(t);
  outil.lier(nom, TABLEAU, b);
  const ref = join(b.depot, 'references', nom);
  const gare = { id: '111', image: `${web}/images/gare.png` }, port = { id: '222', image: `${web}/images/port.png` };

  let r = await outil.epingler(nom, [gare, port, { id: '333', image: `${web}/page.html` }, { id: '444', image: image('locale.png') }, { id: '../5', image: `${web}/images/x.png` }], b);
  assert.deepEqual(r, { nom, nouvelles: ['gare.jpg', 'port.jpg'], deja: 0, refusees: [
    { id: '444', raison: "ce n'est pas une adresse http ou https" }, // jamais un chemin du PC
    { id: '../5', raison: "ce n'est pas un numéro d'épingle" },
    { id: '333', raison: "ce n'est pas une image jpg, png ou webp" }, // ce que le téléchargement refuse vient après
  ] });
  // Chaque image note qu'elle vient de Pinterest, et son lien d'origine est la page de l'épingle.
  assert.deepEqual(json(ref, 'reference.json').photos, { 'gare.jpg': 'pinterest', 'port.jpg': 'pinterest' });
  assert.equal(json(ref, 'textes.json')['gare.jpg'].lien, 'https://www.pinterest.com/pin/111/');
  assert.deepEqual(json(ref, 'pinterest.json'), { tableau: TABLEAU, epingles: ['111', '222'] });

  // La fois suivante : les épingles déjà prises sont passées, même celle dont l'image a été retirée ; une épingle refusée est retentée.
  outil.retirer(`${nom}/port.jpg`, b);
  r = await outil.epingler(nom, [gare, port, { id: '333', image: `${web}/images/phare.png` }, { id: '555', image: `${web}/images/quai.png` }, { id: '555', image: `${web}/images/quai.png` }], b);
  assert.deepEqual(r, { nom, nouvelles: ['phare.jpg', 'quai.jpg'], deja: 2, refusees: [] });
  assert.deepEqual(readdirSync(join(ref, 'images')), ['000m03s.jpg', 'gare.jpg', 'phare.jpg', 'quai.jpg']);
  assert.deepEqual(json(ref, 'pinterest.json').epingles, ['111', '222', '333', '555']);

  // Rien de nouveau : rien ne bouge, et ce n'est pas une erreur.
  assert.deepEqual(await outil.epingler(nom, [gare, port], b), { nom, nouvelles: [], deja: 2, refusees: [] });
  await assert.rejects(outil.epingler('absente', [gare], b), /Référence inconnue/);
});

test('commande « lier » : une ligne ; sans adresse, une erreur avec le geste', () => {
  const b = banc();
  const nom = video(b);
  let r = commande(b, 'lier', nom, TABLEAU);
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, `Tableau Pinterest lié à ${nom} : ${TABLEAU}\n`);
  r = commande(b, 'lier', nom);
  assert.equal(r.status, 1);
  assert.match(r.stderr, /tableau Pinterest/);
  assert.ok(commande(b).stdout.includes('lier <nom>'));
});

// gallery-dl lit le tableau ; ici un faux (un script shell : ces tests sautent sous Windows) écrit ce que le vrai écrirait.
const UNIX = { skip: process.platform === 'win32' };
const FAUX_GALLERY = fileURLToPath(new URL('./faux/gallery-dl', import.meta.url));
const tableauLu = (web) => JSON.stringify([
  [2, { id: '111', board: { name: 'Affiches anciennes' } }],
  [3, `${web}/images/gare.png`, { id: '111', media_id: '', page_id: '', extension: 'png' }],
  [3, `${web}/images/film.mp4`, { id: '222', media_id: '', page_id: '', extension: 'mp4' }], // une vidéo : pas une image, passée
  [3, 'text:un mot', { id: '333', media_id: 'b1', page_id: '', extension: 'txt' }],
  [3, `${web}/images/page-1.png`, { id: '444', media_id: '', page_id: 'p1', extension: 'png' }], // une épingle à deux pages
  [3, `${web}/images/page-2.png`, { id: '444', media_id: '', page_id: 'p2', extension: 'png' }],
  [6, 'https://www.pinterest.com/ana-lune/affiches-anciennes/id:9', {}],
]);

test('synchroniser : gallery-dl lit le tableau lié, seules ses nouvelles images entrent', UNIX, async (t) => {
  const b = { ...banc(), outils: { galleryDl: FAUX_GALLERY } };
  const nom = video(b);
  const web = await site(t);
  const ref = join(b.depot, 'references', nom);
  t.after(() => { delete process.env.FAUX_EPINGLES; delete process.env.FAUX_ERREUR; });
  await assert.rejects(outil.synchroniser(nom, b), /Aucun tableau Pinterest n'est lié/);
  outil.lier(nom, TABLEAU, b);

  process.env.FAUX_EPINGLES = tableauLu(web);
  let r = await outil.synchroniser(nom, b);
  assert.deepEqual(r, { nom, tableau: TABLEAU, nouvelles: ['gare.jpg', 'page-1.jpg', 'page-2.jpg'], deja: 0, refusees: [], ignorees: 2 });
  assert.equal(json(ref, 'textes.json')['page-2.jpg'].lien, 'https://www.pinterest.com/pin/444/');
  assert.deepEqual(json(ref, 'pinterest.json').epingles, ['111', '444_p1', '444_p2']);
  r = await outil.synchroniser(nom, b);
  assert.deepEqual([r.nouvelles, r.deja], [[], 3]);

  // Les pannes sont dites simplement : le tableau illisible, ce que gallery-dl signale, un gallery-dl absent.
  process.env.FAUX_EPINGLES = JSON.stringify([[-1, { error: 'NotFoundError', message: "Requested board could not be found" }]]);
  await assert.rejects(outil.synchroniser(nom, b), /gallery-dl n'a pas pu lire le tableau.*Requested board could not be found/s);
  process.env.FAUX_ERREUR = '[pinterest][error] HttpError: 429 Too Many Requests';
  await assert.rejects(outil.synchroniser(nom, b), /gallery-dl n'a pas pu lire le tableau.*429 Too Many Requests/s);
  await assert.rejects(outil.synchroniser(nom, { ...b, outils: { galleryDl: '/nulle/part/gallery-dl' } }), (e) => /gallery-dl introuvable/.test(e.message) && /winget install mikf\.gallery-dl/.test(e.geste));
});

test('commande « synchroniser » : sans nom, tous les tableaux liés ; une ligne par référence', UNIX, async (t) => {
  const b = banc();
  const nom = video(b);
  const web = await site(t);
  outil.lier(nom, TABLEAU, b);
  const env = { ...process.env, REFERENCES_DEPOT: b.depot, REFERENCES_VIDEOS: b.videos, GALLERY_DL: FAUX_GALLERY, FAUX_EPINGLES: tableauLu(web) };
  // Le site d'essai vit dans ce processus : la commande ne peut pas être attendue en bloquant (spawnSync).
  const lancee = (...args) => new Promise((ok) => {
    const p = spawn('node', [OUTIL, ...args], { env });
    let stdout = '', stderr = '';
    p.stdout.on('data', (d) => { stdout += d; });
    p.stderr.on('data', (d) => { stderr += d; });
    p.on('close', (status) => ok({ status, stdout, stderr }));
  });
  let r = await lancee('synchroniser');
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, `${nom} : 3 nouvelles images, 0 déjà prise, 2 ignorées (pas des images)\n`);
  r = await lancee('synchroniser', nom);
  assert.equal(r.stdout, `${nom} : 0 nouvelle image, 3 déjà prises, 2 ignorées (pas des images)\n`);
  r = await lancee('synchroniser', 'absente');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /Référence inconnue/);
  assert.ok((await lancee()).stdout.includes('synchroniser'));
});

test("page : un tableau Pinterest se lie à une fiche, qui prend ses nouvelles épingles", UNIX, async (t) => {
  const b = { ...banc(), outils: { galleryDl: FAUX_GALLERY } };
  const nom = video(b);
  const web = await site(t);
  const { appel } = await page(t, b);
  t.after(() => { delete process.env.FAUX_EPINGLES; });
  assert.equal((await appel('GET', `/api/references/${nom}`)).corps.pinterest, null);
  assert.equal((await appel('POST', `/api/references/${nom}/epingles`)).statut, 400); // aucun tableau lié
  assert.equal((await appel('POST', `/api/references/${nom}/pinterest`, { tableau: 'https://exemple.fr/a/b/' })).statut, 400);
  assert.deepEqual(await appel('POST', `/api/references/${nom}/pinterest`, { tableau: TABLEAU }), { statut: 200, corps: { nom, tableau: TABLEAU } });

  process.env.FAUX_EPINGLES = tableauLu(web);
  const r = await appel('POST', `/api/references/${nom}/epingles`);
  assert.deepEqual(r, { statut: 200, corps: { nom, tableau: TABLEAU, nouvelles: ['gare.jpg', 'page-1.jpg', 'page-2.jpg'], deja: 0, refusees: [], ignorees: 2 } });
  assert.deepEqual((await appel('GET', `/api/references/${nom}`)).corps.pinterest, { tableau: TABLEAU, prises: 3 });
  assert.equal((await appel('POST', '/api/references/absente/epingles')).statut, 404);
});

test('page : une image se décrit, des images se regroupent, la bibliothèque se cherche, un groupe se retire', async (t) => {
  const b = await collection();
  const { url, appel } = await page(t, b);
  let r = await appel('PUT', '/api/textes/essai/digue.jpg', { sujet: 'Un cycliste sur une digue', categories: ['style'], pour: ['parallaxe'], relu: true });
  assert.equal(r.statut, 200);
  assert.equal(json(b.depot, 'references/essai/textes.json')['digue.jpg'].sujet, 'Un cycliste sur une digue');
  assert.equal(r.corps.relu, true);

  r = await appel('POST', '/api/groupes', { titre: 'Contre-jour doré', categorie: 'style', images: ['essai/digue.jpg', 'essai/canal.jpg'] });
  assert.equal(r.statut, 200);
  assert.equal(r.corps.nom, 'contre-jour-dore');

  assert.deepEqual((await appel('GET', '/api/groupes')).corps.map((g) => [g.nom, g.titre, g.images.length]), [['contre-jour-dore', 'Contre-jour doré', 2]]);
  r = await appel('GET', '/api/bibliotheque?q=cycliste&categorie=style');
  assert.deepEqual(r.corps.images.map((i) => i.id), ['essai/digue.jpg']);
  r = await appel('GET', '/api/bibliotheque?groupe=contre-jour-dore');
  assert.deepEqual([r.corps.images.map((i) => i.id), r.corps.groupes.map((g) => g.nom)], [['essai/canal.jpg', 'essai/digue.jpg'], ['contre-jour-dore']]);

  // Corriger un groupe : sa liste d'images devient exactement celle donnée.
  r = await appel('PUT', '/api/groupes/contre-jour-dore', { texte: 'Lumière basse.', pour: ['parallaxe'], images: ['essai/digue.jpg'] });
  assert.deepEqual([r.corps.titre, r.corps.texte, r.corps.images], ['Contre-jour doré', 'Lumière basse.', ['essai/digue.jpg']]);
  assert.equal((await appel('DELETE', '/api/groupes/contre-jour-dore')).statut, 200);
  assert.deepEqual((await appel('GET', '/api/bibliotheque')).corps.groupes, []);

  const img = await fetch(`${url}/image/essai/digue.jpg`); // une image importée se montre comme une image de vidéo
  assert.equal(img.headers.get('content-type'), 'image/jpeg');
  assert.deepEqual([...new Uint8Array(await img.arrayBuffer()).subarray(0, 2)], [0xff, 0xd8]);
});

test('page : importer le dossier « _a-trier » crée la collection, que la liste des références montre', async (t) => {
  const b = banc();
  image('brume 1.png', { dir: join(b.videos, '_a-trier') });
  const { appel } = await page(t, b);
  assert.deepEqual((await appel('GET', '/api/import')).corps, { dossier: join(b.videos, '_a-trier'), attente: 1 }); // ce qui attend d'être rangé
  let r = await appel('POST', '/api/import', { nom: 'Brume', source: 'midjourney', auteur: 'Moi' });
  assert.deepEqual([r.statut, r.corps], [200, { nom: 'brume', images: ['brume-1.jpg'], refusees: [] }]);
  r = await appel('GET', '/api/references');
  assert.deepEqual(r.corps.map((x) => [x.nom, x.plateforme, x.auteur, x.images, x.video]), [['brume', 'images', 'Moi', ['brume-1.jpg'], false]]);
  r = await appel('POST', '/api/import', { nom: 'Brume' });
  assert.equal(r.statut, 400);
  assert.match(r.corps.erreur, /Aucune image/);
  assert.match(r.corps.geste, /_a-trier/);
});

test('page : les routes de la bibliothèque refusent les chemins tordus et les inconnus', async (t) => {
  const b = await collection();
  const { url, appel } = await page(t, b);
  assert.equal((await appel('PUT', '/api/textes/essai/..%2F..%2Fx.jpg', { sujet: 'x' })).statut, 404);
  assert.equal((await appel('PUT', '/api/textes/essai/absente.jpg', { sujet: 'x' })).statut, 404);
  assert.equal((await appel('PUT', '/api/textes/essai/digue.jpg', { categories: ['couleur'] })).statut, 400);
  assert.equal((await appel('PUT', '/api/groupes/inconnu', { texte: 'x' })).statut, 404);
  assert.equal((await appel('DELETE', '/api/groupes/..%2Freferences%2Fessai%2Freference')).statut, 404);
  assert.equal((await appel('POST', '/api/groupes', { titre: 'X', images: ['essai/..%2Fx.jpg'] })).statut, 404);
  assert.equal((await fetch(`${url}/image/essai/..%2Freference.json`)).status, 404);
  assert.ok(existsSync(join(b.depot, 'references/essai/reference.json')));
});

// La page dans un vrai navigateur (Playwright, s'il est installé sur la machine ; sinon ce test saute).
const playwright = (() => { try { return createRequire(import.meta.url)('playwright'); } catch { return null; } })();

test('page : « ouvrir le dossier » ouvre le dossier d\'une référence ou le dossier à trier, jamais un chemin venu du navigateur', async (t) => {
  const b = await collection();
  mkdirSync(join(b.depot, 'references/ailleurs'));
  writeFileSync(join(b.depot, 'references/ailleurs/reference.json'), '{"plateforme":"images","titre":"Ailleurs"}');
  const ouverts = [];
  let reussit = true;
  const { appel } = await page(t, { ...b, ouvrir: (dossier) => { ouverts.push(dossier); return reussit; } });

  assert.deepEqual(await appel('POST', '/api/dossier', { nom: 'essai' }), { statut: 200, corps: { dossier: join(b.videos, 'essai'), ouvert: true } });
  assert.ok(!existsSync(join(b.videos, '_a-trier')));
  reussit = false; // pas d'Explorateur sur ce système : la page reçoit quand même le chemin
  assert.deepEqual(await appel('POST', '/api/dossier', { chemin: 'C:\\Windows' }), { statut: 200, corps: { dossier: join(b.videos, '_a-trier'), ouvert: false } });
  assert.ok(existsSync(join(b.videos, '_a-trier'))); // créé pour y déposer des images
  assert.deepEqual(ouverts, [join(b.videos, 'essai'), join(b.videos, '_a-trier')]);

  // Un nom tordu, inconnu, ou une référence dont le dossier n'est pas sur ce PC : rien ne s'ouvre.
  for (const nom of ['..', '../essai', 'absente', 'C:\\Windows', '', 0, ['essai'], 'ailleurs']) assert.equal((await appel('POST', '/api/dossier', { nom })).statut, 404, JSON.stringify(nom));
  assert.match((await appel('POST', '/api/dossier', { nom: 'ailleurs' })).corps.erreur, /n'est pas sur ce PC/);
  assert.equal(ouverts.length, 2);

  // Le dossier du dépôt : celui d'une référence (même sans dossier sur ce PC), ou celui de toutes les références.
  reussit = true;
  assert.deepEqual((await appel('POST', '/api/dossier', { nom: 'ailleurs', depot: true })).corps, { dossier: join(b.depot, 'references', 'ailleurs'), ouvert: true });
  assert.deepEqual((await appel('POST', '/api/dossier', { depot: true })).corps, { dossier: join(b.depot, 'references'), ouvert: true });
  assert.equal((await appel('POST', '/api/dossier', { nom: '..', depot: true })).statut, 404);
  assert.equal(ouverts.length, 4);
});

test('page : une fiche se renomme, reçoit des photos choisies (en octets, jamais un chemin), en perd une', async (t) => {
  const b = banc();
  const nom = video(b);
  const { appel } = await page(t, b);
  const donnees = readFileSync(image('Affiche gare.png')).toString('base64');

  let r = await appel('POST', `/api/references/${nom}/photos`, { nom: 'Affiche gare.png', donnees, source: 'pinterest' });
  assert.deepEqual(r, { statut: 200, corps: { nom, images: ['affiche-gare.jpg'], refusees: [] } });
  r = await appel('POST', `/api/references/${nom}/photos`, { nom: '..\\..\\..\\Windows\\../x.png', donnees });
  assert.deepEqual(r.corps.images, ['x.jpg']); // du nom donné par le navigateur, seul un nom propre est gardé
  assert.deepEqual(readdirSync(join(b.videos, nom, 'originaux')), ['affiche-gare.png', 'x.png']);
  r = await appel('GET', `/api/references/${nom}`);
  assert.deepEqual([r.corps.images, r.corps.photos], [['000m03s.jpg'], ['affiche-gare.jpg', 'x.jpg']]);

  // Refusés : ce qui n'est pas une image, des octets illisibles, une référence inconnue.
  assert.equal((await appel('POST', `/api/references/${nom}/photos`, { nom: 'notes.txt', donnees })).statut, 400);
  assert.equal((await appel('POST', `/api/references/${nom}/photos`, { nom: 'vide.png', donnees: '' })).statut, 400);
  assert.equal((await appel('POST', '/api/references/absente/photos', { nom: 'a.png', donnees })).statut, 404);
  assert.ok(!existsSync(join(b.depot, 'references/absente')));

  // Une image glissée depuis une page web arrive par son adresse ; un chemin du PC déguisé en adresse est refusé.
  const web = await site(t);
  r = await appel('POST', `/api/references/${nom}/photos`, { url: `${web}/images/port.png`, source: 'web' });
  assert.deepEqual(r, { statut: 200, corps: { nom, images: ['port.jpg'], refusees: [] } });
  for (const url of ['C:\\Windows\\win.png', 'file:///etc/passwd', '/etc/passwd', '']) assert.equal((await appel('POST', `/api/references/${nom}/photos`, { url })).statut, 400, url);
  outil.retirer(`${nom}/port.jpg`, b);
  // Une image copiée dans une page web arrive en octets, avec l'adresse d'où elle vient : elle devient son lien d'origine.
  r = await appel('POST', `/api/references/${nom}/photos`, { nom: 'image.png', donnees, source: 'web', lien: 'https://exemple.test/vues/port.png' });
  assert.deepEqual(r.corps.images, ['image.jpg']);
  assert.equal(json(b.depot, `references/${nom}/textes.json`)['image.jpg'].lien, 'https://exemple.test/vues/port.png');
  assert.equal((await appel('POST', `/api/references/${nom}/photos`, { nom: 'image.png', donnees, lien: 'file:///etc/passwd' })).statut, 400);
  outil.retirer(`${nom}/image.jpg`, b);

  // Le dossier à trier peut aussi entrer dans la fiche.
  image('brume.png', { dir: join(b.videos, '_a-trier') });
  r = await appel('POST', '/api/import', { nom, source: 'web' });
  assert.deepEqual(r.corps, { nom, images: ['brume.jpg'], refusees: [] });

  r = await appel('POST', `/api/references/${nom}/titre`, { titre: 'Vox · cartes animées' });
  assert.deepEqual(r, { statut: 200, corps: { nom: 'vox-cartes-animees', titre: 'Vox · cartes animées' } });
  assert.equal((await appel('GET', '/api/references/vox-cartes-animees')).corps.titre_origine, 'Cartes qui mentent');
  assert.equal((await appel('GET', `/api/references/${nom}`)).statut, 404);

  assert.equal((await appel('DELETE', '/api/images/vox-cartes-animees/x.jpg')).statut, 200);
  assert.deepEqual((await appel('GET', '/api/references/vox-cartes-animees')).corps.photos, ['affiche-gare.jpg', 'brume.jpg']);
  assert.equal((await appel('DELETE', '/api/images/vox-cartes-animees/..%2Freference.json')).statut, 404);
  assert.ok(existsSync(join(b.depot, 'references/vox-cartes-animees/reference.json')));
});

test('page dans le navigateur : renommer une fiche, lui ajouter des photos choisies, en retirer une', { skip: !playwright }, async (t) => {
  const b = banc();
  const nom = video(b);
  const { url } = await page(t, { ...b, ouvrir: () => true });
  const navigateur = await playwright.chromium.launch();
  t.after(() => navigateur.close());
  const p = await navigateur.newPage();
  const erreurs = [];
  p.on('pageerror', (e) => erreurs.push(e.message));
  await p.goto(`${url}/#${nom}`);
  await p.getByRole('heading', { name: 'Cartes qui mentent' }).waitFor();

  // Renommer : le titre change, l'adresse et le dossier suivent, le titre d'origine reste écrit.
  await p.getByLabel('Titre de la fiche').fill('Vox · cartes animées');
  await p.getByRole('button', { name: 'Renommer' }).click();
  await p.getByRole('heading', { name: 'Vox · cartes animées' }).waitFor();
  assert.equal(new URL(p.url()).hash, '#vox-cartes-animees');
  await p.getByText("titre d'origine : « Cartes qui mentent »").waitFor();
  const images = () => readdirSync(join(b.depot, 'references/vox-cartes-animees/images'));
  await p.getByRole('button', { name: 'Ouvrir le dossier du dépôt' }).click();
  await p.getByText(`Dossier ouvert : ${join(b.depot, 'references', 'vox-cartes-animees')}`).waitFor();

  // Des photos choisies dans la fenêtre de fichiers entrent dans la fiche, avec leur source.
  await p.getByLabel('Ces photos viennent de').selectOption('pinterest');
  await p.getByLabel('Ajouter des photos').setInputFiles([image('Affiche gare.png'), image('port.png', { couleur: 'blue' })]);
  await p.getByText('2 photos ajoutées').waitFor();
  assert.deepEqual(images(), ['000m03s.jpg', 'affiche-gare.jpg', 'port.jpg']);
  assert.deepEqual(json(b.depot, 'references/vox-cartes-animees/reference.json').photos, { 'affiche-gare.jpg': 'pinterest', 'port.jpg': 'pinterest' });

  // Une image copiée dans une page web se colle dans la fiche (Ctrl+V) ; une image glissée depuis une page web arrive par son adresse.
  await p.evaluate((octets) => {
    const presse = new DataTransfer();
    presse.items.add(new File([new Uint8Array(octets)], 'image.png', { type: 'image/png' }));
    presse.setData('text/html', '<img src="https://exemple.test/vues/collee.png" alt="">'); // « Copier l'image » donne aussi sa balise
    document.dispatchEvent(new ClipboardEvent('paste', { clipboardData: presse, bubbles: true }));
  }, [...readFileSync(image('collee.png'))]);
  await p.getByRole('link', { name: 'Écrire le texte de image.jpg' }).waitFor();
  assert.equal(json(b.depot, 'references/vox-cartes-animees/textes.json')['image.jpg'].lien, 'https://exemple.test/vues/collee.png');
  const web = await site(t);
  await p.evaluate((adresse) => {
    const glisse = new DataTransfer();
    glisse.setData('text/html', `<meta charset="utf-8"><img src="${adresse}" alt="">`);
    // Lâchée à côté de la fiche (sur l'en-tête de la page), l'image entre quand même, et la page ne part pas afficher l'image.
    const lache = new DragEvent('drop', { dataTransfer: glisse, bubbles: true, cancelable: true });
    document.body.dispatchEvent(lache);
    if (!lache.defaultPrevented) throw new Error('la page laisserait le navigateur ouvrir l\'image');
  }, `${web}/images/quai.png`);
  await p.getByRole('link', { name: 'Écrire le texte de quai.jpg' }).waitFor();
  assert.deepEqual(images(), ['000m03s.jpg', 'affiche-gare.jpg', 'image.jpg', 'port.jpg', 'quai.jpg']);
  assert.equal(json(b.depot, 'references/vox-cartes-animees/textes.json')['quai.jpg'].lien, `${web}/images/quai.png`);
  // Coller du texte dans un champ reste un collage ordinaire.
  await p.getByLabel("Ce que j'aime dans ce style").focus();
  await p.evaluate((adresse) => {
    const presse = new DataTransfer();
    presse.setData('text/plain', adresse);
    document.activeElement.dispatchEvent(new ClipboardEvent('paste', { clipboardData: presse, bubbles: true }));
  }, `${web}/images/ignoree.png`);

  // Le dossier à trier entre aussi dans la fiche ; une photo mène à son texte ; une photo se retire.
  image('brume.png', { dir: join(b.videos, '_a-trier') });
  await p.getByRole('button', { name: 'Prendre le dossier à trier' }).click();
  await p.getByRole('link', { name: 'Écrire le texte de brume.jpg' }).waitFor(); // le message « 1 photo ajoutée » est déjà là depuis l'image glissée
  await p.getByText('1 photo ajoutée').waitFor();
  assert.equal(await p.getByRole('link', { name: 'Écrire le texte de affiche-gare.jpg' }).getAttribute('href'), '#/image/vox-cartes-animees/affiche-gare.jpg');
  await p.getByRole('button', { name: 'Retirer port.jpg' }).click();
  await p.getByText('Photo retirée : port.jpg').waitFor();
  assert.deepEqual(images(), ['000m03s.jpg', 'affiche-gare.jpg', 'brume.jpg', 'image.jpg', 'quai.jpg']);
  assert.deepEqual(erreurs, []);
});

test('page dans le navigateur : lier un tableau Pinterest à une fiche, prendre ses nouvelles épingles', { skip: UNIX.skip || !playwright }, async (t) => {
  const b = { ...banc(), outils: { galleryDl: FAUX_GALLERY } };
  const nom = video(b);
  const web = await site(t);
  process.env.FAUX_EPINGLES = tableauLu(web);
  t.after(() => { delete process.env.FAUX_EPINGLES; });
  const { url } = await page(t, b);
  const navigateur = await playwright.chromium.launch();
  t.after(() => navigateur.close());
  const p = await navigateur.newPage();
  const erreurs = [];
  p.on('pageerror', (e) => erreurs.push(e.message));
  await p.goto(`${url}/#${nom}`);
  await p.getByRole('heading', { name: 'Cartes qui mentent' }).waitFor();

  // Sans tableau lié, rien à prendre ; une adresse qui n'est pas un tableau est refusée avec le geste.
  const prendre = p.getByRole('button', { name: 'Prendre les nouvelles épingles' });
  assert.equal(await prendre.isDisabled(), true);
  await p.getByLabel('Tableau Pinterest lié').fill('https://exemple.fr/ana/affiches/');
  await p.getByRole('button', { name: 'Lier le tableau' }).click();
  await p.getByText("Ce n'est pas l'adresse d'un tableau Pinterest").waitFor();
  await p.getByLabel('Tableau Pinterest lié').fill(TABLEAU);
  await p.getByRole('button', { name: 'Lier le tableau' }).click();
  await p.getByText('Tableau lié. 0 épingle prise').waitFor();

  await prendre.click();
  await p.getByText('3 nouvelles images, 0 déjà prise, 2 ignorées (pas des images)').waitFor();
  await p.getByRole('link', { name: 'Écrire le texte de page-2.jpg' }).waitFor();
  assert.deepEqual(readdirSync(join(b.depot, 'references', nom, 'images')), ['000m03s.jpg', 'gare.jpg', 'page-1.jpg', 'page-2.jpg']);
  await prendre.click();
  await p.getByText('0 nouvelle image, 3 déjà prises, 2 ignorées (pas des images)').waitFor();

  // La fiche rouverte se souvient du tableau.
  await p.reload();
  await p.getByRole('heading', { name: 'Cartes qui mentent' }).waitFor();
  assert.equal(await p.getByLabel('Tableau Pinterest lié').inputValue(), TABLEAU);
  assert.equal(await prendre.isDisabled(), false);
  assert.deepEqual(erreurs, []);
});

test("page dans le navigateur : ranger les images d'un artiste, décrire une image, chercher, regrouper, corriger le groupe", { skip: !playwright }, async (t) => {
  const b = await collection();
  image('brume 1.png', { dir: join(b.videos, '_a-trier') });
  const { url } = await page(t, { ...b, ouvrir: () => false }); // comme sur un système sans Explorateur
  const navigateur = await playwright.chromium.launch();
  t.after(() => navigateur.close());
  const p = await navigateur.newPage();
  const erreurs = [];
  p.on('pageerror', (e) => erreurs.push(e.message));
  await p.goto(url);

  // Accueil : un nom d'artiste ouvre la recherche d'images ailleurs, puis le dossier à trier devient sa collection.
  await p.getByLabel("Nom de la collection ou de l'artiste").fill('Jamie Jones');
  assert.match(await p.getByRole('link', { name: 'Google Images' }).getAttribute('href'), /^https:\/\/www\.google\.com\/search\?.*q=Jamie(\+|%20)Jones/);
  await p.getByText('1 image attend dans').waitFor();
  await p.getByRole('button', { name: 'Ouvrir le dossier à trier' }).click();
  await p.getByText(`Le dossier est ici : ${join(b.videos, '_a-trier')}`).waitFor();
  await p.getByRole('button', { name: 'Ouvrir le dépôt' }).click();
  await p.getByText(`Le dossier est ici : ${join(b.depot, 'references')}`).waitFor();
  await p.getByLabel('Elles viennent de').selectOption('web');
  await p.getByRole('button', { name: 'Ranger les images du dossier à trier' }).click();
  await p.getByRole('heading', { name: 'Bibliothèque' }).waitFor();
  await p.getByText('1 image · 0 groupe').waitFor();
  assert.deepEqual([json(b.depot, 'references/jamie-jones/reference.json').source, readdirSync(join(b.depot, 'references/jamie-jones/images'))], ['web', ['brume-1.jpg']]);
  // Une collection ouvre ses deux dossiers : les originaux sur le PC, la fiche et les images légères dans le dépôt.
  await p.getByRole('button', { name: 'Ouvrir le dossier du dépôt' }).click();
  await p.getByText(`Le dossier est ici : ${join(b.depot, 'references', 'jamie-jones')}`).waitFor();
  await p.getByRole('button', { name: 'Ouvrir le dossier du PC' }).click();
  await p.getByText(`Le dossier est ici : ${join(b.videos, 'jamie-jones')}`).waitFor();

  // Une image : son texte en quatre parties, ses catégories, ses usages, et le prompt prêt à copier.
  await p.getByRole('link', { name: 'Bibliothèque' }).click();
  await p.getByText('4 images · 0 groupe').waitFor();
  await p.getByRole('link', { name: 'Ouvrir essai/digue.jpg' }).click();
  await p.getByRole('textbox', { name: 'Sujet' }).fill('Un cycliste sur une digue');
  await p.getByRole('textbox', { name: 'Style' }).fill('Lumière dorée');
  await p.getByRole('group', { name: 'Catégorie' }).getByLabel('Style').check();
  await p.getByRole('group', { name: 'Pour quoi' }).getByLabel('Parallaxe').check();
  await p.getByLabel('Relu par moi').check();
  assert.equal(await p.locator('#prompt').innerText(), 'Un cycliste sur une digue. Lumière dorée.');
  await p.getByLabel('Format du prompt').selectOption('midjourney');
  assert.equal(await p.locator('#prompt').innerText(), 'Un cycliste sur une digue, Lumière dorée');
  await p.getByRole('button', { name: 'Enregistrer le texte' }).click();
  await p.getByText('Texte enregistré').waitFor();
  assert.deepEqual(json(b.depot, 'references/essai/textes.json')['digue.jpg'],
    { sujet: 'Un cycliste sur une digue', composition: '', style: 'Lumière dorée', art: '', categories: ['style'], pour: ['parallaxe'], lien: '', relu: true });

  // Chercher sans accent, filtrer par source, choisir deux images, les regrouper.
  await p.getByRole('link', { name: 'Bibliothèque' }).click();
  await p.getByLabel('Chercher', { exact: true }).fill('doree');
  await p.getByText('1 image · 0 groupe').waitFor();
  await p.getByLabel('Chercher', { exact: true }).fill('');
  await p.getByLabel('Source').selectOption('pinterest');
  await p.getByText('3 images · 0 groupe').waitFor();
  await p.getByRole('checkbox', { name: 'Choisir essai/digue.jpg' }).check();
  await p.getByRole('checkbox', { name: 'Choisir essai/canal.jpg' }).check();
  await p.getByLabel('Titre du groupe').fill('Contre-jour doré');
  await p.getByRole('button', { name: 'Regrouper' }).click();
  await p.getByText('Groupe « Contre-jour doré » : 2 images').waitFor();
  assert.deepEqual(json(b.depot, 'groupes/contre-jour-dore.json').images, ['essai/digue.jpg', 'essai/canal.jpg']);

  // Le groupe : son texte, sa catégorie, son usage ; puis une image en sort.
  await p.getByRole('link', { name: 'Groupes' }).click();
  await p.getByRole('heading', { name: 'Groupes' }).waitFor(); // la vue a changé : la carte cliquée est bien celle des groupes
  await p.getByRole('link', { name: /Contre-jour doré/ }).click();
  await p.getByText('2 images · 1 groupe').waitFor();
  await p.getByLabel('Texte du groupe').fill('Lumière basse, ombres longues.');
  await p.getByLabel('Catégorie du groupe').selectOption('style');
  await p.getByRole('group', { name: 'Le groupe sert pour' }).getByLabel('Parallaxe').check();
  await p.getByRole('button', { name: 'Enregistrer le groupe' }).click();
  await p.getByText('Groupe enregistré').waitFor();
  assert.deepEqual(json(b.depot, 'groupes/contre-jour-dore.json'),
    { titre: 'Contre-jour doré', categorie: 'style', pour: ['parallaxe'], texte: 'Lumière basse, ombres longues.', images: ['essai/digue.jpg', 'essai/canal.jpg'] });
  await p.getByRole('checkbox', { name: 'Choisir essai/canal.jpg' }).check();
  await p.getByRole('button', { name: 'Retirer du groupe' }).click();
  await p.getByText('1 image · 1 groupe').waitFor();
  assert.deepEqual(json(b.depot, 'groupes/contre-jour-dore.json').images, ['essai/digue.jpg']);
  assert.deepEqual(erreurs, []);
});

// ---- La planche de référence : les éléments d'une vidéo, leurs photos (Wikimedia Commons, le web), leurs crédits ----

test('planche : une collection avec ses éléments ; la refaire ajoute des éléments et retouche les mots cherchés', () => {
  const b = banc();
  const r = outil.planche('Port de Brume', ['Le phare des Sablons', { nom: 'Les barques', mots: 'barque de pêche bois' }], b);
  const elements = [{ nom: 'Le phare des Sablons', mots: 'Le phare des Sablons', images: [] }, { nom: 'Les barques', mots: 'barque de pêche bois', images: [] }];
  assert.deepEqual(r, { nom: 'port-de-brume', titre: 'Port de Brume', elements });
  assert.deepEqual(json(b.depot, 'references/port-de-brume/reference.json'), { plateforme: 'images', titre: 'Port de Brume', auteur: '', source: 'web', ajoute_le: AUJOURDHUI, pourquoi: '', elements });
  assert.ok(existsSync(join(b.videos, 'port-de-brume/originaux'))); // « Ouvrir le dossier » marche dès la création

  // La refaire : un élément connu (aux accents et aux majuscules près) change de mots, un nouveau s'ajoute, rien n'est perdu.
  const r2 = outil.planche('port de brume', [{ nom: 'le phare des sablons', mots: ' phare Sablons jetée ' }, 'Le pont tournant'], b);
  assert.deepEqual(r2.elements, [{ nom: 'Le phare des Sablons', mots: 'phare Sablons jetée', images: [] }, elements[1], { nom: 'Le pont tournant', mots: 'Le pont tournant', images: [] }]);
  assert.equal(r2.titre, 'Port de Brume');
});

test("planche : un titre vide, un élément sans nom ou le nom d'une vidéo sont refusés ; un élément retiré laisse ses images dans la planche", async () => {
  const b = banc();
  assert.throws(() => outil.planche(' ', [], b), /titre/);
  assert.throws(() => outil.planche('Port de Brume', ['  '], b), /nom/);
  assert.ok(!existsSync(join(b.depot, 'references/port-de-brume')));
  assert.throws(() => outil.planche(video(b), ['Le phare'], b), /vidéo/);
  assert.equal(json(b.depot, 'references/cartes-qui-mentent/reference.json').elements, undefined);

  outil.planche('Port de Brume', ['Le phare', 'Les barques'], b);
  await outil.importer([image('jetee.png')], { ...b, nom: 'Port de Brume', element: 'Le phare' });
  const r = outil.planche('Port de Brume', [], { ...b, retirer: ['le phare'] });
  assert.deepEqual(r.elements, [{ nom: 'Les barques', mots: 'Les barques', images: [] }]);
  assert.deepEqual(readdirSync(join(b.depot, 'references/port-de-brume/images')), ['jetee.jpg']);
  assert.throws(() => outil.planche('Port de Brume', [], { ...b, retirer: ['absent'] }), /Élément inconnu : absent/);
});

test("importer et ranger : une image entre dans un élément de la planche, passe dans un autre, le quitte quand elle est retirée", async () => {
  const b = banc();
  outil.planche('Port de Brume', ['Le phare', 'Les barques'], b);
  const r = await outil.importer([image('jetee.png'), image('coque.png')], { ...b, nom: 'Port de Brume', element: 'le phare' });
  assert.deepEqual(r.images, ['coque.jpg', 'jetee.jpg']);
  const elements = () => json(b.depot, 'references/port-de-brume/reference.json').elements.map((e) => [e.nom, e.images]);
  assert.deepEqual(elements(), [['Le phare', ['coque.jpg', 'jetee.jpg']], ['Les barques', []]]);

  assert.deepEqual(outil.ranger('port-de-brume', 'Les barques', ['coque.jpg'], b), { nom: 'Les barques', mots: 'Les barques', images: ['coque.jpg'] });
  assert.deepEqual(elements(), [['Le phare', ['jetee.jpg']], ['Les barques', ['coque.jpg']]]);

  // Un élément inconnu est refusé avant d'importer ; une image absente ou tordue, une collection qui n'est pas une planche aussi.
  await assert.rejects(outil.importer([image('x.png')], { ...b, nom: 'Port de Brume', element: 'La halle' }), /Élément inconnu : La halle/);
  assert.deepEqual(readdirSync(join(b.depot, 'references/port-de-brume/images')), ['coque.jpg', 'jetee.jpg']);
  assert.throws(() => outil.ranger('port-de-brume', 'Le phare', ['absente.jpg'], b), /Image inconnue/);
  assert.throws(() => outil.ranger('port-de-brume', 'Le phare', ['../reference.json'], b), /Image inconnue/);
  await collection(b);
  assert.throws(() => outil.ranger('essai', 'Le phare', ['digue.jpg'], b), /n'est pas une planche/);

  outil.retirer('port-de-brume/jetee.jpg', b);
  assert.deepEqual(elements(), [['Le phare', []], ['Les barques', ['coque.jpg']]]);
});

/** Un faux Wikimedia Commons : la recherche, les fiches par numéro, les images réduites. Il note ce qu'on lui demande. */
async function commons(t) {
  const png = readFileSync(image('source.png'));
  const FICHES = [ // rendues dans le désordre, comme Commons : c'est « index » qui donne le rang
    { pageid: 13, title: 'File:Carte postale de 1910.tif', mime: 'image/tiff', width: 1500, height: 960, meta: { LicenseShortName: { value: 'Public domain' } } },
    { pageid: 14, title: 'File:Plan du phare.pdf', mime: 'application/pdf', width: 1240, height: 1754, meta: {} },
    { pageid: 11, title: 'File:Le phare vu de la jetée.jpg', mime: 'image/jpeg', width: 4000, height: 3000,
      meta: { Artist: { value: '<a href="//commons.wikimedia.org/wiki/User:Tessier" title="User:Tessier">M. Tessier</a>' }, LicenseShortName: { value: 'CC BY-SA 4.0' } } },
    { pageid: 12, title: 'File:Phare, côté port.png', mime: 'image/png', width: 2400, height: 1600, meta: { Artist: { value: 'P.&nbsp;Varenne\n' }, LicenseShortName: { value: 'CC BY-SA 3.0' } } },
  ];
  const RANG = [11, 12, 13, 14];
  const demandes = [];
  const s = createServer((req, res) => {
    const u = new URL(req.url, 'http://x'), q = u.searchParams, base = `http://${req.headers.host}`;
    demandes.push({ chemin: u.pathname, q: Object.fromEntries(q), agent: req.headers['user-agent'] ?? '' });
    if (u.pathname.startsWith('/reduites/')) return void res.writeHead(200, { 'content-type': 'image/png' }).end(png);
    if (u.pathname !== '/w/api.php' || q.get('gsrsearch') === 'panne') return void res.writeHead(503).end('trop de demandes');
    const voulues = q.get('pageids') ? q.get('pageids').split('|').map(Number) : q.get('gsrsearch') === 'rien' ? [] : RANG;
    const pages = FICHES.filter((f) => voulues.includes(f.pageid)).map((f) => ({
      pageid: f.pageid, ns: 6, title: f.title, ...(q.get('generator') && { index: RANG.indexOf(f.pageid) + 1 }),
      imageinfo: [{ width: f.width, height: f.height, mime: f.mime, url: `${base}/originaux/${encodeURIComponent(f.title.slice(5))}`,
        thumburl: `${base}/reduites/${q.get('iiurlwidth')}px-${encodeURIComponent(f.title.slice(5))}.png`,
        descriptionurl: `https://commons.wikimedia.org/wiki/File:${encodeURIComponent(f.title.slice(5).replaceAll(' ', '_'))}`, extmetadata: f.meta }],
    }));
    for (const id of voulues) if (!FICHES.some((f) => f.pageid === id)) pages.push({ pageid: id, missing: true });
    res.writeHead(200, { 'content-type': 'application/json' }).end(JSON.stringify({ batchcomplete: true, ...(pages.length && { query: { pages } }) }));
  });
  await new Promise((ok) => s.listen(0, '127.0.0.1', ok));
  t.after(() => { s.closeAllConnections(); s.close(); });
  const site = `http://127.0.0.1:${s.address().port}`;
  return { api: `${site}/w/api.php`, demandes, reduite: (largeur, fichier) => `${site}/reduites/${largeur}px-${encodeURIComponent(fichier)}.png` };
}
const PAGE_COMMONS = (fichier) => `https://commons.wikimedia.org/wiki/File:${encodeURIComponent(fichier)}`;

test("chercherCommons : la recherche d'un élément rend des photos (auteur, licence, taille) dans l'ordre de Commons ; ce qui n'est pas une image est écarté", async (t) => {
  const c = await commons(t), b = { ...banc(), outils: { commons: c.api } };
  outil.planche('Port de Brume', [{ nom: 'Le phare', mots: 'phare des Sablons' }], b);
  const r = await outil.chercherCommons('port-de-brume', 'le phare', b);
  assert.deepEqual(r, { nom: 'port-de-brume', element: 'Le phare', mots: 'phare des Sablons', photos: [
    { id: 11, titre: 'Le phare vu de la jetée', auteur: 'M. Tessier', licence: 'CC BY-SA 4.0', largeur: 4000, hauteur: 3000, vignette: c.reduite(330, 'Le phare vu de la jetée.jpg'), page: PAGE_COMMONS('Le_phare_vu_de_la_jetée.jpg'), deja: false },
    { id: 12, titre: 'Phare, côté port', auteur: 'P. Varenne', licence: 'CC BY-SA 3.0', largeur: 2400, hauteur: 1600, vignette: c.reduite(330, 'Phare, côté port.png'), page: PAGE_COMMONS('Phare,_côté_port.png'), deja: false },
    { id: 13, titre: 'Carte postale de 1910', auteur: 'auteur inconnu', licence: 'Public domain', largeur: 1500, hauteur: 960, vignette: c.reduite(330, 'Carte postale de 1910.tif'), page: PAGE_COMMONS('Carte_postale_de_1910.tif'), deja: false },
  ] });

  // La demande faite à Commons : les fichiers (espace 6), les mots de l'élément, une petite image pour la grille.
  const { q, agent } = c.demandes[0];
  assert.deepEqual([q.action, q.generator, q.gsrsearch, q.gsrnamespace, q.prop, q.iiurlwidth], ['query', 'search', 'phare des Sablons', '6', 'imageinfo', '330']);
  assert.match(agent, /^references-style\/[\d.]+ \(/); // l'outil se nomme, comme Wikimedia le demande aux outils
  assert.doesNotMatch(agent, /@|https?:|Mozilla/); // sans adresse d'une personne, et sans se faire passer pour un navigateur

  // D'autres mots le temps d'une recherche ; rien trouvé ; Commons en panne ; un élément inconnu.
  assert.equal((await outil.chercherCommons('port-de-brume', 'Le phare', { ...b, mots: ' lanterne ' })).mots, 'lanterne');
  assert.equal(c.demandes.at(-1).q.gsrsearch, 'lanterne');
  assert.deepEqual((await outil.chercherCommons('port-de-brume', 'Le phare', { ...b, mots: 'rien' })).photos, []);
  await assert.rejects(outil.chercherCommons('port-de-brume', 'Le phare', { ...b, mots: 'panne' }), (e) => /Wikimedia Commons ne répond pas/.test(e.message) && /Réessaie/.test(e.geste));
  await assert.rejects(outil.chercherCommons('port-de-brume', 'La halle', b), /Élément inconnu : La halle/);
});

test("prendreCommons : les photos cochées entrent dans l'élément, avec auteur, licence et page d'origine ; une photo déjà là n'est pas reprise", async (t) => {
  const c = await commons(t), b = { ...banc(), outils: { commons: c.api } };
  outil.planche('Port de Brume', ['Le phare', 'Les barques'], b);
  const r = await outil.prendreCommons('port-de-brume', 'le phare', [11, '13', 14, 99, 'x; rm'], b);
  assert.deepEqual(r, { nom: 'port-de-brume', element: 'Le phare', images: ['le-phare-vu-de-la-jetee.jpg', 'carte-postale-de-1910.jpg'], deja: 0, refusees: [
    { photo: 'Plan du phare', raison: "ce n'est pas une image" },
    { photo: '99', raison: 'introuvable sur Commons' },
    { photo: 'x; rm', raison: "ce n'est pas un numéro de Commons" },
  ] });
  assert.deepEqual(json(b.depot, 'references/port-de-brume/textes.json')['le-phare-vu-de-la-jetee.jpg'],
    { sujet: 'Le phare vu de la jetée', composition: '', style: '', art: '', categories: [], pour: [], lien: PAGE_COMMONS('Le_phare_vu_de_la_jetée.jpg'), relu: false, auteur: 'M. Tessier', licence: 'CC BY-SA 4.0' });
  assert.deepEqual(json(b.depot, 'references/port-de-brume/reference.json').elements[0].images, ['le-phare-vu-de-la-jetee.jpg', 'carte-postale-de-1910.jpg']);

  // C'est l'image réduite à 1920 qui est téléchargée (un TIFF ou un original de 40 Mo ne passeraient pas), par l'outil qui se nomme.
  assert.equal(c.demandes[0].q.pageids, '11|13|14|99');
  assert.deepEqual(c.demandes.filter((d) => d.chemin.startsWith('/reduites/')).map((d) => decodeURIComponent(d.chemin)),
    ['/reduites/1920px-Le phare vu de la jetée.jpg.png', '/reduites/1920px-Carte postale de 1910.tif.png']);
  assert.ok(c.demandes.every((d) => d.agent.startsWith('references-style/')));
  assert.deepEqual(readdirSync(join(b.videos, 'port-de-brume/originaux')).sort(), ['carte-postale-de-1910.png', 'le-phare-vu-de-la-jetee.png']);

  // Ce qui est déjà dans la planche (même page d'origine) n'est pas repris, même pour un autre élément ; la recherche le dit.
  const r2 = await outil.prendreCommons('port-de-brume', 'Les barques', [11, 12], b);
  assert.deepEqual(r2, { nom: 'port-de-brume', element: 'Les barques', images: ['phare-cote-port.jpg'], deja: 1, refusees: [] });
  assert.deepEqual((await outil.chercherCommons('port-de-brume', 'Le phare', b)).photos.map((p) => p.deja), [true, true, true]);

  // Rien de coché, plus de vingt photos, un élément inconnu : refusé, sans rien demander à Commons.
  const avant = c.demandes.length;
  await assert.rejects(outil.prendreCommons('port-de-brume', 'Le phare', [], b), /Aucune photo/);
  await assert.rejects(outil.prendreCommons('port-de-brume', 'Le phare', Array.from({ length: 21 }, (_, i) => i + 1), b), /20 photos au plus/);
  await assert.rejects(outil.prendreCommons('port-de-brume', 'La halle', [11], b), /Élément inconnu/);
  assert.equal(c.demandes.length, avant);
});

test('credits : une ligne par photo de Commons (titre, auteur, licence, page) ; une image du web reste un modèle, sans crédit', async (t) => {
  const c = await commons(t), web = await site(t), b = { ...banc(), outils: { commons: c.api } };
  outil.planche('Port de Brume', ['Le phare', 'Les barques'], b);
  assert.deepEqual(outil.credits('port-de-brume', b), { photos: 0, texte: '' });
  await outil.prendreCommons('port-de-brume', 'Les barques', [12], b);
  await outil.prendreCommons('port-de-brume', 'Le phare', [13, 11], b);
  await outil.importer([`${web}/images/quai.png`], { ...b, nom: 'Port de Brume', element: 'Le phare' });
  assert.deepEqual(outil.credits('port-de-brume', b), { photos: 3, texte: [
    'Photos : Wikimedia Commons',
    `« Carte postale de 1910 », auteur inconnu, Public domain, ${PAGE_COMMONS('Carte_postale_de_1910.tif')}`,
    `« Le phare vu de la jetée », M. Tessier, CC BY-SA 4.0, ${PAGE_COMMONS('Le_phare_vu_de_la_jetée.jpg')}`,
    `« Phare, côté port », P. Varenne, CC BY-SA 3.0, ${PAGE_COMMONS('Phare,_côté_port.png')}`,
  ].join('\n') });
  await collection(b);
  assert.throws(() => outil.credits('essai', b), /n'est pas une planche/);
});

test("navigateur : sous Windows, une adresse s'ouvre dans le navigateur habituel, sans passer par un shell", () => {
  const adresse = 'https://www.google.com/search?udm=2&q=phare%20des%20Sablons';
  assert.deepEqual(outil.navigateur(adresse, 'win32'), ['rundll32', ['url.dll,FileProtocolHandler', adresse]]);
  assert.equal(outil.navigateur(adresse, 'linux'), null);
});

test('commandes « planche », « commons », « credits » : une planche se crée, se cherche et se remplit en quelques lignes', async (t) => {
  const c = await commons(t), b = banc();
  const env = { ...process.env, REFERENCES_DEPOT: b.depot, REFERENCES_VIDEOS: b.videos, COMMONS: c.api };
  // Le faux Commons vit dans ce processus : la commande ne peut pas être attendue en bloquant (spawnSync).
  const lancee = (...args) => new Promise((ok) => {
    const p = spawn('node', [OUTIL, ...args], { env });
    let stdout = '', stderr = '';
    p.stdout.on('data', (d) => { stdout += d; });
    p.stderr.on('data', (d) => { stderr += d; });
    p.on('close', (status) => ok({ status, stdout, stderr }));
  });
  let r = await lancee('planche', 'Port de Brume', 'Le phare=phare des Sablons', 'Les barques');
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, 'port-de-brume : 2 éléments (Le phare, Les barques)\n');
  assert.deepEqual(json(b.depot, 'references/port-de-brume/reference.json').elements.map((e) => e.mots), ['phare des Sablons', 'Les barques']);

  r = await lancee('commons', 'port-de-brume', 'Le phare');
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, '11\tLe phare vu de la jetée\tM. Tessier\tCC BY-SA 4.0\t4000x3000\n12\tPhare, côté port\tP. Varenne\tCC BY-SA 3.0\t2400x1600\n13\tCarte postale de 1910\tauteur inconnu\tPublic domain\t1500x960\n');
  r = await lancee('commons', 'port-de-brume', 'Le phare', 'lanterne', 'rouge');
  assert.equal(c.demandes.at(-1).q.gsrsearch, 'lanterne rouge');

  r = await lancee('commons', 'port-de-brume', 'Le phare', '--prendre', '11,14');
  assert.equal(r.status, 0, r.stderr);
  assert.equal(r.stdout, "port-de-brume, Le phare : 1 photo ajoutée (le-phare-vu-de-la-jetee.jpg)\nrefusée : Plan du phare (ce n'est pas une image)\n");
  r = await lancee('commons', 'port-de-brume', 'Le phare');
  assert.match(r.stdout, /^11\t.*\t4000x3000\tdéjà dans la planche\n12\t/);

  r = await lancee('importer', image('coque.png'), '--nom', 'Port de Brume', '--element', 'Les barques');
  assert.equal(r.status, 0, r.stderr);
  assert.deepEqual(json(b.depot, 'references/port-de-brume/reference.json').elements[1].images, ['coque.jpg']);

  r = await lancee('credits', 'port-de-brume');
  assert.equal(r.stdout, `Photos : Wikimedia Commons\n« Le phare vu de la jetée », M. Tessier, CC BY-SA 4.0, ${PAGE_COMMONS('Le_phare_vu_de_la_jetée.jpg')}\n`);
  r = await lancee('planche', 'Port de Brume', '--retirer', 'Les barques');
  assert.equal(r.stdout, 'port-de-brume : 1 élément (Le phare)\n');

  r = await lancee('commons', 'port-de-brume', 'La halle');
  assert.equal(r.status, 1);
  assert.match(r.stderr, /Élément inconnu : La halle/);
  const aide = (await lancee()).stdout;
  for (const mot of ['planche', 'commons', '--prendre', 'credits', '--element']) assert.ok(aide.includes(mot), mot);
});

test('page : une planche se crée, reçoit des éléments, cherche sur Commons, prend les photos cochées, ouvre les recherches Google Images', async (t) => {
  const c = await commons(t), web = await site(t), b = { ...banc(), outils: { commons: c.api } };
  const ouvertes = [];
  let reussit = true;
  const { appel } = await page(t, { ...b, naviguer: (adresse) => { ouvertes.push(adresse); return reussit; } });

  let r = await appel('POST', '/api/planches', { titre: 'Port de Brume', elements: ['Le phare'] });
  assert.deepEqual(r, { statut: 200, corps: { nom: 'port-de-brume', titre: 'Port de Brume', elements: [{ nom: 'Le phare', mots: 'Le phare', images: [] }] } });
  assert.equal((await appel('POST', '/api/planches', { titre: '' })).statut, 400);
  r = await appel('POST', '/api/references/port-de-brume/elements', { nom: 'Les barques', mots: 'barque de pêche' });
  assert.deepEqual(r.corps.elements.map((e) => e.mots), ['Le phare', 'barque de pêche']);
  assert.equal((await appel('POST', '/api/references/absente/elements', { nom: 'x' })).statut, 404);
  assert.ok(!existsSync(join(b.depot, 'references/absente'))); // cette route ne crée pas de planche

  // La grille : c'est la page locale qui interroge Commons ; d'autres mots le temps d'une recherche.
  r = await appel('GET', '/api/references/port-de-brume/commons?element=le-phare');
  assert.deepEqual([r.statut, r.corps.mots, r.corps.photos.map((p) => p.id)], [200, 'Le phare', [11, 12, 13]]);
  await appel('GET', `/api/references/port-de-brume/commons?element=le-phare&mots=${encodeURIComponent('phare jetée')}`);
  assert.equal(c.demandes.at(-1).q.gsrsearch, 'phare jetée');
  assert.equal((await appel('GET', '/api/references/port-de-brume/commons?element=la-halle')).statut, 404);

  // Les photos cochées : seuls leurs numéros viennent du navigateur ; l'adresse, l'auteur et la licence viennent de Commons.
  r = await appel('POST', '/api/references/port-de-brume/commons', { element: 'le-phare', ids: [11, 'https://exemple.test/x.png'] });
  assert.deepEqual(r, { statut: 200, corps: { nom: 'port-de-brume', element: 'Le phare', images: ['le-phare-vu-de-la-jetee.jpg'], deja: 0,
    refusees: [{ photo: 'https://exemple.test/x.png', raison: "ce n'est pas un numéro de Commons" }] } });
  assert.equal((await appel('POST', '/api/references/port-de-brume/commons', { element: 'le-phare', ids: 'tout' })).statut, 400);

  // Une image glissée ou collée va dans l'élément en cours ; un élément inconnu est refusé avant de la prendre.
  r = await appel('POST', '/api/references/port-de-brume/photos', { url: `${web}/images/coque.png`, element: 'les-barques' });
  assert.deepEqual(r.corps.images, ['coque.jpg']);
  assert.equal((await appel('POST', '/api/references/port-de-brume/photos', { url: `${web}/images/x.png`, element: 'la-halle' })).statut, 404);

  // La fiche de la planche : ses éléments avec leur recherche Google Images, et d'où vient chaque photo.
  const google = ['https://www.google.com/search?udm=2&q=Le%20phare', 'https://www.google.com/search?udm=2&q=barque%20de%20p%C3%AAche'];
  r = await appel('GET', '/api/references/port-de-brume');
  assert.deepEqual(r.corps.elements, [
    { nom: 'Le phare', mots: 'Le phare', images: ['le-phare-vu-de-la-jetee.jpg'], cle: 'le-phare', google: google[0] },
    { nom: 'Les barques', mots: 'barque de pêche', images: ['coque.jpg'], cle: 'les-barques', google: google[1] },
  ]);
  assert.deepEqual(r.corps.provenances, {
    'le-phare-vu-de-la-jetee.jpg': { lien: PAGE_COMMONS('Le_phare_vu_de_la_jetée.jpg'), auteur: 'M. Tessier', licence: 'CC BY-SA 4.0' },
    'coque.jpg': { lien: `${web}/images/coque.png` },
  });

  // « Ouvrir toutes les recherches » : une recherche par élément, dont l'adresse se déduit des mots enregistrés, jamais du navigateur.
  r = await appel('POST', '/api/references/port-de-brume/recherches', { adresse: 'https://exemple.test/piege' });
  assert.deepEqual(r, { statut: 200, corps: { ouvert: true, adresses: google } });
  assert.deepEqual(ouvertes, google);
  reussit = false; // ailleurs que sous Windows : la page reçoit quand même les adresses
  assert.deepEqual((await appel('POST', '/api/references/port-de-brume/recherches')).corps, { ouvert: false, adresses: google });

  r = await appel('GET', '/api/references/port-de-brume/credits');
  assert.deepEqual(r.corps, { photos: 1, texte: `Photos : Wikimedia Commons\n« Le phare vu de la jetée », M. Tessier, CC BY-SA 4.0, ${PAGE_COMMONS('Le_phare_vu_de_la_jetée.jpg')}` });
  r = await appel('POST', '/api/references/port-de-brume/elements', { retirer: 'le-phare' });
  assert.deepEqual(r.corps.elements.map((e) => e.nom), ['Les barques']);
  await collection(b);
  for (const chemin of ['commons?element=x', 'credits']) assert.equal((await appel('GET', `/api/references/essai/${chemin}`)).statut, 400, chemin);
});

test('page dans le navigateur : créer une planche, chercher un élément sur Commons, cocher, glisser une image, copier les crédits', { skip: !playwright }, async (t) => {
  const c = await commons(t), web = await site(t), b = { ...banc(), outils: { commons: c.api } };
  const ouvertes = [];
  const { url } = await page(t, { ...b, ouvrir: () => true, naviguer: (adresse) => { ouvertes.push(adresse); return true; } });
  const navigateur = await playwright.chromium.launch();
  t.after(() => navigateur.close());
  const p = await navigateur.newPage();
  const erreurs = [];
  p.on('pageerror', (e) => erreurs.push(e.message));
  await p.goto(url);
  await p.getByRole('link', { name: 'Planches', exact: true }).click();
  await p.getByLabel('Nom de la planche').fill('Port de Brume');
  await p.getByRole('button', { name: 'Créer la planche' }).click();
  await p.getByRole('heading', { name: 'Port de Brume' }).waitFor();
  assert.equal(new URL(p.url()).hash, '#/planche/port-de-brume');

  // Deux éléments ; le premier est l'élément en cours.
  for (const nom of ['Le phare', 'Les barques']) {
    await p.getByLabel('Nouvel élément').fill(nom);
    await p.getByRole('button', { name: "Ajouter l'élément" }).click();
    await p.getByRole('heading', { name: nom }).waitFor();
  }
  await p.getByText('va dans : Le phare').waitFor();

  // Les mots cherchés d'un élément se retouchent ; « Chercher sur Commons » ouvre la grille, on coche, on ajoute.
  await p.getByLabel('Mots cherchés pour Le phare').fill('phare des Sablons');
  await p.getByLabel('Mots cherchés pour Le phare').blur();
  await p.getByText('Mots enregistrés pour Le phare').waitFor();
  await p.getByRole('button', { name: 'Chercher sur Commons : Le phare' }).click();
  const grille = p.getByRole('dialog', { name: 'Chercher sur Wikimedia Commons' });
  await grille.getByText('0 photo cochée · 3 photos trouvées').waitFor();
  assert.equal(c.demandes.findLast((d) => d.chemin === '/w/api.php').q.gsrsearch, 'phare des Sablons');
  assert.equal(await grille.getByRole('button', { name: 'Ajouter 0 photo' }).isDisabled(), true);
  await grille.getByLabel('Le phare vu de la jetée').check();
  await grille.getByLabel('Carte postale de 1910').check();
  await grille.getByRole('button', { name: 'Ajouter 2 photos' }).click();
  await p.getByText('2 photos ajoutées à Le phare').waitFor();
  await p.getByRole('link', { name: 'Écrire le texte de le-phare-vu-de-la-jetee.jpg' }).waitFor();
  await p.getByText('Commons · M. Tessier, CC BY-SA 4.0').waitFor();

  // Rouverte, la grille dit ce qui est déjà dans la planche et ne le laisse pas recocher.
  await p.getByRole('button', { name: 'Chercher sur Commons : Le phare' }).click();
  await grille.getByText('2 sont déjà dans la planche').waitFor();
  assert.equal(await grille.getByLabel('Le phare vu de la jetée').isDisabled(), true);
  await grille.getByRole('button', { name: 'Annuler' }).click();

  // Une image glissée depuis une page web (Google Images) va dans l'élément en cours : ici « Les barques ».
  await p.getByRole('button', { name: 'Mettre en cours : Les barques' }).click();
  await p.getByText('va dans : Les barques').waitFor();
  await p.evaluate((adresse) => {
    const glisse = new DataTransfer();
    glisse.setData('text/html', `<meta charset="utf-8"><img src="${adresse}" alt="">`);
    const lache = new DragEvent('drop', { dataTransfer: glisse, bubbles: true, cancelable: true });
    document.body.dispatchEvent(lache);
    if (!lache.defaultPrevented) throw new Error('la page laisserait le navigateur ouvrir l\'image');
  }, `${web}/images/coque.png`);
  await p.getByRole('link', { name: 'Écrire le texte de coque.jpg' }).waitFor();
  await p.getByText('Web · modèle seulement').waitFor();
  assert.deepEqual(json(b.depot, 'references/port-de-brume/reference.json').elements.map((e) => e.images), [['le-phare-vu-de-la-jetee.jpg', 'carte-postale-de-1910.jpg'], ['coque.jpg']]);

  // Les recherches Google Images : un lien par élément, et un bouton qui les ouvre toutes dans le navigateur habituel.
  const google = ['https://www.google.com/search?udm=2&q=phare%20des%20Sablons', 'https://www.google.com/search?udm=2&q=Les%20barques'];
  assert.equal(await p.getByRole('link', { name: 'Ouvrir Google Images : Le phare' }).getAttribute('href'), google[0]);
  await p.getByRole('button', { name: 'Ouvrir toutes les recherches Google Images' }).click();
  await p.getByText('2 recherches ouvertes dans ton navigateur').waitFor();
  assert.deepEqual(ouvertes, google);

  // Les crédits : le texte à mettre sous la vidéo.
  await p.getByRole('button', { name: 'Copier les crédits' }).click();
  await p.getByText('« Le phare vu de la jetée », M. Tessier, CC BY-SA 4.0').waitFor();

  // Une photo se retire ; un élément se retire, ses photos restent dans la planche, « sans élément ».
  await p.getByRole('button', { name: 'Retirer coque.jpg' }).click();
  await p.getByText('Photo retirée : coque.jpg').waitFor();
  p.once('dialog', (d) => d.accept());
  await p.getByRole('button', { name: "Retirer l'élément Le phare" }).click();
  await p.getByRole('heading', { name: 'Sans élément' }).waitFor();
  await p.getByText('va dans : Les barques').waitFor();

  // La planche est rangée dans la rubrique « Planches », et s'y rouvre.
  await p.getByRole('link', { name: 'Planches', exact: true }).click();
  await p.getByRole('link', { name: /Port de Brume/ }).click();
  await p.getByRole('heading', { name: 'Les barques' }).waitFor();
  assert.deepEqual(erreurs, []);
});
