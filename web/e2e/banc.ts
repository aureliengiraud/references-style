import { test as base } from '@playwright/test';
import { ChildProcess, spawn } from 'node:child_process';
import { appendFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';

const RACINE = resolve(__dirname, '../..');
/**
 * Ce que les essais lancent : le banc d'essai de l'écran (crates/commande/examples/banc_page.rs), que « npm run e2e » vient de
 * fabriquer. Ce n'est pas l'outil, qui n'ouvre aucun port : le banc sert l'écran au navigateur des essais, contre le vrai cœur.
 */
export const PROGRAMME = join(RACINE, 'target', 'debug', 'examples', process.platform === 'win32' ? 'banc_page.exe' : 'banc_page');

// Une vraie petite image (32 × 18, bleue) : le navigateur doit pouvoir l'afficher.
const IMAGE = Buffer.from(
  '/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDABQODxIPDRQSEBIXFRQYHjIhHhwcHj0sLiQySUBMS0dARkVQWnNiUFVtVkVGZIhlbXd7gYKBTmCNl4x9lnN+gXz/2wBDARUXFx4aHjshITt8U0ZTfHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHz/wAARCAASACADASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwDKooor2DygooooAKKKKACiiigD/9k=',
  'base64',
);

/** Une bibliothèque jetable, et le vrai programme lancé dessus. */
export class Bibliotheque {
  readonly racine = mkdtempSync(join(tmpdir(), 'reference-page-'));
  readonly depot = join(this.racine, 'depot');
  readonly videos = join(this.racine, 'videos');
  private programme?: ChildProcess;

  constructor() {
    mkdirSync(join(this.depot, 'references'), { recursive: true });
    mkdirSync(this.videos);
  }

  ecrire(chemin: string, contenu: string | Buffer | object) {
    const fichier = join(this.depot, chemin);
    mkdirSync(dirname(fichier), { recursive: true });
    const brut = typeof contenu === 'string' || Buffer.isBuffer(contenu);
    writeFileSync(fichier, brut ? contenu : JSON.stringify(contenu, null, 2) + '\n');
  }

  lire(chemin: string) {
    return JSON.parse(readFileSync(join(this.depot, chemin), 'utf8'));
  }

  /** Une référence : sa fiche, et ses images gardées s'il y en a. */
  fiche(nom: string, champs: object, images: string[] = []) {
    this.ecrire(`references/${nom}/reference.json`, champs);
    for (const image of images) this.ecrire(`references/${nom}/images/${image}`, IMAGE);
  }

  /** Les catégories, telles que categories.json les garde. */
  categories(liste: object[]) {
    this.ecrire('categories.json', liste);
  }

  /** Le texte d'une vidéo est prêt. */
  texte(nom: string) {
    this.ecrire(`references/${nom}/transcript.md`, `# Transcript : ${nom}\n\nOn part du point A.\n`);
  }

  /** La vidéo est sur ce PC. */
  video(nom: string) {
    mkdirSync(join(this.videos, nom), { recursive: true });
    writeFileSync(join(this.videos, nom, 'video.mkv'), 'vidéo');
  }

  /** Des appels notés dans le journal, comme le programme les écrit : une ligne chacun, à côté des vidéos. */
  journal(appels: object[]) {
    appendFileSync(join(this.videos, 'appels.jsonl'), appels.map((appel) => JSON.stringify(appel) + '\n').join(''));
  }

  /** Lance le banc d'essai sur un port libre et rend l'adresse qu'il annonce. */
  ouvrir(): Promise<string> {
    const programme = spawn(PROGRAMME, ['--port', '0'], {
      env: {
        ...process.env,
        REFERENCES_DEPOT: this.depot,
        REFERENCES_VIDEOS: this.videos,
        REFERENCES_PAGE: join(RACINE, 'web', 'dist'),
        // Ce que le programme publie pour le lanceur de la suite va dans un dossier jetable, jamais dans le vrai.
        SUITE_DOSSIER: join(this.racine, 'suite'),
      },
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    this.programme = programme;
    return new Promise((oui, non) => {
      let dit = '';
      programme.stdout.on('data', (morceau) => {
        dit += morceau;
        if (dit.includes('\n')) oui(dit.trim());
      });
      programme.stderr.on('data', (morceau) => (dit += morceau));
      programme.on('error', non);
      programme.on('exit', () => non(new Error(`La page ne s'est pas ouverte : ${dit}`)));
    });
  }

  fermer() {
    this.programme?.kill();
    rmSync(this.racine, { recursive: true, force: true });
  }
}

export const test = base.extend<{ bibliotheque: Bibliotheque; francais: boolean }>({
  // La page s'ouvre en anglais. Les essais des écrans sont écrits en français : ils le choisissent d'avance,
  // comme le ferait le bouton. Un essai de la langue le refuse : test.use({ francais: false }).
  francais: [true, { option: true }],
  page: async ({ page, francais }, use) => {
    // La fenêtre de l'appli, jouée par le banc : son canal interne mène au vrai programme, et ses images à leur adresse du banc.
    // Ce que l'écran lui envoie est gardé dans « __recus », pour les essais qui le regardent.
    await page.addInitScript(() => {
      const recus: unknown[] = [];
      Object.assign(window, {
        __recus: recus,
        __TAURI__: {
          core: {
            invoke: async (commande: string, envoi: { commande: string; arguments: object; langue: string }) => {
              recus.push([commande, envoi]);
              const reponse = await fetch(`/api/${envoi.commande}`, {
                method: 'POST',
                headers: { 'content-type': 'application/json', 'x-langue': envoi.langue },
                body: JSON.stringify(envoi.arguments),
              });
              const corps = await reponse.json();
              if (reponse.ok) return corps;
              throw corps;
            },
            convertFileSrc: (chemin: string, protocole: string) => {
              recus.push(['convertFileSrc', chemin, protocole]);
              return `/${protocole}/${chemin}`;
            },
          },
        },
      });
    });
    if (francais) {
      await page.addInitScript(() => {
        if (!localStorage.getItem('langue')) localStorage.setItem('langue', 'fr');
      });
    }
    await use(page);
  },
  bibliotheque: async ({}, use) => {
    const bibliotheque = new Bibliotheque();
    await use(bibliotheque);
    bibliotheque.fermer();
  },
});
export { expect } from '@playwright/test';

/** L'ancienne page (l'outil Node), où vivent encore les écrans pas refaits. */
export const ANCIENNE = 'http://127.0.0.1:5199/';
