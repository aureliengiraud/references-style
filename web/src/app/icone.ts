import { Component, input } from '@angular/core';

// Les icônes sont dessinées ici, en un seul tracé chacune : pas de police d'icônes à télécharger.
const TRACES = {
  references:
    'M5 7h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2zM7 3h12a2 2 0 0 1 2 2v12',
  plus: 'M12 5v14M5 12h14',
  dossier: 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z',
  suite: 'm9 6 6 6-6 6',
  dehors: 'M14 4h6v6M20 4l-9 9M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4',
  image: 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM3 16l5-5 4 4 3-3 6 6M15.500 8.500h.010',
};

@Component({
  selector: 'app-icone',
  template: `<svg
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path [attr.d]="traces[nom()]" />
  </svg>`,
})
export class Icone {
  readonly nom = input.required<keyof typeof TRACES>();
  protected readonly traces = TRACES;
}
