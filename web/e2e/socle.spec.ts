import { rmSync } from 'node:fs';
import { join } from 'node:path';
import { ANCIENNE, expect, test } from './banc';

test("la page s'ouvre sur les références, avec ses cinq rubriques", async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());

  await expect(page).toHaveTitle('Références de style');
  await expect(page.getByRole('banner').getByRole('link', { name: 'Références de style' })).toBeVisible();
  const rubriques = page.getByRole('navigation', { name: 'Rubriques' });
  await expect(rubriques.getByRole('link')).toHaveText(['Références', 'Bibliothèque', 'Groupes', 'Planches', 'Code mode']);
  await expect(rubriques.getByRole('link', { name: 'Références' })).toHaveAttribute('aria-current', 'page');
  await expect(page.getByRole('heading', { level: 1, name: 'Références' })).toBeVisible();
});

test("les rubriques pas encore refaites mènent à l'ancienne page, et le disent", async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());

  const rubriques = page.getByRole('navigation', { name: 'Rubriques' });
  for (const [nom, adresse] of [['Bibliothèque', '#/bibliotheque'], ['Groupes', '#/groupes'], ['Planches', '#/planches']]) {
    const lien = rubriques.getByRole('link', { name: nom });
    await expect(lien).toHaveAttribute('href', ANCIENNE + adresse);
    await expect(lien).toHaveAttribute('title', "Encore sur l'ancienne page");
  }
});

test('la page ne charge rien depuis Internet', async ({ page, bibliotheque }) => {
  const adresse = await bibliotheque.ouvrir();
  const demandes: string[] = [];
  page.on('request', (demande) => demandes.push(demande.url()));

  await page.goto(adresse);
  await expect(page.getByRole('heading', { level: 1, name: 'Références' })).toBeVisible();
  await page.evaluate(() => document.fonts.ready);

  expect(demandes.length).toBeGreaterThan(2);
  expect(demandes.filter((url) => !url.startsWith(adresse))).toEqual([]);
  expect(await page.evaluate(() => document.fonts.check('500 14px Roboto'))).toBe(true);
});

test("le navigateur ne trouve rien à redire à la page", async ({ page, bibliotheque }) => {
  const soucis: string[] = [];
  page.on('console', (message) => message.type() === 'error' && soucis.push(message.text()));
  page.on('pageerror', (erreur) => soucis.push(erreur.message));

  await page.goto(await bibliotheque.ouvrir());
  await expect(page.getByRole('heading', { level: 1, name: 'Références' })).toBeVisible();

  expect(soucis).toEqual([]);
});

test("dans un dossier qui n'est pas une bibliothèque, la page le dit avec le geste", async ({ page, bibliotheque }) => {
  rmSync(join(bibliotheque.depot, 'references'), { recursive: true });
  await page.goto(await bibliotheque.ouvrir());

  const alerte = page.getByRole('alert');
  await expect(alerte).toContainText('Pas de bibliothèque ici');
  await expect(alerte).toContainText('REFERENCES_DEPOT');
});
