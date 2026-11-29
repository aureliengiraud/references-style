import { Component, computed, inject, signal } from '@angular/core';
import { MatButtonModule } from '@angular/material/button';
import { MatFormFieldModule } from '@angular/material/form-field';
import { MatInputModule } from '@angular/material/input';
import { RouterLink } from '@angular/router';
import { ANCIENNE, Categorie, Coeur, Rangement, adresseImage, compte } from './coeur';
import { Icone } from './icone';

/** L'accueil des références : une carte par catégorie, ce qui reste à ranger, et de quoi créer une catégorie. */
@Component({
  selector: 'app-accueil',
  imports: [RouterLink, MatButtonModule, MatFormFieldModule, MatInputModule, Icone],
  template: `
    <header class="colonne serre">
      <h1>Références</h1>
      <p class="doux">{{ resume() }}</p>
    </header>

    @if (phrase(); as fait) {
      <p role="status" class="fait">{{ fait }}</p>
    }

    <section aria-label="Ajouter une vidéo" class="carte ligne">
      <a matButton="filled" [href]="ancienne"><app-icone nom="plus" matButtonIcon />Ajouter une vidéo</a>
      <p class="doux large">
        Ajouter une vidéo se fait encore sur l'ancienne page. Une fois ajoutée, elle attend ici, dans « À ranger ».
      </p>
    </section>

    <ul aria-label="Les catégories" class="grille">
      @for (c of categories(); track c.nom) {
        <li class="carte colonne">
          <a [routerLink]="['/categorie', c.nom]" class="vignette" [attr.aria-label]="'Ouvrir la catégorie ' + c.titre">
            @if (c.miniature) {
              <img [src]="image(c.miniature)" [alt]="'Miniature de la catégorie ' + c.titre" />
            } @else {
              <app-icone nom="image" />
            }
          </a>
          @if (renomme() === c.nom) {
            <form class="colonne" (submit)="renommer(c, titre.value, $event)">
              <mat-form-field>
                <mat-label>Nouveau nom de {{ c.titre }}</mat-label>
                <input matInput #titre [value]="c.titre" />
              </mat-form-field>
              <div class="ligne">
                <button matButton="filled">Enregistrer</button>
                <button matButton type="button" (click)="renomme.set('')">Annuler</button>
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
                  <span class="puce">Pas encore de dossier</span>
                }
              </p>
            </div>
            <div class="ligne bas">
              <a matButton="tonal" [routerLink]="['/categorie', c.nom]">Ouvrir</a>
              <button matButton type="button" (click)="renomme.set(c.nom)">Renommer</button>
              <a matButton [routerLink]="['/categorie', c.nom]">Changer la miniature</a>
            </div>
          }
        </li>
      }

      <li class="carte pointille colonne">
        <h2>À ranger</h2>
        @if (aRanger(); as n) {
          <p class="doux">
            {{ n > 1 ? n + ' références ne sont' : '1 référence n\\'est' }} encore dans aucune catégorie.
            {{ n > 1 ? 'Elles attendent' : 'Elle attend' }} ici, pas sur l'accueil.
          </p>
          <a matButton="outlined" routerLink="/a-ranger" class="bas">{{ n > 1 ? 'Les ranger' : 'La ranger' }}</a>
        } @else {
          <p class="doux">Tout est rangé.</p>
        }
      </li>

      <li class="carte pointille colonne">
        <h2>Nouvelle catégorie</h2>
        <form class="colonne" (submit)="creer(nom, $event)">
          <mat-form-field>
            <mat-label>Nom de la catégorie</mat-label>
            <input matInput #nom placeholder="Storyboard, lumière, typographie…" />
          </mat-form-field>
          <button matButton="outlined" class="bas">Créer la catégorie</button>
        </form>
      </li>
    </ul>

    <section aria-label="Comment c'est rangé" class="carte teinte colonne">
      <h2>Comment c'est rangé</h2>
      <dl class="lexique">
        <dt>Catégorie</dt>
        <dd>Le premier niveau : Maps, Digital painting, Vidéo. Un nom et une miniature que tu choisis.</dd>
        <dt>Dossier</dt>
        <dd>Dans une catégorie, un sujet : Canal de l'Ourcq dans Vidéo. Une catégorie peut s'en passer.</dd>
        <dt>Provenance</dt>
        <dd>
          Dans un dossier, les images se séparent toutes seules selon d'où elles viennent : Pinterest, d'autres vidéos,
          ton parcours.
        </dd>
      </dl>
      <p class="doux">
        Ranger ne déplace aucun fichier sur ton PC. La catégorie et le dossier sont notés dans la fiche de chaque
        référence.
      </p>
    </section>
  `,
})
export class Accueil {
  private readonly coeur = inject(Coeur);
  private readonly rangement = signal<Rangement>({ categories: [], a_ranger: 0 });
  protected readonly categories = computed(() => this.rangement().categories);
  protected readonly aRanger = computed(() => this.rangement().a_ranger);
  protected readonly resume = computed(() => {
    const { categories, a_ranger } = this.rangement();
    const rangees = categories.reduce((somme, c) => somme + c.nombre, 0);
    return [
      compte(categories.length, 'catégorie') || "Aucune catégorie pour l'instant",
      compte(rangees, 'référence rangée', 'références rangées'),
      a_ranger ? `${a_ranger} à ranger` : '',
    ]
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
    const parts = [
      compte(c.dossiers.length, 'dossier'),
      compte(c.videos, 'vidéo'),
      compte(c.collections, "collection d'images", "collections d'images"),
    ];
    return parts.filter(Boolean).join(' · ') || "Vide pour l'instant";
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
