import { Injectable, signal } from '@angular/core';

// Ce que le cœur Rust répond à la page : les formes de « reference schema » (crates/coeur/src/api.rs).
export type Contenu = {
  nom: string;
  titre: string;
  nombre: number;
  videos: number;
  collections: number;
  images: number;
  miniature: string | null;
};
export type Categorie = Contenu & { dossiers: Contenu[] };
export type Rangement = { categories: Categorie[]; a_ranger: number };
export type Reference = {
  nom: string;
  titre: string;
  auteur: string;
  url: string;
  plateforme: string;
  duree: number;
  serie: string;
  categorie: string;
  dossier: string;
  image: string;
  texte: boolean;
  video: boolean;
};
export type Rang = { source: string; titre: string; nombre: number; images?: string[] };
export type Souci = { message: string; geste: string };

// ponytail: l'adresse de l'ancienne page (l'outil Node) est écrite ici ; elle part avec lui (C261).
export const ANCIENNE = 'http://127.0.0.1:5199/';

/** L'adresse d'une image du dépôt, par son identifiant « reference/image.jpg ». */
export const adresseImage = (id: string) => `/image/${id}`;

/** « 1 vidéo », « 2 vidéos » ; rien pour zéro. */
export const compte = (n: number, mot: string, pluriel = mot + 's') =>
  n ? `${n} ${n > 1 ? pluriel : mot}` : '';

/** 724 secondes se lisent « 12:04 ». */
export const duree = (secondes: number) =>
  secondes
    ? `${Math.floor(secondes / 60)}:${String(Math.round(secondes % 60)).padStart(2, '0')}`
    : '';

/** « Caméra » se cherche aussi en tapant « camera ». */
export const sansAccent = (texte: string) =>
  texte
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase();

const LECTURES = ['liste', 'categories', 'images'];

/** La seule porte de la page vers le cœur : une commande, ses arguments, sa réponse. */
@Injectable({ providedIn: 'root' })
export class Coeur {
  /** Le dernier souci, dit en haut de la page avec le geste qui en sort. */
  readonly souci = signal<Souci | null>(null);

  /**
   * Rend la réponse de la commande, ou rien si elle a refusé (le souci est alors affiché).
   * Un souci reste affiché jusqu'au geste suivant : une commande qui écrit, ou un changement d'écran.
   * Une lecture qui réussit ne l'efface pas, car un écran en lance plusieurs à la fois.
   */
  async appeler<T>(commande: string, args: object = {}): Promise<T | null> {
    let souci: Souci = { message: 'Le programme ne répond plus.', geste: 'Relance « reference ui ».' };
    if (!LECTURES.includes(commande)) this.souci.set(null);
    try {
      const reponse = await fetch(`/api/${commande}`, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(args),
      });
      const corps = await reponse.json();
      if (reponse.ok) return corps as T;
      souci = { message: corps.erreur, geste: corps.geste ?? '' };
    } catch {
      // Le programme est arrêté, ou sa réponse n'est pas du JSON : le souci par défaut le dit.
    }
    this.souci.set(souci);
    return null;
  }
}
