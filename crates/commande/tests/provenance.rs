//! C242 : d'où vient chaque image. Un dossier montre ses images rang par rang : Pinterest, autres vidéos, mon parcours.
//! La provenance est celle que l'outil Node note déjà (la source d'une collection, celle de chaque photo ajoutée à une vidéo) ;
//! il s'y ajoute « moi », pour ses propres photos.
mod banc;
use banc::Banc;

const CANAL: &str = "Vidéo/Canal de l'Ourcq";

fn canal() -> Banc {
    let b = Banc::nouveau();
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=c", "plateforme": "youtube", "titre": "Une balade", "photos": { "photo-pont.jpg": "pinterest" } }"#);
    for image in ["000m02s.jpg", "000m10s.jpg", "photo-pont.jpg", "Pas-Une-Image.png"] {
        b.ecrire(&format!("references/une-balade/images/{image}"), "image");
    }
    b.fiche("canal-ambiance", r#"{ "plateforme": "images", "titre": "Canal, ambiance", "source": "pinterest" }"#);
    b.ecrire("references/canal-ambiance/images/a.jpg", "image");
    b.ecrire("references/canal-ambiance/images/b.jpg", "image");
    b.fiche("mon-trajet", r#"{ "plateforme": "images", "titre": "Mon trajet" }"#);
    b.ecrire("references/mon-trajet/images/depart.jpg", "image");
    b.fiche("ailleurs", r#"{ "plateforme": "images", "titre": "Ailleurs", "source": "midjourney" }"#);
    b.ecrire("references/ailleurs/images/z.jpg", "image");
    b.commande(&["ranger", "une-balade", "canal-ambiance", "mon-trajet", "--dans", CANAL]);
    b
}

#[test]
fn images_compte_les_images_d_un_dossier_par_provenance() {
    let b = canal();

    let r = b.commande(&["images", "--dans", CANAL]);

    assert!(r.reussie, "{}", r.erreur);
    // Les trois rangs du dossier sont toujours dits ; une autre provenance seulement si elle a des images.
    assert_eq!(r.sortie, "Pinterest\t3 images\nAutres vidéos\t2 images\nMon parcours\t0 image\nFichier\t1 image\n");
}

#[test]
fn images_d_une_provenance_sont_listees_une_par_ligne() {
    let b = canal();

    assert_eq!(b.commande(&["images", "--dans", CANAL, "--source", "pinterest"]).sortie, "canal-ambiance/a.jpg\ncanal-ambiance/b.jpg\nune-balade/photo-pont.jpg\n");
    assert_eq!(b.commande(&["images", "--source", "midjourney"]).sortie, "ailleurs/z.jpg\n");
    assert_eq!(b.commande(&["images", "--dans", CANAL, "--source", "moi"]).sortie, "");
}

#[test]
fn images_donne_a_chaque_image_la_meme_provenance_que_l_outil_node() {
    let Some(node) = banc::node() else { return };
    let b = canal();
    let script = "import(require('node:url').pathToFileURL(process.argv[2]).href).then((m) => console.log(m.bibliotheque({ source: process.argv[1] }).images.map((i) => i.id).join('\\n')))";
    let outil = format!("{}/../../outil/reference.mjs", env!("CARGO_MANIFEST_DIR"));

    for source in ["video", "pinterest", "midjourney", "fichier"] {
        let r = std::process::Command::new(&node).args(["-e", script, source, &outil]).env("REFERENCES_DEPOT", &b.depot).output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        let attendu = String::from_utf8(r.stdout).unwrap();
        assert_eq!(b.commande(&["images", "--source", source]).sortie.trim_end(), attendu.trim_end(), "{source}");
    }
}

#[test]
fn provenance_dit_qu_une_collection_vient_de_lui() {
    let b = canal();

    let r = b.commande(&["provenance", "mon-trajet", "--source", "moi"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, "1 image passe dans « Mon parcours »\n");
    assert_eq!(b.json("references/mon-trajet/reference.json")["source"], "moi");
    assert_eq!(b.commande(&["images", "--dans", CANAL]).sortie, "Pinterest\t3 images\nAutres vidéos\t2 images\nMon parcours\t1 image\n");
}

#[test]
fn provenance_change_celle_d_une_photo_ajoutee_a_une_video() {
    let b = canal();

    let r = b.commande(&["provenance", "une-balade/photo-pont.jpg", "canal-ambiance", "--source", "moi"]);

    assert_eq!(r.sortie, "3 images passent dans « Mon parcours »\n");
    assert_eq!(b.json("references/une-balade/reference.json")["photos"]["photo-pont.jpg"], "moi");
    assert_eq!(b.commande(&["images", "--dans", CANAL, "--source", "moi"]).sortie, "canal-ambiance/a.jpg\ncanal-ambiance/b.jpg\nune-balade/photo-pont.jpg\n");
}

#[test]
fn provenance_refuse_ce_qui_n_a_pas_de_sens_sans_rien_ecrire() {
    let b = canal();
    let avant = b.lire("references/mon-trajet/reference.json");
    let erreur = |args: &[&str]| b.commande(args).erreur;

    assert_eq!(erreur(&["provenance", "mon-trajet", "une-balade/000m02s.jpg", "--source", "moi"]),
        "une-balade/000m02s.jpg est une image de la vidéo elle-même : sa provenance ne change pas.\n");
    assert_eq!(erreur(&["provenance", "mon-trajet", "une-balade", "--source", "moi"]),
        "une-balade est une vidéo.\nDésigne une de ses photos ajoutées : « une-balade/image.jpg ».\n");
    assert_eq!(erreur(&["provenance", "mon-trajet", "canal-ambiance/a.jpg", "--source", "moi"]),
        "Une collection a une seule provenance.\nChange celle de la collection entière : « canal-ambiance ».\n");
    assert_eq!(erreur(&["provenance", "mon-trajet", "inconnue", "--source", "moi"]), "Référence inconnue : inconnue\nLes noms sont ceux de la commande « list ».\n");
    assert_eq!(erreur(&["provenance", "mon-trajet", "une-balade/../secret.jpg", "--source", "moi"]),
        "Image inconnue : une-balade/../secret.jpg\nUne image se désigne par « reference/image.jpg ».\n");
    assert_eq!(erreur(&["provenance", "mon-trajet", "--source", "ailleurs"]), "Provenance inconnue : ailleurs\nChoisis parmi : pinterest, midjourney, web, fichier, moi.\n");
    assert_eq!(erreur(&["provenance", "mon-trajet"]), "Il manque la provenance.\nAjoute --source suivi de : pinterest, midjourney, web, fichier, moi.\n");
    assert_eq!(erreur(&["provenance", "--source", "moi"]), "Il manque ce qui change de provenance.\nDonne une collection, ou une photo ajoutée à une vidéo : « reference/image.jpg ».\n");
    assert_eq!(b.lire("references/mon-trajet/reference.json"), avant);
}

/// C283 : les rangs et la phrase de « provenance », en anglais. Les valeurs tapées (moi, pinterest) ne changent pas.
#[test]
fn les_provenances_se_lisent_en_anglais() {
    let b = canal();
    assert_eq!(b.anglais(&["provenance", "mon-trajet", "--source", "moi"]).sortie, "1 image moved to “My own”\n");
    assert_eq!(b.anglais(&["images", "--in", CANAL]).sortie, "Pinterest\t3 images\nOther videos\t2 images\nMy own\t1 image\n");
    assert_eq!(b.anglais(&["provenance", "une-balade/photo-pont.jpg", "canal-ambiance", "--source", "moi"]).sortie, "3 images moved to “My own”\n");
    assert_eq!(b.anglais(&["provenance", "une-balade", "--source", "moi"]).erreur, "une-balade is a video.\nPoint to one of its added photos: “une-balade/image.jpg”.\n");
}
