import { Bibliotheque, expect, test } from './banc';

// La page s'ouvre en anglais ; un bouton la passe en français, et retour. Le choix est gardé sur ce PC.
test.use({ francais: false });

const video = { plateforme: 'youtube', url: 'https://www.youtube.com/watch?v=exemple' };
const ici = { categorie: 'video', dossier: 'canal-de-l-ourcq' };

/** Une petite bibliothèque, avec des exemples inventés : deux catégories, un dossier, une référence pas rangée. */
function rangee(b: Bibliotheque) {
  b.categories([
    { nom: 'maps', titre: 'Maps' },
    { nom: 'video', titre: 'Vidéo', dossiers: [{ nom: 'canal-de-l-ourcq', titre: "Canal de l'Ourcq" }] },
  ]);
  b.fiche('un-trajet-anime', { ...video, titre: 'Un trajet animé de A à B', categorie: 'maps' }, ['000m04s.jpg']);
  b.fiche('le-relief', { ...video, titre: 'Le relief en fausse 3D', categorie: 'maps' });
  b.fiche('une-balade', { ...video, ...ici, titre: 'Une balade filmée', photos: { 'pont.jpg': 'moi' } }, ['000m09s.jpg', 'pont.jpg']);
  b.fiche('canal-ambiance', { ...ici, plateforme: 'images', source: 'pinterest', titre: 'Canal, ambiance' }, ['ecluse.jpg']);
  b.fiche('pas-rangee', { ...video, titre: 'Pas encore rangée' });
}

test.beforeEach(async ({ bibliotheque }) => rangee(bibliotheque));

test("la page s'ouvre en anglais, et un bouton la passe en français et retour", async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());

  await expect(page).toHaveTitle('Style References');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await expect(page.getByRole('banner').getByRole('link', { name: 'Style References' })).toBeVisible();
  const rubriques = page.getByRole('navigation', { name: 'Sections' });
  await expect(rubriques.getByRole('link')).toHaveText(['References', 'Library', 'Groups', 'Boards', 'Code mode']);
  await expect(rubriques.getByRole('link', { name: 'Library' })).toHaveAttribute('title', 'Still on the old page');
  await expect(page.getByRole('heading', { level: 1, name: 'References' })).toBeVisible();

  // Le bouton porte le nom de l'autre langue, dans cette langue : quelqu'un qui ne lit pas l'anglais le trouve.
  await page.getByRole('button', { name: 'Français' }).click();
  await expect(page).toHaveTitle('Références de style');
  await expect(page.locator('html')).toHaveAttribute('lang', 'fr');
  await expect(page.getByRole('navigation', { name: 'Rubriques' }).getByRole('link')).toHaveText(['Références', 'Bibliothèque', 'Groupes', 'Planches', 'Code mode']);
  await expect(page.getByRole('heading', { level: 2, name: 'À ranger' })).toBeVisible();

  // Le choix est gardé : la page se rouvre en français, jusqu'à ce qu'on revienne à l'anglais.
  await page.reload();
  await expect(page.getByRole('heading', { level: 1, name: 'Références' })).toBeVisible();
  await page.getByRole('button', { name: 'English' }).click();
  await expect(page.getByRole('heading', { level: 2, name: 'To sort' })).toBeVisible();
  await page.reload();
  await expect(page).toHaveTitle('Style References');
});

test("le programme refuse dans la langue de l'écran, qui la lui dit à chaque appel", async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());
  const maps = page.getByRole('listitem').filter({ has: page.getByRole('heading', { name: 'Maps' }) });

  await maps.getByRole('button', { name: 'Rename' }).click();
  await page.getByLabel('New name of Maps').fill('Vidéo');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByRole('alert')).toContainText('Title refused: Vidéo');
  await expect(page.getByRole('alert')).toContainText('another category already has this name');

  // Le même programme, sans le relancer : l'écran passé en français, le refus l'est aussi.
  await page.getByRole('button', { name: 'Français' }).click();
  await page.getByRole('button', { name: 'Enregistrer' }).click();
  await expect(page.getByRole('alert')).toContainText('Titre refusé : Vidéo');
  await expect(page.getByRole('alert')).toContainText('une autre catégorie porte déjà ce nom');
});

test("l'accueil est en anglais : les cartes, ce qui reste à ranger, l'explication", async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());

  await expect(page.getByText('2 categories · 4 sorted references · 1 to sort')).toBeVisible();
  const cartes = page.getByRole('list', { name: 'The categories' }).getByRole('listitem');
  await expect(cartes.getByRole('heading')).toHaveText(['Maps', 'Vidéo', 'To sort', 'New category']);
  const maps = cartes.filter({ has: page.getByRole('heading', { name: 'Maps' }) });
  await expect(maps).toContainText('2 videos');
  await expect(maps).toContainText('No folder yet');
  await expect(maps.getByRole('link', { name: 'Open the category Maps' }).getByRole('img')).toHaveAttribute('alt', 'Thumbnail of the category Maps');
  await expect(maps.getByRole('link', { name: 'Open', exact: true })).toBeVisible();
  await expect(maps.getByRole('button', { name: 'Rename' })).toBeVisible();
  await expect(maps.getByRole('link', { name: 'Change the thumbnail' })).toBeVisible();
  await expect(cartes.filter({ has: page.getByRole('heading', { name: 'Vidéo' }) })).toContainText('1 folder · 1 video · 1 image collection');
  await expect(cartes.filter({ has: page.getByRole('heading', { name: 'To sort' }) })).toContainText('1 reference is not in any category yet. It waits here, not on the home screen.');
  await expect(page.getByRole('link', { name: 'Sort it' })).toBeVisible();
  await expect(page.getByLabel('Category name')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Create the category' })).toBeVisible();
  await expect(page.getByRole('link', { name: 'Add a video' })).toBeVisible();
  const explication = page.getByRole('region', { name: 'How it is sorted' });
  await expect(explication.getByRole('term')).toHaveText(['Category', 'Folder', 'Source']);
  await expect(explication).toContainText('Sorting moves no file on your PC.');
});

test("l'écran d'une catégorie est en anglais : les filtres, la recherche, le déplacement", async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/maps');

  await expect(page.getByRole('navigation', { name: 'Breadcrumb' }).getByRole('link', { name: 'References' })).toBeVisible();
  await expect(page.getByText('2 videos · 0 with their text · 0 with their video on this PC')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Rename the category' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'New folder' })).toBeVisible();
  await expect(page.getByLabel('Search in Maps')).toBeVisible();
  await expect(page.getByRole('group', { name: 'Show' }).getByRole('button')).toHaveText(['All 2', 'Video on this PC 0', 'Text only 2', 'No text yet 2']);
  const liste = page.getByRole('list', { name: 'The references of Maps' });
  await expect(liste.getByRole('listitem').first()).toContainText('No text yet');
  await expect(liste.getByRole('button', { name: 'Make it the thumbnail' })).toHaveCount(0); // la seule image est déjà la miniature
  await expect(liste).toContainText('Thumbnail of Maps');

  await page.getByRole('checkbox', { name: 'Le relief en fausse 3D' }).check();
  const choisies = page.getByRole('region', { name: 'The selected references' });
  await expect(choisies).toContainText('1 reference selected');
  await expect(choisies.getByLabel('Move to')).toContainText('To sort');
  await expect(choisies.getByLabel('Move to')).toContainText('A new category…');
  await page.getByRole('button', { name: 'Check all (2)' }).click();
  await expect(choisies).toContainText('2 references selected');
  await choisies.getByRole('button', { name: 'Uncheck all' }).click();
  await expect(choisies).toHaveCount(0);

  // « À ranger » a son écran, lui aussi.
  await page.goto(page.url().replace(/#.*/, '') + '#/a-ranger');
  await expect(page.getByRole('heading', { level: 1, name: 'To sort' })).toBeVisible();
  await expect(page.getByRole('list', { name: 'The references to sort' }).getByRole('listitem')).toHaveCount(1);
});

test("l'écran d'un dossier est en anglais : les provenances et leurs images", async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/video/canal-de-l-ourcq');

  await expect(page.getByText('Folder of the category Vidéo · 1 video · 1 image collection · 3 images, sorted by where they come from')).toBeVisible();
  await expect(page.getByRole('navigation', { name: 'Go to a source' }).getByRole('link')).toHaveText([
    'Reference videos 1', 'Images from Pinterest 1', 'Images from other videos 1', 'My own images 1',
  ]);
  await expect(page.getByRole('region', { name: 'Reference videos' })).toContainText('1 video whose style you like.');
  await expect(page.getByRole('link', { name: 'Open the video “Une balade filmée”' })).toBeVisible();
  const pinterest = page.getByRole('region', { name: 'Images from Pinterest' });
  await expect(pinterest).toContainText('Collection “Canal, ambiance” · 1 image');
  await expect(pinterest.getByLabel('Move the collection Canal, ambiance')).toContainText('Move the collection to…');
  await expect(page.getByRole('region', { name: 'Images from other videos' })).toContainText('1 image taken from 1 reference video. Each keeps the name of its video and its moment.');
  const miennes = page.getByRole('region', { name: 'My own images' });
  await expect(miennes).toContainText('1 image of your own');
  await expect(miennes.getByLabel('Move the image pont.jpg').getByRole('option')).toHaveText(['Move to…', 'Pinterest', 'Midjourney', 'Web', 'File']);

  await miennes.getByLabel('Move the image pont.jpg').selectOption('web');
  await expect(page.getByRole('status')).toHaveText('1 image moved to “Web”');
});
