//! C272 à C276 : ce que Références de style publie pour le Lanceur Studio (proposition du 29 novembre 2026, qui complète la convention
//! « Code mode » 0.2). L'outil dépose quelques petits fichiers dans « <dossier commun>/RS/ » et le lanceur vient les lire : personne
//! n'appelle personne, aucun port. Chaque fichier est en UTF-8 sans marque en tête, écrit dans un fichier provisoire puis renommé, et
//! seulement quand son contenu change. Rien de privé n'y entre : des comptes, des codes, des noms de commandes, le titre des projets.
//! Le dossier commun ne fait jamais échouer un appel.
mod banc;
use banc::Banc;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn deux_videos() -> Banc {
    let b = Banc::nouveau();
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=b", "plateforme": "youtube", "titre": "Une balade" }"#);
    b.fiche("un-port", r#"{ "url": "https://www.youtube.com/watch?v=p", "plateforme": "youtube", "titre": "Un port" }"#);
    b
}

/// Le dossier de l'outil dans le dossier commun.
fn rs(b: &Banc) -> PathBuf {
    b.suite.join("RS")
}

fn publie(b: &Banc, fichier: &str) -> Value {
    let brut = fs::read(rs(b).join(fichier)).unwrap_or_else(|e| panic!("{fichier} : {e}"));
    assert!(!brut.starts_with(&[0xEF, 0xBB, 0xBF]), "{fichier} commence par une marque en tête (BOM)");
    serde_json::from_slice(&brut).unwrap_or_else(|e| panic!("{fichier} : {e} : {}", String::from_utf8_lossy(&brut)))
}

fn cles(valeur: &Value) -> Vec<&str> {
    valeur.as_object().unwrap().keys().map(String::as_str).collect()
}

/// Une heure UTC en ISO, à la seconde, comme dans le journal : 2026-11-29T22:10:04Z.
fn est_une_heure(texte: &str) -> bool {
    texte.len() == 20 && texte.bytes().enumerate().all(|(i, c)| match i { 4 | 7 => c == b'-', 10 => c == b'T', 13 | 16 => c == b':', 19 => c == b'Z', _ => c.is_ascii_digit() })
}

/// Une IA qui se présente, avec ce rôle.
fn ia(b: &Banc, role: &str, args: &[&str]) -> banc::Rendu {
    b.commande(&[&["--ia", "claude-code", "--pour", "SI", "--role", role][..], args].concat())
}

#[test]
fn chaque_lancement_depose_la_fiche_de_l_outil_et_rien_ne_se_reecrit_sans_changement() {
    let b = deux_videos();

    assert!(b.commande(&["liste"]).reussie);

    // Ni licence ni adresse d'appli : Aurelien ne les a pas encore décidées, et le lanceur accepte qu'elles manquent.
    assert_eq!(publie(&b, "fiche.json"), json!({
        "v": 1, "code": "RS", "nom": "Références de style", "quoi": "Library of style references", "version": env!("CARGO_PKG_VERSION"),
        "region": "video", "commande": "reference", "mcp": "reference mcp",
    }));
    assert_eq!(cles(&publie(&b, "fiche.json")), ["v", "code", "nom", "quoi", "version", "region", "commande", "mcp"]);
    assert_eq!(Banc::noms(&rs(&b)), ["attente.json", "fiche.json", "notice.md", "projets.json"], "aucun fichier provisoire ne reste");

    // Un deuxième lancement ne réécrit rien : le contenu n'a pas changé.
    let ecrits = || ["attente.json", "fiche.json", "notice.md", "projets.json"].map(|f| fs::metadata(rs(&b).join(f)).unwrap().modified().unwrap());
    let avant = ecrits();
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert!(b.commande(&["categories"]).reussie);
    assert_eq!(ecrits(), avant);

    // Windows laisse la personne vider le dossier commun : tout se refait au lancement suivant, même pour une simple demande d'aide.
    fs::remove_dir_all(&b.suite).unwrap();
    assert!(b.commande(&["aide"]).reussie);
    assert_eq!(Banc::noms(&rs(&b)), ["attente.json", "fiche.json", "notice.md", "projets.json"]);
    // Une fiche abîmée est remise d'aplomb.
    fs::write(rs(&b).join("fiche.json"), "{").unwrap();
    assert!(b.commande(&["liste"]).reussie);
    assert_eq!(publie(&b, "fiche.json")["code"], "RS");
}

#[test]
fn hors_d_une_bibliotheque_l_outil_dit_qu_il_est_installe_et_ne_touche_pas_a_ce_qui_attend() {
    let b = deux_videos();
    assert!(b.commande(&["liste"]).reussie);
    let attente = fs::read(rs(&b).join("attente.json")).unwrap();
    let projets = fs::read(rs(&b).join("projets.json")).unwrap();

    // La même commande, lancée là où il n'y a pas de bibliothèque : elle ne sait pas ce qui attend, elle ne l'efface donc pas.
    let ailleurs = Banc::vide();
    let r = ailleurs.commande_avec(("SUITE_DOSSIER", b.suite.to_str().unwrap()), &["liste"]);
    assert!(!r.reussie);
    assert_eq!(fs::read(rs(&b).join("attente.json")).unwrap(), attente);
    assert_eq!(fs::read(rs(&b).join("projets.json")).unwrap(), projets);

    // Dans un dossier commun neuf, elle ne dépose que sa fiche et sa notice.
    assert!(!ailleurs.commande(&["liste"]).reussie);
    assert_eq!(Banc::noms(&rs(&ailleurs)), ["fiche.json", "notice.md"]);
    // Et elle ne crée rien là où irait le journal : pas de journal, rien à recopier.
    assert!(!ailleurs.journal.exists(), "le dossier du journal a été créé hors d'une bibliothèque");
}

#[test]
fn la_notice_pour_une_ia_range_chaque_commande_sous_sa_categorie_sans_rien_de_ce_pc() {
    let b = deux_videos();
    let schema: Value = serde_json::from_str(&b.commande(&["schema"]).sortie).unwrap();
    let mut attendues: Vec<(String, String)> = schema["commandes"].as_array().unwrap().iter()
        .map(|c| (c["categorie"].as_str().unwrap().to_string(), c["nom"].as_str().unwrap().to_string())).collect();
    assert_eq!(attendues.len(), 31);

    let notice = fs::read_to_string(rs(&b).join("notice.md")).unwrap();

    // Une catégorie ouvre son paragraphe (« read (…) »), puis une ligne par commande, en retrait : son nom d'abord.
    let mut rangees: Vec<(String, String)> = Vec::new();
    let mut categorie = "";
    for ligne in notice.lines() {
        if let Some(nom) = ["read", "propose", "deposit", "edit"].into_iter().find(|c| ligne.starts_with(&format!("{c} ("))) {
            categorie = nom;
        } else if let Some(commande) = ligne.strip_prefix("  ").filter(|l| !l.starts_with(' ')) {
            rangees.push((categorie.to_string(), commande.split(' ').next().unwrap().to_string()));
        }
    }
    attendues.sort();
    rangees.sort();
    assert_eq!(rangees, attendues, "{notice}");

    // Elle dit les rôles, et le rôle de qui n'en dit pas.
    for role in ["read", "parallax", "animation", "map", "images", "assistant", "pilot"] {
        assert!(notice.contains(role), "{role} : {notice}");
    }
    // Pas plus de 150 lignes, en anglais, sans titre (le lanceur met le sien), la même pour tous : ni chemin, ni nom de projet.
    assert!(notice.lines().count() <= 150, "{} lignes", notice.lines().count());
    assert!(notice.is_ascii(), "{notice}");
    assert!(!notice.lines().any(|l| l.starts_with('#')), "{notice}");
    assert!(notice.ends_with('\n') && !notice.starts_with(char::is_whitespace));
    for prive in ["\\", ":/", "/home", "balade", "un-port", b.depot.to_str().unwrap(), b.videos.to_str().unwrap()] {
        assert!(!notice.contains(prive), "« {prive} » est dans la notice : {notice}");
    }
    let ailleurs = Banc::vide();
    ailleurs.commande(&["aide"]);
    assert_eq!(fs::read_to_string(rs(&ailleurs).join("notice.md")).unwrap(), notice);

    // Une notice changée à la main est refaite au lancement suivant.
    fs::write(rs(&b).join("notice.md"), "une autre notice\n").unwrap();
    b.commande(&["liste"]);
    assert_eq!(fs::read_to_string(rs(&b).join("notice.md")).unwrap(), notice);
}

#[test]
fn le_dossier_commun_est_celui_de_suite_dossier_sinon_suite_studio_dans_les_applis_sinon_chez_la_personne() {
    let b = deux_videos();
    let racine = b.suite.parent().unwrap().to_path_buf();
    let lancer = |choisi: Option<&str>, applis: Option<&Path>, maison: &Path| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_reference"));
        c.arg("liste").env("REFERENCES_DEPOT", &b.depot).env("REFERENCES_VIDEOS", &b.videos).env("REFERENCES_JOURNAL", &b.journal)
            .env("HOME", maison).env("USERPROFILE", maison).env_remove("SUITE_DOSSIER").env_remove("LOCALAPPDATA");
        if let Some(choisi) = choisi {
            c.env("SUITE_DOSSIER", choisi);
        }
        if let Some(applis) = applis {
            c.env("LOCALAPPDATA", applis);
        }
        assert!(c.output().unwrap().status.success());
    };
    let fiche = |dossier: &Path| dossier.join("RS").join("fiche.json").is_file();

    // Le dossier des applis de Windows, sous le nom « Suite Studio ». Un SUITE_DOSSIER vide ne dit rien.
    let (applis, maison) = (racine.join("applis"), racine.join("maison"));
    lancer(Some(""), Some(&applis), &maison);
    assert!(fiche(&applis.join("Suite Studio")));
    assert!(!maison.exists());

    // Sans dossier des applis (ou vide), « Suite Studio » chez la personne : la même règle que le lanceur.
    lancer(None, None, &maison);
    assert!(fiche(&maison.join("Suite Studio")));
    let autre = racine.join("autre maison");
    let mut vide = Command::new(env!("CARGO_BIN_EXE_reference"));
    vide.arg("liste").env("REFERENCES_DEPOT", &b.depot).env("REFERENCES_VIDEOS", &b.videos).env("REFERENCES_JOURNAL", &b.journal)
        .env("HOME", &autre).env("USERPROFILE", &autre).env_remove("SUITE_DOSSIER").env("LOCALAPPDATA", "");
    assert!(vide.output().unwrap().status.success());
    assert!(fiche(&autre.join("Suite Studio")));

    // SUITE_DOSSIER passe devant tout.
    let choisi = racine.join("choisi");
    lancer(Some(choisi.to_str().unwrap()), Some(&racine.join("d'autres applis")), &maison);
    assert!(fiche(&choisi));
    assert!(!racine.join("d'autres applis").exists());
}

#[test]
fn la_page_dit_qu_elle_tourne_et_l_efface_quand_on_l_arrete() {
    let b = deux_videos();
    b.ecrire_page("index.html", "<!doctype html>");
    let vivant = rs(&b).join("vivant.json");

    // Une commande ou un serveur MCP ne disent pas « je tourne » : ce qui tourne, c'est la page.
    assert!(b.commande(&["liste"]).reussie);
    b.mcp(&[]);
    assert!(!vivant.exists());

    let page = b.page();
    let v = publie(&b, "vivant.json");
    assert_eq!(cles(&v), ["v", "pid", "depuis"]);
    assert_eq!((&v["v"], &v["pid"]), (&json!(1), &json!(page.pid())));
    assert!(est_une_heure(v["depuis"].as_str().unwrap()), "{v}");
    // Elle a déposé sa fiche comme tout lancement.
    assert_eq!(publie(&b, "fiche.json")["code"], "RS");

    // Ctrl+C dans le terminal : la page s'arrête proprement et retire son fichier.
    #[cfg(unix)]
    {
        assert!(page.arreter());
        assert!(!vivant.exists());
        assert_eq!(Banc::noms(&rs(&b)), ["attente.json", "fiche.json", "notice.md", "projets.json"]);
    }
}

#[test]
fn ce_qui_attend_la_personne_est_publie_des_que_ca_change() {
    let b = deux_videos();
    for image in ["000m04s.jpg", "000m09s.jpg", "000m14s.jpg"] {
        b.ecrire(&format!("references/une-balade/images/{image}"), "image");
    }

    // Deux références pas encore rangées. Les mots sont ceux de l'écran, en anglais.
    assert!(b.commande(&["liste"]).reussie);
    let a = publie(&b, "attente.json");
    assert_eq!(cles(&a), ["v", "maj", "attentes"]);
    assert_eq!(a["v"], 1);
    assert!(est_une_heure(a["maj"].as_str().unwrap()), "{a}");
    assert_eq!(a["attentes"], json!([{ "quoi": "references to sort", "nombre": 2 }]));

    // Une IA propose le texte d'une image : il attend d'être relu, sur sa référence. C'est publié sans attendre un autre lancement.
    assert!(ia(&b, "assistant", &["decrire", "une-balade/000m04s.jpg", "--sujet", "Un pont dans la brume"]).reussie);
    let a = publie(&b, "attente.json");
    assert_eq!(a["attentes"], json!([
        { "quoi": "references to sort", "nombre": 2 },
        { "projet": "RS-P02", "quoi": "image texts to review", "nombre": 1 },
    ]));
    assert_eq!(cles(&a["attentes"][1]), ["projet", "quoi", "nombre"]);
    // N'importe laquelle des quatre parties du texte compte. Un texte sans un mot (une image seulement classée) n'attend pas de relecture.
    assert!(ia(&b, "assistant", &["decrire", "une-balade/000m09s.jpg", "--art", "Peinture numérique"]).reussie);
    assert_eq!(publie(&b, "attente.json")["attentes"][1]["nombre"], 2);
    assert!(ia(&b, "assistant", &["decrire", "une-balade/000m14s.jpg", "--categories", "style"]).reussie);
    let a = publie(&b, "attente.json");
    assert_eq!(a["attentes"][1]["nombre"], 2);

    // « maj » ne change que si la liste change : la même liste, relue une heure après, garde sa date.
    let ancienne = serde_json::to_string(&json!({ "v": 1, "maj": "2026-01-01T00:00:00Z", "attentes": a["attentes"] })).unwrap();
    fs::write(rs(&b).join("attente.json"), &ancienne).unwrap();
    assert!(b.commande(&["liste"]).reussie);
    assert!(ia(&b, "lecture", &["fiche", "une-balade"]).reussie);
    assert_eq!(fs::read_to_string(rs(&b).join("attente.json")).unwrap(), ancienne);

    // La personne relit un texte : il n'attend plus, et la date avance. Puis l'autre : plus de texte à relire.
    assert!(b.commande(&["decrire", "une-balade/000m04s.jpg", "--relu"]).reussie);
    let a = publie(&b, "attente.json");
    assert_eq!(a["attentes"], json!([{ "quoi": "references to sort", "nombre": 2 }, { "projet": "RS-P02", "quoi": "image texts to review", "nombre": 1 }]));
    assert_ne!(a["maj"], "2026-01-01T00:00:00Z");
    assert!(est_une_heure(a["maj"].as_str().unwrap()), "{a}");
    assert!(b.commande(&["decrire", "une-balade/000m09s.jpg", "--relu"]).reussie);
    assert_eq!(publie(&b, "attente.json")["attentes"], json!([{ "quoi": "references to sort", "nombre": 2 }]));

    // Elle range une référence, puis l'autre : plus rien n'attend, la liste est vide.
    assert!(b.commande(&["ranger", "un-port", "--dans", "Cartes"]).reussie);
    assert_eq!(publie(&b, "attente.json")["attentes"], json!([{ "quoi": "references to sort", "nombre": 1 }]));
    assert!(b.commande(&["ranger", "une-balade", "--dans", "Cartes"]).reussie);
    assert_eq!(publie(&b, "attente.json")["attentes"], json!([]));
}

#[test]
fn un_geste_dans_la_page_met_a_jour_ce_qui_attend_sans_la_relancer() {
    let b = deux_videos();
    b.ecrire_page("index.html", "<!doctype html>");
    let page = b.page();
    assert_eq!(publie(&b, "attente.json")["attentes"], json!([{ "quoi": "references to sort", "nombre": 2 }]));

    assert_eq!(page.appeler("ranger", json!({ "noms": ["un-port"], "dans": "Cartes" })).statut, 200);

    assert_eq!(publie(&b, "attente.json")["attentes"], json!([{ "quoi": "references to sort", "nombre": 1 }]));
}

#[test]
fn les_projets_publies_sont_les_planches_et_les_references_que_le_journal_cite() {
    let b = deux_videos();

    // Sans planche ni appel noté : aucun projet. Publier toutes les références noierait la vue « par projet » du lanceur.
    assert!(b.commande(&["liste"]).reussie);
    assert_eq!(publie(&b, "projets.json"), json!({ "v": 1, "projets": [] }));
    assert_eq!(cles(&publie(&b, "projets.json")), ["v", "projets"]);

    // Une planche est le projet d'un film : elle est publiée avec son titre, dès qu'elle est créée.
    assert!(b.commande(&["planche", "Le canal à vélo", "--elements", "Écluse"]).reussie);
    assert_eq!(publie(&b, "projets.json")["projets"], json!([{ "code": "RS-P03", "titre": "Le canal à vélo" }]));

    // Une référence qu'un appel noté vise : le lanceur a besoin de son titre. C'est publié aussitôt, même pour une lecture.
    assert!(ia(&b, "images", &["fiche", "une-balade"]).reussie);
    assert_eq!(publie(&b, "projets.json")["projets"], json!([{ "code": "RS-P02", "titre": "Une balade" }, { "code": "RS-P03", "titre": "Le canal à vélo" }]));
    // La personne dans son terminal n'est pas notée : ce qu'elle lit n'est pas publié.
    assert!(b.commande(&["fiche", "un-port"]).reussie);
    assert_eq!(publie(&b, "projets.json")["projets"].as_array().unwrap().len(), 2);

    // Le code que l'outil d'où vient le film lui a donné suit la planche.
    assert!(b.commande(&["planche", "Le canal à vélo", "--origine", "SC-P01"]).reussie);
    assert_eq!(publie(&b, "projets.json")["projets"][1], json!({ "code": "RS-P03", "titre": "Le canal à vélo", "origine": "SC-P01" }));
    assert_eq!(cles(&publie(&b, "projets.json")["projets"][1]), ["code", "titre", "origine"]);

    // Un titre qui change est republié ; une référence sans titre porte le nom de son dossier.
    assert!(b.commande(&["fiche", "une-balade", "--titre", "Une balade au port"]).reussie);
    b.fiche("sans-titre", "{}");
    assert!(ia(&b, "images", &["fiche", "sans-titre"]).reussie);
    assert_eq!(publie(&b, "projets.json")["projets"], json!([
        { "code": "RS-P02", "titre": "Une balade au port" },
        { "code": "RS-P03", "titre": "Le canal à vélo", "origine": "SC-P01" },
        { "code": "RS-P04", "titre": "sans-titre" },
    ]));

    // Une origine écrite à la main dans une fiche, qui n'est pas le code d'un projet d'un autre outil, n'est pas publiée.
    b.fiche("a-la-main", r#"{ "titre": "À la main", "elements": [], "origine": "pas un code" }"#);
    assert!(b.commande(&["liste"]).reussie);
    assert_eq!(publie(&b, "projets.json")["projets"][3], json!({ "code": "RS-P05", "titre": "À la main" }));
}

#[test]
fn ce_qui_est_publie_suit_l_ordre_des_codes_pas_celui_des_noms() {
    // Cent une références : la centième porte RS-P100, qui vient après RS-P11. Une dernière, arrivée plus tard, passe devant par son nom.
    let b = Banc::nouveau();
    for n in 1..=101 {
        b.fiche(&format!("r{n:03}"), &format!(r#"{{ "titre": "Référence {n}", "categorie": "cartes" }}"#));
    }
    b.fiche("a-venir", r#"{ "titre": "À venir", "categorie": "cartes", "ajoute_le": "2026-06-01" }"#);
    b.ecrire("categories.json", r#"[{ "nom": "cartes", "titre": "Cartes" }]"#);
    for nom in ["a-venir", "r100", "r011"] {
        b.ecrire(&format!("references/{nom}/images/000m04s.jpg"), "image");
        assert!(ia(&b, "assistant", &["decrire", &format!("{nom}/000m04s.jpg"), "--sujet", "Un pont"]).reussie);
    }

    let codes = |fichier: &str, liste: &str, cle: &str| -> Vec<String> {
        publie(&b, fichier)[liste].as_array().unwrap().iter().map(|e| e[cle].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(codes("attente.json", "attentes", "projet"), ["RS-P11", "RS-P100", "RS-P102"]);
    assert_eq!(codes("projets.json", "projets", "code"), ["RS-P11", "RS-P100", "RS-P102"]);
}

#[test]
fn le_journal_des_appels_est_aussi_dans_le_dossier_commun_et_se_refait_depuis_celui_de_l_outil() {
    let b = deux_videos();
    let prive = || fs::read_to_string(b.journal.join("appels.jsonl")).unwrap();
    let commun = || fs::read_to_string(rs(&b).join("appels.jsonl")).unwrap();

    // La personne dans son terminal n'est pas notée : pas de journal, ni ici ni là.
    assert!(b.commande(&["liste"]).reussie);
    assert!(!rs(&b).join("appels.jsonl").exists());

    // Chaque appel noté laisse la même ligne dans les deux journaux, y compris un refus.
    assert!(ia(&b, "images", &["liste"]).reussie);
    assert!(!ia(&b, "images", &["ranger", "un-port", "--dans", "Cartes"]).reussie);
    assert_eq!(prive().lines().count(), 2);
    assert_eq!(commun(), prive());

    // Le dossier commun vidé : le journal revient au lancement suivant, et les numéros ne repartent pas en arrière.
    fs::remove_dir_all(&b.suite).unwrap();
    assert!(b.commande(&["liste"]).reussie);
    assert_eq!(commun(), prive());
    assert!(ia(&b, "images", &["categories"]).reussie);
    assert_eq!(commun(), prive());
    assert!(commun().lines().last().unwrap().contains(r#""id":"RS-000003""#), "{}", commun());

    // Un journal commun abîmé (une ligne en moins) est refait lui aussi.
    fs::write(rs(&b).join("appels.jsonl"), prive().lines().next().unwrap()).unwrap();
    assert!(b.commande(&["liste"]).reussie);
    assert_eq!(commun(), prive());
    assert_eq!(Banc::noms(&rs(&b)), ["appels.jsonl", "attente.json", "fiche.json", "notice.md", "projets.json"]);
}

#[test]
fn un_dossier_commun_qui_ne_s_ecrit_pas_ne_fait_echouer_aucun_appel() {
    let b = deux_videos();
    b.ecrire_page("index.html", "<!doctype html>");
    // Le dossier commun désigné est un fichier : rien ne peut s'y écrire.
    let bouche = b.suite.parent().unwrap().join("bouche");
    fs::write(&bouche, "pas un dossier").unwrap();
    let reglage = ("SUITE_DOSSIER", bouche.to_str().unwrap());

    let r = b.commande_reglee(&[reglage], &["--ia", "codex", "--role", "pilote", "ranger", "un-port", "--dans", "Cartes"]);
    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.erreur, "");
    let liste = b.commande_avec(reglage, &["liste"]);
    assert_eq!((liste.sortie.lines().count(), liste.erreur.as_str()), (2, ""));

    // L'appel est quand même noté dans le journal de l'outil.
    assert_eq!(b.appels().len(), 1);
    assert_eq!(fs::read_to_string(&bouche).unwrap(), "pas un dossier");

    // Un fichier qui ne peut pas être remplacé (un dossier porte son nom) : l'appel passe, et rien de provisoire ne reste.
    fs::create_dir_all(rs(&b).join("fiche.json")).unwrap();
    let r = b.commande(&["liste"]);
    assert_eq!((r.reussie, r.erreur.as_str()), (true, ""));
    assert_eq!(Banc::noms(&rs(&b)), ["appels.jsonl", "attente.json", "fiche.json", "notice.md", "projets.json"]);
}

#[test]
fn rien_de_prive_n_entre_dans_le_dossier_commun() {
    let b = Banc::nouveau();
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=secret", "plateforme": "youtube", "titre": "Une balade", "auteur": "Camille Inconnue", "pourquoi": "La lumière rasante" }"#);
    b.ecrire("references/une-balade/images/000m04s.jpg", "image");
    b.ecrire("references/une-balade/transcript.md", "**0:00** Le texte intime de la vidéo.\n");
    assert!(ia(&b, "pilote", &["decrire", "une-balade/000m04s.jpg", "--sujet", "Un pont dans la brume"]).reussie);
    assert!(ia(&b, "pilote", &["grouper", "Brume", "--images", "une-balade/000m04s.jpg", "--texte", "Des ponts noyés"]).reussie);
    assert!(ia(&b, "pilote", &["planche", "Le canal à vélo", "--elements", "Écluse=écluse de Sevran"]).reussie);
    assert!(ia(&b, "lecture", &["fiche", "une-balade"]).reussie);

    let tout: String = Banc::noms(&rs(&b)).iter().map(|f| fs::read_to_string(rs(&b).join(f)).unwrap()).collect();

    // Le titre d'un projet est le seul texte de la personne admis : il est dans projets.json, et nulle part ailleurs.
    assert!(tout.contains("Le canal à vélo") && tout.contains("Une balade"));
    for prive in ["brume", "Brume", "noyés", "Écluse", "Sevran", "Camille", "rasante", "intime", "secret", "watch?v", "000m04s", b.depot.to_str().unwrap(), b.videos.to_str().unwrap(), b.journal.to_str().unwrap()] {
        assert!(!tout.contains(prive), "« {prive} » est dans le dossier commun : {tout}");
    }
}

/// C286 : le lanceur est le juge de paix du nom d'un film (demande du 30 novembre 2026). Chaque outil de la suite sait donner ce
/// nom à son projet, sous la même forme partout : « <commande> rename <code du projet> --title "<nouveau titre>" ».
#[test]
fn renommer_un_projet_par_son_code_change_son_titre_garde_son_code_et_le_republie_aussitot() {
    let b = deux_videos();
    assert!(b.commande(&["planche", "Le canal à vélo", "--elements", "Écluse"]).reussie);
    assert_eq!(publie(&b, "projets.json")["projets"], json!([{ "code": "RS-P03", "titre": "Le canal à vélo" }]));

    let r = b.anglais(&["rename", "RS-P03", "--title", "De Montmartre à la Poudrerie, à vélo"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, "RS-P03 is now “De Montmartre à la Poudrerie, à vélo” (it was “Le canal à vélo”)\n");
    // Le code ne change jamais ; le nouveau titre est publié tout de suite, sans attendre un autre appel.
    assert_eq!(publie(&b, "projets.json")["projets"], json!([{ "code": "RS-P03", "titre": "De Montmartre à la Poudrerie, à vélo" }]));
    // Rien d'autre ne bouge dans le projet : ses éléments sont là, et il répond toujours à son code.
    let planche: Value = serde_json::from_str(&b.commande(&["planche", "De Montmartre à la Poudrerie, à vélo", "--json"]).sortie).unwrap();
    assert_eq!(planche["elements"][0]["nom"], "Écluse", "{planche}");
    // En français, puis en JSON : le code, le nom, le titre, et celui d'avant.
    assert_eq!(b.commande(&["rename", "RS-P03", "--title", "Le canal"]).sortie, "RS-P03 s'appelle maintenant « Le canal » (avant : « De Montmartre à la Poudrerie, à vélo »)\n");
    let r: Value = serde_json::from_str(&b.commande(&["rename", "RS-P03", "--title", "Le canal à vélo", "--json"]).sortie).unwrap();
    assert_eq!(r, json!({ "code": "RS-P03", "nom": "le-canal-a-velo", "titre": "Le canal à vélo", "avant": "Le canal" }));
    // Une référence se renomme de la même façon ; l'ancienne forme (show <nom> --title) passe toujours.
    assert!(b.commande(&["rename", "RS-P01", "--title", "Un port, le matin"]).reussie);
    assert!(b.commande(&["show", "une-balade", "--title", "Une balade au port"]).reussie);
    let liste: Value = serde_json::from_str(&b.commande(&["list", "--json"]).sortie).unwrap();
    let titres: Vec<Value> = liste["references"].as_array().unwrap().iter().map(|f| json!([f["code"], f["titre"]])).collect();
    assert_eq!(titres, [json!(["RS-P03", "Le canal à vélo"]), json!(["RS-P01", "Un port, le matin"]), json!(["RS-P02", "Une balade au port"])], "{liste}");
}

#[test]
fn renommer_se_note_rename_dans_edit_reste_ferme_a_qui_lit_et_passe_par_le_mcp() {
    let b = deux_videos();
    assert!(b.commande(&["planche", "Le canal à vélo", "--elements", "Écluse"]).reussie);
    let renomme = |role: &str, titre: &str| ia(&b, role, &["rename", "RS-P03", "--title", titre]);

    // Lire n'ouvre pas « edit » ; proposer non plus : une IA qui aligne un nom se présente en pilote.
    assert_eq!(renomme("read", "Autre").erreur.lines().next(), Some("« rename » est fermé au rôle « read »."));
    assert!(!renomme("assistant", "Autre").reussie);
    assert_eq!(publie(&b, "projets.json")["projets"][0]["titre"], "Le canal à vélo", "un refus ne change rien");
    assert!(renomme("pilot", "Le long du canal").reussie);
    // Par le MCP : la même commande, les mêmes mots.
    let appel = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "call", "arguments": { "calls": [
        { "command": "rename", "arguments": { "name": "RS-P03", "title": "Par le MCP" } },
    ] } } });
    let r = b.mcp_role("pilot", &[appel]);
    assert_eq!(r[0]["result"]["structuredContent"]["resultats"][0], json!({ "commande": "rename", "reponse": { "code": "RS-P03", "nom": "par-le-mcp", "titre": "Par le MCP", "avant": "Le long du canal" } }), "{}", r[0]);
    assert_eq!(publie(&b, "projets.json")["projets"][0], json!({ "code": "RS-P03", "titre": "Par le MCP" }));

    let notes: Vec<Value> = b.appels().iter().map(|l| json!([l["role"], l["commande"], l["categorie"], l["resultat"], l["projet"], l["pris"]])).collect();
    assert_eq!(notes, [
        json!(["read", "rename", "edit", "refuse", "RS-P03", "nothing: closed to role read"]),
        json!(["assistant", "rename", "edit", "refuse", "RS-P03", "nothing: closed to role assistant"]),
        json!(["pilot", "rename", "edit", "ok", "RS-P03", "1 change"]),
        json!(["pilot", "rename", "edit", "ok", "RS-P03", "1 change"]),
    ]);

    // Mal demandé : le refus dit le geste, avec la forme commune.
    let sans_titre = b.anglais(&["rename", "RS-P03"]).erreur;
    assert_eq!(sans_titre, "The new title is missing.\nFor example: reference rename RS-P03 --title \"The new title\".\n");
    assert_eq!(b.anglais(&["rename", "RS-P03", "--title", "  "]).erreur, sans_titre);
    assert_eq!(b.anglais(&["rename", "--title", "Sans code"]).erreur, "The code of the project is missing.\nFor example: reference rename RS-P12 --title \"The new title\". “reference list --json” gives the code of each reference.\n");
    assert_eq!(b.anglais(&["rename", "RS-P99", "--title", "Nulle part"]).erreur.lines().next(), Some("Unknown code: RS-P99"));
    // Le lanceur écrit la ligne à lancer avec la commande que la fiche de l'outil annonce.
    assert_eq!(publie(&b, "fiche.json")["commande"], "reference");
}
