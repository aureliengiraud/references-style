import { Component, inject } from '@angular/core';
import { NavigationStart, Router, RouterLink, RouterOutlet } from '@angular/router';
import { ANCIENNE, Coeur } from './coeur';
import { Icone } from './icone';

@Component({
  selector: 'app-root',
  imports: [RouterLink, RouterOutlet, Icone],
  template: `
    <header class="barre">
      <a routerLink="/" class="marque"><app-icone nom="references" /> Références de style</a>
      <nav aria-label="Rubriques">
        <a routerLink="/" aria-current="page">Références</a>
        @for (rubrique of rubriques; track rubrique.nom) {
          <a [href]="ancienne + rubrique.adresse" title="Encore sur l'ancienne page">{{
            rubrique.nom
          }}</a>
        }
      </nav>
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
  protected readonly ancienne = ANCIENNE;

  constructor() {
    // Un souci appartient à l'écran où il est arrivé : changer d'écran l'efface.
    inject(Router).events.subscribe((e) => e instanceof NavigationStart && this.coeur.souci.set(null));
  }

  // Les rubriques pas encore refaites : elles s'ouvrent dans l'ancienne page.
  protected readonly rubriques = [
    { nom: 'Bibliothèque', adresse: '#/bibliotheque' },
    { nom: 'Groupes', adresse: '#/groupes' },
    { nom: 'Planches', adresse: '#/planches' },
  ];
}
