import { Routes } from '@angular/router';
import { Accueil } from './accueil';

export const routes: Routes = [
  { path: '', component: Accueil },
  { path: '**', redirectTo: '' },
];
