//! C240 : la commande Rust lit la bibliothèque telle que l'outil Node l'a écrite.
mod banc;
use banc::{Banc, node};

#[test]
fn liste_rend_une_ligne_par_reference_sans_le_modele() {
    let b = Banc::nouveau();
    b.fiche("comment-les-cartes-mentent", r#"{ "url": "https://www.youtube.com/watch?v=abc", "plateforme": "youtube", "titre": "Comment les cartes mentent", "auteur": "Vox" }"#);
    b.fiche("tuto-carte", r#"{ "url": "https://www.youtube.com/watch?v=def", "titre": "Tuto carte", "auteur": "Carto", "serie": "Tutoriel · explication · GEOlayers" }"#);
    b.fiche("_modele", r#"{ "url": "https://www.youtube.com/watch?v=EXEMPLE", "titre": "Titre de la vidéo" }"#);
    b.fiche("atelier-des-rives", r#"{ "plateforme": "images", "titre": "Atelier des Rives" }"#);

    let r = b.commande(&["liste"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, "atelier-des-rives\tAtelier des Rives\t\t\n\
        comment-les-cartes-mentent\tComment les cartes mentent\tVox\thttps://www.youtube.com/watch?v=abc\n\
        tuto-carte\tTuto carte\tCarto\thttps://www.youtube.com/watch?v=def\tTutoriel · explication · GEOlayers\n");
}

#[test]
fn liste_dit_les_memes_lignes_que_l_outil_node() {
    let Some(node) = node() else { return }; // sans Node sur la machine, rien à comparer
    let b = Banc::nouveau();
    b.fiche("un-style-de-carte-ancienne", r#"{ "url": "https://youtu.be/xyz", "titre": "Un style de carte ancienne", "auteur": "Élodie & Cie" }"#);
    b.fiche("le-relief", r#"{ "url": "https://www.youtube.com/watch?v=r", "titre": "Le relief en fausse 3D", "auteur": "Carto", "serie": "Cartes" }"#);
    b.fiche("fiche-abimee", "{ pas du json");

    let mut lignes_node: Vec<String> = b.node(&node, &["liste"]).sortie.lines().map(String::from).collect();
    lignes_node.sort();

    let rust = b.commande(&["liste"]);
    assert_eq!(rust.sortie.lines().collect::<Vec<_>>(), lignes_node);
}

#[test]
fn sans_dossier_references_la_panne_est_dite_simplement() {
    let b = Banc::vide();

    let r = b.commande(&["liste"]);

    assert!(!r.reussie);
    assert!(r.erreur.starts_with("Pas de bibliothèque ici : "), "{}", r.erreur);
    assert!(r.erreur.contains("REFERENCES_DEPOT"), "{}", r.erreur);
}
