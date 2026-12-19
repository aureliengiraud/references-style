import { Page } from '@playwright/test';
import { Bibliotheque, PROGRAMME, expect, test } from './banc';

// C270 et C271 : l'écran « Code mode ». Qui est venu se servir ici (quelle IA, pour quel outil, par quel rôle), ce qu'il a pris,
// et de quoi brancher un autre outil. Les exemples sont inventés.

const MAINTENANT = Date.parse('2026-11-29T12:00:00Z') / 1000;
const MINUTE = 60;
const HEURE = 3600;
const JOUR = 86400;

type Qui = [pour: string, ia: string, role: string, raison: string];
const SM: Qui = ['SM', 'claude-code', 'animation', 'Choisir un style pour le générique'];
const SI: Qui = ['SI', 'codex', 'pilote', 'Décrire les images'];
const MUET: Qui = ['inconnu', 'codex', 'inconnu', 'inconnu'];

/** Une ligne du journal, telle que la convention la décrit. */
function appel(n: number, ilYA: number, [pour, ia, role, raison]: Qui, projet: string | null, [commande, categorie, resultat]: string[], pris: string) {
  const t = MAINTENANT - ilYA;
  const quand = new Date(t * 1000).toISOString().replace('.000Z', 'Z');
  const id = `RS-${String(n).padStart(6, '0')}`;
  return { id, quand, outil: 'RS', projet, ia, pour, role, raison, commande, categorie, resultat, pris, nombre: parseInt(pris) || 0, ms: 3, t };
}

/** Deux références, et le journal de deux outils venus à des moments différents. « Un port » est RS-P01, « Une balade » RS-P02. */
function visitee(b: Bibliotheque) {
  b.fiche('un-port', { plateforme: 'images', titre: 'Un port' }, ['quai.jpg']);
  b.fiche('une-balade', { plateforme: 'youtube', url: 'https://www.youtube.com/watch?v=exemple', titre: 'Une balade' });
  b.journal([
    appel(1, 30 * JOUR, SM, 'RS-P09', ['fiche', 'lire', 'ok'], '1 fiche'),
    appel(2, 3 * JOUR, SI, 'RS-P02', ['importer', 'deposer', 'ok'], '4 images déposées'),
    appel(3, 3 * HEURE, SI, 'RS-P01', ['decrire', 'proposer', 'ok'], '1 proposition'),
    appel(4, 2 * HEURE, SM, 'RS-P01', ['fiche', 'lire', 'ok'], '1 fiche'),
    appel(5, 10 * MINUTE, SM, 'RS-P01', ['ranger', 'monter', 'refuse'], 'rien : fermé au rôle animation'),
    appel(6, 2 * MINUTE, MUET, null, ['liste', 'lire', 'ok'], '2 références'),
  ]);
}

/** Ouvre l'écran à une heure connue : « il y a 2 min » ne dépend pas du jour où l'essai tourne. */
async function ouvrir(page: Page, b: Bibliotheque) {
  await page.clock.setFixedTime(MAINTENANT * 1000);
  await page.goto((await b.ouvrir()) + '/#/code-mode');
}

const lu = { useInnerText: true };
const tuiles = (page: Page, nom: string) => page.getByRole('list', { name: nom }).getByRole('listitem');

test('la barre mène à l\'écran « Code mode », et dit où on est', async ({ page, bibliotheque }) => {
  await page.goto(await bibliotheque.ouvrir());
  const rubriques = page.getByRole('navigation', { name: 'Rubriques' });
  await expect(rubriques.getByRole('link', { name: 'Code mode' })).not.toHaveAttribute('aria-current');

  await rubriques.getByRole('link', { name: 'Code mode' }).click();

  await expect(page.getByRole('heading', { level: 1, name: 'Code mode' })).toBeVisible();
  await expect(page).toHaveURL(/#\/code-mode$/);
  await expect(rubriques.getByRole('link', { name: 'Code mode' })).toHaveAttribute('aria-current', 'page');
  await expect(rubriques.getByRole('link', { name: 'Références' })).not.toHaveAttribute('aria-current');

  await rubriques.getByRole('link', { name: 'Références' }).click();
  await expect(rubriques.getByRole('link', { name: 'Références' })).toHaveAttribute('aria-current', 'page');
  await expect(rubriques.getByRole('link', { name: 'Code mode' })).not.toHaveAttribute('aria-current');
});

test("sans journal, l'écran dit que personne n'est venu et comment brancher un outil", async ({ page, bibliotheque }) => {
  await ouvrir(page, bibliotheque);

  await expect(tuiles(page, 'Les chiffres')).toHaveText(
    ['📞 Appels 0 0 au total', '🤖 IA différentes 0', '🧩 Outils servis 0', '📥 Éléments pris 0 lus ou trouvés', '📤 Fichiers déposés 0 💡 0 proposition', '⛔ Refus 0 hors de leur rôle'],
    lu,
  );
  await expect(page.getByText('Aucune IA ni aucun outil n\'est encore venu. Clique sur « 🔌 Brancher un outil », choisis l\'outil et copie la ligne : ses appels s\'afficheront ici.')).toBeVisible();
  await expect(page.getByRole('region', { name: 'Qui est venu' })).toContainText('Personne sur cette période.');
  await expect(page.getByRole('region', { name: 'Par référence' })).toContainText('Aucune référence visée sur cette période.');
  await expect(page.getByRole('region', { name: 'Le fil des appels' })).toContainText('Aucun appel sur cette période.');
  await expect(page.getByRole('table')).toHaveCount(0);
});

test('les chiffres, qui est venu, par référence et le fil racontent le journal du jour', async ({ page, bibliotheque }) => {
  visitee(bibliotheque);
  await ouvrir(page, bibliotheque);

  // « Aujourd'hui » : les dernières 24 heures. Le total reste celui de tout le journal.
  const periode = page.getByRole('group', { name: 'Période' });
  await expect(periode.getByRole('button')).toHaveText(["Aujourd'hui", '7 jours', 'Tout']);
  await expect(periode.getByRole('button', { name: "Aujourd'hui" })).toHaveAttribute('aria-pressed', 'true');
  await expect(tuiles(page, 'Les chiffres')).toHaveText(
    [
      '📞 Appels 4 6 au total',
      '🤖 IA différentes 2 claude-code, codex',
      '🧩 Outils servis 2 SI, SM',
      '📥 Éléments pris 3 lus ou trouvés',
      '📤 Fichiers déposés 0 💡 1 proposition',
      '⛔ Refus 1 hors de leur rôle',
    ],
    lu,
  );
  await expect(page.getByText("Aucune IA ni aucun outil n'est encore venu.")).toHaveCount(0);

  // Qui est venu : une carte par outil et par IA, la dernière venue d'abord.
  const venus = page.getByRole('region', { name: 'Qui est venu' }).getByRole('listitem');
  await expect(venus).toHaveText(
    [
      "Outil non présenté il y a 2 min avec codex N'a pas dit pourquoi. Rôle non dit (assistant) · 1 appel · 📥 2 pris · 📤 0 déposé",
      '🎞️ Studio Motion SM il y a 10 min avec claude-code Choisir un style pour le générique Rôle animation · 2 appels · 📥 1 pris · 📤 0 déposé · ⛔ 1',
      '🖼️ Studio Image SI il y a 3 h avec codex Décrire les images Rôle pilot · 1 appel · 📥 0 pris · 📤 0 déposé · 💡 1',
    ],
    lu,
  );

  // Par référence : la plus visitée d'abord, avec son titre d'aujourd'hui, et pour quels outils.
  const parReference = page.getByRole('region', { name: 'Par référence' });
  await expect(parReference.getByRole('listitem')).toHaveText(['RS-P01 Un port 3 appels SM 2 · SI 1'], lu);
  await expect(parReference).toContainText('📋 Sans référence (list, help) : 1 appel');

  // Le fil : le dernier appel d'abord, avec la catégorie de la commande et son résultat.
  const lignes = page.getByRole('table').getByRole('row');
  await expect(lignes).toHaveText(
    [
      'Numéro Quand IA Pour Référence Commande Ce qu\'il a pris Résultat',
      'RS-000006 il y a 2 min codex non présenté – 👀 list 2 références ✅ ok',
      'RS-000005 il y a 10 min claude-code SM RS-P01 ✂️ sort rien : fermé au rôle animation ⛔ refusé',
      'RS-000004 il y a 2 h claude-code SM RS-P01 👀 show 1 fiche ✅ ok',
      'RS-000003 il y a 3 h codex SI RS-P01 💡 describe 1 proposition ✅ ok',
    ],
    lu,
  );
  // L'heure exacte se lit au survol.
  const heure = await page.evaluate((ms) => new Date(ms).toLocaleString('fr'), (MAINTENANT - 2 * MINUTE) * 1000);
  expect(heure).toContain('2026');
  await expect(lignes.nth(1).getByText('il y a 2 min')).toHaveAttribute('title', heure);
});

test('la période élargit ce qui est compté : 7 jours, puis tout', async ({ page, bibliotheque }) => {
  visitee(bibliotheque);
  await ouvrir(page, bibliotheque);
  const periode = page.getByRole('group', { name: 'Période' });
  const chiffres = tuiles(page, 'Les chiffres');
  const parReference = page.getByRole('region', { name: 'Par référence' }).getByRole('listitem');

  await periode.getByRole('button', { name: '7 jours' }).click();
  await expect(periode.getByRole('button', { name: '7 jours' })).toHaveAttribute('aria-pressed', 'true');
  await expect(periode.getByRole('button', { name: "Aujourd'hui" })).toHaveAttribute('aria-pressed', 'false');
  await expect(chiffres.nth(0)).toHaveText('📞 Appels 5 6 au total', lu);
  await expect(chiffres.nth(4)).toHaveText('📤 Fichiers déposés 4 💡 1 proposition', lu);
  await expect(parReference).toHaveText(['RS-P01 Un port 3 appels SM 2 · SI 1', 'RS-P02 Une balade 1 appel SI 1'], lu);
  await expect(page.getByRole('table').getByRole('row').last()).toHaveText('RS-000002 il y a 3 j codex SI RS-P02 📤 import 4 images déposées ✅ ok', lu);

  await periode.getByRole('button', { name: 'Tout' }).click();
  await expect(chiffres.nth(0)).toHaveText('📞 Appels 6 6 au total', lu);
  await expect(chiffres.nth(3)).toHaveText('📥 Éléments pris 4 lus ou trouvés', lu);
  // Une référence partie depuis : son code reste, son titre n'est plus connu.
  await expect(parReference.last()).toHaveText('RS-P09 Référence partie 1 appel SM 1', lu);
  await expect(page.getByRole('table').getByRole('row').last()).toContainText('RS-000001 il y a 30 j', lu);
});

test("un outil venu il y a trois jours sans nommer son IA : rien aujourd'hui, sa carte sur 7 jours", async ({ page, bibliotheque }) => {
  bibliotheque.journal([appel(1, 3 * JOUR, ['SA', 'inconnu', 'carte', 'Choisir un style de carte'], null, ['liste', 'lire', 'ok'], '2 références')]);
  await ouvrir(page, bibliotheque);

  // Aujourd'hui, personne. Mais le journal n'est pas vide : l'écran ne dit pas que personne n'est jamais venu.
  await expect(tuiles(page, 'Les chiffres').nth(0)).toHaveText('📞 Appels 0 1 au total', lu);
  await expect(page.getByRole('region', { name: 'Qui est venu' })).toContainText('Personne sur cette période.');
  await expect(page.getByText("Aucune IA ni aucun outil n'est encore venu.")).toHaveCount(0);

  // Sur 7 jours, sa carte : une IA qui ne s'est pas nommée est dite ainsi, et ne compte pas parmi les IA différentes.
  await page.getByRole('group', { name: 'Période' }).getByRole('button', { name: '7 jours' }).click();
  await expect(tuiles(page, 'Les chiffres').nth(1)).toHaveText('🤖 IA différentes 0', lu);
  await expect(page.getByRole('region', { name: 'Qui est venu' }).getByRole('listitem')).toHaveText(
    ['🗺️ Studio Atlas SA il y a 3 j avec une IA non présentée Choisir un style de carte Rôle map · 1 appel · 📥 2 pris · 📤 0 déposé'],
    lu,
  );
  await expect(page.getByRole('table').getByRole('row').nth(1)).toHaveText('RS-000001 il y a 3 j non présenté SA – 👀 list 2 références ✅ ok', lu);
});

test("l'écran se met à jour tout seul, sans recharger la page", async ({ page, bibliotheque }) => {
  visitee(bibliotheque);
  await page.clock.install({ time: MAINTENANT * 1000 });
  await page.goto((await bibliotheque.ouvrir()) + '/#/code-mode');
  const appels = tuiles(page, 'Les chiffres').nth(0);
  await expect(appels).toHaveText('📞 Appels 4 6 au total', lu);

  bibliotheque.journal([appel(7, 0, SM, 'RS-P02', ['fiche', 'lire', 'ok'], '1 fiche')]);
  await page.clock.fastForward(5000);

  await expect(appels).toHaveText('📞 Appels 5 7 au total', lu);
  await expect(page.getByRole('table').getByRole('row').nth(1)).toContainText("RS-000007 à l'instant", lu);
});

test.describe('en anglais', () => {
  test.use({ francais: false });

  test("l'écran « Code mode » parle anglais, jusqu'à ce que l'appelant a pris", async ({ page, bibliotheque }) => {
    visitee(bibliotheque);
    await ouvrir(page, bibliotheque);

    await expect(page.getByRole('heading', { level: 1, name: 'Code mode' })).toBeVisible();
    await expect(page.getByRole('button', { name: '🔌 Plug in a tool' })).toBeVisible();
    await expect(page.getByRole('group', { name: 'Period' }).getByRole('button')).toHaveText(['Today', '7 days', 'All']);
    await expect(tuiles(page, 'The figures')).toHaveText(
      [
        '📞 Calls 4 6 in total',
        '🤖 Different AIs 2 claude-code, codex',
        '🧩 Tools served 2 SI, SM',
        '📥 Items taken 3 read or found',
        '📤 Files added 0 💡 1 proposal',
        '⛔ Refusals 1 outside their role',
      ],
      lu,
    );
    await expect(page.getByRole('region', { name: 'Who came' }).getByRole('listitem')).toHaveText(
      [
        'Tool not named 2 min ago with codex Gave no reason. Role not said (assistant) · 1 call · 📥 2 taken · 📤 0 added',
        '🎞️ Studio Motion SM 10 min ago with claude-code Choisir un style pour le générique Role animation · 2 calls · 📥 1 taken · 📤 0 added · ⛔ 1',
        '🖼️ Studio Image SI 3 h ago with codex Décrire les images Role pilot · 1 call · 📥 0 taken · 📤 0 added · 💡 1',
      ],
      lu,
    );
    const parReference = page.getByRole('region', { name: 'By reference' });
    await expect(parReference.getByRole('listitem')).toHaveText(['RS-P01 Un port 3 calls SM 2 · SI 1'], lu);
    await expect(parReference).toContainText('📋 No reference (list, help): 1 call');
    await expect(page.getByRole('region', { name: 'The call feed' }).getByRole('row')).toHaveText(
      [
        'Number When AI For Reference Command What it took Result',
        'RS-000006 2 min ago codex not named – 👀 list 2 references ✅ ok',
        'RS-000005 10 min ago claude-code SM RS-P01 ✂️ sort nothing: closed to role animation ⛔ refused',
        'RS-000004 2 h ago claude-code SM RS-P01 👀 show 1 sheet ✅ ok',
        'RS-000003 3 h ago codex SI RS-P01 💡 describe 1 proposal ✅ ok',
      ],
      lu,
    );

    await page.getByRole('group', { name: 'Period' }).getByRole('button', { name: 'All' }).click();
    await expect(parReference.getByRole('listitem').last()).toHaveText('RS-P09 Reference gone 1 call SM 1', lu);
    await expect(page.getByRole('table').getByRole('row').last()).toContainText('RS-000001 30 d ago', lu);
  });

  test("sans journal, l'écran vide parle anglais", async ({ page, bibliotheque }) => {
    await ouvrir(page, bibliotheque);

    await expect(page.getByText('No AI or tool has come yet. Click “🔌 Plug in a tool”, choose the tool and copy the line: its calls will show here.')).toBeVisible();
    await expect(page.getByRole('region', { name: 'Who came' })).toContainText('Nobody in this period.');
    await expect(page.getByRole('region', { name: 'By reference' })).toContainText('No reference touched in this period.');
    await expect(page.getByRole('region', { name: 'The call feed' })).toContainText('No call in this period.');
  });

  test('« Brancher un outil » parle anglais', async ({ page, bibliotheque }) => {
    await ouvrir(page, bibliotheque);
    await page.getByRole('button', { name: '🔌 Plug in a tool' }).click();
    const brancher = page.getByRole('region', { name: 'Plug in a tool' });

    await brancher.getByRole('group', { name: '1. Which tool plugs in' }).getByRole('button', { name: 'Studio Image' }).click();
    await expect(brancher.getByRole('group', { name: '2. Its role' })).toContainText('Reads, to create images.');
    const peut = brancher.getByRole('group', { name: '3. What it can do' });
    await expect(peut).toContainText('11 of 32 commands');
    await expect(peut.getByRole('listitem')).toHaveText([/^👀 Read\s+Allowed\s/, /^💡 Propose\s+Closed\s/, /^📤 Add files\s+Closed\s/, /^✂️ Change the library\s+Closed\s/], lu);
    const ligne = brancher.getByRole('group', { name: '4. Plug it in' });
    await expect(ligne.getByRole('button')).toHaveText(['Copy', 'Copy for Claude Code']);
    await expect(ligne).toContainText('The tool plugs in on this PC only: no open port. With a role that only reads, nothing leaves the PC.');

    await brancher.getByRole('group', { name: '2. Its role' }).getByRole('button', { name: 'assistant' }).click();
    await expect(ligne).toContainText('With this role, the tool can bring videos and images in from the Internet (YouTube, Pinterest, Wikimedia Commons).');

    const roles = brancher.getByRole('group', { name: '2. Its role' });
    const phrases = {
      read: 'Reads the library, nothing else.',
      parallax: 'Reads, to build parallax shots.',
      animation: 'Reads, to animate.',
      map: 'Reads, to draw maps.',
      images: 'Reads, to create images.',
      assistant: 'Reads, proposes texts, and adds videos and images.',
      pilot: 'Everything, including sorting, renaming and removing.',
    };
    for (const [role, phrase] of Object.entries(phrases)) {
      await roles.getByRole('button', { name: role, exact: true }).click();
      await expect(roles.locator('p')).toHaveText(phrase);
    }
  });
});

// C271 : « Brancher un outil ».

test('« Brancher un outil » : choisir l\'outil et son rôle donne la ligne à copier', async ({ page, bibliotheque, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await ouvrir(page, bibliotheque);
  const bouton = page.getByRole('button', { name: '🔌 Brancher un outil' });
  await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  await expect(page.getByRole('region', { name: 'Brancher un outil' })).toHaveCount(0);

  await bouton.click();
  await expect(bouton).toHaveAttribute('aria-expanded', 'true');
  const brancher = page.getByRole('region', { name: 'Brancher un outil' });

  // 1. Les autres outils de la suite. Rien n'est choisi d'avance : la ligne attend.
  const outils = brancher.getByRole('group', { name: '1. Quel outil se branche' });
  await expect(outils.getByRole('button')).toHaveText(
    ['🎬 Studio Vidéo', '📝 Studio Scénario', '🎬 Studio Storyboard', '🖼️ Studio Image', '🎞️ Studio Motion', '🧊 Atelier 3D', '🎙️ Studio Son', '🗺️ Studio Atlas', '🧠 Hub IA'],
    lu,
  );
  await expect(brancher.getByRole('group', { name: '4. Le brancher' })).toHaveCount(0);

  // 2. Choisir l'outil propose le rôle qui lui va d'habitude ; il se change.
  await outils.getByRole('button', { name: 'Studio Image' }).click();
  await expect(outils.getByRole('button', { name: 'Studio Image' })).toHaveAttribute('aria-pressed', 'true');
  const roles = brancher.getByRole('group', { name: '2. Son rôle' });
  await expect(roles.getByRole('button')).toHaveText(['read', 'parallax', 'animation', 'map', 'images', 'assistant', 'pilot']);
  await expect(roles.getByRole('button', { name: 'images' })).toHaveAttribute('aria-pressed', 'true');
  await expect(roles).toContainText('Lit, pour créer des images.');

  // 3. Ce que ce rôle ouvre : les commandes qui lisent, rien d'autre.
  const peut = brancher.getByRole('group', { name: '3. Ce qu\'il peut faire' });
  await expect(peut).toContainText('11 commandes sur 32');
  await expect(peut.getByRole('listitem')).toHaveText(
    [
      '👀 Lire Autorisé list categories images show groups search credits clips status calls roles',
      '💡 Proposer Fermé rate describe group board commons',
      '📤 Déposer Fermé add import batch sync take',
      '✂️ Changer la bibliothèque Fermé sort category provenance rename cut capture transcribe remove link extract tune',
    ],
    lu,
  );

  // 4. La ligne lance le programme qui tourne, avec le rôle et le code de l'outil.
  const ligne = brancher.getByRole('group', { name: '4. Le brancher' });
  await expect(ligne.getByRole('code')).toHaveText(`"${PROGRAMME}" mcp --role images --for SI`);
  await expect(ligne).toContainText("L'outil se branche sur ce PC seulement : aucun port ouvert. Avec un rôle qui ne fait que lire, rien ne sort du PC.");
  await ligne.getByRole('button', { name: 'Copier', exact: true }).click();
  await expect(ligne.getByRole('status')).toHaveText('Copié. Colle la ligne dans un terminal, ou dans les réglages de ton outil.');
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(`"${PROGRAMME}" mcp --role images --for SI`);

  // Un rôle plus ouvert : tout s'ouvre, et l'écran prévient de ce qui peut venir d'Internet.
  await roles.getByRole('button', { name: 'pilot' }).click();
  await expect(roles).toContainText('Tout, y compris ranger, renommer et retirer.');
  await expect(peut).toContainText('32 commandes sur 32');
  await expect(peut.getByRole('listitem')).toHaveText([/Lire\s+Autorisé/, /Proposer\s+Autorisé/, /Déposer\s+Autorisé/, /Changer la bibliothèque\s+Autorisé/], lu);
  await expect(ligne).toContainText("Avec ce rôle, l'outil peut faire venir des vidéos et des images d'Internet (YouTube, Pinterest, Wikimedia Commons).");
  await expect(ligne.getByRole('status')).toHaveCount(0);
  await ligne.getByRole('button', { name: 'Copier pour Claude Code' }).click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(`claude mcp add references-style-si -- "${PROGRAMME}" mcp --role pilot --for SI`);

  // Changer d'outil remet le rôle qui lui va.
  await outils.getByRole('button', { name: 'Studio Motion' }).click();
  await expect(ligne.getByRole('code')).toHaveText(`"${PROGRAMME}" mcp --role animation --for SM`);

  // Chaque rôle a sa phrase : un rôle sans phrase laisserait un blanc.
  const phrases = {
    read: "Lit la bibliothèque, rien d'autre.",
    parallax: 'Lit, pour fabriquer des parallaxes.',
    animation: 'Lit, pour animer.',
    map: 'Lit, pour dessiner des cartes.',
    images: 'Lit, pour créer des images.',
    assistant: 'Lit, propose des textes, et dépose des vidéos et des images.',
    pilot: 'Tout, y compris ranger, renommer et retirer.',
  };
  for (const [role, phrase] of Object.entries(phrases)) {
    await roles.getByRole('button', { name: role, exact: true }).click();
    await expect(roles.locator('p')).toHaveText(phrase);
  }

  // Le bouton referme.
  await bouton.click();
  await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  await expect(brancher).toHaveCount(0);
});

test("quand le navigateur refuse la copie, l'écran dit de copier à la main", async ({ page, bibliotheque }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'clipboard', { value: { writeText: () => Promise.reject(new Error('refusé')) } });
  });
  await ouvrir(page, bibliotheque);
  await page.getByRole('button', { name: '🔌 Brancher un outil' }).click();
  const brancher = page.getByRole('region', { name: 'Brancher un outil' });
  await brancher.getByRole('button', { name: 'Hub IA' }).click();

  await brancher.getByRole('button', { name: 'Copier', exact: true }).click();

  await expect(brancher.getByRole('status')).toHaveText('La copie est refusée ici : sélectionne la ligne et copie-la à la main.');
  await expect(brancher.getByRole('code')).toHaveText(`"${PROGRAMME}" mcp --role assistant --for HI`);
});
