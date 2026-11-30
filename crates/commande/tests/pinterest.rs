//! C257 : un tableau Pinterest lié à une référence. gallery-dl lit le tableau ; seules ses épingles pas encore prises entrent.
//! Ici un faux gallery-dl (un script sh : ces essais-là sautent sous Windows) écrit ce que le vrai écrirait, et un petit
//! site lancé sur cette machine sert les images : rien ne sort sur le réseau.
mod banc;
use banc::{Banc, Site, fabriquer_image};
use serde_json::{Value, json};
use std::process::Command;

const TABLEAU: &str = "https://www.pinterest.com/ana-lune/affiches-anciennes/";
const NOM: &str = "une-balade";

/// Une bibliothèque avec une vidéo, qui garde une image de plan.
fn bibliotheque() -> Banc {
    let b = Banc::nouveau();
    b.fiche(NOM, r#"{ "url": "https://www.youtube.com/watch?v=abc", "plateforme": "youtube", "titre": "Une balade" }"#);
    b.ecrire("references/une-balade/images/000m03s.jpg", "image");
    b
}

fn json_de(r: banc::Rendu) -> Value {
    assert!(r.reussie, "{}", r.erreur);
    serde_json::from_str(&r.sortie).unwrap_or_else(|e| panic!("{e} : {}", r.sortie))
}

#[test]
fn lier_un_tableau_pinterest_a_une_reference_son_adresse_est_rangee_proprement() {
    let b = bibliotheque();

    let r = b.commande(&["lier", NOM, "--tableau", TABLEAU]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, format!("Tableau Pinterest lié à {NOM} : {TABLEAU}\n"));
    assert_eq!(b.lire("references/une-balade/pinterest.json"), format!("{{\n  \"tableau\": \"{TABLEAU}\",\n  \"epingles\": []\n}}\n"));
    assert_eq!(json_de(b.commande(&["fiche", NOM, "--json"]))["pinterest"], json!({ "tableau": TABLEAU, "prises": 0 }));

    // Sans ce qui suit le nom du tableau ; les épingles déjà prises restent notées.
    b.ecrire("references/une-balade/pinterest.json", r#"{ "tableau": "ancien", "epingles": ["111"] }"#);
    let r = json_de(b.commande(&["lier", NOM, "--tableau", " https://FR.pinterest.com/Ana-Lune/affiches-anciennes?invite=1#haut ", "--json"]));
    assert_eq!(r, json!({ "nom": NOM, "tableau": "https://fr.pinterest.com/Ana-Lune/affiches-anciennes/" }));
    assert_eq!(b.json("references/une-balade/pinterest.json"), json!({ "tableau": "https://fr.pinterest.com/Ana-Lune/affiches-anciennes/", "epingles": ["111"] }));
    for acceptee in ["https://pinterest.fr/ana/affiches", "https://www.pinterest.co.uk/ana/affiches/#haut", "https://pinterest.com/ana/affiches/?x=1", "HTTPS://WWW.PINTEREST.COM/ana/affiches/"] {
        let r = b.commande(&["lier", NOM, "--tableau", acceptee]);
        assert!(r.reussie, "{acceptee} : {}", r.erreur);
    }
}

#[test]
fn ce_qui_n_est_pas_l_adresse_d_un_tableau_pinterest_est_refuse_et_rien_n_est_ecrit() {
    let b = bibliotheque();

    for refusee in ["", "https://www.pinterest.com/ana-lune/", "https://www.pinterest.com/pin/123/", "https://www.pinterest.com/search/pins/", "https://www.pinterest.com/IDEAS/affiches/",
        "http://www.pinterest.com/ana-lune/affiches/", "https://pinterest.com.exemple.fr/ana-lune/affiches/", "https://exemple.fr/ana-lune/affiches/", "https://www.pinterest.com/ana-lune/affiches/section/",
        "https://www.pinterest.com//affiches/", "https://www.pinterest.com:8443/ana-lune/affiches/", "https://ana@pinterest.com/ana-lune/affiches/", "https://www.pinterest.comme/ana-lune/affiches/",
        "https://pinterest.co.ukx/ana-lune/affiches/", "https://w3.pinterest.com/ana-lune/affiches/", "https://é.pinterest.com/ana-lune/affiches/", "https:/", "C:\\Users\\ana\\affiches"] {
        let r = b.commande(&["lier", NOM, "--tableau", refusee]);
        assert!(!r.reussie, "{refusee}");
        assert_eq!(r.erreur, format!("Ce n'est pas l'adresse d'un tableau Pinterest : {refusee}\nElle ressemble à https://www.pinterest.com/<compte>/<tableau>/\n"));
    }
    let sans_adresse = b.commande(&["lier", NOM]);
    assert!(!sans_adresse.reussie);
    assert_eq!(sans_adresse.erreur, "Ce n'est pas l'adresse d'un tableau Pinterest : \nElle ressemble à https://www.pinterest.com/<compte>/<tableau>/\n");
    assert!(!b.depot.join("references/une-balade/pinterest.json").exists());

    let inconnue = b.commande(&["lier", "absente", "--tableau", TABLEAU]);
    assert!(!inconnue.reussie);
    assert_eq!(inconnue.erreur, "Référence inconnue : absente\nLes noms sont ceux de la commande « list ».\n");
    assert!(!b.depot.join("references/absente").exists());
    assert!(b.commande(&[]).sortie.contains("reference link <nom> --pinterest"));
}

#[test]
fn un_fichier_pinterest_illisible_n_est_pas_reecrit() {
    let b = bibliotheque();
    b.ecrire("references/une-balade/pinterest.json", "{ pas du json");

    let r = b.commande(&["lier", NOM, "--tableau", TABLEAU]);

    assert!(!r.reussie);
    assert_eq!(r.erreur, "Le tableau Pinterest de une-balade est illisible.\nOuvre references/une-balade/pinterest.json et répare-le : écrire maintenant effacerait ce qu'il contient.\n");
    assert_eq!(b.lire("references/une-balade/pinterest.json"), "{ pas du json");
    let r = b.commande(&["synchroniser", NOM]);
    assert!(!r.reussie);
    assert!(r.erreur.starts_with("Le tableau Pinterest de une-balade est illisible.\n"), "{}", r.erreur);
}

/// Ce qui suit a besoin du faux gallery-dl (un script sh) et de ffmpeg.
#[cfg(unix)]
mod avec_gallery_dl {
    use super::*;

    /// La bibliothèque, le tableau lié à la vidéo, et le petit site qui sert les images des épingles.
    fn essai() -> Option<(Banc, Site)> {
        banc::ffmpeg().then(|| {
            let b = bibliotheque();
            assert!(b.commande(&["lier", NOM, "--tableau", TABLEAU]).reussie);
            let site = Site::nouveau(std::fs::read(fabriquer_image(&b.videos.parent().unwrap().join("ailleurs"), "source.png", "320x200")).unwrap());
            (b, site)
        })
    }

    /// Ce que gallery-dl écrit pour « -J <tableau> » : un message par ligne du tableau. 3 : un fichier d'épingle.
    fn epingle(adresse: &str, id: &str, page: &str) -> Value {
        json!([3, adresse, { "id": id, "media_id": "", "page_id": page, "extension": "png" }])
    }

    fn tableau_lu(web: &str) -> String {
        json!([
            [2, { "id": "111", "board": { "name": "Affiches anciennes" } }],
            epingle(&format!("{web}/images/gare.png"), "111", ""),
            // Une vidéo, un texte : pas des images, passés.
            epingle(&format!("{web}/images/film.mp4"), "222", ""),
            [3, "text:un mot", { "id": "333", "media_id": "b1", "page_id": "", "extension": "txt" }],
            // Une épingle à deux pages.
            epingle(&format!("{web}/images/page-1.png?v=2"), "444", "p1"),
            epingle(&format!("{web}/images/page-2.PNG"), "444", "p2"),
            [6, "https://www.pinterest.com/ana-lune/affiches-anciennes/id:9", {}],
        ]).to_string()
    }

    fn synchroniser(b: &Banc, faux: &[(&str, &str)], args: &[&str]) -> banc::Rendu {
        let gallery_dl = banc::faux_gallery_dl();
        b.commande_reglee(&[&[("GALLERY_DL", gallery_dl.as_str())], faux].concat(), &[&["synchroniser"], args].concat())
    }

    /// Le bilan d'une référence, en JSON.
    fn bilan(b: &Banc, epingles: &str) -> Value {
        json_de(synchroniser(b, &[("FAUX_EPINGLES", epingles)], &[NOM, "--json"]))["tableaux"][0].clone()
    }

    #[test]
    fn synchroniser_prend_les_nouvelles_images_du_tableau_lie_et_seulement_elles() {
        let Some((b, site)) = essai() else { return };
        let web = &site.adresse;

        let r = bilan(&b, &tableau_lu(web));

        assert_eq!(r, json!({ "nom": NOM, "tableau": TABLEAU, "nouvelles": ["gare.jpg", "page-1.jpg", "page-2.jpg"], "deja": 0, "refusees": [], "ignorees": 2 }));
        // Chaque image note qu'elle vient de Pinterest, et son lien d'origine est la page de l'épingle.
        assert_eq!(b.json("references/une-balade/reference.json")["photos"], json!({ "gare.jpg": "pinterest", "page-1.jpg": "pinterest", "page-2.jpg": "pinterest" }));
        let textes = b.json("references/une-balade/textes.json");
        assert_eq!(textes["gare.jpg"]["lien"], "https://www.pinterest.com/pin/111/");
        assert_eq!(textes["page-2.jpg"]["lien"], "https://www.pinterest.com/pin/444/");
        assert_eq!(b.json("references/une-balade/pinterest.json"), json!({ "tableau": TABLEAU, "epingles": ["111", "444_p1", "444_p2"] }));
        assert_eq!(Banc::noms(&b.depot.join("references/une-balade/images")), ["000m03s.jpg", "gare.jpg", "page-1.jpg", "page-2.jpg"]);
        assert_eq!(site.vues(), ["/images/gare.png", "/images/page-1.png?v=2", "/images/page-2.PNG"], "ni la vidéo ni le texte ne sont demandés");

        // La fois suivante, rien de nouveau : rien n'est redemandé, et ce qui attend dans le dossier à trier n'y entre pas.
        let attente = fabriquer_image(&b.videos.join("_a-trier"), "attente.png", "32x20");
        let r = bilan(&b, &tableau_lu(web));
        assert_eq!(r, json!({ "nom": NOM, "tableau": TABLEAU, "nouvelles": [], "deja": 3, "refusees": [], "ignorees": 2 }));
        assert_eq!(site.vues().len(), 3, "une image déjà prise n'est pas téléchargée de nouveau");
        assert!(std::path::Path::new(&attente).is_file());
        assert_eq!(Banc::noms(&b.depot.join("references/une-balade/images")).len(), 4);
    }

    #[test]
    fn une_epingle_retiree_ne_revient_pas_une_epingle_refusee_est_retentee() {
        let Some((b, site)) = essai() else { return };
        let web = &site.adresse;
        let (gare, port) = (epingle(&format!("{web}/images/gare.png"), "111", ""), epingle(&format!("{web}/images/port.png"), "222", ""));

        // L'image de 333 est perdue ; « ../5 » n'est pas un numéro d'épingle. Ce que le téléchargement refuse vient après.
        let r = bilan(&b, &json!([gare, port, epingle(&format!("{web}/perdue.png"), "333", ""), epingle(&format!("{web}/images/x.png"), "../5", ""), gare]).to_string());
        assert_eq!(r, json!({ "nom": NOM, "tableau": TABLEAU, "nouvelles": ["gare.jpg", "port.jpg"], "deja": 0, "ignorees": 0, "refusees": [
            { "id": "../5", "raison": "ce n'est pas un numéro d'épingle" },
            { "id": "333", "raison": "ce n'est pas une image jpg, png ou webp" },
        ] }));
        assert_eq!(b.json("references/une-balade/pinterest.json")["epingles"], json!(["111", "222"]));
        assert!(!site.vues().contains(&"/images/x.png".to_string()));

        // Il retire une image : son épingle reste notée, elle ne revient pas. 333 a retrouvé son image : elle entre.
        assert!(b.commande(&["retirer", "une-balade/port.jpg"]).reussie);
        // La même épingle donnée deux fois est prise une fois ; deux épingles qui montrent la même image n'en font qu'une.
        let quai = epingle(&format!("{web}/images/quai.png"), "555", "");
        let r = bilan(&b, &json!([gare, port, epingle(&format!("{web}/images/phare.png"), "333", ""), quai, quai, epingle(&format!("{web}/images/quai.png"), "556", "")]).to_string());
        assert_eq!(r, json!({ "nom": NOM, "tableau": TABLEAU, "nouvelles": ["phare.jpg", "quai.jpg"], "deja": 2, "refusees": [], "ignorees": 0 }));
        assert_eq!(Banc::noms(&b.depot.join("references/une-balade/images")), ["000m03s.jpg", "gare.jpg", "phare.jpg", "quai.jpg"]);
        assert_eq!(b.json("references/une-balade/pinterest.json")["epingles"], json!(["111", "222", "333", "555", "556"]));
        assert_eq!(site.vues().iter().filter(|vue| *vue == "/images/quai.png").count(), 1);
        assert_eq!(b.json("references/une-balade/textes.json")["quai.jpg"]["lien"], "https://www.pinterest.com/pin/556/");
    }

    #[test]
    fn quand_aucune_image_n_entre_le_tableau_reste_lie_et_les_refus_sont_dits() {
        let Some((b, site)) = essai() else { return };

        let r = bilan(&b, &json!([epingle(&format!("{}/perdue.png", site.adresse), "333", "")]).to_string());

        assert_eq!(r, json!({ "nom": NOM, "tableau": TABLEAU, "nouvelles": [], "deja": 0, "ignorees": 0, "refusees": [{ "id": "333", "raison": "ce n'est pas une image jpg, png ou webp" }] }));
        assert_eq!(b.json("references/une-balade/pinterest.json"), json!({ "tableau": TABLEAU, "epingles": [] }));
        assert!(!b.videos.join(NOM).exists(), "rien n'est créé sur le PC pour rien");
    }

    #[test]
    fn quand_gallery_dl_ne_lit_pas_le_tableau_la_panne_est_dite_simplement_et_rien_ne_bouge() {
        let Some((b, site)) = essai() else { return };
        let illisible = "Le tableau doit être public (visible sans être connecté à Pinterest). S'il l'est, mets gallery-dl à jour.\n";

        let r = synchroniser(&b, &[("FAUX_EPINGLES", r#"[[-1, { "error": "NotFoundError", "message": "Requested board could not be found" }]]"#)], &[NOM]);
        assert!(!r.reussie);
        assert_eq!(r.erreur, format!("gallery-dl n'a pas pu lire le tableau {TABLEAU} : NotFoundError Requested board could not be found\n{illisible}"));

        let r = synchroniser(&b, &[("FAUX_EPINGLES", &tableau_lu(&site.adresse)), ("FAUX_ERREUR", "[pinterest][error] HttpError: 429 Too Many Requests")], &[NOM]);
        assert!(!r.reussie);
        assert_eq!(r.erreur, format!("gallery-dl n'a pas pu lire le tableau {TABLEAU} : [pinterest][error] HttpError: 429 Too Many Requests\n{illisible}"));

        let r = synchroniser(&b, &[("FAUX_EPINGLES", "pas du json")], &[NOM]);
        assert!(!r.reussie);
        assert_eq!(r.erreur, format!("gallery-dl n'a pas pu lire le tableau {TABLEAU} : [pinterest][warning] un avertissement, qui ne doit pas gêner la lecture\n{illisible}"));

        let r = b.commande_avec(("GALLERY_DL", "/nulle/part/gallery-dl"), &["synchroniser", NOM]);
        assert!(!r.reussie);
        assert_eq!(r.erreur, "gallery-dl introuvable (/nulle/part/gallery-dl).\nInstalle-le : winget install mikf.gallery-dl, puis rouvre le terminal.\n");

        assert!(site.vues().is_empty(), "rien n'est téléchargé d'un tableau mal lu");
        assert_eq!(b.json("references/une-balade/pinterest.json"), json!({ "tableau": TABLEAU, "epingles": [] }));
    }

    #[test]
    fn ce_qui_est_note_comme_tableau_ne_part_vers_gallery_dl_que_si_c_est_l_adresse_d_un_tableau() {
        let Some((b, site)) = essai() else { return };
        let lu = tableau_lu(&site.adresse);

        // Le fichier a pu être changé à la main, ou venir d'ailleurs : une option glissée là ne part pas vers le programme.
        b.ecrire("references/une-balade/pinterest.json", r#"{ "tableau": "--config=/tmp/x", "epingles": [] }"#);
        let r = synchroniser(&b, &[("FAUX_EPINGLES", &lu)], &[NOM]);
        assert!(!r.reussie);
        assert_eq!(r.erreur, "Ce qui est noté pour une-balade n'est pas l'adresse d'un tableau Pinterest : --config=/tmp/x\nLie-le de nouveau : reference link une-balade --pinterest https://www.pinterest.com/<compte>/<tableau>/\n");
        assert!(site.vues().is_empty());

        // Une adresse de tableau écrite un peu autrement est lue, rangée proprement.
        b.ecrire("references/une-balade/pinterest.json", r#"{ "tableau": "https://www.pinterest.com/ana-lune/affiches-anciennes?x=1", "epingles": [] }"#);
        assert_eq!(bilan(&b, &lu)["tableau"], TABLEAU);
    }

    #[test]
    fn sans_nom_tous_les_tableaux_lies_une_ligne_par_reference() {
        let Some((b, site)) = essai() else { return };
        let lu = tableau_lu(&site.adresse);
        b.fiche("affiches", r#"{ "plateforme": "images", "titre": "Affiches", "source": "pinterest" }"#);
        b.fiche("sans-tableau", r#"{ "plateforme": "images", "titre": "Sans tableau", "source": "web" }"#);
        assert!(b.commande(&["lier", "affiches", "--tableau", "https://www.pinterest.com/ana-lune/gares/"]).reussie);

        let r = synchroniser(&b, &[("FAUX_EPINGLES", &lu)], &[]);
        assert!(r.reussie, "{}", r.erreur);
        assert_eq!(r.sortie, "affiches : 3 nouvelles images, 0 déjà prise, 2 ignorées (pas des images)\nune-balade : 3 nouvelles images, 0 déjà prise, 2 ignorées (pas des images)\n");
        assert_eq!(b.json("references/affiches/reference.json"), json!({ "plateforme": "images", "titre": "Affiches", "source": "pinterest" }), "une collection a une seule provenance");

        let r = synchroniser(&b, &[("FAUX_EPINGLES", &lu)], &[NOM]);
        assert_eq!(r.sortie, "une-balade : 0 nouvelle image, 3 déjà prises, 2 ignorées (pas des images)\n");

        // Une épingle de plus, dont l'image est perdue : une image refusée, et pourquoi.
        let plus = json!([epingle(&format!("{}/perdue.png", site.adresse), "666", ""), epingle(&format!("{}/images/phare.png", site.adresse), "777", "")]).to_string();
        let r = synchroniser(&b, &[("FAUX_EPINGLES", &plus)], &[NOM]);
        assert_eq!(r.sortie, "une-balade : 1 nouvelle image, 0 déjà prise, 1 refusée (ce n'est pas une image jpg, png ou webp)\n");

        // Un nom inconnu, ou une référence sans tableau : rien n'est lancé, même pour les autres noms donnés.
        let neuve = json!([epingle(&format!("{}/images/neuve.png", site.adresse), "888", "")]).to_string();
        let r = synchroniser(&b, &[("FAUX_EPINGLES", &neuve)], &[NOM, "absente"]);
        assert!(!r.reussie);
        assert_eq!(r.erreur, "Référence inconnue : absente\nLes noms sont ceux de la commande « list ».\n");
        let r = synchroniser(&b, &[("FAUX_EPINGLES", &neuve)], &[NOM, "sans-tableau"]);
        assert!(!r.reussie);
        assert_eq!(r.erreur, "Aucun tableau Pinterest n'est lié à sans-tableau.\nLie-le d'abord : reference link sans-tableau --pinterest https://www.pinterest.com/<compte>/<tableau>/\n");
        assert!(!site.vues().contains(&"/images/neuve.png".to_string()));
        assert!(b.commande(&[]).sortie.contains("reference sync [nom…]"));
    }

    #[test]
    fn sans_aucun_tableau_lie_synchroniser_le_dit() {
        let b = Banc::nouveau();
        b.fiche("affiches", r#"{ "plateforme": "images", "titre": "Affiches", "source": "pinterest" }"#);

        let r = synchroniser(&b, &[], &[]);

        assert!(r.reussie, "{}", r.erreur);
        assert_eq!(r.sortie, "Aucun tableau Pinterest n'est lié : « reference link <nom> --pinterest https://www.pinterest.com/<compte>/<tableau>/ » en lie un.\n");
        assert_eq!(json_de(synchroniser(&b, &[], &["--json"])), json!({ "tableaux": [] }));
    }

    #[test]
    fn lier_et_synchroniser_ecrivent_les_memes_fichiers_que_l_outil_node() {
        let (Some((b, site)), Some(node)) = (essai(), banc::node()) else { return };
        let autre = bibliotheque();
        let lu = tableau_lu(&site.adresse);
        let outil = format!("{}/../../outil/reference.mjs", env!("CARGO_MANIFEST_DIR"));
        let par_node = |args: &[&str]| {
            let r = Command::new(&node).arg(&outil).args(args).env("REFERENCES_DEPOT", &autre.depot).env("REFERENCES_VIDEOS", &autre.videos)
                .env("GALLERY_DL", banc::faux_gallery_dl()).env("FAUX_EPINGLES", &lu).env("TZ", "UTC").output().unwrap();
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        };
        let memes = |fichier: &str| {
            let chemin = format!("references/une-balade/{fichier}");
            assert_eq!(std::fs::read(b.depot.join(&chemin)).unwrap(), std::fs::read(autre.depot.join(&chemin)).unwrap(), "{chemin}");
        };

        par_node(&["lier", NOM, TABLEAU]);
        memes("pinterest.json");

        par_node(&["synchroniser", NOM]);
        bilan(&b, &lu);
        for fichier in ["pinterest.json", "textes.json", "reference.json", "images/gare.jpg", "images/page-2.jpg"] {
            memes(fichier);
        }
        assert_eq!(Banc::noms(&b.videos.join("une-balade/originaux")), Banc::noms(&autre.videos.join("une-balade/originaux")));

        // Une image retirée, puis le même tableau : les mêmes épingles restent notées des deux côtés.
        par_node(&["retirer", "une-balade/gare.jpg"]);
        assert!(b.commande(&["retirer", "une-balade/gare.jpg"]).reussie);
        par_node(&["synchroniser", NOM]);
        bilan(&b, &lu);
        for fichier in ["pinterest.json", "textes.json", "reference.json"] {
            memes(fichier);
        }
    }
}

/// C283 : lier et synchroniser, en anglais.
#[test]
fn pinterest_repond_en_anglais() {
    let b = Banc::nouveau();
    b.fiche("essai", r#"{ "plateforme": "images", "titre": "Essai" }"#);
    assert_eq!(b.anglais(&["sync"]).sortie, "No Pinterest board is linked: “reference link <name> --pinterest https://www.pinterest.com/<account>/<board>/” links one.\n");
    assert_eq!(b.anglais(&["sync", "essai"]).erreur, "No Pinterest board is linked to essai.\nLink it first: reference link essai --pinterest https://www.pinterest.com/<account>/<board>/\n");
    assert_eq!(b.anglais(&["link", "essai", "--pinterest", "https://example.org/x"]).erreur, "This is not the address of a Pinterest board: https://example.org/x\nIt looks like https://www.pinterest.com/<account>/<board>/\n");
    assert_eq!(b.anglais(&["link", "essai", "--pinterest", "https://www.pinterest.com/lina/canal/"]).sortie, "Pinterest board linked to essai: https://www.pinterest.com/lina/canal/\n");
}
