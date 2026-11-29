import { Component, computed, effect, inject, input, signal, untracked } from '@angular/core';
import { MatButtonModule } from '@angular/material/button';
import { RouterLink } from '@angular/router';
import { ANCIENNE, Coeur, Rang, Rangement, Reference, adresseImage, duree } from './coeur';
import { Icone } from './icone';
import { Langue } from './langue';

const VISIBLES = 12;
type Image = { id: string; fichier: string; reference: Reference | undefined; origine: string; seule: boolean };
type Collection = { nom: string; titre: string; nombre: number };
type RangMontre = { source: string; titre: string; ancre: string; aide: string; images: Image[]; collections: Collection[] };

/** « 002m14s.jpg » est l'image de la vidéo à 2:14 ; une photo ajoutée n'a pas de moment. */
const moment = (fichier: string) => {
  const m = /^(\d+)m(\d+)s/.exec(fichier);
  return m ? `${Number(m[1])}:${m[2]}` : '';
};

/** Un dossier : ses vidéos de référence, puis ses images, rangées selon d'où elles viennent. */
@Component({
  selector: 'app-dossier',
  imports: [RouterLink, MatButtonModule, Icone],
  template: `
    <nav [attr.aria-label]="m().filDAriane" class="fil">
      <a routerLink="/">{{ m().references }}</a>
      <app-icone nom="suite" />
      <a [routerLink]="['/categorie', categorie()]">{{ titreCategorie() }}</a>
      <app-icone nom="suite" />
      <span aria-current="page">{{ titre() }}</span>
    </nav>

    <section [attr.aria-label]="m().leDossier" class="colonne">
      <h1>{{ titre() }}</h1>
      <p class="doux">{{ resume() }}</p>
      <nav [attr.aria-label]="m().allerAUneProvenance" class="ligne">
        <a href="{{ adresse() }}#videos" (click)="aller('videos', $event)" class="filtre">{{ m().videosDeReference }} <span>{{ videos().length }}</span></a>
        @for (r of rangs(); track r.source) {
          <a href="{{ adresse() }}#{{ r.ancre }}" (click)="aller(r.ancre, $event)" class="filtre">{{ r.titre }} <span>{{ r.images.length }}</span></a>
        }
      </nav>
    </section>

    @if (phrase(); as fait) {
      <p role="status" class="fait">{{ fait }}</p>
    }

    <section id="videos" aria-labelledby="t-videos" class="colonne">
      <div class="entre">
        <div>
          <h2 id="t-videos">{{ m().videosDeReference }}</h2>
          <p class="doux">{{ videos().length ? m().dontTuAimesLeStyle(videos().length) : m().aucuneVideoIci }}</p>
        </div>
        <a matButton="outlined" [href]="ancienne" [title]="m().anciennePage"><app-icone nom="plus" matButtonIcon />{{ m().ajouterUneVideo }}</a>
      </div>
      <ul class="grille fine">
        @for (v of videos(); track v.nom) {
          <li class="colonne serre">
            <a [href]="ancienne + '#' + v.nom" class="vignette" [attr.aria-label]="m().ouvrirLaVideo(v.titre)" [title]="m().anciennePage">
              @if (v.image) {
                <img [src]="image(v.image)" alt="" loading="lazy" />
              } @else {
                <app-icone nom="image" />
              }
              @if (v.duree) {
                <span class="coin">{{ duree(v.duree) }}</span>
              }
            </a>
            <span>{{ v.titre }}</span>
          </li>
        }
      </ul>
    </section>

    @for (r of rangs(); track r.source) {
      <section [id]="r.ancre" [attr.aria-labelledby]="'t-' + r.ancre" class="colonne">
        <div>
          <h2 [id]="'t-' + r.ancre">{{ r.titre }}</h2>
          <p class="doux">{{ r.aide }}</p>
        </div>
        @for (c of r.collections; track c.nom) {
          <p class="ligne">
            <span>{{ m().collection(true) }}<a [href]="ancienne + '#' + c.nom" [title]="m().anciennePage">{{ c.titre }}</a>{{ m().collection(false) }}{{ m().nImages(c.nombre) }}</span>
            <select class="menu" [attr.aria-label]="m().deplacerLaCollection(c.titre)" (change)="changerDeRang(c.nom, $any($event.target))">
              <option value="" selected>{{ m().deplacerLaCollectionVers }}</option>
              @for (s of autresSources(r.source); track s.source) {
                <option [value]="s.source">{{ s.titre }}</option>
              }
            </select>
          </p>
        }
        <ul class="grille images">
          @for (i of ouverts().has(r.source) ? r.images : r.images.slice(0, visibles); track i.id) {
            <li class="colonne serre">
              <div class="vignette" [class.haute]="r.source === 'pinterest'">
                <img [src]="image(i.id)" [alt]="m().imageVenantDe(i.origine)" loading="lazy" />
              </div>
              @if (i.seule || r.source === 'video' || r.collections.length > 1) {
                <a [href]="ancienne + '#' + (i.reference?.nom ?? '')" class="doux" [title]="m().anciennePage">{{ i.origine }}</a>
              }
              @if (i.seule) {
                <select class="menu" [attr.aria-label]="m().deplacerLImage(i.fichier)" (change)="changerDeRang(i.id, $any($event.target))">
                  <option value="" selected>{{ m().deplacerVersMenu }}</option>
                  @for (s of autresSources(r.source); track s.source) {
                    <option [value]="s.source">{{ s.titre }}</option>
                  }
                </select>
              }
            </li>
          }
        </ul>
        @if (r.images.length > visibles && !ouverts().has(r.source)) {
          <button matButton="outlined" type="button" class="bas" (click)="ouvrir(r.source)">{{ m().voirLesImages(r.images.length) }}</button>
        }
      </section>
    }

    <p class="doux">{{ m().provenanceTouteSeule }}</p>
  `,
})
export class EcranDossier {
  readonly categorie = input.required<string>();
  readonly dossier = input.required<string>();
  private readonly coeur = inject(Coeur);
  protected readonly m = inject(Langue).mots;
  private readonly rangement = signal<Rangement>({ categories: [], a_ranger: 0 });
  private readonly references = signal<Reference[]>([]);
  private readonly parSource = signal<Rang[]>([]);

  private readonly ficheCategorie = computed(() => this.rangement().categories.find((c) => c.nom === this.categorie()));
  private readonly fiche = computed(() => this.ficheCategorie()?.dossiers.find((d) => d.nom === this.dossier()));
  protected readonly titreCategorie = computed(() => this.ficheCategorie()?.titre ?? this.categorie());
  protected readonly titre = computed(() => this.fiche()?.titre ?? this.dossier());
  protected readonly adresse = computed(() => `#/categorie/${this.categorie()}/${this.dossier()}`);
  protected readonly videos = computed(() => this.references().filter((r) => r.plateforme !== 'images'));
  protected readonly resume = computed(() => {
    const f = this.fiche();
    const m = this.m();
    const parts = f ? [m.nVideos(f.videos), m.nCollections(f.collections), m.nImages(f.images)] : [];
    return m.resumeDuDossier(this.titreCategorie(), parts.filter(Boolean).join(' · '));
  });
  protected readonly rangs = computed<RangMontre[]>(() => {
    const fiches = new Map(this.references().map((r) => [r.nom, r]));
    const m = this.m();
    return this.parSource().map((rang) => {
      const images = (rang.images ?? []).map((id): Image => {
        const [nom, fichier] = id.split('/');
        const reference = fiches.get(nom);
        const quand = rang.source === 'video' ? moment(fichier) : '';
        return {
          id,
          fichier,
          reference,
          origine: [reference?.titre || nom, quand].filter(Boolean).join(' · '),
          // Une photo ajoutée à une vidéo change de rang seule ; une image tirée de la vidéo ne bouge pas.
          seule: reference?.plateforme !== 'images' && rang.source !== 'video',
        };
      });
      const collections = [...new Set(images.filter((i) => i.reference?.plateforme === 'images').map((i) => i.reference!))].map(
        (c): Collection => ({ nom: c.nom, titre: c.titre || c.nom, nombre: images.filter((i) => i.reference === c).length }),
      );
      const n = images.length;
      const sources = new Set(images.map((i) => i.reference?.nom)).size;
      const aide = !n ? m.aucuneImage : rang.source === 'video' ? m.aideVideo(n, sources) : rang.source === 'moi' ? m.aideMoi(n) : `${m.nImages(n)}.`;
      // Les rangs toujours montrés portent le nom de la maquette ; les autres n'apparaissent que s'ils ont des images.
      return { source: rang.source, titre: m.titresDesRangs[rang.source] ?? m.imagesDe(m.sources[rang.source] ?? rang.titre), ancre: `rang-${rang.source}`, aide, images, collections };
    });
  });
  /** Les rangs dont on a demandé toutes les images. */
  protected readonly ouverts = signal<ReadonlySet<string>>(new Set());
  protected readonly phrase = signal('');
  protected readonly visibles = VISIBLES;
  protected readonly ancienne = ANCIENNE;
  protected readonly image = adresseImage;
  protected readonly duree = duree;

  constructor() {
    effect(() => {
      this.categorie();
      this.dossier();
      untracked(() => {
        this.references.set([]);
        this.parSource.set([]);
        this.phrase.set('');
        void this.charger();
      });
    });
  }

  /** Les rangs où une image peut aller : tous sauf le sien, et sauf « autres vidéos », qui ne se choisit pas. */
  protected autresSources(source: string) {
    return ['pinterest', 'moi', 'midjourney', 'web', 'fichier'].filter((s) => s !== source).map((s) => ({ source: s, titre: this.m().sources[s] }));
  }

  protected ouvrir(source: string) {
    this.ouverts.set(new Set([...this.ouverts(), source]));
  }

  /** Descend jusqu'à un rang sans changer l'adresse (elle porte déjà le # de l'écran). */
  protected aller(ancre: string, clic: Event) {
    clic.preventDefault();
    document.getElementById(ancre)?.scrollIntoView({ behavior: 'smooth' });
  }

  protected async changerDeRang(cible: string, menu: HTMLSelectElement) {
    const source = menu.value;
    menu.value = '';
    if (!source) return;
    const fait = await this.coeur.appeler<{ nombre: number; rang: string }>('provenance', { cibles: [cible], source });
    if (!fait) return;
    this.phrase.set(this.m().passeDans(fait.nombre, this.m().sources[source] ?? fait.rang));
    await this.charger();
  }

  private async charger() {
    const dans = `${this.categorie()}/${this.dossier()}`;
    const [rangement, liste, nombres] = await Promise.all([
      this.coeur.appeler<Rangement>('categories'),
      this.coeur.appeler<{ references: Reference[] }>('liste', { dans }),
      this.coeur.appeler<{ rangs: Rang[] }>('images', { dans }),
    ]);
    if (rangement) this.rangement.set(rangement);
    if (!liste || !nombres) return;
    // Le cœur donne d'abord les nombres, puis les noms d'un rang à la fois : seuls les rangs qui ont des images sont demandés.
    const rangs = await Promise.all(
      nombres.rangs.map(async (rang) =>
        rang.nombre ? ((await this.coeur.appeler<{ rangs: Rang[] }>('images', { dans, source: rang.source }))?.rangs[0] ?? rang) : rang,
      ),
    );
    this.references.set(liste.references);
    this.parSource.set(rangs);
  }
}
