// Le garde-fou du dépôt : chaque cas monte un petit dépôt Git jetable et y lance verifier.mjs.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const VERIFIER = fileURLToPath(new URL('../verifier.mjs', import.meta.url));

function depot(fichiers) {
  const d = mkdtempSync(join(tmpdir(), 'refs-'));
  execFileSync('git', ['init', '-q'], { cwd: d });
  for (const [chemin, contenu] of Object.entries(fichiers)) {
    mkdirSync(dirname(join(d, chemin)), { recursive: true });
    writeFileSync(join(d, chemin), contenu);
  }
  execFileSync('git', ['add', '-A', '-f'], { cwd: d });
  return spawnSync('node', [VERIFIER], { cwd: d, encoding: 'utf8' });
}
const fiche = JSON.stringify({ url: 'https://www.youtube.com/watch?v=abc', plateforme: 'youtube' });

test('une référence légère et complète passe', () => {
  const r = depot({ 'references/demo/reference.json': fiche, 'references/demo/images/01.jpg': 'x' });
  assert.equal(r.status, 0, r.stderr);
});

test('une vidéo est refusée, même petite', () => {
  const r = depot({ 'references/demo/reference.json': fiche, 'references/demo/video.mkv': 'x' });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /video\.mkv.*vidéo/);
});

test('un fichier de plus de 2 Mo est refusé', () => {
  const r = depot({ 'references/demo/reference.json': fiche, 'references/demo/images/gros.jpg': Buffer.alloc(2 * 1024 * 1024 + 1) });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /gros\.jpg.*2 Mo/);
});

test('une référence sans fiche ou sans lien est refusée', () => {
  assert.match(depot({ 'references/demo/style.md': 'x' }).stderr, /demo.*reference\.json/);
  assert.match(depot({ 'references/demo/reference.json': '{"plateforme":"youtube"}' }).stderr, /demo.*url/);
});

test("une collection d'images n'a pas de lien, un groupe n'est pas une référence : ils passent", () => {
  const r = depot({ 'references/jamie-jones/reference.json': JSON.stringify({ plateforme: 'images', titre: 'Jamie Jones' }), 'references/jamie-jones/images/halo.jpg': 'x', 'groupes/brume.json': '{}' });
  assert.equal(r.status, 0, r.stderr);
});

test("le code de la page (TypeScript, .ts) n'est pas une vidéo ; un .ts ailleurs reste refusé", () => {
  const page = depot({ 'web/src/app/accueil.ts': 'export const accueil = 1;', 'web/e2e/banc.ts': 'export {};', 'web/playwright.config.ts': 'export default {};' });
  assert.equal(page.status, 0, page.stderr);

  const video = depot({ 'references/demo/reference.json': fiche, 'references/demo/extrait.ts': 'x' });
  assert.equal(video.status, 1);
  assert.match(video.stderr, /extrait\.ts.*vidéo/);
});
