import { ANCIENNE, Bibliotheque, expect, test } from './banc';

const video = { plateforme: 'youtube', url: 'https://www.youtube.com/watch?v=exemple' };
const ici = { categorie: 'video', dossier: 'canal-de-l-ourcq' };

/** Le dossier de la maquette, en petit : deux vidéos, une collection épinglée, une photo à soi. Exemples inventés. */
function dossier(b: Bibliotheque) {
  b.categories([
    { nom: 'maps', titre: 'Maps' },
    { nom: 'video', titre: 'Vidéo', dossiers: [{ nom: 'canal-de-l-ourcq', titre: "Canal de l'Ourcq" }] },
  ]);
  b.fiche('une-balade', { ...video, ...ici, titre: 'Une balade filmée', duree: 492, photos: { 'pont.jpg': 'moi' } }, ['000m09s.jpg', '002m14s.jpg', 'pont.jpg']);
  b.fiche('filmer-a-velo', { ...video, ...ici, titre: 'Filmer à vélo' }, ['001m36s.jpg']);
  b.fiche('canal-ambiance', { ...ici, plateforme: 'images', source: 'pinterest', titre: 'Canal, ambiance' }, ['ecluse.jpg', 'peniche.jpg', 'reflets.jpg']);
  b.fiche('ailleurs', { ...video, titre: 'Dans une autre catégorie', categorie: 'maps' }, ['000m01s.jpg']);
}

test.beforeEach(async ({ bibliotheque }) => dossier(bibliotheque));

const ouvrir = async (b: Bibliotheque) => (await b.ouvrir()) + '/#/categorie/video/canal-de-l-ourcq';
const images = (rang: import('@playwright/test').Locator) => rang.getByRole('list').getByRole('img');

test("un dossier range ses images selon d'où elles viennent", async ({ page, bibliotheque }) => {
  await page.goto(await ouvrir(bibliotheque));

  const fil = page.getByRole('navigation', { name: "Fil d'Ariane" });
  await expect(fil.getByRole('link', { name: 'Vidéo' })).toHaveAttribute('href', /#\/categorie\/video$/);
  await expect(fil).toContainText("Canal de l'Ourcq");
  await expect(page.getByRole('heading', { level: 1, name: "Canal de l'Ourcq" })).toBeVisible();
  await expect(page.getByText("Dossier de la catégorie Vidéo · 2 vidéos · 1 collection d'images · 7 images, rangées selon d'où elles viennent")).toBeVisible();
  await expect(page.getByRole('navigation', { name: 'Aller à une provenance' }).getByRole('link')).toHaveText([
    'Vidéos de référence 2', 'Images de Pinterest 3', "Images d'autres vidéos 3", 'Images de mon parcours 1',
  ]);

  const pinterest = page.getByRole('region', { name: 'Images de Pinterest' });
  await expect(images(pinterest)).toHaveCount(3);
  await expect(pinterest).toContainText('Canal, ambiance');

  const autres = page.getByRole('region', { name: "Images d'autres vidéos" });
  await expect(autres).toContainText('3 images prises dans 2 vidéos de référence');
  await expect(autres.getByRole('listitem')).toContainText(['Filmer à vélo · 1:36', 'Une balade filmée · 0:09', 'Une balade filmée · 2:14']);

  const miennes = page.getByRole('region', { name: 'Images de mon parcours' });
  await expect(images(miennes)).toHaveAttribute('src', '/image/une-balade/pont.jpg');
  await expect(page.getByRole('img', { name: /Dans une autre catégorie/ })).toHaveCount(0);
});

test("les vidéos de référence du dossier s'ouvrent encore dans l'ancienne page", async ({ page, bibliotheque }) => {
  await page.goto(await ouvrir(bibliotheque));

  const videos = page.getByRole('region', { name: 'Vidéos de référence' });
  await expect(videos.getByRole('listitem')).toHaveCount(2);
  const balade = videos.getByRole('link', { name: 'Ouvrir la vidéo « Une balade filmée »' });
  await expect(balade).toHaveAttribute('href', ANCIENNE + '#une-balade');
  await expect(balade).toContainText('8:12');
  await expect(videos.getByRole('link', { name: 'Ajouter une vidéo' })).toHaveAttribute('href', ANCIENNE);
});

test('une collection de tes propres photos passe en entier dans « mon parcours »', async ({ page, bibliotheque }) => {
  await page.goto(await ouvrir(bibliotheque));

  await page.getByRole('region', { name: 'Images de Pinterest' }).getByLabel('Déplacer la collection Canal, ambiance').selectOption({ label: 'Mon parcours' });

  await expect(page.getByRole('status')).toHaveText('3 images passent dans « Mon parcours »');
  await expect(images(page.getByRole('region', { name: 'Images de mon parcours' }))).toHaveCount(4);
  await expect(page.getByRole('region', { name: 'Images de Pinterest' })).toContainText("Aucune image pour l'instant.");
  expect(bibliotheque.lire('references/canal-ambiance/reference.json').source).toBe('moi');
});

test("une photo ajoutée à une vidéo change de rang seule ; une image tirée de la vidéo ne bouge pas", async ({ page, bibliotheque }) => {
  await page.goto(await ouvrir(bibliotheque));

  await expect(page.getByRole('region', { name: "Images d'autres vidéos" }).getByRole('combobox')).toHaveCount(0);
  await page.getByRole('region', { name: 'Images de mon parcours' }).getByLabel("Déplacer l'image pont.jpg").selectOption({ label: 'Pinterest' });

  await expect(page.getByRole('status')).toHaveText('1 image passe dans « Pinterest »');
  await expect(images(page.getByRole('region', { name: 'Images de Pinterest' }))).toHaveCount(4);
  expect(bibliotheque.lire('references/une-balade/reference.json').photos).toEqual({ 'pont.jpg': 'pinterest' });
});

test('un long rang montre douze images, puis toutes sur demande', async ({ page, bibliotheque }) => {
  // Quinze images de plus dans la collection, qui en avait trois.
  const quinze = Array.from({ length: 15 }, (_, i) => `image-${String(i).padStart(2, '0')}.jpg`);
  bibliotheque.fiche('canal-ambiance', { ...ici, plateforme: 'images', source: 'pinterest', titre: 'Canal, ambiance' }, quinze);
  await page.goto(await ouvrir(bibliotheque));

  const pinterest = page.getByRole('region', { name: 'Images de Pinterest' });
  await expect(images(pinterest)).toHaveCount(12);
  await pinterest.getByRole('button', { name: 'Voir les 18 images' }).click();
  await expect(images(pinterest)).toHaveCount(18);
});

test("un dossier qui n'existe pas : la page le dit", async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/video/inconnu');

  await expect(page.getByRole('alert')).toContainText('Dossier inconnu');
  // L'alerte reste, même quand une autre demande de la page réussit juste après.
  await page.waitForTimeout(300);
  await expect(page.getByRole('alert')).toContainText('Dossier inconnu');
});

test('un refus disparaît au geste suivant qui réussit', async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/video/inconnu');
  await expect(page.getByRole('alert')).toBeVisible();

  await page.getByRole('navigation', { name: "Fil d'Ariane" }).getByRole('link', { name: 'Vidéo' }).click();

  await expect(page.getByRole('heading', { level: 1, name: 'Vidéo' })).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
});
