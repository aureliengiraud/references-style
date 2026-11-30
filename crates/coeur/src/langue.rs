//! La langue des phrases (C283, règle commune de la suite Studio) : l'anglais d'abord, le français quand on le demande
//! (« --fr » sur la ligne, ou l'écran qui dit sa langue à la page). Ce qu'on tape, les clés des réponses et les fichiers écrits
//! ne passent pas par ici : ils ne dépendent pas de la langue.
//! La langue tient au fil qui répond. La commande et le MCP n'en ont qu'un ; la page la pose à chaque appel, pour cet appel.

use std::cell::Cell;

thread_local! {
    static FRANCAIS: Cell<bool> = const { Cell::new(false) };
}

/// Choisit la langue des phrases dites par ce fil : le français, sinon l'anglais.
pub fn parler(francais: bool) {
    FRANCAIS.set(francais);
}

pub fn francais() -> bool {
    FRANCAIS.get()
}

/// Une phrase dans ses deux langues : l'anglais, puis le français, puis ce qu'elles nomment, comme pour `format!`.
#[macro_export]
macro_rules! dire {
    ($anglais:literal, $francais:literal $(, $($quoi:tt)*)?) => {
        if $crate::langue::francais() { format!($francais $(, $($quoi)*)?) } else { format!($anglais $(, $($quoi)*)?) }
    };
}

/// Le même choix pour un texte fixe, là où il faut un `&'static str` : `mot!("file not found", "fichier introuvable")`.
#[macro_export]
macro_rules! mot {
    ($anglais:literal, $francais:literal) => {
        if $crate::langue::francais() { $francais } else { $anglais }
    };
}
