import { expect, test } from './banc';

// L'écran vit dans la fenêtre de l'appli : il ne parle au cœur que par le canal interne de la fenêtre, jamais par une adresse.
// Ici la fenêtre est jouée par le banc (e2e/banc.ts), qui mène ce canal au vrai programme.

test("l'écran appelle le cœur par le canal de la fenêtre, avec sa langue, et prend ses images à l'adresse de la fenêtre", async ({ page, bibliotheque }) => {
  bibliotheque.categories([{ nom: 'maps', titre: 'Maps' }]);
  bibliotheque.fiche('un-trajet-anime', { plateforme: 'youtube', url: 'https://www.youtube.com/watch?v=exemple', titre: 'Un trajet animé', categorie: 'maps' }, ['000m04s.jpg']);

  await page.goto(await bibliotheque.ouvrir());
  await expect(page.getByRole('heading', { level: 1, name: 'Références' })).toBeVisible();
  await expect(page.getByRole('img').first()).toBeVisible();

  const recus = await page.evaluate(() => (window as unknown as { __recus: unknown[] }).__recus);
  expect(recus).toContainEqual(['appeler', { commande: 'categories', arguments: {}, langue: 'fr' }]);
  expect(recus).toContainEqual(['convertFileSrc', '', 'image']);
  // L'image est bien venue par là : elle s'affiche, à sa vraie taille.
  expect(await page.getByRole('img').first().evaluate((image: HTMLImageElement) => image.naturalWidth)).toBe(32);
});

test("hors de la fenêtre, l'écran dit que le programme ne répond plus au lieu de chercher une adresse", async ({ page, bibliotheque }) => {
  // La fenêtre retirée : l'écran ouvert tout seul dans un navigateur.
  await page.addInitScript(() => delete (window as { __TAURI__?: unknown }).__TAURI__);
  const demandes: string[] = [];
  page.on('request', (demande) => demandes.push(new URL(demande.url()).pathname));

  await page.goto(await bibliotheque.ouvrir());

  await expect(page.getByRole('alert')).toContainText('Ferme la fenêtre et rouvre-la.');
  expect(demandes.filter((chemin) => chemin.startsWith('/api/'))).toEqual([]);
});
