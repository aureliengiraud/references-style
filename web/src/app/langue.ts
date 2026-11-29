import { Injectable, computed, effect, signal } from '@angular/core';
import { EN, FR, Mots } from './mots';

const CLE = 'langue';

/** Le choix gardé sur ce PC ; sans choix, l'anglais. Un navigateur qui refuse de garder quoi que ce soit reste en anglais. */
function gardee(): 'fr' | 'en' {
  try {
    return localStorage.getItem(CLE) === 'fr' ? 'fr' : 'en';
  } catch {
    return 'en';
  }
}

/** La langue de la page : l'anglais d'abord, le français par le bouton. Les écrans lisent leurs mots ici. */
@Injectable({ providedIn: 'root' })
export class Langue {
  private readonly code = signal(gardee());
  readonly mots = computed<Mots>(() => (this.code() === 'fr' ? FR : EN));

  constructor() {
    // Le titre de l'onglet et la langue annoncée aux lecteurs d'écran suivent.
    effect(() => {
      document.documentElement.lang = this.code();
      document.title = this.mots().titre;
    });
  }

  basculer() {
    this.code.set(this.code() === 'fr' ? 'en' : 'fr');
    try {
      localStorage.setItem(CLE, this.code());
    } catch {
      // Le choix vaut au moins jusqu'à la fermeture de la page.
    }
  }
}
