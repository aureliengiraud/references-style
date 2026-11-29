// Garde-fou du dépôt : aucune vidéo, aucun fichier de plus de 2 Mo, une fiche par référence (avec son lien si c'est une vidéo).
// Lancé avant chaque commit (hooks/pre-commit) et sur GitHub. Ne regarde que ce que Git suit.
import { execFileSync } from 'node:child_process';
import { readFileSync, statSync } from 'node:fs';

// « .ts » est aussi le TypeScript de la page : dans web/, c'est du code. Une vraie vidéo y serait de toute façon trop lourde.
const VIDEO = /\.(mkv|mp4|mov|webm|avi|m4v|flv|wmv)$|^(?!web\/).*\.ts$/i;
const MAX = 2 * 1024 * 1024;
const suivis = execFileSync('git', ['ls-files', '-z'], { encoding: 'utf8' }).split('\0').filter(Boolean);
const erreurs = [];

for (const f of suivis) {
  if (VIDEO.test(f)) erreurs.push(`${f} : c'est une vidéo, elle reste sur le PC (Parallaxes\\references).`);
  else if (statSync(f, { throwIfNoEntry: false })?.size > MAX) erreurs.push(`${f} : plus de 2 Mo, trop lourd pour ce dépôt.`);
}

const references = new Set(suivis.map((f) => f.match(/^references\/([^/]+)\//)?.[1]).filter(Boolean));
for (const nom of references) {
  const fiche = `references/${nom}/reference.json`;
  if (!suivis.includes(fiche)) { erreurs.push(`${nom} : il manque reference.json.`); continue; }
  try {
    const { url, plateforme } = JSON.parse(readFileSync(fiche, 'utf8'));
    // Une collection d'images n'a pas de lien : ses images ne viennent pas d'une vidéo.
    if (plateforme !== 'images' && !/^https?:\/\//.test(url ?? '')) erreurs.push(`${nom} : reference.json n'a pas de lien (url).`);
  } catch (e) {
    erreurs.push(`${nom} : reference.json est illisible (${e.message}).`);
  }
}

if (erreurs.length) {
  console.error(erreurs.join('\n'));
  process.exit(1);
}
console.log(`${references.size} référence(s), ${suivis.length} fichier(s) : rien de lourd.`);
