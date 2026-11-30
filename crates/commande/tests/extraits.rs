//! C259 : les extraits animés. Un passage d'une vidéo, cadré, gardé comme modèle : son clip, un dessin par pose, sa fiche.
//! « extraire » le découpe (ffmpeg), « regler » choisit les poses gardées, la cadence et le sens, « extraits » les liste
//! avec les demandes prêtes à coller dans Studio Image et Studio Motion. Tout reste sur le PC, à côté de la vidéo.
//! Sans ffmpeg sur la machine, ces essais sautent.
mod banc;
use banc::Banc;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

const REF: &str = "les-moulins";
const NOM: &str = "le-meunier-et-son-sac";
/// Le meunier : les 2,6 premières secondes, dans un cadre de 240 sur 80.
const MEUNIER: [&str; 10] = ["extraire", REF, "--element", "Le meunier et son sac", "--debut", "0", "--fin", "2.6", "--cadre", "20,80,240,80"];

/// Une référence et sa vidéo sur le PC : 4 secondes à 12 images par seconde, un carré blanc sur fond noir,
/// posé à l'abscisse « x » (une expression de ffmpeg, selon le temps t).
fn film(b: &Banc, nom: &str, x: &str) {
    b.fiche(nom, &format!(r#"{{ "url": "https://www.youtube.com/watch?v={nom}", "plateforme": "youtube", "titre": "Les moulins de Valombre" }}"#));
    std::fs::create_dir_all(b.videos.join(nom)).unwrap();
    let r = Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", "color=black:s=320x240:r=12:d=4", "-f", "lavfi", "-i", "color=white:s=40x40:r=12:d=4",
        "-filter_complex", &format!("[0][1]overlay=x='{x}':y=100"), "-c:v", "libx264", "-pix_fmt", "yuv420p", "-y"]).arg(b.videos.join(nom).join("video.mkv")).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
}

/// Le film des moulins : le carré est tenu 4 images à gauche, 4 au milieu, 4 à droite, 4 au milieu, et on recommence.
/// Trois poses, en aller et retour, 3 dessins par seconde.
fn moulins() -> Option<Banc> {
    if !banc::ffmpeg() {
        return None;
    }
    let b = Banc::nouveau();
    // Le temps, pas le numéro d'image : dans « overlay », n vaut 1 à la première image, et la première tenue ne ferait que 3 images.
    let tenue = "mod(t*3+0.01,4)";
    film(&b, REF, &format!("if(lt({tenue},1),40,if(lt({tenue},2),120,if(lt({tenue},3),200,120)))"));
    Some(b)
}

/// Deux autres films : un train qui glisse sans s'arrêter (une image, une pose), et un sémaphore qui n'a que deux poses.
const TRAIN: &str = "10+t*60";
const SEMAPHORE: &str = "if(lt(mod(t*3+0.01,2),1),40,200)";

fn dossier(b: &Banc, extrait: &str) -> PathBuf {
    b.videos.join(REF).join("extraits").join(extrait)
}

/// La réponse en JSON d'une commande qui doit réussir.
fn dit(b: &Banc, args: &[&str]) -> Value {
    let r = b.commande(&[args, &["--json"]].concat());
    assert!(r.reussie, "{}", r.erreur);
    serde_json::from_str(&r.sortie).unwrap_or_else(|e| panic!("{e} : {}", r.sortie))
}

/// Ce que dit une commande qui doit être refusée.
fn refus(b: &Banc, args: &[&str]) -> String {
    let r = b.commande(args);
    assert!(!r.reussie, "{}", r.sortie);
    r.erreur
}

/// La fiche d'un extrait, telle qu'elle est sur le PC.
fn fiche(b: &Banc, extrait: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dossier(b, extrait).join("extrait.json")).unwrap()).unwrap()
}

/// La taille d'un film ou d'une image, « largeur,hauteur », lue par ffprobe.
fn taille(fichier: &Path) -> String {
    let r = Command::new("ffprobe").args(["-v", "error", "-show_entries", "stream=width,height", "-of", "csv=p=0"]).arg(fichier).output().unwrap();
    String::from_utf8(r.stdout).unwrap().trim().to_string()
}

/// La clarté (0 à 255) du carré de 40 points pris en x = 200 dans une pose : blanc si le carré du film y est.
fn clarte_a_droite(pose: &Path) -> u8 {
    let r = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(pose).args(["-vf", "crop=40:40:200:100,scale=1:1", "-f", "rawvideo", "-pix_fmt", "gray", "-"]).output().unwrap();
    r.stdout[0]
}

/// Ce qui reste d'un travail en cours dans le dossier de la vidéo : rien, quand tout s'est bien fini ou bien défait.
fn restes(b: &Banc) -> Vec<String> {
    Banc::noms(&b.videos.join(REF)).into_iter().filter(|n| n.starts_with('.')).collect()
}

#[test]
fn extraire_une_boucle_garde_le_passage_cadre_un_dessin_par_pose_la_cadence_et_le_sens_mesures() {
    let Some(b) = moulins() else { return };

    let e = dit(&b, &MEUNIER);

    let ici = dossier(&b, NOM);
    assert_eq!(Banc::noms(&ici), ["clip.mkv", "extrait.json", "poses"]);
    assert_eq!(Banc::noms(&ici.join("poses")), ["01.png", "02.png", "03.png"]);
    assert_eq!(taille(&ici.join("clip.mkv")), "240,80");
    assert_eq!(taille(&ici.join("poses/01.png")), "240,80");
    let poses = json!([{ "fichier": "01.png", "tenue": 4, "gardee": true }, { "fichier": "02.png", "tenue": 4, "gardee": true }, { "fichier": "03.png", "tenue": 4, "gardee": true }]);
    let sur_le_pc = fiche(&b, NOM);
    let jour = sur_le_pc["cree_le"].as_str().unwrap();
    assert!(jour.len() == 10 && jour.split('-').all(|n| n.parse::<u32>().is_ok()), "{jour}");
    assert_eq!(sur_le_pc, json!({
        "element": "Le meunier et son sac", "genre": "boucle", "debut": 0, "fin": 2.6, "cadre": { "x": 20, "y": 80, "l": 240, "h": 80 }, "images_par_seconde": 12,
        "poses": poses, "suite": [1, 2, 3, 2, 1, 2, 3, 2], "cadence": 3, "sens": "allerRetour", "ordre": [1, 2, 3, 2], "note": "", "cree_le": jour,
    }));
    // La réponse : la fiche, et ce qui s'en déduit.
    let dossier_dit = ici.display().to_string();
    assert_eq!(e, json!({
        "nom": NOM, "element": "Le meunier et son sac", "genre": "boucle", "debut": 0, "fin": 2.6, "cadre": { "x": 20, "y": 80, "l": 240, "h": 80 }, "images_par_seconde": 12,
        "poses": poses, "suite": [1, 2, 3, 2, 1, 2, 3, 2], "cadence": 3, "sens": "allerRetour", "ordre": [1, 2, 3, 2], "note": "", "cree_le": jour,
        "dossier": dossier_dit, "detail": "3 poses · 3 dessins par seconde · 2,6 s",
        "demandes": {
            "image": format!("Dessine ma version de « Le meunier et son sac » en 3 images, une par pose, sur fond uni. Même taille et même cadrage dans chaque image. Suis les poses des modèles 01, 02 et 03. Garde mon style, pas celui des modèles.\nDossier du modèle : {dossier_dit}"),
            "motion": format!("Pose mes 3 dessins de « Le meunier et son sac » au même endroit sur mon fond. Fais-les défiler en aller et retour (ordre 1, 2, 3, 2), 3 dessins par seconde, pendant 2,6 secondes, puis recommence.\nDossier du modèle : {dossier_dit}"),
            "rotoscopie": format!("Détoure « Le meunier et son sac » dans clip.mkv et rends une image par pose, sur fond transparent.\nDossier du modèle : {dossier_dit}"),
        },
    }));
    // La vidéo d'origine n'est pas touchée, et rien ne traîne à côté d'elle.
    assert_eq!(Banc::noms(&b.videos.join(REF)), ["extraits", "video.mkv"]);
    // Rien ne va dans le dépôt Git.
    assert_eq!(Banc::noms(&b.depot.join("references").join(REF)), ["reference.json"]);
}

#[test]
fn extraire_depuis_le_milieu_de_la_video_sans_cadre_prend_toute_l_image_a_partir_du_bon_instant() {
    let Some(b) = moulins() else { return };

    // L'image 21 est dans la tenue « milieu » (20 à 23).
    let e = dit(&b, &["extraire", REF, "--element", "Plein cadre", "--debut", "1.7", "--fin", "3"]);

    let ici = dossier(&b, "plein-cadre");
    assert_eq!(taille(&ici.join("clip.mkv")), "320,240");
    assert_eq!(e["cadre"], Value::Null);
    // Le passage commence en plein élan : milieu, droite, milieu, gauche. Les poses sont numérotées d'un bout à l'autre du geste
    // (droite, milieu, gauche), pour que l'aller et retour « 1, 2, 3, 2 » soit bien le mouvement de la vidéo.
    assert_eq!(e["suite"].as_array().unwrap()[..4], [json!(2), json!(1), json!(2), json!(3)]); // selon l'arrondi, la toute fin peut reprendre le milieu
    assert_eq!((&e["sens"], &e["ordre"]), (&json!("allerRetour"), &json!([1, 2, 3, 2])));
    assert!(clarte_a_droite(&ici.join("poses/01.png")) > 200, "la pose 1 est le carré à droite");
    assert!(clarte_a_droite(&ici.join("poses/02.png")) < 50, "la pose 2 est le carré au milieu");
    assert_eq!(Banc::noms(&ici.join("poses")), ["01.png", "02.png", "03.png"]);
}

#[test]
fn deux_images_presque_pareilles_sont_la_meme_pose_qui_dure_et_le_seuil_regle_ce_presque() {
    let Some(b) = moulins() else { return };

    // Tout se ressemble : une seule pose, tenue tout le passage.
    let e = dit(&b, &[&MEUNIER[..], &["--seuil", "255"]].concat());

    assert_eq!((&e["poses"], &e["suite"], &e["cadence"]), (&json!([{ "fichier": "01.png", "tenue": 31, "gardee": true }]), &json!([1]), &json!(1)));
    assert_eq!(e["detail"], "1 pose · 1 dessin par seconde · 2,6 s");
    assert_eq!(Banc::noms(&dossier(&b, NOM).join("poses")), ["01.png"]);
    // Rien ne se ressemble : chaque image qui change est une pose, même revenue au même endroit.
    let e = dit(&b, &[&MEUNIER[..], &["--seuil", "0", "--remplacer"]].concat());
    assert!(e["poses"].as_array().unwrap().len() >= 3, "{}", e["poses"]);
    for seuil in ["300", "-1"] {
        assert_eq!(refus(&b, &[&MEUNIER[..], &["--remplacer", "--seuil", seuil]].concat()), format!("Seuil refusé : {seuil}\nDonne un nombre de 0 à 255 : plus bas, plus de poses.\n"));
    }
}

#[test]
fn une_rotation_ou_un_deplacement_ne_garde_qu_un_dessin_le_premier() {
    let Some(b) = moulins() else { return };

    for (genre, nom) in [("rotation", "les-ailes-du-moulin"), ("deplacement", "la-charrette")] {
        let e = dit(&b, &["extraire", REF, "--element", &nom.replace('-', " "), "--genre", genre, "--debut", "0", "--fin", "2.6", "--cadre", "20,80,240,80"]);

        assert_eq!(Banc::noms(&dossier(&b, nom).join("poses")), ["01.png"]);
        assert_eq!((&e["poses"], &e["suite"], &e["cadence"], &e["ordre"]), (&json!([{ "fichier": "01.png", "tenue": 31, "gardee": true }]), &json!([1]), &json!(0), &json!([1])));
        assert_eq!((&e["genre"], &e["detail"]), (&json!(genre), &json!("1 dessin · 2,6 s")));
    }
}

#[test]
fn un_mouvement_continu_garde_vingt_quatre_poses_reparties_et_deux_poses_qui_alternent_tournent_en_rond() {
    let Some(b) = moulins() else { return };
    film(&b, "le-train", TRAIN);
    film(&b, "le-semaphore", SEMAPHORE);

    // 36 images, toutes différentes : 24 dessins répartis, du premier au dernier ; l'ordre mesuré est celui du film.
    let e = dit(&b, &["extraire", "le-train", "--element", "Le train", "--debut", "0", "--fin", "3"]);

    let poses = e["poses"].as_array().unwrap();
    assert_eq!(poses.len(), 24);
    assert!(poses.iter().all(|p| p["tenue"] == 1 && p["gardee"] == true), "{}", e["poses"]);
    assert_eq!((&e["suite"], &e["ordre"]), (&json!((1..=24).collect::<Vec<_>>()), &json!((1..=24).collect::<Vec<_>>())));
    assert_eq!((&e["sens"], &e["cadence"], &e["detail"]), (&json!("rond"), &json!(8), &json!("24 poses · 8 dessins par seconde · 3 s")));
    let dessins = Banc::noms(&b.videos.join("le-train/extraits/le-train/poses"));
    assert_eq!((dessins.len(), dessins[0].as_str(), dessins[23].as_str()), (24, "01.png", "24.png"));
    // Le dernier dessin gardé est la dernière image du passage : à 2,92 s le train est en x = 185, et couvre plus de la moitié
    // du carré regardé (une image plus tôt, il n'en couvrirait que la moitié).
    let au_bout = clarte_a_droite(&b.videos.join("le-train/extraits/le-train/poses/24.png"));
    assert!(au_bout > 140, "{au_bout}");
    assert!(clarte_a_droite(&b.videos.join("le-train/extraits/le-train/poses/01.png")) < 50);

    // Deux poses qui alternent (1, 2, 1, 2) ne font pas un aller et retour : il en faut trois.
    let e = dit(&b, &["extraire", "le-semaphore", "--element", "Le sémaphore", "--debut", "0", "--fin", "2"]);
    assert_eq!((&e["suite"], &e["sens"], &e["ordre"], &e["cadence"]), (&json!([1, 2, 1, 2, 1, 2]), &json!("rond"), &json!([1, 2]), &json!(3)));
}

#[test]
fn extraire_refuse_ce_qui_est_mal_dit_avant_de_lancer_ffmpeg() {
    let Some(b) = moulins() else { return };
    // Si ffmpeg était lancé, la panne dirait « ffmpeg introuvable » : chaque refus tombe avant.
    let sans_ffmpeg = |args: &[&str]| {
        let r = b.commande_avec(("FFMPEG", "/nulle/part/ffmpeg"), args);
        assert!(!r.reussie, "{}", r.sortie);
        r.erreur
    };
    let avec = |change: &[&str]| {
        let mut args: Vec<&str> = MEUNIER.to_vec();
        for paire in change.chunks(2) {
            match args.iter().position(|a| *a == paire[0]) {
                Some(i) => args[i + 1] = paire[1],
                None => args.extend_from_slice(paire),
            }
        }
        sans_ffmpeg(&args)
    };

    assert_eq!(sans_ffmpeg(&["extraire", "inconnue", "--element", "Le meunier", "--debut", "0", "--fin", "1"]), "Référence inconnue : inconnue\nLes noms sont ceux de la commande « list ».\n");
    assert_eq!(sans_ffmpeg(&["extraire", "--element", "Le meunier", "--debut", "0", "--fin", "1"]), "Il manque le nom de la référence.\nPar exemple : reference extract une-balade. Les noms sont ceux de la commande « list ».\n");
    for vide in [vec!["--element", " "], vec![]] {
        assert_eq!(sans_ffmpeg(&[&["extraire", REF, "--debut", "0", "--fin", "1"], &vide[..]].concat()), "Il manque le nom de l'élément.\nDonne un nom court, par exemple « L'ouvrier à la pioche ».\n");
    }
    // Un nom trop long est refusé : rien n'est coupé en silence.
    assert_eq!(avec(&["--element", &"é".repeat(81)]), "Ce nom fait 81 caractères : c'est 80 au plus.\nRaccourcis-le.\n");
    assert_eq!(avec(&["--genre", "danse"]), "Genre inconnu : danse\nChoisis parmi : boucle, rotation, deplacement, effet.\n");
    let passage = "Donne un début et une fin en secondes, la fin après le début : --start 134 --end 136.5.\n";
    assert_eq!(avec(&["--fin", "0"]), format!("Passage refusé : de 0 à 0.\n{passage}"));
    assert_eq!(avec(&["--debut", "-1"]), format!("Passage refusé : de -1 à 2.6.\n{passage}"));
    assert_eq!(avec(&["--debut", "x"]), "L'argument « start » de « extract » doit être un nombre.\n");
    assert_eq!(sans_ffmpeg(&["extraire", REF, "--element", "Le meunier", "--debut", "0"]), format!("Il manque le début ou la fin du passage.\n{passage}"));
    assert_eq!(sans_ffmpeg(&["extraire", REF, "--element", "Le meunier", "--fin", "2"]), format!("Il manque le début ou la fin du passage.\n{passage}"));
    assert_eq!(avec(&["--fin", "25"]), "Un extrait dure 20 secondes au plus ; celui-ci en ferait 25.\nRapproche le début et la fin.\n");
    assert_eq!(avec(&["--debut", "1", "--fin", "21.26"]), "Un extrait dure 20 secondes au plus ; celui-ci en ferait 20,3.\nRapproche le début et la fin.\n");
    let cadre = "Cadre refusé.\nDonne quatre nombres entiers (x, y, largeur, hauteur) : un cadre de 16 pixels de côté au moins, dans l'image.\n";
    for tordu in ["0,0,8,80", "0,0,80,8", "-4,0,80,80", "0,-4,80,80", "20,80", "20,80,240,80,5", "0,0,17,80000000000"] {
        assert_eq!(avec(&["--cadre", tordu]), cadre, "{tordu}");
    }
    assert_eq!(avec(&["--cadre", "a,b,c,d"]), "L'argument « crop » de « extract » doit être une liste de nombres entiers.\n");
    assert_eq!(avec(&["--cadre", "1.5,0,80,80"]), "L'argument « crop » de « extract » doit être une liste de nombres entiers.\n");
    // Une référence qui n'a que ses textes : pas de vidéo à découper. Une collection d'images non plus.
    b.fiche("textes-seuls", r#"{ "url": "https://youtu.be/textes00001", "titre": "Textes" }"#);
    b.fiche("jamie-jones", r#"{ "plateforme": "images", "titre": "Jamie Jones" }"#);
    assert_eq!(sans_ffmpeg(&["extraire", "textes-seuls", "--element", "Le meunier", "--debut", "0", "--fin", "1"]), "La vidéo de textes-seuls n'est pas sur ce PC.\nFais-la d'abord venir ici : commande « add », avec son lien.\n");
    assert_eq!(sans_ffmpeg(&["extraire", "jamie-jones", "--element", "Le meunier", "--debut", "0", "--fin", "1"]), "Jamie Jones est une collection d'images : elle n'a pas de vidéo.\n");

    assert!(!b.videos.join(REF).join("extraits").exists(), "un refus ne laisse rien");
    assert_eq!(restes(&b), [] as [&str; 0]);
    // Tout est bien dit : cette fois ffmpeg est lancé, et c'est lui qui manque.
    assert_eq!(sans_ffmpeg(&MEUNIER), "ffmpeg introuvable (/nulle/part/ffmpeg).\nInstalle-le : winget install Gyan.FFmpeg, puis rouvre le terminal.\n");
    assert_eq!(restes(&b), [] as [&str; 0]);
}

#[test]
fn un_cadre_qui_sort_de_l_image_ou_un_passage_hors_de_la_video_ne_laisse_rien() {
    let Some(b) = moulins() else { return };
    let avec = |change: &[&str]| refus(&b, &[&MEUNIER[..8], change].concat());

    // ffmpeg recale sans rien dire un cadre qui dépasse : on le refuse, pour ne pas garder autre chose que ce qui a été dessiné.
    assert_eq!(avec(&["--cadre", "300,0,200,80"]), "Le cadre sort de l'image (320 × 240).\nRedessine-le dans l'image.\n");
    assert_eq!(avec(&["--cadre", "0,200,80,80"]), "Le cadre sort de l'image (320 × 240).\nRedessine-le dans l'image.\n");
    assert_eq!(avec(&["--cadre", "0,0,400,80"]), "Le cadre sort de l'image (320 × 240).\nRedessine-le dans l'image.\n");
    // Un cadre qui touche le bord sans le passer est bon ; une largeur impaire est ramenée au nombre pair d'en dessous.
    let e = dit(&b, &["extraire", REF, "--element", "Au bord", "--debut", "0", "--fin", "1", "--cadre", "79,0,241,240"]);
    assert_eq!(e["cadre"], json!({ "x": 79, "y": 0, "l": 240, "h": 240 }));
    assert_eq!(taille(&dossier(&b, "au-bord").join("clip.mkv")), "240,240");
    // Un passage après la fin de la vidéo : ffmpeg ne sort aucune image.
    let hors = refus(&b, &["extraire", REF, "--element", "Trop tard", "--debut", "10", "--fin", "12"]);
    assert!(hors.starts_with("ffmpeg n'a pas pu découper l'extrait : "), "{hors}");
    assert!(hors.ends_with("\nVérifie que le passage est bien dans la vidéo et le cadre dans l'image.\n"), "{hors}");

    assert_eq!(Banc::noms(&b.videos.join(REF).join("extraits")), ["au-bord"]);
    assert_eq!(restes(&b), [] as [&str; 0]);
}

#[test]
fn un_extrait_deja_la_n_est_remplace_que_si_on_le_demande_et_un_remplacement_rate_garde_l_ancien() {
    let Some(b) = moulins() else { return };
    dit(&b, &MEUNIER);
    let avant = std::fs::read(dossier(&b, NOM).join("extrait.json")).unwrap();

    assert_eq!(refus(&b, &MEUNIER), format!("Un extrait porte déjà ce nom : {NOM}\nDonne un autre nom, ou remplace-le.\n"));
    // Écrit autrement, c'est le même dossier.
    assert_eq!(refus(&b, &["extraire", REF, "--element", "LE MEUNIER et son sac !", "--debut", "0", "--fin", "1"]), format!("Un extrait porte déjà ce nom : {NOM}\nDonne un autre nom, ou remplace-le.\n"));
    // Un remplacement qui rate ne casse pas l'ancien.
    refus(&b, &["extraire", REF, "--element", "Le meunier et son sac", "--debut", "0", "--fin", "1", "--cadre", "300,0,200,80", "--remplacer"]);
    refus(&b, &["extraire", REF, "--element", "Le meunier et son sac", "--debut", "10", "--fin", "12", "--remplacer"]);
    assert_eq!(std::fs::read(dossier(&b, NOM).join("extrait.json")).unwrap(), avant);
    assert_eq!(Banc::noms(&dossier(&b, NOM).join("poses")), ["01.png", "02.png", "03.png"]);
    assert_eq!(restes(&b), [] as [&str; 0]);

    let e = dit(&b, &["extraire", REF, "--element", "Le meunier et son sac", "--debut", "0", "--fin", "1.3", "--cadre", "20,80,240,80", "--remplacer"]);

    assert_eq!(e["suite"], json!([1, 2, 3, 2]));
    assert_eq!(fiche(&b, NOM)["fin"], json!(1.3));
    assert_eq!(Banc::noms(&b.videos.join(REF).join("extraits")), [NOM]);
    assert_eq!(restes(&b), [] as [&str; 0]);
}

#[test]
fn regler_un_extrait_change_les_poses_gardees_la_cadence_le_sens_la_note_et_l_ordre_suit() {
    let Some(b) = moulins() else { return };
    dit(&b, &MEUNIER);
    let regle = |args: &[&str]| dit(&b, &[&["regler", REF, "--extrait", NOM], args].concat());

    let e = regle(&["--poses", "03,1", "--cadence", "6", "--sens", "rond", "--note", "  Deux dessins suffisent.  "]);

    assert_eq!(e["poses"].as_array().unwrap().iter().map(|p| p["gardee"] == true).collect::<Vec<_>>(), [true, false, true]);
    assert_eq!((&e["cadence"], &e["sens"], &e["ordre"], &e["note"]), (&json!(6), &json!("rond"), &json!([1, 3]), &json!("Deux dessins suffisent.")));
    assert_eq!(e["detail"], "2 poses · 6 dessins par seconde · 2,6 s");
    assert_eq!(fiche(&b, NOM)["ordre"], json!([1, 3]));
    assert_eq!(regle(&["--poses", "01.png,02.png,03.png", "--sens", "allerRetour"])["ordre"], json!([1, 2, 3, 2]));
    // Ce qui n'est pas donné ne change pas.
    let e = regle(&["--genre", "effet"]);
    assert_eq!((&e["genre"], &e["cadence"], &e["note"], &e["ordre"]), (&json!("effet"), &json!(6), &json!("Deux dessins suffisent."), &json!([1, 2, 3, 2])));
    assert_eq!(regle(&["--note", ""])["note"], "");
    // Le nom affiché se corrige ; le dossier garde son premier nom, pour que les chemins déjà donnés aux autres outils tiennent.
    let e = regle(&["--element", "  Le meunier  "]);
    assert_eq!((&e["element"], &e["nom"]), (&json!("Le meunier"), &json!(NOM)));
    assert_eq!(Banc::noms(&b.videos.join(REF).join("extraits")), [NOM]);
    // Sans rien donner : l'extrait tel qu'il est.
    assert_eq!(regle(&[]), e);
}

#[test]
fn regler_refuse_ce_qui_est_mal_dit_et_ne_change_rien() {
    let Some(b) = moulins() else { return };
    dit(&b, &MEUNIER);
    let avant = std::fs::read(dossier(&b, NOM).join("extrait.json")).unwrap();
    let regle = |args: &[&str]| refus(&b, &[&["regler", REF, "--extrait", NOM], args].concat());

    assert_eq!(regle(&["--element", " "]), "Il manque le nom de l'élément.\nDonne un nom court, par exemple « L'ouvrier à la pioche ».\n");
    assert_eq!(regle(&["--element", &"é".repeat(81)]), "Ce nom fait 81 caractères : c'est 80 au plus.\nRaccourcis-le.\n");
    assert_eq!(regle(&["--poses", ""]), "Garde au moins une pose.\nCoche celle que tu veux garder.\n");
    assert_eq!(regle(&["--poses", "1,9"]), "Pose inconnue : 09.png\nChoisis parmi les poses de cet extrait.\n");
    assert_eq!(regle(&["--poses", "../01"]), "Pose inconnue : ../01.png\nChoisis parmi les poses de cet extrait.\n");
    for cadence in ["0", "31", "-2"] {
        assert_eq!(regle(&["--cadence", cadence]), format!("Cadence refusée : {cadence}\nDonne un nombre de dessins par seconde, de 1 à 30.\n"));
    }
    assert_eq!(regle(&["--sens", "zigzag"]), "Sens inconnu : zigzag\nChoisis parmi : allerRetour, rond.\n");
    assert_eq!(regle(&["--genre", "danse"]), "Genre inconnu : danse\nChoisis parmi : boucle, rotation, deplacement, effet.\n");
    assert_eq!(regle(&["--note", &"n".repeat(4001)]), "Ce texte fait 4001 caractères : c'est 4000 au plus.\nRaccourcis-le.\n");
    // Une bonne demande à côté d'une mauvaise : rien n'est écrit à moitié.
    regle(&["--cadence", "6", "--sens", "zigzag"]);
    regle(&["--poses", "1", "--cadence", "0"]);
    let inconnu = "Les extraits d'une vidéo sont listés par la commande « clips ».\n";
    // Un chemin tordu qui mène à un vrai extrait est refusé comme un nom inconnu.
    let tordu = format!("../extraits/{NOM}");
    for absent in ["absent", "../ailleurs", "Le-Meunier-Et-Son-Sac", "", &tordu] {
        assert_eq!(refus(&b, &["regler", REF, "--extrait", absent, "--cadence", "4"]), format!("Extrait inconnu : {absent}\n{inconnu}"), "{absent}");
        assert_eq!(refus(&b, &["extraits", REF, "--extrait", absent]), format!("Extrait inconnu : {absent}\n{inconnu}"), "{absent}");
    }
    assert_eq!(refus(&b, &["regler", REF, "--cadence", "4"]), "Il manque l'extrait.\nPar exemple : reference tune une-balade --clip le-meunier --rate 4. Les extraits d'une vidéo sont listés par la commande « clips ».\n");
    assert_eq!(refus(&b, &["regler", "inconnue", "--extrait", NOM]), "Référence inconnue : inconnue\nLes noms sont ceux de la commande « list ».\n");

    assert_eq!(std::fs::read(dossier(&b, NOM).join("extrait.json")).unwrap(), avant);
}

#[test]
fn une_fiche_d_extrait_retouchee_a_la_main_garde_ses_champs_et_une_fiche_illisible_n_est_jamais_reecrite() {
    let Some(b) = moulins() else { return };
    dit(&b, &MEUNIER);
    let fichier = dossier(&b, NOM).join("extrait.json");
    // Un champ ajouté à la main survit à un réglage.
    let mut retouchee = fiche(&b, NOM);
    retouchee["couleur"] = json!("bleu");
    std::fs::write(&fichier, retouchee.to_string()).unwrap();

    dit(&b, &["regler", REF, "--extrait", NOM, "--cadence", "5"]);

    assert_eq!((&fiche(&b, NOM)["couleur"], &fiche(&b, NOM)["cadence"]), (&json!("bleu"), &json!(5)));
    // Un ordre corrigé à la main (un geste tordu, que la mesure n'a pas su lire) tient tant que ni les poses ni le sens ne changent.
    let mut corrigee = fiche(&b, NOM);
    corrigee["ordre"] = json!([3, 1, 2]);
    std::fs::write(&fichier, corrigee.to_string()).unwrap();
    assert_eq!(dit(&b, &["regler", REF, "--extrait", NOM, "--cadence", "4", "--note", "Un huit."])["ordre"], json!([3, 1, 2]));
    assert_eq!(fiche(&b, NOM)["ordre"], json!([3, 1, 2]));
    assert_eq!(dit(&b, &["regler", REF, "--extrait", NOM, "--sens", "rond"])["ordre"], json!([1, 2, 3]));
    assert_eq!(dit(&b, &["regler", REF, "--extrait", NOM, "--poses", "3,2"])["ordre"], json!([2, 3]));
    // Une fiche qui ne se lit plus : on le dit, on ne la réécrit pas, et on peut toujours retirer l'extrait ou le refaire.
    let illisible = format!("L'extrait {NOM} est illisible.\nOuvre {} et répare-le, ou refais l'extrait : « extract » avec --replace.\n", fichier.display());
    for cassee in ["{ pas du json", r#"{ "element": "Le meunier", "poses": "aucune" }"#, r#"{ "poses": [{ "fichier": 3 }], "debut": 0, "fin": 1 }"#, r#"{ "poses": [], "debut": "zéro", "fin": 1 }"#, r#"{ "poses": [], "debut": 0 }"#, r#"{ "poses": "aucune", "debut": 0, "fin": 1 }"#, "[]"] {
        std::fs::write(&fichier, cassee).unwrap();
        assert_eq!(refus(&b, &["regler", REF, "--extrait", NOM, "--cadence", "4"]), illisible, "{cassee}");
        assert_eq!(refus(&b, &["extraits", REF]), illisible, "{cassee}");
        assert_eq!(std::fs::read_to_string(&fichier).unwrap(), cassee);
    }
    assert_eq!(dit(&b, &[&MEUNIER[..], &["--remplacer"]].concat())["nom"], NOM);
    std::fs::write(&fichier, "{ pas du json").unwrap();
    assert_eq!(dit(&b, &["extraits", REF, "--retirer", NOM]), json!({ "extraits": [] }));
}

#[test]
fn les_extraits_d_une_video_se_lisent_dans_l_ordre_du_film_avec_leurs_demandes_pour_les_autres_outils() {
    let Some(b) = moulins() else { return };
    assert_eq!(dit(&b, &["extraits", REF]), json!({ "extraits": [] }));
    dit(&b, &["extraire", REF, "--element", "La farine qui vole", "--genre", "effet", "--debut", "1.4", "--fin", "2.6", "--cadre", "20,80,240,80"]);
    dit(&b, &["extraire", REF, "--element", "Les ailes du moulin", "--genre", "rotation", "--debut", "2", "--fin", "3", "--cadre", "20,80,240,80"]);
    let meunier = dit(&b, &MEUNIER);
    // Ce qui n'est pas un extrait (un dossier sans fiche, un nom tordu) n'est pas listé.
    std::fs::create_dir_all(dossier(&b, "sans-fiche")).unwrap();
    std::fs::create_dir_all(dossier(&b, "Pas Un Nom")).unwrap();
    std::fs::write(dossier(&b, "Pas Un Nom").join("extrait.json"), "{}").unwrap();

    let liste = dit(&b, &["extraits", REF]);

    let liste = liste["extraits"].as_array().unwrap();
    assert_eq!(liste.iter().map(|e| (e["nom"].as_str().unwrap(), e["genre"].as_str().unwrap())).collect::<Vec<_>>(), [(NOM, "boucle"), ("la-farine-qui-vole", "effet"), ("les-ailes-du-moulin", "rotation")]);
    assert_eq!(liste[0], meunier);
    let demande = |rang: usize, outil: &str| liste[rang]["demandes"][outil].as_str().unwrap().to_string();
    let n = liste[1]["poses"].as_array().unwrap().len();
    assert!(n >= 2, "{n}");
    assert_eq!(demande(1, "motion"), format!("Pose mes {n} dessins de « La farine qui vole » par-dessus mon image, dans l'ordre, {} dessins par seconde, une seule fois.\nDossier du modèle : {}", liste[1]["cadence"], dossier(&b, "la-farine-qui-vole").display()));
    let ailes = dossier(&b, "les-ailes-du-moulin").display().to_string();
    assert_eq!(demande(2, "image"), format!("Dessine ma version de « Les ailes du moulin » en une seule image, sur fond uni. Suis le modèle 01. Garde mon style, pas celui du modèle.\nDossier du modèle : {ailes}"));
    assert_eq!(demande(2, "motion"), format!("Pose mon dessin de « Les ailes du moulin » sur mon fond et fais-le tourner comme dans le modèle clip.mkv (1 seconde).\nDossier du modèle : {ailes}"));
    // Un déplacement glisse au lieu de tourner.
    let e = dit(&b, &["regler", REF, "--extrait", "les-ailes-du-moulin", "--genre", "deplacement"]);
    assert!(e["demandes"]["motion"].as_str().unwrap().starts_with("Pose mon dessin de « Les ailes du moulin » sur mon fond et fais-le glisser comme dans le modèle clip.mkv (1 seconde)."));

    // Devenu une boucle sans avoir été mesuré (cadence 0), il reste un seul dessin.
    let e = dit(&b, &["regler", REF, "--extrait", "les-ailes-du-moulin", "--genre", "boucle"]);
    assert_eq!(e["detail"], "1 dessin · 1 s");
    assert!(e["demandes"]["image"].as_str().unwrap().starts_with("Dessine ma version de « Les ailes du moulin » en une seule image"));
    // Une boucle mesurée, dite « rotation » après coup : un seul dessin qui tourne.
    let e = dit(&b, &["regler", REF, "--extrait", "la-farine-qui-vole", "--genre", "rotation"]);
    assert_eq!(e["detail"], "1 dessin · 1,2 s");
    assert!(e["demandes"]["motion"].as_str().unwrap().starts_with("Pose mon dessin de « La farine qui vole » sur mon fond et fais-le tourner comme dans le modèle clip.mkv (1,2 seconde)."));

    // Les demandes suivent les réglages : deux poses gardées, en rond.
    dit(&b, &["regler", REF, "--extrait", NOM, "--poses", "1,3", "--sens", "rond", "--cadence", "4"]);
    let un = dit(&b, &["extraits", REF, "--extrait", NOM]);
    let un = un["extraits"].as_array().unwrap();
    assert_eq!(un.len(), 1);
    let ici = dossier(&b, NOM).display().to_string();
    assert_eq!(un[0]["demandes"]["motion"], format!("Pose mes 2 dessins de « Le meunier et son sac » au même endroit sur mon fond. Fais-les défiler en rond (ordre 1, 3), 4 dessins par seconde, pendant 2,6 secondes, puis recommence.\nDossier du modèle : {ici}"));
    assert_eq!(un[0]["demandes"]["image"], format!("Dessine ma version de « Le meunier et son sac » en 2 images, une par pose, sur fond uni. Même taille et même cadrage dans chaque image. Suis les poses des modèles 01 et 03. Garde mon style, pas celui des modèles.\nDossier du modèle : {ici}"));
    // Une seule pose gardée : un dessin, au singulier.
    let e = dit(&b, &["regler", REF, "--extrait", NOM, "--poses", "2", "--cadence", "1"]);
    assert_eq!(e["detail"], "1 pose · 1 dessin par seconde · 2,6 s");
    assert!(e["demandes"]["image"].as_str().unwrap().starts_with("Dessine ma version de « Le meunier et son sac » en 1 image, une par pose, sur fond uni. Même taille et même cadrage dans chaque image. Suis les poses des modèles 02. "));
    assert!(e["demandes"]["motion"].as_str().unwrap().starts_with("Pose mes 1 dessin de « Le meunier et son sac » au même endroit sur mon fond. Fais-les défiler en rond (ordre 2), 1 dessin par seconde, pendant 2,6 secondes, puis recommence."));

    assert_eq!(refus(&b, &["extraits", REF, "--extrait", "absent"]), "Extrait inconnu : absent\nLes extraits d'une vidéo sont listés par la commande « clips ».\n");
    assert_eq!(refus(&b, &["extraits", "inconnue"]), "Référence inconnue : inconnue\nLes noms sont ceux de la commande « list ».\n");
    assert_eq!(refus(&b, &["extraits"]), "Il manque le nom de la référence.\nPar exemple : reference clips une-balade. Les noms sont ceux de la commande « list ».\n");
    // Une référence sans vidéo sur ce PC n'a pas d'extrait : la liste est vide, ce n'est pas une panne.
    b.fiche("textes-seuls", r#"{ "url": "https://youtu.be/textes00001", "titre": "Textes" }"#);
    assert_eq!(dit(&b, &["extraits", "textes-seuls"]), json!({ "extraits": [] }));
}

#[test]
fn retirer_un_extrait_emporte_son_dossier_et_laisse_la_video() {
    let Some(b) = moulins() else { return };
    dit(&b, &MEUNIER);
    dit(&b, &["extraire", REF, "--element", "Plein cadre", "--debut", "1.7", "--fin", "3"]);

    let reste = dit(&b, &["extraits", REF, "--retirer", NOM]);

    assert_eq!(reste["extraits"].as_array().unwrap().iter().map(|e| e["nom"].as_str().unwrap()).collect::<Vec<_>>(), ["plein-cadre"]);
    assert!(!dossier(&b, NOM).exists());
    assert_eq!(Banc::noms(&b.videos.join(REF)), ["extraits", "video.mkv"]);
    let inconnu = "Les extraits d'une vidéo sont listés par la commande « clips ».\n";
    for absent in [NOM, "..", "../../les-moulins", "", "../extraits/plein-cadre"] {
        assert_eq!(refus(&b, &["extraits", REF, "--retirer", absent]), format!("Extrait inconnu : {absent}\n{inconnu}"), "{absent}");
    }
    assert!(b.videos.join(REF).join("video.mkv").is_file());
    assert!(dossier(&b, "plein-cadre").is_dir());
}

#[test]
fn en_lignes_un_extrait_se_fait_se_regle_se_lit_et_se_retire() {
    let Some(b) = moulins() else { return };
    let ici = dossier(&b, NOM).display().to_string();
    let lignes = |args: &[&str]| {
        let r = b.commande(args);
        assert!(r.reussie, "{}", r.erreur);
        r.sortie
    };

    assert_eq!(lignes(&MEUNIER), format!("Extrait prêt : {NOM} (3 poses · 3 dessins par seconde · 2,6 s)\n  dossier : {ici}\n"));
    assert_eq!(lignes(&["regler", REF, "--extrait", NOM, "--poses", "1,03", "--cadence", "4", "--sens", "rond", "--note", "Deux dessins suffisent."]), format!("{NOM} : 2 poses · 4 dessins par seconde · 2,6 s, ordre 1, 3\n"));
    assert_eq!(fiche(&b, NOM)["note"], "Deux dessins suffisent.");
    assert_eq!(lignes(&["extraits", REF]), format!("{NOM}\tboucle\t2 poses · 4 dessins par seconde · 2,6 s\t{ici}\n"));
    // Les demandes pour les autres outils, prêtes à coller.
    assert_eq!(lignes(&["extraits", REF, "--extrait", NOM]), format!(
        "Studio Image :\nDessine ma version de « Le meunier et son sac » en 2 images, une par pose, sur fond uni. Même taille et même cadrage dans chaque image. Suis les poses des modèles 01 et 03. Garde mon style, pas celui des modèles.\nDossier du modèle : {ici}\n\n\
         Studio Motion :\nPose mes 2 dessins de « Le meunier et son sac » au même endroit sur mon fond. Fais-les défiler en rond (ordre 1, 3), 4 dessins par seconde, pendant 2,6 secondes, puis recommence.\nDossier du modèle : {ici}\n\n\
         Rotoscopie, seulement si besoin :\nDétoure « Le meunier et son sac » dans clip.mkv et rends une image par pose, sur fond transparent.\nDossier du modèle : {ici}\n"));
    assert_eq!(lignes(&["extraits", REF, "--retirer", NOM]), format!("Extrait retiré : {NOM}\n"));
    assert_eq!(lignes(&["extraits", REF]), "Aucun extrait.\n");
    let mode_d_emploi = lignes(&[]);
    for commande in ["reference extract <nom> --element", "reference tune <nom> --clip", "reference clips <nom>"] {
        assert!(mode_d_emploi.contains(commande), "{commande}");
    }
    assert!(mode_d_emploi.contains("\nLes écrans de la page pas encore refaits sont dans : node outil/reference.mjs ui"), "{mode_d_emploi}");
}

/// Le même travail par l'outil Node et par la commande Rust, sur deux bibliothèques pareilles : les mêmes fichiers, à la lettre.
#[test]
fn les_extraits_ecrivent_les_memes_fichiers_que_l_outil_node() {
    let (Some(b), Some(autre), Some(node)) = (moulins(), moulins(), banc::node()) else { return };
    let outil = format!("{}/../../outil/reference.mjs", env!("CARGO_MANIFEST_DIR"));
    let racine = |banc: &Banc| banc.videos.display().to_string();
    let par_node = |args: &[&str]| {
        let r = Command::new(&node).arg(&outil).args(args).env("REFERENCES_DEPOT", &autre.depot).env("REFERENCES_VIDEOS", &autre.videos).env("TZ", "UTC").output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        String::from_utf8(r.stdout).unwrap().replace(&racine(&autre), "<videos>")
    };
    let par_rust = |args: &[&str]| {
        let r = b.commande(args);
        assert!(r.reussie, "{}", r.erreur);
        r.sortie.replace(&racine(&b), "<videos>")
    };
    let memes_dans = |video: &str, extrait: &str| {
        let (ici, la) = (b.videos.join(video).join("extraits").join(extrait), autre.videos.join(video).join("extraits").join(extrait));
        assert_eq!(std::fs::read_to_string(ici.join("extrait.json")).unwrap(), std::fs::read_to_string(la.join("extrait.json")).unwrap(), "{extrait}");
        assert_eq!(Banc::noms(&ici), Banc::noms(&la), "{extrait}");
        assert_eq!(Banc::noms(&ici.join("poses")), Banc::noms(&la.join("poses")), "{extrait}");
        for pose in Banc::noms(&ici.join("poses")) {
            assert!(std::fs::read(ici.join("poses").join(&pose)).unwrap() == std::fs::read(la.join("poses").join(&pose)).unwrap(), "{extrait}/{pose}");
        }
    };
    let memes = |extrait: &str| memes_dans(REF, extrait);

    // Une boucle cadrée, un passage pris en plein élan sans cadre, un seul dessin, un effet au seuil bas, un cadre impair.
    assert_eq!(par_rust(&MEUNIER), par_node(&["extraire", REF, "Le meunier et son sac", "--debut", "0", "--fin", "2.6", "--cadre", "20,80,240,80"]));
    memes(NOM);
    assert_eq!(par_rust(&["extraire", REF, "--element", "Plein cadre", "--debut", "1.7", "--fin", "3"]), par_node(&["extraire", REF, "Plein cadre", "--debut", "1.7", "--fin", "3"]));
    memes("plein-cadre");
    assert_eq!(par_rust(&["extraire", REF, "--element", "Les ailes du moulin", "--genre", "rotation", "--debut", "2", "--fin", "3", "--cadre", "20,80,240,80"]),
        par_node(&["extraire", REF, "Les ailes du moulin", "--genre", "rotation", "--debut", "2", "--fin", "3", "--cadre", "20,80,240,80"]));
    memes("les-ailes-du-moulin");
    assert_eq!(par_rust(&["extraire", REF, "--element", "La farine qui vole", "--genre", "effet", "--debut", "0.25", "--fin", "3.9", "--cadre", "21,81,241,81", "--seuil", "3"]),
        par_node(&["extraire", REF, "La farine qui vole", "--genre", "effet", "--debut", "0.25", "--fin", "3.9", "--cadre", "21,81,241,81", "--seuil", "3"]));
    memes("la-farine-qui-vole");

    assert_eq!(par_rust(&["regler", REF, "--extrait", NOM, "--poses", "1,03", "--cadence", "4", "--sens", "rond", "--note", "Deux dessins suffisent."]),
        par_node(&["regler", REF, NOM, "--poses", "1,03", "--cadence", "4", "--sens", "rond", "--note", "Deux dessins suffisent."]));
    memes(NOM);
    assert_eq!(par_rust(&["regler", REF, "--extrait", "plein-cadre", "--genre", "effet", "--sens", "allerRetour"]), par_node(&["regler", REF, "plein-cadre", "--genre", "effet", "--sens", "allerRetour"]));
    memes("plein-cadre");
    assert_eq!(par_rust(&["extraits", REF]), par_node(&["extraits", REF]));
    for extrait in [NOM, "plein-cadre", "les-ailes-du-moulin", "la-farine-qui-vole"] {
        assert_eq!(par_rust(&["extraits", REF, "--extrait", extrait]), par_node(&["extraits", REF, extrait]), "{extrait}");
    }
    assert_eq!(par_rust(&["extraits", REF, "--retirer", "plein-cadre"]), par_node(&["extraire", REF, "--retirer", "plein-cadre"]));
    assert_eq!(par_rust(&["extraits", REF]), par_node(&["extraits", REF]));

    // Un mouvement continu (plus de 24 poses), et deux poses qui alternent.
    for banc in [&b, &autre] {
        film(banc, "le-train", TRAIN);
        film(banc, "le-semaphore", SEMAPHORE);
    }
    assert_eq!(par_rust(&["extraire", "le-train", "--element", "Le train", "--debut", "0.5", "--fin", "3.75"]), par_node(&["extraire", "le-train", "Le train", "--debut", "0.5", "--fin", "3.75"]));
    memes_dans("le-train", "le-train");
    assert_eq!(par_rust(&["extraire", "le-semaphore", "--element", "Le sémaphore", "--debut", "0", "--fin", "2", "--cadre", "0,60,320,120"]),
        par_node(&["extraire", "le-semaphore", "Le sémaphore", "--debut", "0", "--fin", "2", "--cadre", "0,60,320,120"]));
    memes_dans("le-semaphore", "le-semaphore");
    assert_eq!(par_rust(&["extraits", "le-train", "--extrait", "le-train"]), par_node(&["extraits", "le-train", "le-train"]));
}

/// C283 : un extrait se fait, se règle, se lit et se retire en anglais. Les demandes pour les autres outils aussi ; les nombres s'écrivent 2.6 et non 2,6.
#[test]
fn en_anglais_un_extrait_se_fait_se_regle_se_lit_et_se_retire() {
    let Some(b) = moulins() else { return };
    let ici = dossier(&b, NOM).display().to_string();
    let lignes = |args: &[&str]| {
        let r = b.anglais(args);
        assert!(r.reussie, "{}", r.erreur);
        r.sortie
    };

    assert_eq!(lignes(&["extract", REF, "--element", "Le meunier et son sac", "--start", "0", "--end", "2.6", "--crop", "20,80,240,80"]),
        format!("Clip ready: {NOM} (3 poses · 3 drawings per second · 2.6 s)\n  folder: {ici}\n"));
    assert_eq!(lignes(&["tune", REF, "--clip", NOM, "--poses", "1,03", "--rate", "4", "--direction", "rond"]), format!("{NOM}: 2 poses · 4 drawings per second · 2.6 s, order 1, 3\n"));
    assert_eq!(lignes(&["clips", REF]), format!("{NOM}\tboucle\t2 poses · 4 drawings per second · 2.6 s\t{ici}\n"));
    assert_eq!(lignes(&["clips", REF, "--clip", NOM]), format!(
        "Studio Image:\nDraw my version of “Le meunier et son sac” in 2 images, one per pose, on a plain background. Same size and same framing in every image. Follow the poses of models 01 and 03. Keep my style, not that of the models.\nModel folder: {ici}\n\n\
         Studio Motion:\nPlace my 2 drawings of “Le meunier et son sac” at the same spot on my background. Play them in a loop (order 1, 3), 4 drawings per second, for 2.6 seconds, then start again.\nModel folder: {ici}\n\n\
         Rotoscoping, only if needed:\nCut “Le meunier et son sac” out of clip.mkv and return one image per pose, on a transparent background.\nModel folder: {ici}\n"));
    assert_eq!(b.anglais(&["tune", REF, "--clip", NOM, "--rate", "40"]).erreur, "Rate refused: 40\nGive a number of drawings per second, from 1 to 30.\n");
    assert_eq!(b.anglais(&["tune", REF, "--clip", NOM, "--direction", "zigzag"]).erreur, "Unknown direction: zigzag\nChoose among: allerRetour, rond.\n");
    assert_eq!(b.anglais(&["clips", REF, "--clip", "nope"]).erreur, "Unknown clip: nope\nThe clips of a video are listed by the “clips” command.\n");
    assert_eq!(b.anglais(&["extract", REF, "--element", "x", "--start", "3", "--end", "1"]).erreur, "Passage refused: from 3 to 1.\nGive a start and an end in seconds, the end after the start: --start 134 --end 136.5.\n");
    assert_eq!(lignes(&["clips", REF, "--remove", NOM]), format!("Clip removed: {NOM}\n"));
    assert_eq!(lignes(&["clips", REF]), "No clip.\n");
}
