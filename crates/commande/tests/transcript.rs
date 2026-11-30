//! C254 : le texte d'une vidéo. « transcrire » (ré)écrit transcript.md depuis les sous-titres rapportés avec la vidéo ;
//! sans sous-titres, l'audio passe par Whisper, le filtre de ffmpeg. Le fichier est le même que celui de l'outil Node.
mod banc;
use banc::Banc;
use serde_json::{Value, json};

const SOUS_TITRES: &str = "WEBVTT\nKind: captions\nLanguage: fr\n\n\
    00:00:01.000 --> 00:00:03.000 align:start position:0%\n<c.colorE5E5E5>Bonjour &amp; bienvenue</c>\n\n\
    00:00:03.000 --> 00:00:05.000\nBonjour &amp; bienvenue\n\n\
    00:00:05.500 --> 00:00:09.000\nsur   le canal&nbsp;de l&#39;Ourcq &#x2764; &inconnue;\n\n\
    00:01:02.250 --> 00:01:04.000\n<00:01:02.500><c> on</c> roule &lt;vite&gt;\n\n\
    1:00:00.000 --> 1:00:02.000\nUne heure plus tard.\n";

fn balade() -> Banc {
    let b = Banc::nouveau();
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=c", "plateforme": "youtube", "titre": "Une balade" }"#);
    std::fs::create_dir_all(b.videos.join("une-balade")).unwrap();
    b
}

fn sur_le_pc(b: &Banc, fichier: &str, contenu: &str) {
    std::fs::write(b.videos.join("une-balade").join(fichier), contenu).unwrap();
}

#[test]
fn transcrire_ecrit_le_texte_depuis_les_sous_titres_de_la_video() {
    let b = balade();
    sur_le_pc(&b, "video.fr.vtt", SOUS_TITRES);

    let r = b.commande(&["transcrire", "une-balade"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, "Transcript écrit (4 lignes) : references/une-balade/transcript.md\n");
    // Un paragraphe par minute, la minute en gras devant ; ni balise ni en-tête ; une phrase répétée n'est gardée qu'une fois.
    assert_eq!(b.lire("references/une-balade/transcript.md"), "# Transcript : Une balade\n\nhttps://www.youtube.com/watch?v=c\n\n\
        **0:00** Bonjour & bienvenue sur le canal de l'Ourcq ❤ &inconnue;\n\n**1:00** on roule <vite>\n\n**60:00** Une heure plus tard.\n");
    assert!(b.commande(&["liste", "--json"]).sortie.contains("\"texte\": true"), "la liste dit que son texte est prêt");
}

#[test]
fn transcrire_repond_en_json_et_dit_quand_la_video_ne_parle_pas() {
    let b = balade();
    sur_le_pc(&b, "video.fr.vtt", "WEBVTT\n\n");

    let r = b.commande(&["transcrire", "une-balade", "--json"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(serde_json::from_str::<Value>(&r.sortie).unwrap(), json!({ "lignes": 0, "transcript": "references/une-balade/transcript.md" }));
    assert!(b.lire("references/une-balade/transcript.md").ends_with("\n\nAucune parole dans cette vidéo.\n"));
}

#[test]
fn transcrire_prend_les_sous_titres_de_la_langue_de_la_video() {
    let b = balade();
    let dit = |phrase: &str| format!("WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n{phrase}\n");
    let texte = |b: &Banc| {
        assert!(b.commande(&["transcrire", "une-balade"]).reussie);
        b.lire("references/une-balade/transcript.md").lines().last().unwrap().to_string()
    };

    // Sans rien savoir de la vidéo : le français d'abord, puis l'anglais ; une traduction automatique (« fr-en ») après la langue simple.
    sur_le_pc(&b, "video.en.vtt", &dit("In English."));
    assert_eq!(texte(&b), "**0:00** In English.");
    sur_le_pc(&b, "video.fr-en.vtt", &dit("Traduit de l'anglais."));
    sur_le_pc(&b, "video.fr.vtt", &dit("En français."));
    assert_eq!(texte(&b), "**0:00** En français.");
    // Les sous-titres d'origine passent devant.
    sur_le_pc(&b, "video.de-orig.vtt", &dit("Auf Deutsch."));
    assert_eq!(texte(&b), "**0:00** Auf Deutsch.");
    // La langue de la vidéo, dite par sa fiche de téléchargement, passe devant tout : les autres sont des traductions.
    sur_le_pc(&b, "video.info.json", r#"{ "language": "en" }"#);
    assert_eq!(texte(&b), "**0:00** In English.");
}

#[test]
fn transcrire_ecrit_le_meme_fichier_que_l_outil_node() {
    let Some(node) = banc::node() else { return };
    let (a, b) = (balade(), balade());
    let srt = "1\n00:00:00,000 --> 00:00:02,500\n Bonjour à tous.\n\n2\n00:01:02,000 --> 00:01:04,000\n12\n\n3\n00:01:05,000 --> 00:01:06,000\nOn roule.\n";
    for (fichier, contenu) in [("video.fr.vtt", SOUS_TITRES), ("video.en.vtt", srt)] {
        for banc in [&a, &b] {
            let _ = std::fs::remove_file(banc.videos.join("une-balade/video.fr.vtt"));
            sur_le_pc(banc, fichier, contenu);
        }

        let (par_node, par_rust) = (a.node(&node, &["transcrire", "une-balade"]), b.commande(&["transcrire", "une-balade"]));

        assert!(par_node.reussie && par_rust.reussie, "{}{}", par_node.erreur, par_rust.erreur);
        assert_eq!(b.lire("references/une-balade/transcript.md"), a.lire("references/une-balade/transcript.md"), "{fichier}");
    }
}

#[test]
fn transcrire_sans_sous_titres_ni_modele_dit_quoi_faire() {
    let b = balade();
    sur_le_pc(&b, "video.mkv", "vidéo");
    b.ecrire("references/une-balade/transcript.md", "le texte d'avant");
    b.fiche("peintres", r#"{ "plateforme": "images", "titre": "Peintres" }"#);
    b.fiche("sans-video", r#"{ "plateforme": "youtube", "titre": "Sans vidéo" }"#);
    let modeles = b.videos.parent().unwrap().join("modeles");

    let r = b.commande(&["transcrire", "une-balade"]);

    assert!(!r.reussie);
    assert_eq!(r.erreur, format!("la vidéo n'a pas de sous-titres, et il n'y a pas de modèle Whisper pour transcrire l'audio.\n\
        Pose un modèle ggml de whisper.cpp (par exemple ggml-large-v3-turbo-q5_0.bin, environ 550 Mo, sur https://huggingface.co/ggerganov/whisper.cpp) dans {}, puis lance : transcribe une-balade\n", modeles.display()));
    assert_eq!(b.lire("references/une-balade/transcript.md"), "le texte d'avant", "un transcript raté ne remplace pas celui d'avant");
    assert_eq!(b.commande(&["transcrire", "peintres"]).erreur, "Peintres est une collection d'images : elle n'a pas de vidéo.\n");
    assert_eq!(b.commande(&["transcrire", "sans-video"]).erreur, "La vidéo de sans-video n'est pas sur ce PC.\nFais-la d'abord venir ici : commande « add », avec son lien.\n");
    assert_eq!(b.commande(&["transcrire", "nulle-part"]).erreur, "Référence inconnue : nulle-part\nLes noms sont ceux de la commande « list ».\n");
}

/// Le faux ffmpeg est un script sh : cet essai tourne sous Linux (le cloud, la CI), pas sous Windows.
#[cfg(unix)]
#[test]
fn sans_sous_titres_l_audio_est_transcrit_par_whisper() {
    let b = balade();
    sur_le_pc(&b, "video.mkv", "vidéo");
    sur_le_pc(&b, "video.info.json", r#"{ "language": "en-US" }"#);
    let modeles = b.videos.parent().unwrap().join("modeles");
    std::fs::create_dir_all(&modeles).unwrap();
    std::fs::write(modeles.join("ggml-essai.bin"), "faux modèle").unwrap();
    let faux = format!("{}/../../test/faux/ffmpeg", env!("CARGO_MANIFEST_DIR"));

    let r = b.commande_avec(("FFMPEG", &faux), &["transcrire", "une-balade"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie, "Transcript écrit (2 lignes) : references/une-balade/transcript.md\n");
    // Transcrire prend des minutes : la commande le dit avant de commencer, à côté de sa réponse.
    assert_eq!(r.erreur, "Pas de sous-titres : je transcris l'audio (Whisper, ggml-essai.bin). Compte quelques minutes…\n");
    assert!(b.lire("references/une-balade/transcript.md").ends_with("\n\n**0:00** Bonjour à tous.\n\n**1:00** On roule.\n"));
    // Dans un filtre ffmpeg, « : » et « \ » ont un sens : le modèle est donné par un chemin relatif au dossier de la vidéo.
    let recue = std::fs::read_to_string(b.videos.join("une-balade/commande-whisper.txt")).unwrap();
    assert!(recue.lines().any(|a| a == "whisper=model='../../modeles/ggml-essai.bin':language=en:queue=20:destination='video.whisper.srt':format=srt"), "{recue}");
}

/// C283 : les mêmes réponses en anglais. Le fichier transcript.md, lui, ne change pas avec la langue.
#[test]
fn transcrire_repond_en_anglais_et_ecrit_le_meme_fichier() {
    let b = balade();
    sur_le_pc(&b, "video.mkv", "vidéo");
    b.fiche("peintres", r#"{ "plateforme": "images", "titre": "Peintres" }"#);
    let modeles = b.videos.parent().unwrap().join("modeles");
    assert_eq!(b.anglais(&["transcribe", "une-balade"]).erreur, format!("the video has no subtitles, and there is no Whisper model to transcribe the audio.\n\
        Put a ggml model of whisper.cpp (for example ggml-large-v3-turbo-q5_0.bin, about 550 MB, on https://huggingface.co/ggerganov/whisper.cpp) in {}, then run: transcribe une-balade\n", modeles.display()));
    assert_eq!(b.anglais(&["transcribe", "peintres"]).erreur, "Peintres is an image collection: it has no video.\n");

    sur_le_pc(&b, "video.fr.vtt", SOUS_TITRES);
    let en_francais = { b.commande(&["transcrire", "une-balade"]); b.lire("references/une-balade/transcript.md") };
    let r = b.anglais(&["transcribe", "une-balade"]);
    assert!(r.sortie.starts_with("Transcript written (") && r.sortie.contains(" lines): references/une-balade/transcript.md"), "{}", r.sortie);
    assert_eq!(b.lire("references/une-balade/transcript.md"), en_francais);
    assert!(en_francais.starts_with("# Transcript : "), "{en_francais}");
}
