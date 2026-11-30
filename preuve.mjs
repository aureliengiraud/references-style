// C260, la preuve : sur une copie de la bibliothèque, l'ancien outil (Node) et la nouvelle commande (Rust) répondent la même
// chose aux commandes qui lisent. Rien n'est écrit : les deux travaillent sur la copie, et la preuve vérifie qu'aucun fichier
// n'a été ajouté, retiré ou changé, ni dans la copie ni dans le dossier des vidéos. Elle s'éteindra avec l'ancien outil.
//   node preuve.mjs [--programme <chemin de reference ou reference.exe>]
import { spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const ICI = fileURLToPath(new URL('.', import.meta.url));
const DEPOT = process.env.REFERENCES_DEPOT ?? ICI;
const VIDEOS = process.env.REFERENCES_VIDEOS ?? join(homedir(), 'Parallaxes', 'references');
const EXE = process.platform === 'win32' ? 'reference.exe' : 'reference';
// Le chemin est rendu complet : les deux outils sont lancés depuis la copie, un chemin relatif n'y mènerait nulle part.
const programme = resolve(parseArgs({ options: { programme: { type: 'string' } } }).values.programme
  ?? [join(ICI, EXE), join(ICI, 'target', 'release', EXE)].find((p) => existsSync(p)) ?? join(ICI, 'target', 'release', EXE));
if (!existsSync(programme)) {
  console.error(`Le programme Rust est introuvable : ${programme}\nFabrique-le (cargo build --release -p commande), ou donne son chemin : node preuve.mjs --programme <chemin>.`);
  process.exit(1);
}

/** Tous les fichiers d'un dossier : leur chemin, leur taille et leur date. */
function empreinte(dossier) {
  const vus = new Map();
  (function voir(d) {
    for (const f of existsSync(d) ? readdirSync(d, { withFileTypes: true }) : []) {
      const chemin = join(d, f.name);
      if (f.isDirectory()) voir(chemin);
      else { const { size, mtimeMs } = statSync(chemin); vus.set(relative(dossier, chemin).replaceAll('\\', '/'), `${size} ${mtimeMs}`); }
    }
  })(dossier);
  return vus;
}

// La copie : ce que les outils lisent dans le dépôt. Les vidéos, trop lourdes, restent où elles sont : ces commandes ne font que lire.
// La nouvelle commande note chaque appel dans un journal, et publie pour le lanceur de la suite dans un dossier commun :
// ceux de la preuve vont à côté de la copie, pas dans les vrais.
const provisoire = mkdtempSync(join(tmpdir(), 'preuve-'));
const copie = join(provisoire, 'copie');
const env = { ...process.env, REFERENCES_DEPOT: copie, REFERENCES_VIDEOS: VIDEOS, REFERENCES_JOURNAL: join(provisoire, 'journal'), SUITE_DOSSIER: join(provisoire, 'suite') };
const essai = spawnSync(programme, ['schema'], { env, encoding: 'utf8' });
if (essai.error) {
  rmSync(provisoire, { recursive: true, force: true });
  console.error(`Le programme Rust ne se lance pas : ${programme}\n${essai.error.message}`);
  process.exit(1);
}
let differences = 0;
try {
  mkdirSync(copie);
  for (const quoi of ['references', 'groupes']) if (existsSync(join(DEPOT, quoi))) cpSync(join(DEPOT, quoi), join(copie, quoi), { recursive: true });
  const avant = [empreinte(copie), empreinte(VIDEOS)];

  const lancer = (commande, args) => {
    const r = spawnSync(commande, args, { env, cwd: copie, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 });
    return { texte: (r.stdout ?? '').replaceAll('\r\n', '\n'), erreur: (r.stderr ?? '').replaceAll('\r\n', '\n'), fin: r.status };
  };
  const ancien = (...args) => lancer(process.execPath, [join(ICI, 'outil', 'reference.mjs'), ...args]);
  // La commande Rust répond en anglais ; l'outil Node ne parle que français : la preuve compare les phrases françaises.
  const nouveau = (...args) => lancer(programme, [...args, '--fr']);
  const lignes = (texte) => texte.split('\n').filter(Boolean);
  const pluriel = (n, mot) => `${n} ${mot}${n > 1 ? 's' : ''}`;

  /** Compare ce que disent les deux outils. Rend la réponse de l'ancien si elles sont pareilles, rien sinon (et la différence est dite). */
  const comparer = (nom, pourAncien, pourNouveau = pourAncien) => {
    const [a, n] = [ancien(...pourAncien), nouveau(...pourNouveau)];
    if (a.texte === n.texte && a.fin === n.fin) return a;
    differences++;
    const [la, ln] = [a.texte.split('\n'), n.texte.split('\n')];
    const i = la.findIndex((l, k) => l !== ln[k]);
    console.log(a.texte === n.texte ? `DIFFÉRENT  ${nom}\n  même texte, mais l'ancien finit par ${a.fin} et le nouveau par ${n.fin}`
      : `DIFFÉRENT  ${nom}\n  ligne ${(i < 0 ? la.length : i) + 1}\n  ancien  : ${la[i] ?? '(rien)'}\n  nouveau : ${ln[i < 0 ? la.length : i] ?? '(rien)'}`);
    return null;
  };
  /** Plusieurs comparaisons sous un même nom : « identique » n'est dit que si toutes le sont. */
  const groupe = (nom, compte, comparaisons) => { if (comparaisons.every(Boolean)) console.log(`identique  ${nom}${compte ? ` (${compte})` : ''}`); };

  const liste = comparer('liste', ['liste']);
  const noms = lignes((liste ?? ancien('liste')).texte).map((l) => l.split('\t')[0]);
  groupe('liste', pluriel(noms.length, 'ligne'), [liste]);
  const groupes = comparer('groupes', ['groupes']);
  groupe('groupes', groupes && pluriel(lignes(groupes.texte).length, 'ligne'), [groupes]);

  const recherches = [[], ...['style', 'composition', 'art-digital'].map((c) => ['--categorie', c]), ...['storyboard', 'parallaxe', 'texte-video'].map((p) => ['--pour', p]),
    ...['video', 'pinterest', 'midjourney', 'web', 'fichier'].map((s) => ['--source', s])];
  groupe('chercher', pluriel(recherches.length, 'recherche'), recherches.map((r) => comparer(['chercher', ...r].join(' '), ['chercher', ...r])));

  // Les extraits animés sont sur le PC, à côté de la vidéo : la liste d'une vidéo, puis les demandes de chaque extrait.
  const avecExtraits = noms.filter((nom) => existsSync(join(VIDEOS, nom, 'extraits')));
  let extraits = 0;
  const pareils = avecExtraits.flatMap((nom) => {
    const tous = comparer(`extraits ${nom}`, ['extraits', nom]);
    const cles = tous?.fin === 0 ? lignes(tous.texte).filter((l) => l.includes('\t')).map((l) => l.split('\t')[0]) : [];
    extraits += cles.length;
    return [tous, ...cles.map((cle) => comparer(`extraits ${nom} ${cle}`, ['extraits', nom, cle], ['extraits', nom, '--extrait', cle]))];
  });
  groupe('extraits', `${pluriel(avecExtraits.length, 'vidéo')}, ${pluriel(extraits, 'extrait')}`, pareils);

  const planches = noms.filter((nom) => { try { return Array.isArray(JSON.parse(readFileSync(join(copie, 'references', nom, 'reference.json'), 'utf8')).elements); } catch { return false; } });
  groupe('credits', pluriel(planches.length, 'planche'), planches.map((nom) => comparer(`credits ${nom}`, ['credits', nom])));
  groupe('etat', '', [comparer('etat', ['etat'])]);

  // L'ancien outil n'a pas de commande « fiche » : la nouvelle doit au moins lire chaque référence.
  const lues = noms.filter((nom) => {
    const r = nouveau('fiche', nom, '--json');
    if (r.fin !== 0) { differences++; console.log(`NON LUE    fiche ${nom} : ${lignes(r.erreur)[0] ?? ''}`); }
    return r.fin === 0;
  }).length;
  console.log(`lues       ${lues} fiche${lues > 1 ? 's' : ''} sur ${noms.length} par la nouvelle commande`);

  const apres = [empreinte(copie), empreinte(VIDEOS)];
  const ecrits = avant.flatMap((a, i) => [...new Set([...a.keys(), ...apres[i].keys()])].filter((f) => a.get(f) !== apres[i].get(f)));
  for (const f of ecrits.slice(0, 20)) console.log(`Écrit pendant la preuve : ${f}`);
  if (ecrits.length) differences++;
  else console.log("Rien n'a été écrit pendant la preuve.");
} finally {
  rmSync(provisoire, { recursive: true, force: true });
}
console.log(differences ? `Preuve non faite : ${differences} différence${differences > 1 ? 's' : ''}.` : "Preuve faite : l'ancien outil et le nouveau disent la même chose.");
process.exitCode = differences ? 1 : 0;
