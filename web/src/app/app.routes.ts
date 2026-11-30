import { Routes } from '@angular/router';
import { Accueil } from './accueil';
import { EcranCategorie } from './categorie';
import { CodeMode } from './code-mode';
import { EcranDossier } from './dossier';

export const routes: Routes = [
  { path: '', component: Accueil },
  { path: 'a-ranger', component: EcranCategorie },
  { path: 'categorie/:categorie', component: EcranCategorie },
  { path: 'categorie/:categorie/:dossier', component: EcranDossier },
  { path: 'code-mode', component: CodeMode },
  { path: '**', redirectTo: '' },
];
