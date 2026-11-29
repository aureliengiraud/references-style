import { Component, inject, signal } from '@angular/core';
import { Coeur, Rangement } from './coeur';

/** L'accueil des références : une carte par catégorie. */
@Component({
  selector: 'app-accueil',
  template: `<h1>Références</h1>`,
})
export class Accueil {
  private readonly coeur = inject(Coeur);
  protected readonly rangement = signal<Rangement | null>(null);

  constructor() {
    void this.charger();
  }

  private async charger() {
    this.rangement.set(await this.coeur.appeler<Rangement>('categories'));
  }
}
