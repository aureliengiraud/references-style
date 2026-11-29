import { Component, computed, inject, signal } from '@angular/core';
import { MatButtonModule } from '@angular/material/button';
import { MatFormFieldModule } from '@angular/material/form-field';
import { MatInputModule } from '@angular/material/input';
import { RouterLink } from '@angular/router';
import { ANCIENNE, Categorie, Coeur, Rangement, adresseImage } from './coeur';
import { Icone } from './icone';
import { Langue } from './langue';

/** L'accueil des références : une carte par catégorie, ce qui reste à ranger, et de quoi créer une catégorie. */
@Component({
  selector: 'app-accueil',
  imports: [RouterLink, MatButtonModule, MatFormFieldModule, MatInputModule, Icone],
  template: `
    <header class="colonne serre">
      <h1>{{ m().references }}</h1>
      <p class="doux">{{ resume() }}</p>
    </header>

    @if (phrase(); as fait) {
      <p role="status" class="fait">{{ fait }}</p>
    }

    <section [attr.aria-label]="m().ajouterUneVideo" class="carte ligne">
      <a matButton="filled" [href]="ancienne"><app-icone nom="plus" matButtonIcon />{{ m().ajouterUneVideo }}</a>
      <p class="doux large">{{ m().ajouterAilleurs }}</p>
    </section>

    <ul [attr.aria-label]="m().lesCategories" class="grille">
      @for (c of categories(); track c.nom) {
        <li class="carte colonne">
          <a [routerLink]="['/categorie', c.nom]" class="vignette" [attr.aria-label]="m().ouvrirLaCategorie(c.titre)">
            @if (c.miniature) {
              <img [src]="image(c.miniature)" [alt]="m().miniatureDeLaCategorie(c.titre)" />
            } @else {
              <app-icone nom="image" />
            }
          </a>
          @if (renomme() === c.nom) {
            <form class="colonne" (submit)="renommer(c, titre.value, $event)">
              <mat-form-field>
                <mat-label>{{ m().nouveauNomDe(c.titre) }}</mat-label>
                <input matInput #titre [value]="c.titre" />
              </mat-form-field>
              <div class="ligne">
                <button matButton="filled">{{ m().enregistrer }}</button>
                <button matButton type="button" (click)="renomme.set('')">{{ m().annuler }}</button>
              </div>
            </form>
          } @else {
            <div class="colonne serre">
              <h2>{{ c.titre }}</h2>
              <p class="doux">{{ contenu(c) }}</p>
              <p class="ligne">
                @for (d of c.dossiers; track d.nom) {
                  <a [routerLink]="['/categorie', c.nom, d.nom]" class="puce bleue"><app-icone nom="dossier" />{{ d.titre }}</a>
                } @empty {
                  <span class="puce">{{ m().pasDeDossier }}</span>
                }
              </p>
            </div>
            <div class="ligne bas">
              <a matButton="tonal" [routerLink]="['/categorie', c.nom]">{{ m().ouvrir }}</a>
              <button matButton type="button" (click)="renomme.set(c.nom)">{{ m().renommer }}</button>
              <a matButton [routerLink]="['/categorie', c.nom]">{{ m().changerLaMiniature }}</a>
            </div>
          }
        </li>
      }

      <li class="carte pointille colonne">
        <h2>{{ m().aRanger }}</h2>
        @if (aRanger(); as n) {
          <p class="doux">{{ m().pasEncoreRangees(n) }}</p>
          <a matButton="outlined" routerLink="/a-ranger" class="bas">{{ m().lesRanger(n) }}</a>
        } @else {
          <p class="doux">{{ m().toutEstRange }}</p>
        }
      </li>

      <li class="carte pointille colonne">
        <h2>{{ m().nouvelleCategorie }}</h2>
        <form class="colonne" (submit)="creer(nom, $event)">
          <mat-form-field>
            <mat-label>{{ m().nomDeLaCategorie }}</mat-label>
            <input matInput #nom [placeholder]="m().exemplesDeCategories" />
          </mat-form-field>
          <button matButton="outlined" class="bas">{{ m().creerLaCategorie }}</button>
        </form>
      </li>
    </ul>

    <section [attr.aria-label]="m().commentCestRange" class="carte teinte colonne">
      <h2>{{ m().commentCestRange }}</h2>
      <dl class="lexique">
        <dt>{{ m().categorie }}</dt>
        <dd>{{ m().categorieExpliquee }}</dd>
        <dt>{{ m().dossier }}</dt>
        <dd>{{ m().dossierExplique }}</dd>
        <dt>{{ m().provenance }}</dt>
        <dd>{{ m().provenanceExpliquee }}</dd>
      </dl>
      <p class="doux">{{ m().rangerNeDeplaceRien }}</p>
    </section>
  `,
})
export class Accueil {
  private readonly coeur = inject(Coeur);
  protected readonly m = inject(Langue).mots;
  private readonly rangement = signal<Rangement>({ categories: [], a_ranger: 0 });
  protected readonly categories = computed(() => this.rangement().categories);
  protected readonly aRanger = computed(() => this.rangement().a_ranger);
  protected readonly resume = computed(() => {
    const { categories, a_ranger } = this.rangement();
    const rangees = categories.reduce((somme, c) => somme + c.nombre, 0);
    const m = this.m();
    return [m.nCategories(categories.length) || m.aucuneCategorie, m.nRangees(rangees), a_ranger ? m.nARanger(a_ranger) : '']
      .filter(Boolean)
      .join(' · ');
  });
  /** La catégorie en train d'être renommée, par son nom. */
  protected readonly renomme = signal('');
  /** Ce que le dernier geste a fait, tel que le cœur le dit. */
  protected readonly phrase = signal('');
  protected readonly ancienne = ANCIENNE;
  protected readonly image = adresseImage;

  constructor() {
    void this.charger();
  }

  protected contenu(c: Categorie) {
    const m = this.m();
    const parts = [m.nDossiers(c.dossiers.length), m.nVideos(c.videos), m.nCollections(c.collections)];
    return parts.filter(Boolean).join(' · ') || m.videPourLInstant;
  }

  protected async renommer(c: Categorie, titre: string, envoi: Event) {
    envoi.preventDefault();
    if (await this.regler({ chemin: c.nom, titre })) this.renomme.set('');
  }

  protected async creer(champ: HTMLInputElement, envoi: Event) {
    envoi.preventDefault();
    if (champ.value.trim() && (await this.regler({ chemin: champ.value }))) champ.value = '';
  }

  private async regler(reglage: { chemin: string; titre?: string }) {
    const fait = await this.coeur.appeler<{ phrase: string }>('categorie', reglage);
    this.phrase.set(fait?.phrase ?? '');
    if (fait) await this.charger();
    return Boolean(fait);
  }

  private async charger() {
    const rangement = await this.coeur.appeler<Rangement>('categories');
    if (rangement) this.rangement.set(rangement);
  }
}
