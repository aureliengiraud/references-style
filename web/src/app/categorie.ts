import { Component, computed, effect, inject, input, signal, untracked } from '@angular/core';
import { MatButtonModule } from '@angular/material/button';
import { MatCheckboxModule } from '@angular/material/checkbox';
import { MatFormFieldModule } from '@angular/material/form-field';
import { MatInputModule } from '@angular/material/input';
import { RouterLink } from '@angular/router';
import { ANCIENNE, Coeur, Rangement, Reference, adresseImage, duree, sansAccent } from './coeur';
import { Icone } from './icone';
import { Langue } from './langue';
import { Mots } from './mots';

const PAQUET = 24;
const NOUVELLE = '+';
type Filtre = { nom: keyof Mots['filtres']; garde: (r: Reference) => boolean };
// « Texte seul » : la vidéo n'est pas sur ce PC, il n'en reste que la fiche et le texte.
const FILTRES: Filtre[] = [
  { nom: 'toutes', garde: () => true },
  { nom: 'videoIci', garde: (r) => r.video },
  { nom: 'texteSeul', garde: (r) => r.plateforme !== 'images' && !r.video },
  { nom: 'sansTexte', garde: (r) => r.plateforme !== 'images' && !r.texte },
];

/** L'intérieur d'une catégorie, ou ce qui reste à ranger : chercher, filtrer, cocher, déplacer, choisir la miniature. */
@Component({
  selector: 'app-categorie',
  imports: [RouterLink, MatButtonModule, MatCheckboxModule, MatFormFieldModule, MatInputModule, Icone],
  template: `
    <nav [attr.aria-label]="m().filDAriane" class="fil">
      <a routerLink="/">{{ m().references }}</a>
      <app-icone nom="suite" />
      <span aria-current="page">{{ titre() }}</span>
    </nav>

    <section [attr.aria-label]="m().laCategorie" class="ligne haut">
      @if (!aRanger()) {
        <div class="vignette petite">
          @if (miniature(); as id) {
            <img [src]="image(id)" [alt]="m().miniatureDeLaCategorie(titre())" />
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
                  <mat-label>{{ m().nouveauNomDe(titre()) }}</mat-label>
                  <input matInput #nouveauTitre [value]="titre()" />
                </mat-form-field>
                <button matButton="filled">{{ m().enregistrer }}</button>
                <button matButton type="button" (click)="reglage.set('')">{{ m().annuler }}</button>
              </form>
            }
            @case ('dossier') {
              <form class="ligne" (submit)="creerDossier(nomDossier.value, $event)">
                <mat-form-field>
                  <mat-label>{{ m().nomDuDossier }}</mat-label>
                  <input matInput #nomDossier [placeholder]="m().exemplesDeDossiers" />
                </mat-form-field>
                <button matButton="filled">{{ m().creerLeDossier }}</button>
                <button matButton type="button" (click)="reglage.set('')">{{ m().annuler }}</button>
              </form>
            }
            @default {
              <div class="ligne">
                <button matButton="outlined" type="button" (click)="reglage.set('titre')">{{ m().renommerLaCategorie }}</button>
                <button matButton="outlined" type="button" (click)="reglage.set('dossier')">{{ m().nouveauDossier }}</button>
              </div>
            }
          }
          <p class="doux">{{ m().pourLaMiniature }}</p>
        }
      </div>
    </section>

    @if (phrase(); as fait) {
      <p role="status" class="fait">{{ fait }}</p>
    }

    @if (references().length) {
      <section [attr.aria-label]="m().trierLesReferences" class="ligne">
        <mat-form-field class="large">
          <mat-label>{{ m().chercherDans(titre()) }}</mat-label>
          <input matInput type="search" [placeholder]="m().chercherQuoi" (input)="chercher($any($event.target).value)" />
        </mat-form-field>
        <fieldset class="ligne">
          <legend class="doux">{{ m().montrer }}</legend>
          @for (f of filtres(); track f.nom; let i = $index) {
            <button type="button" class="filtre" [attr.aria-pressed]="i === filtre()" (click)="filtrer(i)">
              {{ m().filtres[f.nom] }} <span>{{ f.nombre }}</span>
            </button>
          }
        </fieldset>
        @if (gardees().length) {
          <button matButton type="button" (click)="toutCocher()">{{ m().toutCocher(gardees().length) }}</button>
        }
      </section>
    }

    @if (choisies().size; as n) {
      <section [attr.aria-label]="m().lesChoisies" class="carte teinte ligne">
        <strong>{{ m().nChoisies(n) }}</strong>
        <mat-form-field>
          <mat-label>{{ m().deplacerVers }}</mat-label>
          <select matNativeControl #vers (change)="choix.set(vers.value)">
            @for (d of destinations(); track d.valeur) {
              <option [value]="d.valeur" [selected]="d.valeur === destination()">{{ d.nom }}</option>
            }
          </select>
        </mat-form-field>
        @if (destination() === nouvelle) {
          <mat-form-field>
            <mat-label>{{ m().nomDeLaNouvelle }}</mat-label>
            <input matInput #nomNouvelle (input)="nomDeLaNouvelle.set(nomNouvelle.value)" />
          </mat-form-field>
        }
        <button matButton="filled" type="button" (click)="deplacer()">{{ m().deplacer }}</button>
        <button matButton type="button" (click)="choisies.set(aucune)">{{ m().toutDecocher }}</button>
      </section>
    }

    <ul [attr.aria-label]="aRanger() ? m().lesReferencesARanger : m().lesReferencesDe(titre())" class="grille fine">
      @for (r of montrees(); track r.nom) {
        <li class="carte colonne" [class.choisie]="choisies().has(r.nom)">
          <div class="vignette">
            @if (r.image) {
              <img [src]="image(r.image)" [alt]="m().imageDe(r.titre)" loading="lazy" />
            } @else {
              <app-icone nom="image" />
            }
            @if (r.duree) {
              <span class="coin">{{ duree(r.duree) }}</span>
            }
            @if (r.image && r.image === miniature()) {
              <span class="coin haut">{{ m().miniatureDe(titre()) }}</span>
            }
          </div>
          <mat-checkbox [checked]="choisies().has(r.nom)" (change)="cocher(r.nom, $event.checked)">{{ r.titre || r.nom }}</mat-checkbox>
          <p class="ligne">
            @if (r.plateforme === 'images') {
              <span class="puce">{{ m().collectionDImages }}</span>
            } @else {
              <span class="puce" [class.attente]="!r.texte">{{ r.texte ? m().textePret : m().filtres.sansTexte }}</span>
              @if (r.video) {
                <span class="puce bleue">{{ m().filtres.videoIci }}</span>
              } @else if (r.texte) {
                <span class="puce doux">{{ m().filtres.texteSeul }}</span>
              }
            }
            @if (r.dossier && !aRanger()) {
              <a [routerLink]="['/categorie', categorie(), r.dossier]" class="puce bleue"><app-icone nom="dossier" />{{ titreDuDossier(r.dossier) }}</a>
            }
          </p>
          <div class="ligne bas">
            <a matButton [href]="ancienne + '#' + r.nom" [title]="m().anciennePage">{{ m().ouvrir }}</a>
            @if (!aRanger() && r.image && r.image !== miniature()) {
              <button matButton type="button" (click)="regler({ miniature: r.image })">{{ m().enFaireLaMiniature }}</button>
            }
          </div>
        </li>
      }
    </ul>

    @if (!references().length) {
      <p class="doux">{{ aRanger() ? m().toutEstRange : m().categorieVide }}</p>
    } @else if (!gardees().length) {
      <p class="doux">{{ m().rienNeCorrespond }}</p>
    }
    @if (gardees().length > montrees().length) {
      <div class="ligne">
        <p class="doux">{{ m().montreesSur(montrees().length, gardees().length) }}</p>
        <button matButton="outlined" type="button" (click)="paquets.set(paquets() + 1)">{{ m().montrerDePlus(suivantes()) }}</button>
      </div>
    }
    @if (!aRanger()) {
      <p class="doux">{{ m().parLot }}</p>
    }
  `,
})
export class EcranCategorie {
  /** Le nom de la catégorie, pris dans l'adresse ; rien pour « À ranger ». */
  readonly categorie = input<string>();
  private readonly coeur = inject(Coeur);
  protected readonly m = inject(Langue).mots;
  private readonly rangement = signal<Rangement>({ categories: [], a_ranger: 0 });
  protected readonly references = signal<Reference[]>([]);
  protected readonly aRanger = computed(() => !this.categorie());
  private readonly fiche = computed(() => this.rangement().categories.find((c) => c.nom === this.categorie()));
  protected readonly titre = computed(() => (this.aRanger() ? this.m().aRanger : (this.fiche()?.titre ?? this.categorie() ?? '')));
  protected readonly miniature = computed(() => this.fiche()?.miniature ?? null);
  protected readonly dossiers = computed(() => this.fiche()?.dossiers ?? []);
  protected readonly resume = computed(() => {
    const toutes = this.references();
    const videos = toutes.filter((r) => r.plateforme !== 'images');
    const m = this.m();
    const parts = [
      m.nVideos(videos.length),
      m.nCollections(toutes.length - videos.length),
      videos.length ? m.avecLeurTexte(videos.filter((r) => r.texte).length) : '',
      videos.length ? m.avecLeurVideo(videos.filter((r) => r.video).length) : '',
    ];
    return parts.filter(Boolean).join(' · ') || (this.aRanger() ? m.rienARanger : m.aucuneReference);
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
    ...(this.aRanger() ? [] : [{ valeur: '', nom: this.m().aRanger }]),
    { valeur: NOUVELLE, nom: this.m().uneNouvelleCategorie },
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
    const m = this.m();
    this.phrase.set([...fait.creations, fait.ou ? m.rangees(fait.nombre, fait.ou) : m.remises(fait.nombre)].join('\n'));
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
