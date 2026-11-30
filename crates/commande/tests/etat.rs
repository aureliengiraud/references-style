//! « etat » : ce qui est installé sur ce PC et ce qui manque, avec le geste pour l'installer. Les programmes sont joués par
//! de faux (des scripts sh, qui ne répondent qu'à la question posée) : ces essais tournent sous Linux (le cloud, la CI),
//! pas sous Windows.
#![cfg(unix)]
mod banc;
use banc::Banc;
use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};

/// Un faux programme : un script sh posé à côté de la bibliothèque. Rend son chemin.
fn faux(b: &Banc, nom: &str, script: &str) -> String {
    let chemin = b.videos.parent().unwrap().join(nom);
    fs::write(&chemin, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&chemin, fs::Permissions::from_mode(0o755)).unwrap();
    chemin.display().to_string()
}

/// Le dossier où se pose un modèle Whisper : à côté de celui des vidéos.
fn modeles(b: &Banc) -> PathBuf {
    b.videos.parent().unwrap().join("modeles")
}

const ABSENTS: [(&str, &str); 4] = [("YT_DLP", "yt-dlp-absent"), ("DENO", "deno-absent"), ("FFMPEG", "ffmpeg-absent"), ("GALLERY_DL", "gallery-dl-absent")];
/// Un ffmpeg complet : il dit sa version, et le filtre whisper est dans sa liste.
const FFMPEG_COMPLET: &str = r#"case "$*" in
  "-version") printf 'ffmpeg version 8.0-full\nbuilt with gcc 15\n' ;;
  "-hide_banner -filters") printf ' .. volume            A->A       Change input volume.\n .. whisper           A->A       Transcribe audio using whisper.cpp.\n' ;;
  *) exit 1 ;;
esac"#;
/// Un ffmpeg sans le filtre whisper : « whisper.cpp » cité ailleurs ne compte pas.
const FFMPEG_SANS_WHISPER: &str = r#"case "$*" in
  "-version") echo "ffmpeg version 7.1" ;;
  "-hide_banner -filters") printf ' .. volume            A->A       Change input volume.\n .. arnndn            A->A       Denoise (voir whisper.cpp).\n' ;;
  *) exit 1 ;;
esac"#;

#[test]
fn etat_dit_ce_qui_manque_avec_le_geste_pour_l_installer_et_finit_en_echec() {
    let b = Banc::nouveau();

    let r = b.commande_reglee(&ABSENTS, &["etat"]);

    assert_eq!(r.sortie, format!("\
manque  yt-dlp (récupérer la vidéo) : manque, winget install yt-dlp.yt-dlp
manque  Deno (demandé par YouTube) : manque, winget install DenoLand.Deno
manque  ffmpeg (découper les images) : manque, winget install Gyan.FFmpeg
manque  Whisper dans ffmpeg (transcrire sans sous-titres) : manque, winget install Gyan.FFmpeg (version complète, 8 ou plus)
manque  Modèle Whisper : manque, poser un fichier ggml-*.bin de whisper.cpp dans {}
manque  gallery-dl (lire un tableau Pinterest lié) : manque, winget install mikf.gallery-dl
", modeles(&b).display()));
    assert_eq!(r.erreur, "");
    assert!(!r.reussie, "il manque de quoi ajouter une vidéo : la commande finit en échec");
}

#[test]
fn etat_dit_la_version_de_ce_qui_est_la_sur_une_seule_ligne_et_reussit() {
    let b = Banc::nouveau();
    let yt_dlp = faux(&b, "yt-dlp", r#"[ "$*" = "--version" ] && echo "2026.11.01""#);
    let deno = faux(&b, "deno", r#"[ "$*" = "--version" ] && printf 'deno 2.5.6 (stable)\nv8 14.0\ntypescript 5.9\n'"#);
    let ffmpeg = faux(&b, "ffmpeg", FFMPEG_COMPLET);
    let gallery_dl = faux(&b, "gallery-dl", r#"[ "$*" = "--version" ] && echo "1.32.21""#);
    fs::create_dir_all(modeles(&b)).unwrap();
    fs::write(modeles(&b).join("lisez-moi.txt"), "pas un modèle").unwrap();
    fs::write(modeles(&b).join("ggml-base.bin"), "modèle").unwrap();

    let r = b.commande_reglee(&[("YT_DLP", &yt_dlp), ("DENO", &deno), ("FFMPEG", &ffmpeg), ("GALLERY_DL", &gallery_dl)], &["etat"]);

    assert_eq!(r.sortie, format!("\
ok      yt-dlp (récupérer la vidéo) : 2026.11.01
ok      Deno (demandé par YouTube) : deno 2.5.6 (stable)
ok      ffmpeg (découper les images) : ffmpeg version 8.0-full
ok      Whisper dans ffmpeg (transcrire sans sous-titres) : présent
ok      Modèle Whisper : {}
ok      gallery-dl (lire un tableau Pinterest lié) : 1.32.21
", modeles(&b).join("ggml-base.bin").display()));
    assert!(r.reussie);
}

#[test]
fn etat_reussit_sans_ce_qui_est_facultatif_et_le_dit_en_json() {
    let b = Banc::nouveau();
    let present = faux(&b, "present", "echo 1.0");
    let ffmpeg = faux(&b, "ffmpeg", FFMPEG_SANS_WHISPER);

    // Ni Whisper, ni modèle, ni gallery-dl : il y a de quoi ajouter une vidéo qui a ses sous-titres.
    let r = b.commande_reglee(&[("YT_DLP", &present), ("DENO", &present), ("FFMPEG", &ffmpeg), ("GALLERY_DL", "gallery-dl-absent")], &["etat", "--json"]);

    assert!(r.reussie, "{}", r.erreur);
    let etat: Value = serde_json::from_str(&r.sortie).unwrap();
    assert_eq!(etat["pret"], true);
    let lignes = etat["lignes"].as_array().unwrap();
    assert_eq!(lignes.iter().map(|l| l["ok"].as_bool().unwrap()).collect::<Vec<_>>(), [true, true, true, false, false, false]);
    assert_eq!(lignes.iter().map(|l| l["facultatif"].as_bool().unwrap()).collect::<Vec<_>>(), [false, false, false, true, true, true]);
    assert_eq!(lignes[0], json!({ "quoi": "yt-dlp (récupérer la vidéo)", "ok": true, "detail": "1.0", "geste": "winget install yt-dlp.yt-dlp", "facultatif": false }));
    assert_eq!(lignes[3], json!({
        "quoi": "Whisper dans ffmpeg (transcrire sans sous-titres)", "ok": false, "detail": "manque",
        "geste": "winget install Gyan.FFmpeg (version complète, 8 ou plus)", "facultatif": true,
    }));
}

#[test]
fn etat_tient_pour_absent_un_programme_qui_repond_par_un_echec() {
    let b = Banc::nouveau();
    let present = faux(&b, "present", "echo 1.0");
    let casse = faux(&b, "casse", "echo 'ImportError: il manque un module'; exit 1");
    let ffmpeg = faux(&b, "ffmpeg", FFMPEG_COMPLET);

    for (cle, ligne) in [("YT_DLP", 0), ("DENO", 1), ("FFMPEG", 2)] {
        let mut reglages = vec![("YT_DLP", present.as_str()), ("DENO", present.as_str()), ("FFMPEG", ffmpeg.as_str()), ("GALLERY_DL", present.as_str())];
        reglages.retain(|(c, _)| *c != cle);
        reglages.push((cle, casse.as_str()));

        let r = b.commande_reglee(&reglages, &["etat"]);

        assert!(!r.reussie, "{cle}");
        assert!(r.sortie.lines().nth(ligne).unwrap().starts_with("manque  "), "{cle} : {}", r.sortie);
        assert_eq!(r.sortie.lines().filter(|l| l.starts_with("manque  ")).count(), if cle == "FFMPEG" { 3 } else { 2 }, "{cle} : {}", r.sortie);
    }
}

#[test]
fn etat_lit_la_reponse_ou_qu_elle_soit_ecrite_et_tient_pour_absent_un_programme_muet() {
    let b = Banc::nouveau();
    let par_l_erreur = faux(&b, "par-l-erreur", "echo 9.9 >&2");
    let muet = faux(&b, "muet", "exit 0");

    let r = b.commande_reglee(&[("YT_DLP", &par_l_erreur), ("DENO", &muet), ("FFMPEG", "ffmpeg-absent"), ("GALLERY_DL", "gallery-dl-absent")], &["etat"]);

    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes[0], "ok      yt-dlp (récupérer la vidéo) : 9.9");
    assert_eq!(lignes[1], "manque  Deno (demandé par YouTube) : manque, winget install DenoLand.Deno");
}

#[test]
fn etat_prend_le_modele_whisper_designe_par_la_variable_s_il_existe() {
    let b = Banc::nouveau();
    let ailleurs = b.videos.parent().unwrap().join("ggml-ailleurs.bin");
    let modele = |r: &banc::Rendu| r.sortie.lines().nth(4).unwrap().to_string();

    let absent = b.commande_reglee(&[ABSENTS.as_slice(), &[("WHISPER_MODELE", ailleurs.to_str().unwrap())]].concat(), &["etat"]);
    assert_eq!(modele(&absent), format!("manque  Modèle Whisper : manque, poser un fichier ggml-*.bin de whisper.cpp dans {}", modeles(&b).display()));

    fs::write(&ailleurs, "modèle").unwrap();
    let la = b.commande_reglee(&[ABSENTS.as_slice(), &[("WHISPER_MODELE", ailleurs.to_str().unwrap())]].concat(), &["etat"]);
    assert_eq!(modele(&la), format!("ok      Modèle Whisper : {}", ailleurs.display()));
}

#[test]
fn etat_dit_la_meme_chose_que_l_outil_node() {
    let Some(node) = banc::node() else { return };
    let b = Banc::nouveau();
    let present = faux(&b, "present", "echo 1.0");
    let ffmpeg = faux(&b, "ffmpeg", FFMPEG_COMPLET);
    fs::create_dir_all(modeles(&b)).unwrap();
    fs::write(modeles(&b).join("ggml-base.bin"), "modèle").unwrap();

    // Deno n'a pas de variable dans l'outil Node : il est cherché sous son nom, le même des deux côtés.
    let par_l_erreur = faux(&b, "par-l-erreur", "echo 9.9 >&2");
    let muet = faux(&b, "muet", "exit 0");
    for reglages in [
        vec![("YT_DLP", "yt-dlp-absent"), ("FFMPEG", "ffmpeg-absent"), ("GALLERY_DL", "gallery-dl-absent")],
        vec![("YT_DLP", present.as_str()), ("FFMPEG", ffmpeg.as_str()), ("GALLERY_DL", present.as_str())],
        vec![("YT_DLP", par_l_erreur.as_str()), ("FFMPEG", ffmpeg.as_str()), ("GALLERY_DL", muet.as_str())],
    ] {
        let rust = b.commande_reglee(&reglages, &["etat"]);
        let ancien = Command::new(&node).args([concat!(env!("CARGO_MANIFEST_DIR"), "/../../outil/reference.mjs"), "etat"]).envs(reglages.iter().copied())
            .env("REFERENCES_DEPOT", &b.depot).env("REFERENCES_VIDEOS", &b.videos).output().unwrap();

        assert_eq!(rust.sortie, String::from_utf8(ancien.stdout).unwrap());
        assert_eq!(rust.reussie, ancien.status.success());
    }
}

#[test]
fn etat_est_decrit_par_schema_et_se_lit_par_le_mcp() {
    let b = Banc::nouveau();

    let schema: Value = serde_json::from_str(&b.commande(&["schema", "etat"]).sortie).unwrap();
    assert_eq!(schema["commandes"][0]["nom"], "status");
    assert_eq!(schema["commandes"][0]["sortie"]["required"], json!(["pret", "lignes"]));

    // Regarder ce qui est installé ne change rien : c'est une lecture, ouverte par le MCP même sans rôle.
    let appel = |id: u32, outil: &str, arguments: Value| json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": outil, "arguments": arguments } });
    let r = b.mcp_regle(&[("YT_DLP", "/nulle/part/yt-dlp")], &[appel(1, "chercher", json!({ "mots": "installé" })).to_string(), appel(2, "appeler", json!({ "appels": [{ "commande": "etat", "arguments": {} }] })).to_string()]);
    assert_eq!(r[0]["result"]["structuredContent"]["commandes"][0]["nom"], "status");
    assert_eq!(r[1]["result"]["isError"], false, "{}", r[1]);
    assert_eq!(r[1]["result"]["structuredContent"]["resultats"][0]["reponse"]["pret"], false);

    let mode_d_emploi = b.commande(&[]).sortie;
    assert!(mode_d_emploi.contains("\n  reference status\n      Ce qui est installé sur ce PC et ce qui manque, avec le geste pour l'installer.\n"), "{mode_d_emploi}");
    assert!(mode_d_emploi.contains("\nLes écrans de la page pas encore refaits sont dans : node outil/reference.mjs ui"), "{mode_d_emploi}");
}
