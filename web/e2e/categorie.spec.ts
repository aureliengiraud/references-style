import { ANCIENNE, Bibliotheque, expect, test } from './banc';

const video = { plateforme: 'youtube', url: 'https://www.youtube.com/watch?v=exemple', serie: 'Tutoriels de cartes' };

/** La catégorie Maps de la maquette, en petit : quatre vidéos inventées, dans quatre états différents. */
function maps(b: Bibliotheque) {
  b.categories([
    { nom: 'maps', titre: 'Maps' },
    { nom: 'digital-painting', titre: 'Digital painting' },
    { nom: 'video', titre: 'Vidéo', dossiers: [{ nom: 'canal-de-l-ourcq', titre: "Canal de l'Ourcq" }] },
  ]);
  b.fiche('a-un-trajet', { ...video, titre: 'Un trajet animé de A à B', duree: 724, categorie: 'maps' }, ['000m04s.jpg']);
  b.fiche('b-la-camera', { ...video, titre: 'La caméra qui suit le tracé', duree: 1121, categorie: 'maps' }, ['000m09s.jpg']);
  b.fiche('c-des-etiquettes', { ...video, titre: 'Des étiquettes de villes', categorie: 'maps', serie: '' });
  b.fiche('d-le-relief', { ...video, titre: 'Le relief en fausse 3D', duree: 1335, categorie: 'maps' }, ['000m12s.jpg']);
  for (const nom of ['a-un-trajet', 'b-la-camera', 'd-le-relief']) b.texte(nom);
  for (const nom of ['a-un-trajet', 'd-le-relief']) b.video(nom);
  b.fiche('pas-rangee', { ...video, titre: 'Pas encore rangée' });
}

test.beforeEach(async ({ bibliotheque }) => maps(bibliotheque));

const cartes = (page: import('@playwright/test').Page, nom = 'Les références de Maps') =>
  page.getByRole('list', { name: nom }).getByRole('listitem');

test('une catégorie montre ses références, chacune avec son état', async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/maps');

  const fil = page.getByRole('navigation', { name: "Fil d'Ariane" });
  await expect(fil.getByRole('link', { name: 'Références' })).toHaveAttribute('href', /#\/$/);
  await expect(fil).toContainText('Maps');
  await expect(page.getByRole('heading', { level: 1, name: 'Maps' })).toBeVisible();
  await expect(page.getByText('4 vidéos · 3 avec leur texte · 2 avec leur vidéo sur ce PC')).toBeVisible();

  await expect(cartes(page)).toHaveCount(4);
  const trajet = cartes(page).filter({ hasText: 'Un trajet animé de A à B' });
  await expect(trajet).toContainText('12:04');
  await expect(trajet).toContainText('Texte prêt');
  await expect(trajet).toContainText('Vidéo sur ce PC');
  await expect(trajet.getByRole('img')).toHaveAttribute('src', '/image/a-un-trajet/000m04s.jpg');
  await expect(trajet.getByRole('link', { name: 'Ouvrir' })).toHaveAttribute('href', ANCIENNE + '#a-un-trajet');
  await expect(cartes(page).filter({ hasText: 'La caméra' })).toContainText('Texte seul');
  const etiquettes = cartes(page).filter({ hasText: 'Des étiquettes de villes' });
  await expect(etiquettes).toContainText('Pas encore de texte');
  await expect(etiquettes).not.toContainText('Texte seul');
});

test('les filtres montrent une partie de la catégorie, chacun avec son nombre', async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/maps');

  const montrer = page.getByRole('group', { name: 'Montrer' });
  await expect(montrer.getByRole('button')).toHaveText(['Toutes 4', 'Vidéo sur ce PC 2', 'Texte seul 2', 'Pas encore de texte 1']);
  await expect(montrer.getByRole('button', { name: 'Toutes' })).toHaveAttribute('aria-pressed', 'true');

  await montrer.getByRole('button', { name: 'Vidéo sur ce PC' }).click();
  await expect(cartes(page).getByRole('checkbox')).toHaveCount(2);
  await expect(cartes(page)).toContainText(['Un trajet animé', 'Le relief']);
  await expect(montrer.getByRole('button', { name: 'Vidéo sur ce PC' })).toHaveAttribute('aria-pressed', 'true');

  await montrer.getByRole('button', { name: 'Pas encore de texte' }).click();
  await expect(cartes(page)).toContainText(['Des étiquettes de villes']);
  await expect(cartes(page)).toHaveCount(1);
});

test('chercher un mot du titre ou de la série, sans se soucier des accents', async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/maps');

  await page.getByLabel('Chercher dans Maps').fill('camera');
  await expect(cartes(page)).toHaveCount(1);
  await expect(cartes(page)).toContainText(['La caméra qui suit le tracé']);

  await page.getByLabel('Chercher dans Maps').fill('TUTORIELS');
  await expect(cartes(page)).toHaveCount(3);

  await page.getByLabel('Chercher dans Maps').fill('introuvable');
  await expect(page.getByText('Rien ne correspond.')).toBeVisible();
});

test('déplacer les références cochées vers un dossier', async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/maps');
  await expect(page.getByRole('region', { name: 'Les références choisies' })).toHaveCount(0);

  await page.getByRole('checkbox', { name: 'Un trajet animé de A à B' }).check();
  await page.getByRole('checkbox', { name: 'Le relief en fausse 3D' }).check();
  const choisies = page.getByRole('region', { name: 'Les références choisies' });
  await expect(choisies).toContainText('2 références choisies');
  await choisies.getByLabel('Déplacer vers').selectOption({ label: "Vidéo › Canal de l'Ourcq" });
  await choisies.getByRole('button', { name: 'Déplacer' }).click();

  await expect(page.getByRole('status')).toHaveText("2 références rangées dans Vidéo › Canal de l'Ourcq");
  await expect(cartes(page)).toHaveCount(2);
  await expect(choisies).toHaveCount(0);
  for (const nom of ['a-un-trajet', 'd-le-relief']) {
    const fiche = bibliotheque.lire(`references/${nom}/reference.json`);
    expect([fiche.categorie, fiche.dossier]).toEqual(['video', 'canal-de-l-ourcq']);
  }
  expect(bibliotheque.lire('references/b-la-camera/reference.json').categorie).toBe('maps');
});

test('déplacer vers une nouvelle catégorie la crée au passage', async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/maps');

  await page.getByRole('checkbox', { name: 'La caméra qui suit le tracé' }).check();
  const choisies = page.getByRole('region', { name: 'Les références choisies' });
  await choisies.getByLabel('Déplacer vers').selectOption({ label: 'Une nouvelle catégorie…' });
  await choisies.getByLabel('Nom de la nouvelle catégorie').fill('Storyboard');
  await choisies.getByRole('button', { name: 'Déplacer' }).click();

  await expect(page.getByRole('status')).toContainText('Catégorie créée : Storyboard');
  await expect(page.getByRole('status')).toContainText('1 référence rangée dans Storyboard');
  expect(bibliotheque.lire('references/b-la-camera/reference.json').categorie).toBe('storyboard');
});

test('remettre une référence à ranger, ou tout décocher', async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/maps');

  await page.getByRole('checkbox', { name: 'Un trajet animé de A à B' }).check();
  await page.getByRole('checkbox', { name: 'Le relief en fausse 3D' }).check();
  await page.getByRole('button', { name: 'Tout décocher' }).click();
  await expect(page.getByRole('checkbox', { name: 'Le relief en fausse 3D' })).not.toBeChecked();

  await page.getByRole('checkbox', { name: 'Des étiquettes de villes' }).check();
  const choisies = page.getByRole('region', { name: 'Les références choisies' });
  await choisies.getByLabel('Déplacer vers').selectOption({ label: 'À ranger' });
  await choisies.getByRole('button', { name: 'Déplacer' }).click();

  await expect(page.getByRole('status')).toHaveText('1 référence remise à ranger');
  expect(bibliotheque.lire('references/c-des-etiquettes/reference.json').categorie).toBeUndefined();
  expect(bibliotheque.lire('references/a-un-trajet/reference.json').categorie).toBe('maps');
});

test('la miniature de la catégorie se choisit parmi les images de ses références', async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/maps');

  // Sans choix, c'est la première image de la catégorie.
  await expect(cartes(page).filter({ hasText: 'Un trajet animé' })).toContainText('Miniature de Maps');
  await expect(cartes(page).filter({ hasText: 'Un trajet animé' }).getByRole('button', { name: 'En faire la miniature' })).toHaveCount(0);
  await expect(cartes(page).filter({ hasText: 'Des étiquettes' }).getByRole('button', { name: 'En faire la miniature' })).toHaveCount(0);

  const camera = cartes(page).filter({ hasText: 'La caméra' });
  await camera.getByRole('button', { name: 'En faire la miniature' }).click();

  await expect(camera).toContainText('Miniature de Maps');
  await expect(page.getByRole('region', { name: 'La catégorie' }).getByRole('img')).toHaveAttribute('src', '/image/b-la-camera/000m09s.jpg');
  expect(bibliotheque.lire('categories.json')[0].miniature).toBe('b-la-camera/000m09s.jpg');
});

test('renommer la catégorie et lui créer un dossier, depuis son écran', async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/maps');
  const categorie = page.getByRole('region', { name: 'La catégorie' });

  await categorie.getByRole('button', { name: 'Renommer la catégorie' }).click();
  await categorie.getByLabel('Nouveau nom de Maps').fill('Cartes');
  await categorie.getByRole('button', { name: 'Enregistrer' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'Cartes' })).toBeVisible();

  await categorie.getByRole('button', { name: 'Nouveau dossier' }).click();
  await categorie.getByLabel('Nom du dossier').fill('Trajets animés');
  await categorie.getByRole('button', { name: 'Créer le dossier' }).click();

  await expect(categorie.getByRole('link', { name: 'Trajets animés' })).toHaveAttribute('href', /#\/categorie\/maps\/trajets-animes$/);
  expect(bibliotheque.lire('categories.json')[0]).toEqual({ nom: 'maps', titre: 'Cartes', dossiers: [{ nom: 'trajets-animes', titre: 'Trajets animés' }] });
});

test('une longue catégorie se montre par paquets de 24', async ({ page, bibliotheque }) => {
  for (let i = 10; i < 36; i++) bibliotheque.fiche(`e-video-${i}`, { ...video, titre: `Vidéo ${i}`, categorie: 'maps' });
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/maps');

  await expect(cartes(page)).toHaveCount(24);
  await expect(page.getByText('24 références montrées sur 30.')).toBeVisible();
  await page.getByRole('button', { name: 'Montrer 6 de plus' }).click();

  await expect(cartes(page)).toHaveCount(30);
  await expect(page.getByRole('button', { name: /de plus/ })).toHaveCount(0);
});

test("« À ranger » montre ce qui n'a pas de catégorie, prêt à être rangé", async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/a-ranger');

  await expect(page.getByRole('heading', { level: 1, name: 'À ranger' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Renommer la catégorie' })).toHaveCount(0);
  await expect(cartes(page, 'Les références à ranger')).toContainText(['Pas encore rangée']);

  await page.getByRole('checkbox', { name: 'Pas encore rangée' }).check();
  const choisies = page.getByRole('region', { name: 'Les références choisies' });
  await expect(choisies.getByLabel('Déplacer vers').getByRole('option')).toHaveText(['Maps', 'Digital painting', 'Vidéo', "Vidéo › Canal de l'Ourcq", 'Une nouvelle catégorie…']);
  await choisies.getByLabel('Déplacer vers').selectOption({ label: 'Maps' });
  await choisies.getByRole('button', { name: 'Déplacer' }).click();

  await expect(page.getByText('Tout est rangé.')).toBeVisible();
  expect(bibliotheque.lire('references/pas-rangee/reference.json').categorie).toBe('maps');
});

test("une catégorie qui n'existe pas : la page le dit et propose de revenir", async ({ page, bibliotheque }) => {
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/inconnue');

  await expect(page.getByRole('alert')).toContainText('Catégorie inconnue');
  await expect(page.getByRole('navigation', { name: "Fil d'Ariane" }).getByRole('link', { name: 'Références' })).toBeVisible();
});

test('« Tout cocher » prend tout ce que la recherche a gardé, même au-delà du premier paquet', async ({ page, bibliotheque }) => {
  for (let i = 10; i < 36; i++) bibliotheque.fiche(`e-video-${i}`, { ...video, titre: `Vidéo ${i}`, serie: 'Un lot de chaîne', categorie: 'maps' });
  await page.goto((await bibliotheque.ouvrir()) + '/#/categorie/maps');

  await page.getByLabel('Chercher dans Maps').fill('un lot de chaine');
  await page.getByRole('button', { name: 'Tout cocher (26)' }).click();
  const choisies = page.getByRole('region', { name: 'Les références choisies' });
  await expect(choisies).toContainText('26 références choisies');
  await choisies.getByLabel('Déplacer vers').selectOption({ label: 'Digital painting' });
  await choisies.getByRole('button', { name: 'Déplacer' }).click();

  await expect(page.getByRole('status')).toHaveText('26 références rangées dans Digital painting');
  expect(bibliotheque.lire('references/e-video-35/reference.json').categorie).toBe('digital-painting');
  expect(bibliotheque.lire('references/a-un-trajet/reference.json').categorie).toBe('maps');
});
