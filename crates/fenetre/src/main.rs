//! La fenêtre de l'appli « Références de style » : le programme posé à côté de « reference ».
// Sous Windows, pas de console noire derrière la fenêtre.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    fenetre::ouvrir();
}
