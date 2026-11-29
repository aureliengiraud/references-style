import { ANCIENNE, Bibliotheque, expect, test } from './banc';

/** Trois catégories comme sur la maquette, avec des exemples inventés, et une référence pas encore rangée. */
function rangee(b: Bibliotheque) {
  b.categories([
    { nom: 'maps', titre: 'Maps' },
    { nom: 'digital-painting', titre: 'Digital painting' },
    { nom: 'video', titre: 'Vidéo', dossiers: [{ nom: 'canal-de-l-ourcq', titre: "Canal de l'Ourcq" }] },
  ]);
  const video = { plateforme: 'youtube', url: 'https://www.youtube.com/watch?v=exemple' };
  b.fiche('un-trajet-anime', { ...video, titre: 'Un trajet animé de A à B', categorie: 'maps' }, ['000m04s.jpg']);
  b.fiche('le-relief', { ...video, titre: 'Le relief en fausse 3D', categorie: 'maps' });
  b.fiche('un-ciel-peint', { ...video, titre: 'Un ciel peint', categorie: 'digital-painting' });
  b.fiche('peintres', { plateforme: 'images', titre: 'Peintres', categorie: 'digital-painting' });
  b.fiche('une-balade', { ...video, titre: 'Une balade', categorie: 'video', dossier: 'canal-de-l-ourcq' });
  b.fiche('pas-rangee', { ...video, titre: 'Pas encore rangée' });
}

test.beforeEach(async ({ bibliotheque }) => rangee(bibliotheque));

test("chaque catégorie a sa carte : sa miniature, son nom, ce qu'elle contient", async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());

  await expect(page.getByText('3 catégories · 5 références rangées · 1 à ranger')).toBeVisible();
  const cartes = page.getByRole('list', { name: 'Les catégories' }).getByRole('listitem');
  await expect(cartes.getByRole('heading')).toHaveText(['Maps', 'Digital painting', 'Vidéo', 'À ranger', 'Nouvelle catégorie']);

  const maps = cartes.filter({ has: page.getByRole('heading', { name: 'Maps' }) });
  await expect(maps).toContainText('2 vidéos');
  await expect(maps).toContainText('Pas encore de dossier');
  await expect(maps.getByRole('link', { name: 'Ouvrir', exact: true })).toHaveAttribute('href', /#\/categorie\/maps$/);
  const miniature = maps.getByRole('link', { name: 'Ouvrir la catégorie Maps' }).getByRole('img');
  await expect(miniature).toHaveAttribute('src', '/image/un-trajet-anime/000m04s.jpg');
  await expect.poll(() => miniature.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBe(32);

  await expect(cartes.filter({ hasText: 'Digital painting' })).toContainText("1 vidéo · 1 collection d'images");
  const video = cartes.filter({ has: page.getByRole('heading', { name: 'Vidéo' }) });
  await expect(video).toContainText('1 dossier · 1 vidéo');
  await expect(video.getByRole('link', { name: "Canal de l'Ourcq" })).toHaveAttribute('href', /#\/categorie\/video\/canal-de-l-ourcq$/);
});

test('une catégorie sans image garde une vignette, et « Changer la miniature » mène à ses vidéos', async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());

  const peinture = page.getByRole('listitem').filter({ hasText: 'Digital painting' });
  await expect(peinture.getByRole('link', { name: 'Ouvrir la catégorie Digital painting' })).toBeVisible();
  await expect(peinture.getByRole('img')).toHaveCount(0);
  await expect(peinture.getByRole('link', { name: 'Changer la miniature' })).toHaveAttribute('href', /#\/categorie\/digital-painting$/);
});

test('renommer une catégorie change son titre, pas son nom dans les fiches', async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());

  const maps = page.getByRole('listitem').filter({ has: page.getByRole('heading', { name: 'Maps' }) });
  await maps.getByRole('button', { name: 'Renommer' }).click();
  await expect(page.getByLabel('Nouveau nom de Maps')).toHaveValue('Maps');
  await page.getByLabel('Nouveau nom de Maps').fill('Cartes');
  await page.getByRole('button', { name: 'Enregistrer' }).click();

  await expect(page.getByRole('heading', { name: 'Cartes' })).toBeVisible();
  await expect(page.getByRole('status')).toHaveText('Maps devient Cartes');
  expect(bibliotheque.lire('categories.json')[0]).toEqual({ nom: 'maps', titre: 'Cartes' });
});

test('un nom déjà pris est refusé, et la page dit pourquoi', async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());

  await page.getByRole('listitem').filter({ has: page.getByRole('heading', { name: 'Maps' }) }).getByRole('button', { name: 'Renommer' }).click();
  await page.getByLabel('Nouveau nom de Maps').fill('Vidéo');
  await page.getByRole('button', { name: 'Enregistrer' }).click();

  await expect(page.getByRole('alert')).toContainText('Titre refusé : Vidéo');
  await expect(page.getByRole('alert')).toContainText('une autre catégorie porte déjà ce nom');
  expect(bibliotheque.lire('categories.json')[0].titre).toBe('Maps');
});

test('créer une catégorie ajoute sa carte', async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());

  await page.getByLabel('Nom de la catégorie').fill('Storyboard');
  await page.getByRole('button', { name: 'Créer la catégorie' }).click();

  const carte = page.getByRole('listitem').filter({ has: page.getByRole('heading', { name: 'Storyboard' }) });
  await expect(carte).toContainText("Vide pour l'instant");
  await expect(page.getByRole('status')).toHaveText('Catégorie créée : Storyboard');
  await expect(page.getByLabel('Nom de la catégorie')).toHaveValue('');
  expect(bibliotheque.lire('categories.json')[3]).toEqual({ nom: 'storyboard', titre: 'Storyboard' });
});

test("ce qui n'est pas rangé attend dans « À ranger », pas sur l'accueil", async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());

  const carte = page.getByRole('listitem').filter({ has: page.getByRole('heading', { name: 'À ranger' }) });
  await expect(carte).toContainText("1 référence n'est encore dans aucune catégorie");
  await expect(carte.getByRole('link', { name: 'La ranger' })).toHaveAttribute('href', /#\/a-ranger$/);
  await expect(page.getByText('Pas encore rangée')).toHaveCount(0);
});

test('quand tout est rangé, la carte « À ranger » le dit', async ({ page, bibliotheque }) => {
  bibliotheque.fiche('pas-rangee', { plateforme: 'youtube', titre: 'Rangée', categorie: 'maps' });
  await page.goto(await bibliotheque.ouvrir());

  const carte = page.getByRole('listitem').filter({ has: page.getByRole('heading', { name: 'À ranger' }) });
  await expect(carte).toContainText('Tout est rangé.');
  await expect(carte.getByRole('link')).toHaveCount(0);
});

test("ajouter une vidéo se fait encore sur l'ancienne page, et c'est dit", async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());

  const ajouter = page.getByRole('region', { name: 'Ajouter une vidéo' });
  await expect(ajouter.getByRole('link', { name: 'Ajouter une vidéo' })).toHaveAttribute('href', ANCIENNE);
  await expect(ajouter).toContainText('ancienne page');
});

test("la page explique comment c'est rangé", async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());

  const aide = page.getByRole('region', { name: "Comment c'est rangé" });
  await expect(aide.getByRole('term')).toHaveText(['Catégorie', 'Dossier', 'Provenance']);
  await expect(aide).toContainText('Ranger ne déplace aucun fichier sur ton PC.');
});
