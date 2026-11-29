//! Les noms de dossier : le cœur Rust doit donner le même nom que l'outil Node pour le même titre,
//! sinon une même vidéo aurait deux dossiers.
mod banc;
use std::process::Command;

const TITRES: [&str; 12] = [
    "Comment les cartes mentent",
    "Vidéo › Canal de l'Ourcq",
    "  ÉCLUSE n°3 : l'été, ça « brûle » !  ",
    "Çà et là — Œuvres & cætera",
    "Über Straße naïve façade",
    "Việt Nam: phở và bánh mì",
    "How to Animate Historic Battle Maps in After Effects (with GEOlayers) 🪖",
    "日本語のタイトル",
    "ｆｕｌｌｗｉｄｔｈ İstanbul ǅ Kelvin K",
    "---",
    "",
    "Un titre vraiment très long qui dépasse largement les soixante caractères permis pour un nom de dossier",
];

#[test]
fn slug_connu() {
    assert_eq!(coeur::slug("Vidéo › Canal de l'Ourcq"), "video-canal-de-l-ourcq");
    assert_eq!(coeur::slug("!!!"), "reference");
    assert_eq!(coeur::slug(TITRES[11]), "un-titre-vraiment-tres-long-qui-depasse-largement-les-soixan");
}

#[test]
fn slug_donne_le_meme_nom_que_l_outil_node() {
    let Some(node) = banc::node() else { return };
    // Les titres d'abord : si le chemin de l'outil venait en premier, l'outil se croirait lancé pour de bon.
    let script = "import(require('node:url').pathToFileURL(process.argv[2]).href).then((m) => console.log(JSON.stringify(JSON.parse(process.argv[1]).map(m.slug))))";
    let outil = format!("{}/../../outil/reference.mjs", env!("CARGO_MANIFEST_DIR"));
    let r = Command::new(node).args(["-e", script, &serde_json::to_string(&TITRES).unwrap(), &outil]).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let attendus: Vec<String> = serde_json::from_slice(&r.stdout).unwrap();

    assert_eq!(TITRES.map(coeur::slug).to_vec(), attendus);
}
