import { Component, computed, effect, inject, input, signal, untracked } from '@angular/core';
import { MatButtonModule } from '@angular/material/button';
import { MatCheckboxModule } from '@angular/material/checkbox';
import { MatFormFieldModule } from '@angular/material/form-field';
import { MatInputModule } from '@angular/material/input';
import { RouterLink } from '@angular/router';
import { ANCIENNE, Coeur, Rangement, Reference, adresseImage, compte, duree, sansAccent } from './coeur';
import { Icone } from './icone';

const PAQUET = 24;
const NOUVELLE = '+';
type Filtre = { nom: string; garde: (r: Reference) => boolean };
// « Texte seul » : la vidéo n'est pas sur ce PC, il n'en reste que la fiche et le texte.
const FILTRES: Filtre[] = [
  { nom: 'Toutes', garde: () => true },
  { nom: 'Vidéo sur ce PC', garde: (r) => r.video },
  { nom: 'Texte seul', garde: (r) => r.plateforme !== 'images' && !r.video },
  { nom: 'Pas encore de texte', garde: (r) => r.plateforme !== 'images' && !r.texte },
];

/** L'intérieur d'une catégorie, ou ce qui reste à ranger : chercher, filtrer, cocher, déplacer, choisir la miniature. */
@Component({
  selector: 'app-categorie',
  imports: [RouterLink, MatButtonModule, MatCheckboxModule, MatFormFieldModule, MatInputModule, Icone],
  template: `
    <nav aria-label="Fil d'Ariane" class="fil">
      <a routerLink="/">Références</a>
      <app-icone nom="suite" />
      <span aria-current="page">{{ titre() }}</span>
    </nav>

    <section aria-label="La catégorie" class="ligne haut">
      @if (!aRanger()) {
        <div class="vignette petite">
          @if (miniature(); as id) {
            <img [src]="image(id)" [alt]="'Miniature de la catégorie ' + titre()" />
          } @else {
            <app-icone nom="image" />
          }
        </div>
      }
      <div class="colonne large">
        <h1>{{ titre() }}</h1>
        <p class="doux">{{ resume() }}</p>
        @if (!aRanger()) {
          @if (dossiers().length) {
            <p class="ligne">
              @for (d of dossiers(); track d.nom) {
                <a [routerLink]="['/categorie', categorie(), d.nom]" class="puce bleue"><app-icone nom="dossier" />{{ d.titre }}</a>
              }
            </p>
          }
          @switch (reglage()) {
            @case ('titre') {
              <form class="ligne" (submit)="regler({ titre: nouveauTitre.value }, $event)">
                <mat-form-field>
                  <mat-label>Nouveau nom de {{ titre() }}</mat-label>
                  <input matInput #nouveauTitre [value]="titre()" />
                </mat-form-field>
                <button matButton="filled">Enregistrer</button>
                <button matButton type="button" (click)="reglage.set('')">Annuler</button>
              </form>
            }
            @case ('dossier') {
              <form class="ligne" (submit)="creerDossier(nomDossier.value, $event)">
                <mat-form-field>
                  <mat-label>Nom du dossier</mat-label>
                  <input matInput #nomDossier placeholder="Un sujet : un film, un lieu, une série…" />
                </mat-form-field>
                <button matButton="filled">Créer le dossier</button>
                <button matButton type="button" (click)="reglage.set('')">Annuler</button>
              </form>
            }
            @default {
              <div class="ligne">
                <button matButton="outlined" type="button" (click)="reglage.set('titre')">Renommer la catégorie</button>
                <button matButton="outlined" type="button" (click)="reglage.set('dossier')">Nouveau dossier</button>
              </div>
            }
          }
          <p class="doux">Pour la miniature : choisis-la dans la liste, avec « En faire la miniature ».</p>
        }
      </div>
    </section>

    @if (phrase(); as fait) {
      <p role="status" class="fait">{{ fait }}</p>
    }

    @if (references().length) {
      <section aria-label="Trier les références" class="ligne">
        <mat-form-field class="large">
          <mat-label>Chercher dans {{ titre() }}</mat-label>
          <input matInput type="search" placeholder="Un mot du titre, de l'auteur ou de la série" (input)="chercher($any($event.target).value)" />
        </mat-form-field>
        <fieldset class="ligne">
          <legend class="doux">Montrer</legend>
          @for (f of filtres(); track f.nom; let i = $index) {
            <button type="button" class="filtre" [attr.aria-pressed]="i === filtre()" (click)="filtrer(i)">
              {{ f.nom }} <span>{{ f.nombre }}</span>
            </button>
          }
        </fieldset>
        @if (gardees().length) {
          <button matButton type="button" (click)="toutCocher()">Tout cocher ({{ gardees().length }})</button>
        }
      </section>
    }

    @if (choisies().size; as n) {
      <section aria-label="Les références choisies" class="carte teinte ligne">
        <strong>{{ n > 1 ? n + ' références choisies' : '1 référence choisie' }}</strong>
        <mat-form-field>
          <mat-label>Déplacer vers</mat-label>
          <select matNativeControl #vers (change)="choix.set(vers.value)">
            @for (d of destinations(); track d.valeur) {
              <option [value]="d.valeur" [selected]="d.valeur === destination()">{{ d.nom }}</option>
            }
          </select>
        </mat-form-field>
        @if (destination() === nouvelle) {
          <mat-form-field>
            <mat-label>Nom de la nouvelle catégorie</mat-label>
            <input matInput #nomNouvelle (input)="nomDeLaNouvelle.set(nomNouvelle.value)" />
          </mat-form-field>
        }
        <button matButton="filled" type="button" (click)="deplacer()">Déplacer</button>
        <button matButton type="button" (click)="choisies.set(aucune)">Tout décocher</button>
      </section>
    }

    <ul [attr.aria-label]="aRanger() ? 'Les références à ranger' : 'Les références de ' + titre()" class="grille fine">
      @for (r of montrees(); track r.nom) {
        <li class="carte colonne" [class.choisie]="choisies().has(r.nom)">
          <div class="vignette">
            @if (r.image) {
              <img [src]="image(r.image)" [alt]="'Image de « ' + r.titre + ' »'" loading="lazy" />
            } @else {
              <app-icone nom="image" />
            }
            @if (r.duree) {
              <span class="coin">{{ duree(r.duree) }}</span>
            }
            @if (r.image && r.image === miniature()) {
              <span class="coin haut">Miniature de {{ titre() }}</span>
            }
          </div>
          <mat-checkbox [checked]="choisies().has(r.nom)" (change)="cocher(r.nom, $event.checked)">{{ r.titre || r.nom }}</mat-checkbox>
          <p class="ligne">
            @if (r.plateforme === 'images') {
              <span class="puce">Collection d'images</span>
            } @else {
              <span class="puce" [class.attente]="!r.texte">{{ r.texte ? 'Texte prêt' : 'Pas encore de texte' }}</span>
              @if (r.video) {
                <span class="puce bleue">Vidéo sur ce PC</span>
              } @else if (r.texte) {
                <span class="puce doux">Texte seul</span>
              }
            }
            @if (r.dossier && !aRanger()) {
              <a [routerLink]="['/categorie', categorie(), r.dossier]" class="puce bleue"><app-icone nom="dossier" />{{ titreDuDossier(r.dossier) }}</a>
            }
          </p>
          <div class="ligne bas">
            <a matButton [href]="ancienne + '#' + r.nom" title="Encore sur l'ancienne page">Ouvrir</a>
            @if (!aRanger() && r.image && r.image !== miniature()) {
              <button matButton type="button" (click)="regler({ miniature: r.image })">En faire la miniature</button>
            }
          </div>
        </li>
      }
    </ul>

    @if (!references().length) {
      <p class="doux">{{ aRanger() ? 'Tout est rangé.' : "Cette catégorie est vide pour l'instant." }}</p>
    } @else if (!gardees().length) {
      <p class="doux">Rien ne correspond.</p>
    }
    @if (gardees().length > montrees().length) {
      <div class="ligne">
        <p class="doux">{{ montrees().length }} références montrées sur {{ gardees().length }}.</p>
        <button matButton="outlined" type="button" (click)="paquets.set(paquets() + 1)">Montrer {{ suivantes() }} de plus</button>
      </div>
    }
    @if (!aRanger()) {
      <p class="doux">
        Une vidéo ajoutée par lot arrive directement dans sa catégorie, sans passer par l'accueil. Sa série reste notée
        dans sa fiche : tape son nom dans la recherche pour la retrouver.
      </p>
    }
  `,
})
export class EcranCategorie {
  /** Le nom de la catégorie, pris dans l'adresse ; rien pour « À ranger ». */
  readonly categorie = input<string>();
  private readonly coeur = inject(Coeur);
  private readonly rangement = signal<Rangement>({ categories: [], a_ranger: 0 });
  protected readonly references = signal<Reference[]>([]);
  protected readonly aRanger = computed(() => !this.categorie());
  private readonly fiche = computed(() => this.rangement().categories.find((c) => c.nom === this.categorie()));
  protected readonly titre = computed(() => (this.aRanger() ? 'À ranger' : (this.fiche()?.titre ?? this.categorie() ?? '')));
  protected readonly miniature = computed(() => this.fiche()?.miniature ?? null);
  protected readonly dossiers = computed(() => this.fiche()?.dossiers ?? []);
  protected readonly resume = computed(() => {
    const toutes = this.references();
    const videos = toutes.filter((r) => r.plateforme !== 'images');
    const parts = [
      compte(videos.length, 'vidéo'),
      compte(toutes.length - videos.length, "collection d'images", "collections d'images"),
      videos.length ? `${videos.filter((r) => r.texte).length} avec leur texte` : '',
      videos.length ? `${videos.filter((r) => r.video).length} avec leur vidéo sur ce PC` : '',
    ];
    return parts.filter(Boolean).join(' · ') || (this.aRanger() ? 'Rien à ranger.' : 'Aucune référence.');
  });

  protected readonly filtre = signal(0);
  private readonly mots = signal('');
  protected readonly paquets = signal(1);
  protected readonly filtres = computed(() => FILTRES.map((f) => ({ nom: f.nom, nombre: this.references().filter(f.garde).length })));
  protected readonly gardees = computed(() => {
    const mots = sansAccent(this.mots()).split(/\s+/).filter(Boolean);
    return this.references()
      .filter(FILTRES[this.filtre()].garde)
      .filter((r) => {
        const texte = sansAccent(`${r.titre} ${r.auteur} ${r.serie}`);
        return mots.every((mot) => texte.includes(mot));
      });
  });
  protected readonly montrees = computed(() => this.gardees().slice(0, this.paquets() * PAQUET));
  protected readonly suivantes = computed(() => Math.min(PAQUET, this.gardees().length - this.montrees().length));

  protected readonly aucune: ReadonlySet<string> = new Set();
  protected readonly choisies = signal(this.aucune);
  /** Où peuvent aller les références cochées : les autres catégories, les dossiers, « À ranger », une catégorie à créer. */
  protected readonly destinations = computed(() => [
    ...this.rangement().categories.flatMap((c) => [
      ...(c.nom === this.categorie() ? [] : [{ valeur: c.nom, nom: c.titre }]),
      ...c.dossiers.map((d) => ({ valeur: `${c.nom}/${d.nom}`, nom: `${c.titre} › ${d.titre}` })),
    ]),
    ...(this.aRanger() ? [] : [{ valeur: '', nom: 'À ranger' }]),
    { valeur: NOUVELLE, nom: 'Une nouvelle catégorie…' },
  ]);
  /** La destination choisie dans le menu ; sans choix encore, c'est la première de la liste, celle que le menu montre. */
  protected readonly choix = signal<string | null>(null);
  protected readonly destination = computed(() => this.choix() ?? this.destinations()[0].valeur);
  protected readonly nomDeLaNouvelle = signal('');
  protected readonly nouvelle = NOUVELLE;

  /** Ce qui est en train d'être réglé : le titre de la catégorie, ou un nouveau dossier. */
  protected readonly reglage = signal<'' | 'titre' | 'dossier'>('');
  protected readonly phrase = signal('');
  protected readonly ancienne = ANCIENNE;
  protected readonly image = adresseImage;
  protected readonly duree = duree;

  constructor() {
    // Une autre catégorie dans l'adresse : on repart de zéro.
    effect(() => {
      this.categorie();
      untracked(() => {
        this.references.set([]);
        this.choisies.set(this.aucune);
        this.phrase.set('');
        this.filtre.set(0);
        this.mots.set('');
        this.paquets.set(1);
        void this.charger();
      });
    });
  }

  protected titreDuDossier(nom: string) {
    return this.dossiers().find((d) => d.nom === nom)?.titre ?? nom;
  }

  protected chercher(mots: string) {
    this.mots.set(mots);
    this.paquets.set(1);
  }

  protected filtrer(i: number) {
    this.filtre.set(i);
    this.paquets.set(1);
  }

  protected cocher(nom: string, oui: boolean) {
    const choisies = new Set(this.choisies());
    if (oui) choisies.add(nom);
    else choisies.delete(nom);
    this.choisies.set(choisies);
  }

  /** Coche tout ce que la recherche et le filtre ont gardé, pas seulement le paquet montré. */
  protected toutCocher() {
    this.choisies.set(new Set([...this.choisies(), ...this.gardees().map((r) => r.nom)]));
  }

  protected async deplacer() {
    const dans = this.destination() === NOUVELLE ? this.nomDeLaNouvelle().trim() : this.destination();
    if (this.destination() === NOUVELLE && !dans) return;
    const fait = await this.coeur.appeler<{ nombre: number; ou: string | null; creations: string[] }>('ranger', {
      noms: [...this.choisies()],
      dans,
    });
    if (!fait) return;
    const s = fait.nombre > 1 ? 's' : '';
    const combien = `${fait.nombre} référence${s}`;
    this.phrase.set([...fait.creations, fait.ou ? `${combien} rangée${s} dans ${fait.ou}` : `${combien} remise${s} à ranger`].join('\n'));
    this.choisies.set(this.aucune);
    this.choix.set(null);
    this.nomDeLaNouvelle.set('');
    await this.charger();
  }

  protected async creerDossier(nom: string, envoi: Event) {
    envoi.preventDefault();
    if (nom.trim()) await this.regler({}, undefined, `${this.categorie()}/${nom}`);
  }

  /** Change le titre ou la miniature de la catégorie, ou lui crée un dossier (un autre chemin, sans réglage). */
  protected async regler(reglage: { titre?: string; miniature?: string }, envoi?: Event, chemin = this.categorie()) {
    envoi?.preventDefault();
    const fait = await this.coeur.appeler<{ phrase: string }>('categorie', { chemin, ...reglage });
    if (!fait) return;
    this.phrase.set(fait.phrase);
    this.reglage.set('');
    await this.charger();
  }

  private async charger() {
    const nom = this.categorie();
    const [rangement, liste] = await Promise.all([
      this.coeur.appeler<Rangement>('categories'),
      this.coeur.appeler<{ references: Reference[] }>('liste', nom ? { dans: nom } : { a_ranger: true }),
    ]);
    if (rangement) this.rangement.set(rangement);
    if (liste) this.references.set(liste.references);
  }
}
