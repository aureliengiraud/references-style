//! C254 : ajouter une vidéo par son lien. Le lien devient une référence : la vidéo reste sur le PC ; la fiche, le transcript
//! et dix images au plus vont dans le dépôt. yt-dlp est joué par un faux (un script sh, sans réseau) : ces essais tournent
//! sous Linux (le cloud, la CI), pas sous Windows. ffmpeg, lui, est le vrai.
#![cfg(unix)]
mod banc;
use banc::{Banc, FauxYtDlp};
use serde_json::{Value, json};

const LIEN: &str = "https://www.youtube.com/watch?v=abc";
const NOM: &str = "comment-les-cartes-mentent";

fn essai() -> Option<FauxYtDlp> {
    FauxYtDlp::nouveau()
}

/// Ce que ces essais demandent en plus au banc.
trait Ajoute {
    fn ajouter(&self, faux: &[(&str, &str)], args: &[&str]) -> Value;
    fn fiche(&self) -> Value;
}

impl Ajoute for FauxYtDlp {
    fn ajouter(&self, faux: &[(&str, &str)], args: &[&str]) -> Value {
        self.json(faux, &[&["ajouter"], args].concat())
    }

    fn fiche(&self) -> Value {
        self.b.json(&format!("references/{NOM}/reference.json"))
    }
}

fn aujourd_hui() -> String {
    String::from_utf8(std::process::Command::new("date").args(["-u", "+%Y-%m-%d"]).output().unwrap().stdout).unwrap().trim().to_string()
}

#[test]
fn ajouter_la_video_reste_sur_le_pc_la_fiche_le_transcript_et_les_images_vont_dans_le_depot() {
    let Some(e) = essai() else { return };

    let r = e.ajouter(&[], &[LIEN, "--pourquoi", "Les cartes animées"]);

    assert_eq!(r, json!({ "nom": NOM, "titre": "Comment les cartes mentent", "video": true, "lignes": 2, "decoupees": 3, "images": ["000m00s.jpg", "000m02s.jpg", "000m04s.jpg"] }));
    assert_eq!(Banc::noms(&e.b.videos), [NOM], "pas de dossier provisoire oublié");
    assert!(e.b.videos.join(NOM).join("video.mkv").is_file());
    assert_eq!(Banc::noms(&e.b.videos.join(NOM).join("plans")), ["000m00s.jpg", "000m02s.jpg", "000m04s.jpg"]);
    let reference = e.b.depot.join("references").join(NOM);
    assert_eq!(Banc::noms(&reference), ["apercu.jpg", "images", "reference.json", "style.md", "transcript.md"]);
    assert_eq!(e.fiche(), json!({ "url": LIEN, "plateforme": "youtube", "titre": "Comment les cartes mentent", "auteur": "Vox", "duree": 6, "ajoute_le": aujourd_hui(), "pourquoi": "Les cartes animées" }));
    assert_eq!(Banc::noms(&reference.join("images")), ["000m00s.jpg", "000m02s.jpg", "000m04s.jpg"]);
    assert!(e.b.lire(&format!("references/{NOM}/style.md")).starts_with("# Style : Comment les cartes mentent"));
    // Le transcript prend les sous-titres dans la langue de la vidéo.
    assert_eq!(e.b.lire(&format!("references/{NOM}/transcript.md")), format!("# Transcript : Comment les cartes mentent\n\n{LIEN}\n\n**0:00** hello everyone\n\n**1:00** maps lie\n"));
    assert_eq!(e.appels(), [format!("video {LIEN}")]);
}

#[test]
fn ajouter_se_lit_en_quelques_lignes_et_dit_son_avancement_a_cote() {
    let Some(e) = essai() else { return };

    let r = e.commande(&[], &["ajouter", LIEN, "--serie", "  Tutoriels de cartes "]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, format!("Référence prête : {NOM}\nTranscript : 2 lignes\nImages : 3 gardées sur 3 découpées\n"));
    // L'avancement va sur l'autre sortie : la réponse reste courte, et un programme qui la lit n'est pas gêné.
    for etape in ["Je récupère la vidéo (yt-dlp)…", "[download] Destination: ", &format!("Fiche écrite : references/{NOM}"), "Je découpe la vidéo en images (ffmpeg)…"] {
        assert!(r.erreur.contains(etape), "il manque « {etape} » dans : {}", r.erreur);
    }
    assert_eq!(e.fiche()["serie"], "Tutoriels de cartes");
    assert!(e.b.commande(&["liste"]).sortie.starts_with(&format!("{NOM}\tComment les cartes mentent\tVox\t{LIEN}\tTutoriels de cartes")));
}

#[test]
fn ajouter_ecrit_les_memes_fichiers_que_l_outil_node() {
    let (Some(e), Some(node)) = (essai(), banc::node()) else { return };
    let autre = essai().unwrap();
    let yt_dlp = banc::faux_yt_dlp();
    let outil = format!("{}/../../outil/reference.mjs", env!("CARGO_MANIFEST_DIR"));

    let par_node = std::process::Command::new(&node).args([outil.as_str(), "ajouter", LIEN, "--pourquoi", "Les cartes animées", "--serie", "Cartes"])
        .env("REFERENCES_DEPOT", &autre.b.depot).env("REFERENCES_VIDEOS", &autre.b.videos).env("YT_DLP", &yt_dlp).env("FAUX_FILM", &autre.film).env("TZ", "UTC").output().unwrap();
    e.ajouter(&[], &[LIEN, "--pourquoi", "Les cartes animées", "--serie", "Cartes"]);

    assert!(par_node.status.success(), "{}", String::from_utf8_lossy(&par_node.stderr));
    for fichier in ["reference.json", "transcript.md", "style.md"] {
        let chemin = format!("references/{NOM}/{fichier}");
        assert_eq!(e.b.lire(&chemin), autre.b.lire(&chemin), "{fichier}");
    }
    assert_eq!(Banc::noms(&e.b.depot.join("references").join(NOM).join("images")), Banc::noms(&autre.b.depot.join("references").join(NOM).join("images")));
    let sur_le_pc = |b: &Banc| Banc::noms(&b.videos.join(NOM));
    assert_eq!(sur_le_pc(&e.b), sur_le_pc(&autre.b));
}

#[test]
fn ajouter_refuse_la_meme_video_une_deuxieme_fois_avant_tout_telechargement() {
    let Some(e) = essai() else { return };
    e.ajouter(&[], &[LIEN]);

    // Le même lien, puis la même vidéo par d'autres formes de lien.
    for lien in [LIEN, "https://youtu.be/abc?si=xyz", "https://youtu.be/abc/", "https://m.youtube.com/watch?t=3&v=abc", "https://youtube.com/shorts/abc?is=xyz", "https://www.youtube.com/live/abc"] {
        assert_eq!(deja_la(&e.commande(&[], &["ajouter", lien]).erreur), DEJA, "{lien}");
    }
    assert_eq!(e.commande(&[], &["ajouter", LIEN, "--textes"]).erreur, DEJA);
    assert_eq!(e.appels(), [format!("video {LIEN}")], "yt-dlp n'a pas été relancé");
}

/// La fin de ce que la commande dit en refusant une vidéo déjà là (avant, elle a pu dire où elle en était).
fn deja_la(erreur: &str) -> String {
    erreur.rsplit_once("Déjà").map(|(_, fin)| format!("Déjà{fin}")).unwrap_or_default()
}
const DEJA: &str = "Déjà dans la bibliothèque : comment-les-cartes-mentent\nPour refaire ses images : la commande « cut ».\n";

#[test]
fn ajouter_refuse_le_meme_reel_instagram_par_un_autre_lien_et_laisse_entrer_un_autre_reel() {
    let Some(e) = essai() else { return };
    const REEL: &str = "https://www.instagram.com/reel/abc/";
    e.ajouter(&[], &[REEL]);

    for lien in [REEL, "https://www.instagram.com/reel/abc/?igsh=xyz", "https://instagram.com/reels/abc", "https://www.instagram.com/p/abc/", "https://www.instagram.com/tv/abc", "https://www.instagram.com/harvath.art/reel/abc/"] {
        assert_eq!(deja_la(&e.commande(&[], &["ajouter", lien]).erreur), DEJA, "{lien}");
    }
    assert_eq!(e.appels(), [format!("video {REEL}")], "yt-dlp n'a pas été relancé");

    assert_eq!(e.ajouter(&[], &["https://www.instagram.com/reel/abd/"])["nom"], "comment-les-cartes-mentent-2");
    // Le même identifiant sur une autre plateforme n'est pas la même vidéo.
    assert_eq!(e.ajouter(&[], &["https://youtu.be/abc"])["nom"], "comment-les-cartes-mentent-3");
    // Deux liens où l'outil ne lit pas d'identifiant ne sont pas pris pour la même vidéo.
    assert_eq!(e.ajouter(&[], &["https://www.instagram.com/stories/vox/1/"])["nom"], "comment-les-cartes-mentent-4");
    assert_eq!(e.ajouter(&[], &["https://www.instagram.com/stories/vox/2/"])["nom"], "comment-les-cartes-mentent-5");
}

#[test]
fn ajouter_refuse_apres_coup_une_video_que_la_plateforme_dit_deja_la_et_ne_laisse_rien_de_l_essai() {
    let Some(e) = essai() else { return };
    e.ajouter(&[], &["https://www.instagram.com/reel/abc/"]);

    // Un lien de partage : l'outil n'y lit pas l'identifiant du reel. C'est la fiche rendue par yt-dlp qui dit de quelle vidéo
    // il s'agit. C'est aussi ce qui arrête un deuxième ajout de la même vidéo lancé pendant que le premier télécharge encore.
    let fiche = r#"{"id":"abc","title":"Le reel partagé","uploader":"Vox","duration":6,"webpage_url":"https://www.instagram.com/reel/abc/"}"#;
    let refus = e.commande(&[("FAUX_FICHE", fiche)], &["ajouter", "https://www.instagram.com/share/reel/BAxyz"]);

    assert!(!refus.reussie);
    assert_eq!(deja_la(&refus.erreur), DEJA);
    assert_eq!(Banc::noms(&e.b.depot.join("references")), ["_modele", "comment-les-cartes-mentent"]);
    assert_eq!(Banc::noms(&e.b.videos), ["comment-les-cartes-mentent"]);
}

#[test]
fn ajouter_refuse_un_nom_deja_pris_et_numerote_un_titre_deja_pris() {
    let Some(e) = essai() else { return };

    assert_eq!(e.ajouter(&[], &[LIEN, "--nom", "Vox cartes"])["nom"], "vox-cartes");
    assert_eq!(e.commande(&[], &["ajouter", "https://youtu.be/autre", "--nom", "vox-cartes"]).erreur, "Une référence porte déjà ce nom : vox-cartes\nDonne un autre nom.\n");
    assert_eq!(e.ajouter(&[], &["https://youtu.be/autre"])["nom"], NOM);
    assert_eq!(e.ajouter(&[], &["https://youtu.be/encore"])["nom"], "comment-les-cartes-mentent-2");
}

#[test]
fn ajouter_refuse_un_pourquoi_trop_long_avant_tout_telechargement() {
    let Some(e) = essai() else { return };

    let r = e.commande(&[], &["ajouter", LIEN, "--pourquoi", &"a".repeat(2001)]);

    assert_eq!(r.erreur, "Ce texte fait 2001 caractères : c'est 2000 au plus.\nRaccourcis-le.\n");
    assert_eq!(e.appels(), [] as [&str; 0], "rien n'est coupé en silence, et yt-dlp n'a pas été lancé");
    // La série, elle, est une étiquette : elle est raccourcie à 80 caractères, comme dans l'outil Node.
    e.ajouter(&[], &[LIEN, "--serie", &"é".repeat(90)]);
    assert_eq!(e.fiche()["serie"], "é".repeat(80));
}

#[test]
fn ajouter_un_reel_instagram_prend_le_debut_de_sa_legende_et_lit_la_duree_dans_la_video() {
    let Some(e) = essai() else { return };
    let fiche = r#"{"id":"x","title":"Video by harvath.art","uploader":"Logan Harvath","description":"\nThis artist uses hundred-year-old painting techniques in Photoshop.\n\n#art #conceptart"}"#;

    let r = e.ajouter(&[("FAUX_FICHE", fiche)], &["https://www.instagram.com/reel/abc/"]);

    assert_eq!(r["nom"], "this-artist-uses-hundred-year-old-painting-techniques-in-pho");
    let ecrite = e.b.json("references/this-artist-uses-hundred-year-old-painting-techniques-in-pho/reference.json");
    assert_eq!((ecrite["plateforme"].clone(), ecrite["titre"].clone(), ecrite["auteur"].clone(), ecrite["duree"].clone()),
        (json!("instagram"), json!("This artist uses hundred-year-old painting techniques in Photoshop."), json!("Logan Harvath"), json!(6)));
}

/// Largeur et hauteur d'une image, lues par ffprobe.
fn taille(image: &std::path::Path) -> (u32, u32) {
    let r = std::process::Command::new("ffprobe").args(["-v", "error", "-show_entries", "stream=width,height", "-of", "csv=p=0"]).arg(image).output().unwrap();
    let dit = String::from_utf8(r.stdout).unwrap();
    let (l, h) = dit.trim().split_once(',').unwrap_or_else(|| panic!("ffprobe : {dit}"));
    (l.parse().unwrap(), h.parse().unwrap())
}

#[test]
fn ajouter_fait_un_apercu_les_images_gardees_cote_a_cote_en_une_seule_image() {
    let Some(e) = essai() else { return };

    e.ajouter(&[], &[LIEN]);

    let apercu = e.b.depot.join("references").join(NOM).join("apercu.jpg");
    let (largeur, hauteur) = taille(&apercu);
    let (l1, h1) = taille(&e.b.depot.join("references").join(NOM).join("images").join("000m00s.jpg"));
    // Trois images gardées : trois vignettes de 320 de haut sur une ligne, dans leur ordre.
    assert_eq!(hauteur, 320);
    assert_eq!(largeur, 3 * ((l1 * 320 / h1) & !1));
    assert_eq!(e.b.json(&format!("references/{NOM}/reference.json")).get("apercu"), None, "l'aperçu se refait, il ne s'écrit pas dans la fiche");
    let r = e.b.commande(&["show", NOM, "--json"]);
    assert_eq!(serde_json::from_str::<Value>(&r.sortie).unwrap()["apercu"], format!("references/{NOM}/apercu.jpg"));
    // Garder une seule image refait l'aperçu avec elle seule.
    e.b.commande(&["show", NOM, "--images", "000m02s.jpg"]);
    assert_eq!(taille(&apercu).0, (l1 * 320 / h1) & !1);
}

#[test]
fn ajouter_garde_la_date_de_la_video_et_sa_description_entiere() {
    let Some(e) = essai() else { return };
    let fiche = r#"{"id":"x","title":"Video by harvath.art","uploader":"Logan Harvath","upload_date":"20231105","description":"\nThree layers of parallax.\n\nMade in After Effects. #3d "}"#;

    let r = e.ajouter(&[("FAUX_FICHE", fiche)], &["https://www.instagram.com/reel/abc/"]);

    let ecrite = e.b.json(&format!("references/{}/reference.json", r["nom"].as_str().unwrap()));
    assert_eq!(ecrite["date_video"], "2023-11-05");
    assert_eq!(ecrite["description"], "Three layers of parallax.\n\nMade in After Effects. #3d");
    // Sans date ni description, la fiche ne prend pas de champ vide.
    e.ajouter(&[], &[LIEN]);
    let sans = e.fiche();
    assert!(sans.get("date_video").is_none() && sans.get("description").is_none(), "{sans}");
}

#[test]
fn ajouter_traduit_une_panne_de_yt_dlp_et_ne_laisse_rien() {
    let Some(e) = essai() else { return };
    let pannes = [
        ("ERROR: [youtube] abc: Private video", "La vidéo est privée : seuls son auteur et ses invités peuvent la lire.\nChoisis une autre vidéo.\n"),
        ("ERROR: [youtube] abc: Join this channel to get access to members-only content", "La vidéo est réservée aux membres de la chaîne ou à un public connecté.\nChoisis une autre vidéo.\n"),
        ("ERROR: [youtube] abc: Sign in to confirm you’re not a bot", "La plateforme bloque le téléchargement : elle demande une connexion ou limite les robots.\nRéessaie dans une heure. En attendant, l'extension « Transcript YouTube en un clic » copie le transcript sans rien télécharger.\n"),
        ("ERROR: [youtube] abc: Video unavailable", "Vidéo introuvable ou retirée par son auteur.\nVérifie le lien dans le navigateur.\n"),
        ("WARNING: No supported JavaScript runtime could be found\nERROR: Sign in to confirm", "yt-dlp n'a pas trouvé Deno, le petit moteur JavaScript dont YouTube a besoin.\nInstalle-le : winget install DenoLand.Deno, puis rouvre le terminal.\n"),
        ("ERROR: ffmpeg not found. Please install", "yt-dlp n'a pas trouvé ffmpeg pour assembler la vidéo.\nInstalle-le : winget install Gyan.FFmpeg, puis rouvre le terminal.\n"),
        ("WARNING: quelque chose\nERROR: une panne inconnue", "yt-dlp a échoué (code 1) : ERROR: une panne inconnue\nMets yt-dlp à jour (winget upgrade yt-dlp.yt-dlp) : YouTube change souvent et une ancienne version casse.\n"),
    ];

    for (dit, attendu) in pannes {
        let r = e.commande(&[("FAUX_ERREUR", dit)], &["ajouter", LIEN]);
        assert!(!r.reussie);
        assert!(r.erreur.ends_with(attendu), "{dit}\n{}", r.erreur);
    }
    assert_eq!(Banc::noms(&e.b.videos), [] as [&str; 0], "rien ne reste sur le PC");
    assert_eq!(Banc::noms(&e.b.depot.join("references")), ["_modele"]);
    // yt-dlp absent : le message dit comment l'installer.
    let sans = e.b.commande_avec(("YT_DLP", "yt-dlp-absent"), &["ajouter", LIEN]);
    assert!(sans.erreur.ends_with("yt-dlp introuvable (yt-dlp-absent).\nInstalle yt-dlp et Deno : winget install yt-dlp.yt-dlp puis winget install DenoLand.Deno, et rouvre le terminal.\n"), "{}", sans.erreur);
    assert_eq!(Banc::noms(&e.b.videos), [] as [&str; 0]);
}

#[test]
fn ajouter_en_textes_seulement_des_sous_titres_refuses_par_la_plateforme_sont_un_blocage_pas_une_video_muette() {
    let Some(e) = essai() else { return };

    // La plateforme laisse passer la fiche de la vidéo, puis refuse ses sous-titres (429).
    let r = e.commande(&[("FAUX_BLOQUE", "abc")], &["ajouter", LIEN, "--textes"]);

    assert!(r.erreur.ends_with("La plateforme bloque le téléchargement : elle demande une connexion ou limite les robots.\n\
        Réessaie dans une heure. En attendant, l'extension « Transcript YouTube en un clic » copie le transcript sans rien télécharger.\n"), "{}", r.erreur);
    assert_eq!(Banc::noms(&e.b.videos), [] as [&str; 0]);
    assert_eq!(Banc::noms(&e.b.depot.join("references")), ["_modele"], "pas de référence au texte vide");
}

#[test]
fn ajouter_une_video_sans_titre_prend_le_nom_reference_et_l_auteur_de_sa_chaine() {
    let Some(e) = essai() else { return };

    let r = e.ajouter(&[("FAUX_FICHE", r#"{"title":"","uploader":"","channel":"Carto","duration":6.4}"#)], &[LIEN]);

    assert_eq!((r["nom"].clone(), r["titre"].clone()), (json!("reference"), json!("reference")));
    let fiche = e.b.json("references/reference/reference.json");
    assert_eq!((fiche["titre"].clone(), fiche["auteur"].clone(), fiche["duree"].clone()), (json!("reference"), json!("Carto"), json!(6)));
}

#[test]
fn ajouter_refuse_tout_lien_qui_n_est_pas_une_video_youtube_ou_instagram() {
    let Some(e) = essai() else { return };
    const GESTE: &str = "Donne un seul lien https vers une vidéo YouTube (youtube.com, youtu.be) ou Instagram (instagram.com).\n";
    let refuses = [
        "http://www.youtube.com/watch?v=abc",    // pas https
        "https://exemple.fr/watch?v=abc",        // autre site
        "https://youtube.com.exemple.fr/watch",  // faux nez
        "https://moi@www.youtube.com/watch",     // identifiant glissé dans le lien
        "https://www.youtube.com:8443/watch",    // autre porte
        "https://www.youtube.com\\@exemple.fr/", // une barre à l'envers pour changer de site
        "https://127.0.0.1/watch",               // réseau local
        "https://www.youtube.com/watch?v=a b",   // deux mots
        "HTTPS://WWW.YouTube.com/watch?v=abc",   // un lien copié d'un navigateur est en minuscules
        "https://www.youtube.com./watch?v=abc",  // un point de trop
        "file:///etc/passwd",
        "",
    ];

    for lien in refuses {
        assert_eq!(e.commande(&[], &["ajouter", lien]).erreur, format!("Lien refusé : {lien}\n{GESTE}"), "{lien}");
    }
    // Une option à la place du lien ne passe pas non plus.
    assert!(!e.commande(&[], &["ajouter", "--exec=calc"]).reussie);
    assert_eq!(e.commande(&[], &["ajouter"]).erreur, format!("Lien refusé : \n{GESTE}"));
    assert_eq!(e.appels(), [] as [&str; 0], "yt-dlp n'a jamais été lancé");
    // Les formes acceptées.
    for lien in ["https://youtu.be/abc", " https://m.youtube.com/shorts/abc ", "https://youtube.com/watch?v=abc#t=3", "https://www.instagram.com/reel/abc/"] {
        assert!(e.commande(&[("FAUX_ERREUR", "ERROR: Video unavailable")], &["ajouter", lien]).erreur.contains("Vidéo introuvable"), "{lien}");
    }
}

#[test]
fn ajouter_refuse_une_chaine_ou_une_liste_un_lien_youtube_doit_designer_une_seule_video() {
    let Some(e) = essai() else { return };
    // Sans ce refus, yt-dlp irait lire toutes les vidéos de la chaîne, l'une écrasant l'autre.
    let pas_une_video = [
        "https://www.youtube.com/@AtelierCartes", "https://www.youtube.com/channel/UCabc/videos", "https://www.youtube.com/playlist?list=PLabc",
        "https://www.youtube.com/watch?list=PLabc", "https://www.youtube.com/", "https://www.youtube.com", "https://youtu.be/",
    ];

    for lien in pas_une_video {
        assert_eq!(e.commande(&[], &["ajouter", lien]).erreur,
            format!("Ce lien ne désigne pas une vidéo : {lien}\nDonne le lien d'une seule vidéo. Pour les vidéos d'une chaîne : la commande « batch ».\n"), "{lien}");
    }
    assert_eq!(e.appels(), [] as [&str; 0], "yt-dlp n'a jamais été lancé");
    // Une vidéo ouverte depuis une liste reste une vidéo : yt-dlp la prend seule (--no-playlist).
    assert_eq!(e.ajouter(&[], &["https://www.youtube.com/watch?v=abc&list=PLabc"])["nom"], NOM);
}

#[test]
fn ajouter_en_textes_seulement_la_fiche_et_le_transcript_sans_video_ni_image() {
    let Some(e) = essai() else { return };

    let r = e.commande(&[], &["ajouter", LIEN, "--textes", "--serie", "Tutoriels de cartes"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, format!("Référence prête : {NOM}\nTranscript : 2 lignes\nTextes seulement : la vidéo n'est pas sur ce PC\n"));
    assert!(!e.b.videos.join(NOM).join("video.mkv").exists() && !e.b.videos.join(NOM).join("plans").exists());
    assert_eq!(Banc::noms(&e.b.depot.join("references").join(NOM)), ["reference.json", "style.md", "transcript.md"]);
    assert!(e.b.lire(&format!("references/{NOM}/transcript.md")).contains("hello everyone"));
    assert_eq!(e.fiche(), json!({ "url": LIEN, "plateforme": "youtube", "titre": "Comment les cartes mentent", "auteur": "Vox", "duree": 6, "ajoute_le": aujourd_hui(), "pourquoi": "", "serie": "Tutoriels de cartes" }));
    assert_eq!(e.appels(), [format!("textes {LIEN}")]);
}

#[test]
fn ajouter_en_textes_seulement_sans_sous_titres_le_transcript_dit_quoi_faire() {
    let Some(e) = essai() else { return };

    let r = e.ajouter(&[("FAUX_SANS_SOUS_TITRES", "1")], &[LIEN, "--textes"]);

    assert_eq!((r["lignes"].clone(), r["video"].clone()), (json!(0), json!(false)));
    assert!(e.b.lire(&format!("references/{NOM}/transcript.md")).ends_with(&format!("\n\nPas encore de transcript : cette vidéo n'a pas de sous-titres. Pour transcrire son audio, fais venir la vidéo : add {LIEN}\n")));
    assert!(e.b.commande(&["liste", "--json"]).sortie.contains("\"texte\": false"), "le texte n'est pas dit prêt");
}

#[test]
fn ajouter_le_meme_lien_apres_des_textes_seuls_fait_venir_la_video_et_garde_la_fiche_et_le_transcript() {
    let Some(e) = essai() else { return };
    e.ajouter(&[], &[LIEN, "--textes", "--pourquoi", "Les cartes"]);
    e.b.ecrire(&format!("references/{NOM}/transcript.md"), "corrigé à la main");

    let r = e.commande(&[], &["ajouter", "https://youtu.be/abc"]); // la même vidéo, par une autre forme de lien

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, format!("Référence prête : {NOM}\nTranscript gardé\nImages : 3 gardées sur 3 découpées\n"));
    assert_eq!(Banc::noms(&e.b.videos), [NOM]);
    assert!(e.b.videos.join(NOM).join("video.mkv").is_file());
    assert_eq!(Banc::noms(&e.b.depot.join("references").join(NOM).join("images")), ["000m00s.jpg", "000m02s.jpg", "000m04s.jpg"]);
    assert_eq!((e.fiche()["url"].clone(), e.fiche()["pourquoi"].clone()), (json!(LIEN), json!("Les cartes")));
    assert_eq!(e.b.lire(&format!("references/{NOM}/transcript.md")), "corrigé à la main");
    assert!(e.commande(&[], &["ajouter", LIEN]).erreur.contains("Déjà dans la bibliothèque"));
}

#[test]
fn ajouter_apres_des_textes_seuls_sans_sous_titres_refait_le_transcript_avec_la_video() {
    let Some(e) = essai() else { return };
    e.ajouter(&[("FAUX_SANS_SOUS_TITRES", "1")], &[LIEN, "--textes"]);

    let r = e.ajouter(&[], &[LIEN]);

    assert_eq!(r["lignes"], 2);
    assert!(e.b.lire(&format!("references/{NOM}/transcript.md")).contains("hello everyone"));
}

#[test]
fn ajouter_sans_sous_titres_ni_modele_whisper_cree_la_reference_et_dit_quoi_faire() {
    let Some(e) = essai() else { return };

    let r = e.commande(&[("FAUX_SANS_SOUS_TITRES", "1")], &["ajouter", LIEN]);

    // Une transcription impossible n'annule pas la référence : le transcript dit quoi faire, « transcrire » le refait.
    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, format!("Référence prête : {NOM}\nTranscript : aucune ligne, references/{NOM}/transcript.md dit pourquoi\nImages : 3 gardées sur 3 découpées\n"));
    assert!(r.erreur.contains("Pas encore de transcript : la vidéo n'a pas de sous-titres"), "{}", r.erreur);
    let transcript = e.b.lire(&format!("references/{NOM}/transcript.md"));
    assert!(transcript.contains("Pas encore de transcript : la vidéo n'a pas de sous-titres, et il n'y a pas de modèle Whisper pour transcrire l'audio. Pose un modèle ggml"), "{transcript}");
    assert!(transcript.trim_end().ends_with(&format!("puis lance : transcribe {NOM}")), "{transcript}");
}

/// C283 : un ajout se lit en anglais, son avancement et ses refus aussi. La phrase écrite à la place d'un texte manquant suit la langue de l'appel.
#[test]
fn ajouter_repond_en_anglais() {
    let Some(e) = essai() else { return };
    let anglais = |faux: &[(&str, &str)], args: &[&str]| e.commande(&[&[banc::ANGLAIS], faux].concat(), args);

    assert_eq!(anglais(&[], &["add", "https://example.org/x"]).erreur, "Link refused: https://example.org/x\nGive a single https link to a YouTube video (youtube.com, youtu.be) or an Instagram one (instagram.com).\n");
    assert!(anglais(&[("FAUX_ERREUR", "ERROR: Video unavailable")], &["add", LIEN]).erreur.ends_with("Video not found or removed by its author.\nCheck the link in the browser.\n"));
    assert!(anglais(&[("FAUX_ERREUR", "ERROR: [youtube] abc: Sign in to confirm you’re not a bot")], &["add", LIEN]).erreur.ends_with("The platform blocks the download: it asks for a sign-in or limits robots.\n\
        Try again in an hour. Meanwhile, the “Transcript YouTube en un clic” extension copies the transcript without downloading anything.\n"));

    let textes = anglais(&[("FAUX_SANS_SOUS_TITRES", "1")], &["add", LIEN, "--text-only"]);
    assert_eq!(textes.sortie, format!("Reference ready: {NOM}\nTranscript: no line, references/{NOM}/transcript.md says why\nTexts only: the video is not on this PC\n"));
    assert!(e.b.lire(&format!("references/{NOM}/transcript.md")).ends_with(&format!("\n\nNo transcript yet: this video has no subtitles. To transcribe its audio, bring the video here: add {LIEN}\n")));
    // La phrase écrite en anglais dit aussi que le texte manque : la liste ne le dit pas prêt, et la vidéo venue, il est refait.
    assert!(anglais(&[], &["list", "--json"]).sortie.contains("\"texte\": false"), "le texte n'est pas dit prêt");

    let r = anglais(&[], &["add", LIEN]);
    assert_eq!(r.sortie, format!("Reference ready: {NOM}\nTranscript: 2 lines\nImages: 3 kept out of 3 cut\n"));
    for etape in ["Fetching the video (yt-dlp)…", "Cutting the video into images (ffmpeg)…"] {
        assert!(r.erreur.contains(etape), "il manque « {etape} » dans : {}", r.erreur);
    }
    assert_eq!(anglais(&[], &["add", LIEN]).erreur, format!("Already in the library: {NOM}\nTo redo its images: the “cut” command.\n"));
}
