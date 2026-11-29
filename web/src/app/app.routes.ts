import { Routes } from '@angular/router';
import { Accueil } from './accueil';
import { EcranCategorie } from './categorie';

export const routes: Routes = [
  { path: '', component: Accueil },
  { path: 'a-ranger', component: EcranCategorie },
  { path: 'categorie/:categorie', component: EcranCategorie },
  { path: '**', redirectTo: '' },
];
