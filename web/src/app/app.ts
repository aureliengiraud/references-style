import { Component, computed, inject, signal } from '@angular/core';
import { NavigationEnd, NavigationStart, Router, RouterLink, RouterOutlet } from '@angular/router';
import { ANCIENNE, Coeur } from './coeur';
import { Icone } from './icone';
import { Langue } from './langue';

@Component({
  selector: 'app-root',
  imports: [RouterLink, RouterOutlet, Icone],
  template: `
    <header class="barre">
      <a routerLink="/" class="marque"><app-icone nom="references" /> {{ m().titre }}</a>
      <nav [attr.aria-label]="m().rubriques">
        <a routerLink="/" [attr.aria-current]="surCodeMode() ? null : 'page'">{{ m().references }}</a>
        @for (rubrique of rubriques(); track rubrique.adresse) {
          <a [href]="ancienne + rubrique.adresse" [title]="m().anciennePage">{{ rubrique.nom }}</a>
        }
        <a routerLink="/code-mode" [attr.aria-current]="surCodeMode() ? 'page' : null">{{ m().codeMode }}</a>
      </nav>
      <!-- Le bouton porte le nom de l'autre langue, dans cette langue. -->
      <button type="button" class="langue" [attr.lang]="m().code === 'fr' ? 'en' : 'fr'" (click)="langue.basculer()">
        {{ m().autreLangue }}
      </button>
    </header>
    @if (coeur.souci(); as souci) {
      <p role="alert" class="alerte">
        <strong>{{ souci.message }}</strong>
        @if (souci.geste) {
          <span>{{ souci.geste }}</span>
        }
      </p>
    }
    <main class="page"><router-outlet /></main>
  `,
})
export class App {
  protected readonly coeur = inject(Coeur);
  protected readonly langue = inject(Langue);
  protected readonly m = this.langue.mots;
  protected readonly ancienne = ANCIENNE;

  /** Tous les autres écrans sont ceux des références. */
  protected readonly surCodeMode = signal(false);

  constructor() {
    inject(Router).events.subscribe((e) => {
      // Un souci appartient à l'écran où il est arrivé : changer d'écran l'efface.
      if (e instanceof NavigationStart) this.coeur.souci.set(null);
      if (e instanceof NavigationEnd) this.surCodeMode.set(e.urlAfterRedirects.startsWith('/code-mode'));
    });
  }

  // Les rubriques pas encore refaites : elles s'ouvrent dans l'ancienne page.
  protected readonly rubriques = computed(() => [
    { nom: this.m().bibliotheque, adresse: '#/bibliotheque' },
    { nom: this.m().groupes, adresse: '#/groupes' },
    { nom: this.m().planches, adresse: '#/planches' },
  ]);
}
