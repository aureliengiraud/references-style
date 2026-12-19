//! C266 à C268 : le « Code mode » de la suite (convention 0.2 du 29 novembre 2026). Chaque appel d'une IA ou d'un autre outil se
//! présente (--ia --pour --role --raison, ou SUITE_IA, SUITE_POUR, SUITE_ROLE, SUITE_RAISON), passe par son rôle, et laisse une
//! ligne dans appels.jsonl. Sans rôle dit, c'est un assistant. Qui ne dit rien de lui par la commande est la personne dans son
//! terminal : rien ne lui est fermé, rien n'est noté. Le journal reste sur le PC et rien de privé n'y entre : des comptes et des noms de commandes.
//! C277 à C282 : ce que l'outil montre et note se dit en anglais (verbes, options, rôles, catégories). Ces essais tapent encore les
//! anciens mots : c'est la preuve qu'ils passent, et qu'ils laissent au journal la même ligne que les mots anglais (tests/anglais.rs).
mod banc;
use banc::Banc;
use serde_json::{Value, json};

const CHAMPS: [&str; 19] = ["id", "quand", "outil", "projet", "ia", "pour", "role", "raison", "commande", "categorie", "resultat", "pris", "nombre", "ms", "t", "recu", "rendu", "images", "images_octets"];

fn deux_videos() -> Banc {
    let b = Banc::nouveau();
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=b", "plateforme": "youtube", "titre": "Une balade" }"#);
    b.fiche("un-port", r#"{ "url": "https://www.youtube.com/watch?v=p", "plateforme": "youtube", "titre": "Un port" }"#);
    b
}

/// Une ligne du journal sans ce qui change d'un essai à l'autre (l'heure, la durée).
fn stable(ligne: &Value) -> Value {
    let mut l = ligne.clone();
    // L'heure change d'un essai à l'autre ; ce qui est passé par l'appel (C287) a ses propres essais, plus bas.
    for cle in ["quand", "ms", "t", "recu", "rendu", "images", "images_octets"] {
        l.as_object_mut().unwrap().remove(cle);
    }
    l
}

#[test]
fn un_appel_qui_se_presente_laisse_une_ligne_numerotee_avec_ce_qu_il_dit_de_lui() {
    let b = deux_videos();

    // Par les variables.
    let r = b.commande_reglee(&[("SUITE_IA", "claude-code"), ("SUITE_POUR", "SM"), ("SUITE_ROLE", "parallaxe"), ("SUITE_RAISON", "Choisir un style pour les parallaxes")], &["liste"]);
    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie.lines().count(), 2, "la réponse ne change pas : {}", r.sortie);
    // Par les options de la ligne, avant le nom de la commande ou après. L'option gagne sur la variable ; une variable vide ne dit rien.
    // Ce qui manque se note « inconnu » : l'appel passe quand même.
    assert!(b.commande_reglee(&[("SUITE_IA", "codex"), ("SUITE_RAISON", "  ")], &["--pour", "SV", "categories", "--json", "--ia=claude-code"]).reussie);
    // Sans rien dire de soi, c'est la personne dans son terminal : son appel n'est pas noté.
    assert_eq!(b.commande(&["liste"]).sortie.lines().count(), 2);

    let lignes = b.appels();
    assert_eq!(lignes.len(), 2);
    let maintenant = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    for l in &lignes {
        assert_eq!(l.as_object().unwrap().keys().map(String::as_str).collect::<Vec<_>>(), CHAMPS, "les champs de la convention, dans son ordre");
        let quand = l["quand"].as_str().unwrap();
        assert_eq!(quand.len(), 20, "{quand}");
        assert!(quand.bytes().enumerate().all(|(i, c)| match i { 4 | 7 => c == b'-', 10 => c == b'T', 13 | 16 => c == b':', 19 => c == b'Z', _ => c.is_ascii_digit() }), "l'heure UTC, en ISO : {quand}");
        // « t » dit la même heure, en secondes depuis 1970.
        let t = l["t"].as_u64().unwrap();
        assert!(maintenant.abs_diff(t) < 60, "{t}");
        assert_eq!(&quand[11..19], format!("{:02}:{:02}:{:02}", t % 86_400 / 3_600, t % 3_600 / 60, t % 60));
        assert!(l["ms"].is_u64());
    }
    assert_eq!(stable(&lignes[0]), json!({
        "id": "RS-000001", "outil": "RS", "projet": null, "ia": "claude-code", "pour": "SM", "role": "parallax", "raison": "Choisir un style pour les parallaxes",
        "commande": "list", "categorie": "read", "resultat": "ok", "pris": "2 references", "nombre": 2,
    }));
    assert_eq!(stable(&lignes[1]), json!({
        "id": "RS-000002", "outil": "RS", "projet": null, "ia": "claude-code", "pour": "SV", "role": "inconnu", "raison": "inconnu",
        "commande": "categories", "categorie": "read", "resultat": "ok", "pris": "0 categories", "nombre": 0,
    }));
}

#[test]
fn les_options_de_l_appelant_ne_se_melangent_pas_avec_celles_de_la_commande() {
    let b = deux_videos();
    b.ecrire("references/une-balade/images/000m04s.jpg", "image");

    // decrire, grouper et chercher ont leur propre --pour (l'usage). Après leur nom, c'est le leur ; avant, c'est l'outil pour lequel on appelle.
    let r = b.commande(&["--ia", "codex", "--role", "assistant", "--pour", "SM", "decrire", "une-balade/000m04s.jpg", "--sujet", "Un pont", "--pour", "parallaxe"]);
    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(b.json("references/une-balade/textes.json")["000m04s.jpg"]["pour"], json!(["parallaxe"]));
    let r = b.commande(&["chercher", "--pour", "parallaxe", "--ia", "codex", "--raison", "Trouver un style"]);
    assert_eq!(r.sortie, "image\tune-balade/000m04s.jpg\tUn pont\n", "{}", r.erreur);
    // Ailleurs, les quatre options se donnent aussi après le nom, comme dans les autres outils de la suite.
    assert!(b.commande(&["liste", "--ia", "codex", "--pour", "SM", "--role", "parallaxe", "--raison", "Choisir un style"]).reussie);
    // Une option sans sa valeur est dite, et rien n'est lancé.
    let r = b.commande(&["liste", "--role"]);
    assert!(!r.reussie);
    assert_eq!((r.sortie.as_str(), r.erreur.as_str()), ("", "Il manque la valeur de --role.\n"));

    let dit: Vec<Value> = b.appels().iter().map(|l| json!([l["ia"], l["pour"], l["role"], l["raison"], l["commande"]])).collect();
    assert_eq!(dit, [
        json!(["codex", "SM", "assistant", "inconnu", "describe"]),
        json!(["codex", "inconnu", "inconnu", "Trouver un style", "search"]),
        json!(["codex", "SM", "parallax", "Choisir un style", "list"]),
    ]);
}

#[test]
fn une_panne_et_l_aide_sont_notees_et_rien_de_prive_n_entre_dans_le_journal() {
    let b = deux_videos();
    b.ecrire("references/une-balade/images/000m04s.jpg", "image");
    let pilote = |args: &[&str]| b.commande_reglee(&[("SUITE_IA", "claude-code"), ("SUITE_ROLE", "pilote")], args);

    assert!(pilote(&["decrire", "une-balade/000m04s.jpg", "--sujet", "Un pont dans la brume secrète"]).reussie);
    let panne = pilote(&["fiche", "inconnue"]);
    assert!(!panne.reussie);
    assert!(panne.erreur.starts_with("Référence inconnue : inconnue"), "la panne est dite comme avant : {}", panne.erreur);
    assert!(pilote(&["schema"]).reussie);
    assert!(pilote(&["schema", "liste"]).reussie);
    // Sans commande, ou avec un mot qui n'en est pas une : le mode d'emploi. C'est une visite, elle compte.
    assert!(pilote(&[]).sortie.starts_with("Références de style"));
    assert!(pilote(&["grouper", "Brume", "--images", "une-balade/000m04s.jpg"]).reussie);
    // Écrire les mots d'un groupe, c'est changer ce qui est là : la même commande passe dans « edit ».
    assert!(pilote(&["grouper", "Brume", "--texte", "La brume du matin"]).reussie);

    let dit: Vec<Value> = b.appels().iter().map(|l| json!([l["id"], l["commande"], l["categorie"], l["resultat"], l["pris"], l["nombre"]])).collect();
    assert_eq!(dit, [
        json!(["RS-000001", "describe", "propose", "ok", "1 proposal", 1]),
        json!(["RS-000002", "show", "read", "erreur", "nothing", 0]),
        json!(["RS-000003", "schema", "read", "ok", "32 commands", 32]),
        json!(["RS-000004", "schema", "read", "ok", "1 command", 1]),
        json!(["RS-000005", "help", "read", "ok", "1 user guide", 1]),
        json!(["RS-000006", "group", "propose", "ok", "1 proposal", 1]),
        json!(["RS-000007", "group", "edit", "ok", "1 change", 1]),
    ]);
    // Ni titre, ni texte, ni nom de dossier, ni chemin : seulement des comptes et des noms de commandes.
    let journal = std::fs::read_to_string(b.journal.join("appels.jsonl")).unwrap();
    for prive in ["brume", "Brume", "balade", "inconnue", "000m04s", b.depot.to_str().unwrap(), b.videos.to_str().unwrap()] {
        assert!(!journal.contains(prive), "« {prive} » est dans le journal : {journal}");
    }
}

#[test]
fn le_journal_va_dans_le_dossier_des_videos_et_le_numero_se_prend_sous_un_verrou() {
    let b = deux_videos();
    let commande = || {
        let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_reference"));
        c.args(["liste", "--ia", "codex"]).env("REFERENCES_DEPOT", &b.depot).env("REFERENCES_VIDEOS", &b.videos).env_remove("REFERENCES_JOURNAL").env("SUITE_DOSSIER", &b.suite).stdout(std::process::Stdio::null());
        c
    };
    let numeros = || -> Vec<String> {
        let journal = std::fs::read_to_string(b.videos.join("appels.jsonl")).unwrap();
        journal.lines().map(|l| serde_json::from_str::<Value>(l).unwrap()["id"].as_str().unwrap().to_string()).collect()
    };

    let lances: Vec<_> = (0..12).map(|_| commande().spawn().unwrap()).collect();
    for mut lance in lances {
        assert!(lance.wait().unwrap().success());
    }
    assert!(!b.journal.exists(), "sans REFERENCES_JOURNAL, rien ne s'écrit ailleurs");
    assert_eq!(numeros(), (1..=12).map(|n| format!("RS-{n:06}")).collect::<Vec<_>>(), "douze appels au même instant, douze numéros qui se suivent");

    // Avec une commande, chaque appel est un programme à part : tant qu'un autre tient le verrou, celui-ci attend son numéro.
    let verrou = std::fs::File::options().write(true).open(b.videos.join("appels.verrou")).unwrap();
    verrou.lock().unwrap();
    let mut lance = commande().spawn().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(400));
    assert!(lance.try_wait().unwrap().is_none(), "l'appel attend le verrou");
    assert_eq!(numeros().len(), 12);
    verrou.unlock().unwrap();
    assert!(lance.wait().unwrap().success());
    assert_eq!(numeros().last().unwrap(), "RS-000013");
}

// C267 : les rôles. Chaque commande a sa catégorie, un rôle n'ouvre que les siennes.

fn avec_le_role(b: &Banc, role: &str, args: &[&str]) -> banc::Rendu {
    b.commande_reglee(&[("SUITE_IA", "codex"), ("SUITE_ROLE", role)], args)
}

#[test]
fn chaque_commande_a_une_categorie_de_la_convention() {
    let b = Banc::nouveau();
    let schema: Value = serde_json::from_str(&b.commande(&["schema"]).sortie).unwrap();

    let par_categorie = |categorie: &str| -> Vec<String> {
        schema["commandes"].as_array().unwrap().iter().filter(|c| c["categorie"] == categorie).map(|c| c["nom"].as_str().unwrap().to_string()).collect()
    };
    // Lire, c'est lire ce qui est sur ce PC : chercher sur Wikimedia Commons sort du PC, c'est préparer une planche.
    assert_eq!(par_categorie("read"), ["list", "categories", "images", "show", "groups", "search", "credits", "clips", "status", "calls", "roles"]);
    assert_eq!(par_categorie("propose"), ["rate", "describe", "group", "board", "commons"]);
    assert_eq!(par_categorie("deposit"), ["add", "import", "batch", "sync", "take"]);
    assert_eq!(par_categorie("edit"), ["sort", "category", "provenance", "rename", "cut", "capture", "transcribe", "remove", "link", "extract", "tune"]);
    assert_eq!(schema["commandes"].as_array().unwrap().len(), 32, "aucune commande sans catégorie");
}

#[test]
fn un_role_n_ouvre_que_ses_categories_et_ne_change_rien_quand_il_est_refuse() {
    let b = deux_videos();
    b.ecrire("references/une-balade/images/000m04s.jpg", "image");
    let avant = b.lire("references/une-balade/reference.json");

    // Les studios qui viennent chercher un style lisent, et rien d'autre.
    // Le rôle est dit ici par son ancien mot ; le refus le redit en anglais, comme le verbe et les catégories.
    for (role, anglais) in [("lecture", "read"), ("parallaxe", "parallax"), ("animation", "animation"), ("carte", "map"), ("images", "images")] {
        assert!(avec_le_role(&b, role, &["liste"]).reussie, "{role} lit");
        let r = avec_le_role(&b, role, &["ranger", "une-balade", "--dans", "Vidéo"]);
        assert!(!r.reussie);
        assert_eq!(r.erreur, format!("« sort » est fermé au rôle « {anglais} ».\nCe rôle ouvre : read. « sort » est dans « edit » : il faut le rôle pilot. La personne choisit le rôle en branchant l'outil.\n"));
        let r = avec_le_role(&b, role, &["decrire", "une-balade/000m04s.jpg", "--sujet", "Un pont"]);
        assert_eq!(r.erreur, format!("« describe » est fermé au rôle « {anglais} ».\nCe rôle ouvre : read. « describe » est dans « propose » : il faut le rôle assistant ou pilot. La personne choisit le rôle en branchant l'outil.\n"));
    }
    assert_eq!(b.lire("references/une-balade/reference.json"), avant, "un refus ne change rien");
    assert!(!b.depot.join("references/une-balade/textes.json").exists(), "un refus n'écrit rien");

    // L'assistant propose ; il ne change pas ce qui est là.
    assert!(avec_le_role(&b, "assistant", &["decrire", "une-balade/000m04s.jpg", "--sujet", "Un pont"]).reussie);
    let r = avec_le_role(&b, "assistant", &["ranger", "une-balade", "--dans", "Vidéo"]);
    assert_eq!(r.erreur, "« sort » est fermé au rôle « assistant ».\nCe rôle ouvre : read, propose, deposit. « sort » est dans « edit » : il faut le rôle pilot. La personne choisit le rôle en branchant l'outil.\n");
    // Une commande qui lit devient un changement dès qu'on lui donne de quoi réécrire : le titre, le « pourquoi », les images gardées.
    assert!(avec_le_role(&b, "assistant", &["fiche", "une-balade"]).reussie);
    let r = avec_le_role(&b, "assistant", &["fiche", "une-balade", "--pourquoi", "Les couleurs"]);
    assert!(r.erreur.starts_with("« show --why » est fermé au rôle « assistant ».\nCe rôle ouvre : read, propose, deposit. « show --why » est dans « edit »"), "{}", r.erreur);
    assert_eq!(b.lire("references/une-balade/reference.json"), avant);

    // Qui se présente sans dire son rôle est un assistant, lui aussi.
    let r = b.commande(&["ranger", "une-balade", "--dans", "Vidéo", "--ia", "codex"]);
    assert_eq!(r.erreur, "« sort » est fermé au rôle « assistant », celui d'un appelant qui ne dit pas son rôle.\nCe rôle ouvre : read, propose, deposit. « sort » est dans « edit » : il faut le rôle pilot. La personne choisit le rôle en branchant l'outil.\n");
    assert!(b.commande(&["decrire", "une-balade/000m04s.jpg", "--art", "Photo", "--ia", "codex"]).reussie);
    assert_eq!(b.lire("references/une-balade/reference.json"), avant);

    // Le pilote fait tout…
    assert!(avec_le_role(&b, "pilote", &["fiche", "une-balade", "--pourquoi", "Les couleurs"]).reussie);
    assert!(avec_le_role(&b, "pilote", &["ranger", "une-balade", "--dans", "Vidéo"]).reussie);
    // … sauf dire qu'un texte est relu : c'est la marque de la personne, fermée à tous les rôles.
    for role in ["assistant", "pilote"] {
        let r = avec_le_role(&b, role, &["decrire", "une-balade/000m04s.jpg", "--relu"]);
        assert_eq!(r.erreur, "« describe --reviewed » reste le geste de la personne : aucun rôle ne l'ouvre.\nElle le fait elle-même, dans la page ou par la commande.\n");
    }
    assert_eq!(b.json("references/une-balade/textes.json")["000m04s.jpg"]["relu"], false);

    // Un rôle qui n'est pas de la convention est refusé : on ne devine pas ce qu'il voulait.
    let r = avec_le_role(&b, "lecteur", &["liste"]);
    assert_eq!(r.erreur, "Rôle inconnu : lecteur\nRôles : read, parallax, animation, map, images, assistant, pilot.\n");

    // Sans rien dire de soi, par la commande, tout passe comme avant : c'est la personne dans son terminal.
    assert!(b.commande(&["decrire", "une-balade/000m04s.jpg", "--relu"]).reussie);
    assert_eq!(b.json("references/une-balade/textes.json")["000m04s.jpg"]["relu"], true);
}

#[test]
fn un_refus_est_note_dans_le_journal_et_le_schema_ne_montre_que_ce_que_le_role_ouvre() {
    let b = deux_videos();

    avec_le_role(&b, "lecture", &["ranger", "une-balade", "--dans", "Vidéo"]);
    avec_le_role(&b, "assistant", &["fiche", "une-balade", "--titre", "Autre"]);
    avec_le_role(&b, "pilote", &["decrire", "une-balade/000m04s.jpg", "--relu"]);
    avec_le_role(&b, "lecteur", &["liste"]);
    b.commande(&["ranger", "une-balade", "--dans", "Vidéo", "--raison", "Ranger"]);
    let dit: Vec<Value> = b.appels().iter().map(|l| json!([l["role"], l["commande"], l["categorie"], l["resultat"], l["pris"]])).collect();
    assert_eq!(dit, [
        json!(["read", "sort", "edit", "refuse", "nothing: closed to role read"]),
        json!(["assistant", "show", "edit", "refuse", "nothing: closed to role assistant"]),
        json!(["pilot", "describe", "propose", "refuse", "nothing: the person's gesture"]),
        json!(["lecteur", "list", "read", "refuse", "nothing: unknown role"]),
        json!(["inconnu", "sort", "edit", "refuse", "nothing: closed to role assistant"]),
    ]);
    assert!(b.appels().iter().all(|l| l["nombre"] == 0), "un refus ne prend rien");

    let noms = |role: &str| -> Vec<String> {
        let schema: Value = serde_json::from_str(&avec_le_role(&b, role, &["schema"]).sortie).unwrap();
        schema["commandes"].as_array().unwrap().iter().map(|c| c["nom"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(noms("parallaxe"), ["list", "categories", "images", "show", "groups", "search", "credits", "clips", "status", "calls", "roles"]);
    assert_eq!(noms("assistant").len(), 21);
    assert_eq!(noms("pilote").len(), 32);
    assert_eq!(b.appels().last().unwrap()["pris"], "32 commands");
    // Sans rôle dit, on montre ce qu'ouvre l'assistant ; à la personne dans son terminal, tout, et sa visite n'est pas notée.
    let schema: Value = serde_json::from_str(&b.commande(&["schema", "--ia", "codex"]).sortie).unwrap();
    assert_eq!(schema["commandes"].as_array().unwrap().len(), 21);
    let notes = b.appels().len();
    let schema: Value = serde_json::from_str(&b.commande(&["schema"]).sortie).unwrap();
    assert_eq!(schema["commandes"].as_array().unwrap().len(), 32);
    assert_eq!(b.appels().len(), notes);
}

// Le MCP : la même règle, et le même journal.

fn appel(id: u32, outil: &str, arguments: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": outil, "arguments": arguments } })
}

fn bonjour(appli: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": appli, "version": "1" } } })
}

#[test]
fn par_le_mcp_chaque_appel_est_note_avec_le_nom_de_l_appli_branchee() {
    let b = deux_videos();
    let lignes = |messages: &[Value]| -> Vec<String> { messages.iter().map(Value::to_string).collect() };

    // L'outil se branche avec son rôle sur sa ligne : « reference mcp --role parallaxe --pour SM --raison "…" ».
    b.mcp_lance(&["--role", "parallaxe", "--pour", "SM", "--raison", "Choisir un style"], &[("SUITE_ROLE", "pilote")], &lignes(&[
        bonjour("claude-desktop"),
        appel(2, "chercher", json!({})),
        appel(3, "appeler", json!({ "appels": [{ "commande": "liste" }, { "commande": "fiche", "arguments": { "nom": "une-balade" } }] })),
        // Un envoi dont un appel est fermé au rôle : rien n'est lancé, seul le refus est noté.
        appel(4, "appeler", json!({ "appels": [{ "commande": "liste" }, { "commande": "ranger", "arguments": { "noms": ["une-balade"], "dans": "Vidéo" } }] })),
        // Un appel mal écrit : noté comme une panne.
        appel(5, "appeler", json!({ "appels": [{ "commande": "liste", "arguments": { "dan": "x" } }] })),
    ]));

    let dit: Vec<Value> = b.appels().iter().map(|l| json!([l["id"], l["ia"], l["pour"], l["role"], l["raison"], l["commande"], l["categorie"], l["resultat"], l["pris"]])).collect();
    assert_eq!(dit, [
        json!(["RS-000001", "claude-desktop", "SM", "parallax", "Choisir un style", "schema", "read", "ok", "11 commands"]),
        json!(["RS-000002", "claude-desktop", "SM", "parallax", "Choisir un style", "list", "read", "ok", "2 references"]),
        json!(["RS-000003", "claude-desktop", "SM", "parallax", "Choisir un style", "show", "read", "ok", "1 sheet"]),
        json!(["RS-000004", "claude-desktop", "SM", "parallax", "Choisir un style", "sort", "edit", "refuse", "nothing: closed to role parallax"]),
        json!(["RS-000005", "claude-desktop", "SM", "parallax", "Choisir un style", "list", "read", "erreur", "nothing"]),
    ]);
    assert_eq!(b.json("references/une-balade/reference.json").get("categorie"), None);

    // SUITE_IA passe avant le nom que l'appli donne d'elle ; sans l'un ni l'autre, « inconnu ».
    b.mcp_regle(&[("SUITE_IA", "codex")], &lignes(&[bonjour("claude-desktop"), appel(2, "appeler", json!({ "appels": [{ "commande": "liste" }] }))]));
    // Par le MCP, ce n'est jamais la personne dans son terminal : même sans rien dire, l'outil branché est un assistant et ses appels sont notés.
    b.mcp(&[appel(1, "appeler", json!({ "appels": [{ "commande": "ranger", "arguments": { "noms": ["une-balade"], "dans": "Vidéo" } }] })), appel(2, "chercher", json!({}))]);
    let dit: Vec<Value> = b.appels()[5..].iter().map(|l| json!([l["ia"], l["role"], l["commande"], l["resultat"], l["pris"]])).collect();
    assert_eq!(dit, [
        json!(["codex", "inconnu", "list", "ok", "2 references"]),
        json!(["inconnu", "inconnu", "sort", "refuse", "nothing: closed to role assistant"]),
        json!(["inconnu", "inconnu", "schema", "ok", "21 commands"]),
    ]);
}

#[test]
fn le_mode_d_emploi_dit_comment_se_presenter_et_ce_que_chaque_role_ouvre() {
    let b = Banc::nouveau();

    let mode_d_emploi = b.commande(&[]).sortie;

    for phrase in [
        "Les mots à taper sont en anglais. Les anciens mots français passent encore, en silence : ils ne sont plus montrés.",
        "\n  reference [--ai claude-code] [--for SM] [--role parallax] [--reason \"…\"] <commande> …\n",
        "Avant ou après le nom de la commande, ou par les variables SUITE_AI, SUITE_FOR, SUITE_ROLE, SUITE_REASON ;",
        "l'option gagne sur la variable. --for dit toujours l'outil servi ; l'usage d'une image ou d'un groupe se dit --use.",
        "Sans rôle dit, c'est assistant. Sans rien dire de soi, c'est toi dans ton terminal : rien n'est fermé, rien n'est noté.",
        "\n  reference mcp [--ai …] [--for SM] [--role parallax] [--reason \"…\"]\n",
        "Le serveur MCP, pour une appli sans terminal. Deux outils : search, call.",
        "Rôles : read, parallax, animation, map, images (lisent) ; assistant (lit, propose, dépose) ; pilot (tout).",
        "Dire qu'un texte est relu (--reviewed) reste ton geste : aucun rôle ne l'ouvre.",
        "Chaque appel d'une IA ou d'un autre outil est noté dans appels.jsonl",
        "Chaque référence a un code, donné une fois (RS-P01) : il se donne à la place de son nom, et RS-P01/000m04s.jpg désigne une de ses images.",
        "Tout se commande par lui comme par la commande : c'est le rôle donné à l'outil qui ouvre ou ferme.",
    ] {
        assert!(mode_d_emploi.contains(phrase), "il manque « {phrase} » dans : {mode_d_emploi}");
    }
    for ancienne in ["ne supprime rien", "il ne fait que lire", "la commande laisse tout passer"] {
        assert!(!mode_d_emploi.contains(ancienne), "une ancienne règle est encore dite : {ancienne}");
    }
}

#[test]
fn ce_que_l_appelant_dit_tient_sur_une_ligne_et_une_ligne_de_commande_mal_ecrite_est_notee() {
    let b = deux_videos();
    let longue = format!("Choisir\nun style {}", "très ".repeat(80));

    assert!(b.commande_reglee(&[("SUITE_RAISON", &longue), ("SUITE_IA", "  claude-code\t")], &["liste"]).reussie);
    let r = b.commande(&["liste", "--dan", "Vidéo", "--ia", "claude-code"]);
    assert!(!r.reussie);
    assert!(r.erreur.starts_with("Option inconnue pour « list » : --dan"), "{}", r.erreur);

    let journal = std::fs::read_to_string(b.journal.join("appels.jsonl")).unwrap();
    assert_eq!(journal.lines().count(), 2, "une ligne par appel, quoi que dise l'appelant : {journal}");
    let lignes = b.appels();
    let raison = lignes[0]["raison"].as_str().unwrap();
    assert!(raison.starts_with("Choisir un style très très "), "{raison}");
    assert_eq!(raison.chars().count(), 200);
    assert_eq!(lignes[0]["ia"], "claude-code");
    assert_eq!(json!([lignes[1]["id"], lignes[1]["commande"], lignes[1]["categorie"], lignes[1]["resultat"], lignes[1]["pris"]]), json!(["RS-000002", "list", "read", "erreur", "nothing"]));
}

#[test]
fn un_journal_qui_ne_peut_pas_s_ecrire_n_empeche_pas_l_appel() {
    let b = deux_videos();
    let bouche = b.videos.parent().unwrap().join("pas-un-dossier");
    std::fs::write(&bouche, "un fichier là où le journal voudrait son dossier").unwrap();

    let r = b.commande_reglee(&[("REFERENCES_JOURNAL", bouche.to_str().unwrap()), ("SUITE_IA", "codex")], &["liste"]);

    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(r.sortie.lines().count(), 2);
    assert_eq!(r.erreur, "");
    assert!(b.appels().is_empty(), "le journal de l'essai n'a rien reçu : c'est bien l'autre qui était visé");
}

#[test]
fn un_drapeau_a_faux_ne_demande_rien() {
    let b = deux_videos();
    b.ecrire("references/une-balade/images/000m04s.jpg", "image");

    // Un programme écrit souvent toutes les clés : « remplacer » ou « relu » à faux, c'est ne pas le demander.
    let r = b.mcp_role("assistant", &[appel(1, "appeler", json!({ "appels": [
        { "commande": "grouper", "arguments": { "titre": "Brume", "images": ["une-balade/000m04s.jpg"], "remplacer": false } },
        { "commande": "decrire", "arguments": { "image": "une-balade/000m04s.jpg", "sujet": "Un pont", "relu": false } },
    ] }))]);

    assert_eq!(r[0]["result"]["isError"], false, "{}", r[0]);
    let dit: Vec<Value> = b.appels().iter().map(|l| json!([l["commande"], l["categorie"], l["resultat"]])).collect();
    assert_eq!(dit, [json!(["group", "propose", "ok"]), json!(["describe", "propose", "ok"])]);
}

// C269 : un code par référence. Dans cet outil, le « projet » de la convention est une référence : RS-P01, donné une fois.

fn trois_references() -> Banc {
    let b = Banc::nouveau();
    b.fiche("une-balade", r#"{ "plateforme": "youtube", "titre": "Une balade", "ajoute_le": "2026-11-01" }"#);
    b.fiche("un-port", r#"{ "plateforme": "youtube", "titre": "Un port", "ajoute_le": "2026-11-02" }"#);
    // Les plus anciennes fiches n'ont pas de date d'ajout : elles passent devant.
    b.fiche("affiches", r#"{ "plateforme": "images", "titre": "Affiches" }"#);
    b.ecrire("references/une-balade/images/000m04s.jpg", "image");
    b
}

fn liste_en_json(b: &Banc) -> Vec<Value> {
    let liste: Value = serde_json::from_str(&b.commande(&["liste", "--json"]).sortie).unwrap();
    liste["references"].as_array().unwrap().iter().map(|r| json!([r["nom"], r["code"]])).collect()
}

fn pilote(b: &Banc, args: &[&str]) -> banc::Rendu {
    b.commande_reglee(&[("SUITE_IA", "codex"), ("SUITE_ROLE", "pilote")], args)
}

#[test]
fn chaque_reference_recoit_un_code_une_fois_dans_l_ordre_ou_elles_sont_arrivees() {
    let b = trois_references();

    // La liste est par nom ; les codes, eux, suivent la date d'ajout : « Une balade » est arrivée avant « Un port ».
    assert_eq!(liste_en_json(&b), [json!(["affiches", "RS-P01"]), json!(["un-port", "RS-P03"]), json!(["une-balade", "RS-P02"])]);
    let fiche: Value = serde_json::from_str(&b.commande(&["fiche", "un-port", "--json"]).sortie).unwrap();
    assert_eq!(fiche["code"], "RS-P03");
    // La liste à lire ne change pas : le code est pour les programmes.
    assert!(!b.commande(&["liste"]).sortie.contains("RS-P"));

    // Une référence arrivée ensuite prend le numéro suivant, même si sa date ou son nom la mettraient devant : un code ne change plus.
    b.fiche("aaa", r#"{ "plateforme": "youtube", "titre": "Aaa", "ajoute_le": "2020-01-01" }"#);
    assert_eq!(liste_en_json(&b)[..2], [json!(["aaa", "RS-P04"]), json!(["affiches", "RS-P01"])]);
    // Un numéro ne se réutilise pas : celui d'une référence partie n'est pas redonné.
    std::fs::remove_dir_all(b.depot.join("references/aaa")).unwrap();
    b.fiche("zzz", r#"{ "plateforme": "youtube", "titre": "Zzz" }"#);
    assert_eq!(liste_en_json(&b).last().unwrap(), &json!(["zzz", "RS-P05"]));
    assert_eq!(b.commande(&["fiche", "RS-P04"]).erreur.lines().next(), Some("Code inconnu : RS-P04"), "la référence partie ne répond plus à son code");

    // Le registre vit à côté du journal, sur le PC : rien n'est écrit dans la bibliothèque, aucune fiche ne change.
    assert!(b.journal.join("projets.json").is_file());
    assert_eq!(Banc::noms(&b.depot), ["references"]);
    assert_eq!(b.json("references/une-balade/reference.json"), json!({ "plateforme": "youtube", "titre": "Une balade", "ajoute_le": "2026-11-01" }));
}

#[test]
fn une_commande_accepte_le_code_a_la_place_du_nom() {
    let b = trois_references();
    b.commande(&["liste"]);

    let fiche: Value = serde_json::from_str(&b.commande(&["fiche", "RS-P02", "--json"]).sortie).unwrap();
    assert_eq!(fiche["nom"], "une-balade");
    // Un élément d'un projet se désigne par projet + élément : ici, une image.
    let r = b.commande(&["decrire", "RS-P02/000m04s.jpg", "--sujet", "Un pont"]);
    assert!(r.reussie, "{}", r.erreur);
    assert_eq!(b.json("references/une-balade/textes.json")["000m04s.jpg"]["sujet"], "Un pont");
    // Plusieurs noms à la fois, et par le MCP aussi.
    let r = b.mcp_role("pilote", &[appel(1, "appeler", json!({ "appels": [{ "commande": "ranger", "arguments": { "noms": ["RS-P01", "RS-P03"], "dans": "Vidéo" } }] }))]);
    assert_eq!(r[0]["result"]["isError"], false, "{}", r[0]);
    assert_eq!(b.json("references/un-port/reference.json")["categorie"], "video");
    assert_eq!(b.json("references/affiches/reference.json")["categorie"], "video");

    // Un code que personne ne porte est dit, avec le geste ; rien n'est lancé.
    let r = b.commande(&["fiche", "RS-P99"]);
    assert!(!r.reussie);
    assert_eq!(r.erreur, "Code inconnu : RS-P99\n« reference list --json » donne le code de chaque référence.\n");
}

#[test]
fn le_journal_dit_quelle_reference_un_appel_vise() {
    let b = trois_references();

    pilote(&b, &["liste"]);
    pilote(&b, &["fiche", "une-balade"]);
    pilote(&b, &["decrire", "une-balade/000m04s.jpg", "--sujet", "Un pont"]);
    pilote(&b, &["fiche", "RS-P03"]);
    pilote(&b, &["ranger", "une-balade", "un-port", "--dans", "Vidéo"]);
    pilote(&b, &["ranger", "affiches", "--dans", "Vidéo"]);
    pilote(&b, &["fiche", "inconnue"]);
    b.commande_reglee(&[("SUITE_IA", "codex"), ("SUITE_ROLE", "lecture")], &["decouper", "un-port"]);
    pilote(&b, &["planche", "Port de Brume", "--elements", "Le phare"]);
    // Un groupe peut porter le nom d'une référence : ce n'en est pas une.
    pilote(&b, &["grouper", "Affiches", "--images", "une-balade/000m04s.jpg"]);
    b.mcp_role("lecture", &[appel(1, "appeler", json!({ "appels": [{ "commande": "decouper", "arguments": { "nom": "un-port" } }] }))]);
    std::fs::remove_dir_all(b.depot.join("references/port-de-brume")).unwrap();
    pilote(&b, &["fiche", "port-de-brume"]);

    let dit: Vec<Value> = b.appels().iter().map(|l| json!([l["commande"], l["resultat"], l["projet"]])).collect();
    assert_eq!(dit, [
        json!(["list", "ok", null]),
        json!(["show", "ok", "RS-P02"]),
        json!(["describe", "ok", "RS-P02"]),
        json!(["show", "ok", "RS-P03"]),
        // Plusieurs références à la fois : l'appel n'en vise pas une.
        json!(["sort", "ok", null]),
        json!(["sort", "ok", "RS-P01"]),
        json!(["show", "erreur", null]),
        // Un refus dit aussi ce qui était visé.
        json!(["cut", "refuse", "RS-P03"]),
        // Une référence créée par l'appel reçoit son code aussitôt.
        json!(["board", "ok", "RS-P04"]),
        // Un groupe n'est pas une référence.
        json!(["group", "ok", null]),
        // Par le MCP, un refus dit aussi ce qui était visé.
        json!(["cut", "refuse", "RS-P03"]),
        // Une référence partie n'est plus un projet, même si son numéro reste pris.
        json!(["show", "erreur", null]),
    ]);
}

#[test]
fn une_reference_renommee_garde_son_code() {
    let b = trois_references();
    b.commande(&["liste"]);

    let r = pilote(&b, &["fiche", "une-balade", "--titre", "Le long du canal"]);

    assert!(r.reussie, "{}", r.erreur);
    assert!(liste_en_json(&b).contains(&json!(["le-long-du-canal", "RS-P02"])), "{:?}", liste_en_json(&b));
    assert_eq!(b.appels()[0]["projet"], "RS-P02");
    let fiche: Value = serde_json::from_str(&b.commande(&["fiche", "RS-P02", "--json"]).sortie).unwrap();
    assert_eq!(fiche["nom"], "le-long-du-canal");
}

#[test]
fn un_registre_qui_ne_peut_pas_s_ecrire_n_empeche_rien() {
    let b = trois_references();
    let bouche = b.videos.parent().unwrap().join("pas-un-dossier");
    std::fs::write(&bouche, "un fichier là où le registre voudrait son dossier").unwrap();

    let r = b.commande_reglee(&[("REFERENCES_JOURNAL", bouche.to_str().unwrap())], &["liste", "--json"]);

    assert!(r.reussie, "{}", r.erreur);
    let liste: Value = serde_json::from_str(&r.sortie).unwrap();
    assert_eq!(liste["references"].as_array().unwrap().len(), 3);
    assert_eq!(liste["references"][0]["code"], "", "sans registre, pas de code : la liste vient quand même");

    // Un registre qu'on ne sait pas lire n'est pas réécrit : on ne redonne pas des numéros par-dessus les anciens.
    std::fs::create_dir_all(&b.journal).unwrap();
    std::fs::write(b.journal.join("projets.json"), "{ abîmé").unwrap();
    assert_eq!(liste_en_json(&b)[0], json!(["affiches", ""]));
    assert_eq!(std::fs::read_to_string(b.journal.join("projets.json")).unwrap(), "{ abîmé");
}

// C270 : le tableau de bord « Code mode ». La commande « appels » résume le journal ; l'écran la montre.

/// Une ligne du journal, telle que la convention la décrit.
fn ligne(n: u32, t: u64, qui: [&str; 4], projet: Option<&str>, commande: [&str; 3], pris: &str, nombre: u64) -> String {
    let [pour, ia, role, raison] = qui;
    let [commande, categorie, resultat] = commande;
    json!({
        "id": format!("RS-{n:06}"), "quand": format!("2026-11-29T00:{:02}:{:02}Z", t / 60 % 60, t % 60), "outil": "RS", "projet": projet,
        "ia": ia, "pour": pour, "role": role, "raison": raison, "commande": commande, "categorie": categorie, "resultat": resultat,
        "pris": pris, "nombre": nombre, "ms": 3, "t": t,
    }).to_string()
}

/// Deux outils sont venus, et quelqu'un qui n'a dit que son IA. Exemples inventés.
/// C'est un journal d'avant le 30 novembre 2026, avec ses mots français : il n'est jamais réécrit, le tableau de bord le lit en anglais.
fn journal_de_deux_outils(b: &Banc) {
    const SM: [&str; 4] = ["SM", "claude-code", "parallaxe", "Choisir un style"];
    const SI: [&str; 4] = ["SI", "codex", "pilote", "Décrire les images"];
    let lignes = [
        ligne(1, 1000, SM, None, ["liste", "lire", "ok"], "3 références", 3),
        ligne(2, 1010, SM, Some("RS-P03"), ["fiche", "lire", "ok"], "1 fiche", 1),
        ligne(3, 1020, SM, Some("RS-P03"), ["ranger", "monter", "refuse"], "rien : fermé au rôle parallaxe", 0),
        ligne(4, 2000, SI, Some("RS-P03"), ["decrire", "proposer", "ok"], "1 proposition", 1),
        ligne(5, 2010, SI, Some("RS-P02"), ["importer", "deposer", "ok"], "4 images déposées", 4),
        ligne(6, 2020, SI, None, ["schema", "lire", "ok"], "29 commandes", 29),
        ligne(7, 2030, ["inconnu", "codex", "inconnu", "inconnu"], None, ["fiche", "lire", "erreur"], "rien", 0),
        "une ligne abîmée".to_string(),
        ligne(8, 2040, SI, Some("RS-P09"), ["commons", "proposer", "ok"], "12 photos trouvées", 12),
        // Une autre IA, pour le même outil : un changement, qui ne prend, ne dépose ni ne propose rien.
        ligne(9, 2050, ["SI", "gemini", "pilote", "Ranger"], None, ["ranger", "monter", "ok"], "2 références rangées", 2),
    ];
    std::fs::create_dir_all(&b.journal).unwrap();
    std::fs::write(b.journal.join("appels.jsonl"), lignes.join("\n") + "\n").unwrap();
}

fn tableau(b: &Banc, args: &[&str]) -> Value {
    let r = b.commande(&[&["appels", "--json"], args].concat());
    assert!(r.reussie, "{}", r.erreur);
    serde_json::from_str(&r.sortie).unwrap()
}

#[test]
fn appels_resume_le_journal_qui_est_venu_sur_quelles_references_et_ce_qu_il_a_pris() {
    let b = trois_references();
    b.commande(&["liste"]); // les codes sont donnés : « Une balade » est RS-P02, « Un port » RS-P03
    journal_de_deux_outils(&b);

    let r = tableau(&b, &[]);

    assert_eq!(r.as_object().unwrap().keys().collect::<Vec<_>>(), ["outil", "chiffres", "venus", "projets", "sans_projet", "fil"]);
    assert_eq!(r["outil"], "RS");
    // Les éléments pris : ce qui a été lu (3 références, 1 fiche) et trouvé sur Commons (12 photos). L'aide ne compte pas, une panne non plus.
    assert_eq!(r["chiffres"], json!({ "appels": 9, "total": 9, "ia": 3, "outils": 2, "pris": 16, "deposes": 4, "propositions": 1, "refus": 1 }));
    // Une carte par outil et par IA, la dernière venue d'abord, avec le rôle et la raison de son dernier passage.
    assert_eq!(r["venus"], json!([
        { "pour": "SI", "ia": "gemini", "role": "pilot", "raison": "Ranger", "appels": 1, "dernier": "2026-11-29T00:34:10Z", "t": 2050, "pris": 0, "deposes": 0, "propositions": 0, "refus": 0 },
        { "pour": "SI", "ia": "codex", "role": "pilot", "raison": "Décrire les images", "appels": 4, "dernier": "2026-11-29T00:34:00Z", "t": 2040, "pris": 12, "deposes": 4, "propositions": 1, "refus": 0 },
        { "pour": "inconnu", "ia": "codex", "role": "inconnu", "raison": "inconnu", "appels": 1, "dernier": "2026-11-29T00:33:50Z", "t": 2030, "pris": 0, "deposes": 0, "propositions": 0, "refus": 0 },
        { "pour": "SM", "ia": "claude-code", "role": "parallax", "raison": "Choisir un style", "appels": 3, "dernier": "2026-11-29T00:17:00Z", "t": 1020, "pris": 4, "deposes": 0, "propositions": 0, "refus": 1 },
    ]));
    // Par projet : la référence la plus visitée d'abord, et pour qui.
    assert_eq!(r["projets"], json!([
        { "code": "RS-P03", "titre": "Un port", "appels": 3, "par": [{ "pour": "SM", "appels": 2 }, { "pour": "SI", "appels": 1 }] },
        { "code": "RS-P02", "titre": "Une balade", "appels": 1, "par": [{ "pour": "SI", "appels": 1 }] },
        // Une référence partie : son code reste dans le journal, son titre n'est plus connu.
        { "code": "RS-P09", "titre": "", "appels": 1, "par": [{ "pour": "SI", "appels": 1 }] },
    ]));
    assert_eq!(r["sans_projet"], 4);
    // Le fil : le dernier appel d'abord.
    let fil = r["fil"].as_array().unwrap();
    assert_eq!(fil.iter().map(|l| l["id"].as_str().unwrap()).collect::<Vec<_>>(), ["RS-000009", "RS-000008", "RS-000007", "RS-000006", "RS-000005", "RS-000004", "RS-000003", "RS-000002", "RS-000001"]);
    assert_eq!(fil[1], json!({ "id": "RS-000008", "quand": "2026-11-29T00:34:00Z", "t": 2040, "ia": "codex", "pour": "SI", "projet": "RS-P09", "commande": "commons", "categorie": "propose", "pris": "12 photos trouvées", "resultat": "ok" }));
    assert_eq!(fil[8]["projet"], Value::Null);

    // Depuis un instant donné : seulement la suite. Le total, lui, reste celui de tout le journal.
    let r = tableau(&b, &["--depuis", "2000"]);
    assert_eq!(r["chiffres"], json!({ "appels": 6, "total": 9, "ia": 2, "outils": 1, "pris": 12, "deposes": 4, "propositions": 1, "refus": 0 }));
    assert_eq!((r["venus"].as_array().unwrap().len(), r["sans_projet"].as_u64(), r["fil"].as_array().unwrap().len()), (3, Some(3), 6));

    // À lire : les chiffres, puis une ligne par appel.
    let texte = b.commande(&["appels"]).sortie;
    assert_eq!(texte.lines().next(), Some("9 appels · 3 IA · 2 outils · 16 éléments pris · 4 fichiers déposés · 1 proposition · 1 refus"));
    assert_eq!(texte.lines().nth(2), Some("RS-000008\t2026-11-29T00:34:00Z\tcodex\tSI\tRS-P09\tcommons\t12 photos trouvées\tok"));
    // Un appel qui ne vise aucune référence : un tiret à sa place.
    assert_eq!(texte.lines().last(), Some("RS-000001\t2026-11-29T00:16:40Z\tclaude-code\tSM\t-\tlist\t3 références\tok"));
    assert_eq!(texte.lines().count(), 10);
}

#[test]
fn appels_sans_journal_ne_dit_que_des_zeros_et_un_long_journal_ne_montre_que_les_cinquante_derniers() {
    let b = trois_references();

    let r = tableau(&b, &[]);
    assert_eq!(r["chiffres"], json!({ "appels": 0, "total": 0, "ia": 0, "outils": 0, "pris": 0, "deposes": 0, "propositions": 0, "refus": 0 }));
    assert_eq!((&r["venus"], &r["projets"], &r["sans_projet"], &r["fil"]), (&json!([]), &json!([]), &json!(0), &json!([])));
    assert_eq!(b.commande(&["appels"]).sortie, "0 appel · 0 IA · 0 outil · 0 élément pris · 0 fichier déposé · 0 proposition · 0 refus\n");
    assert!(!b.journal.join("appels.jsonl").exists(), "regarder le tableau de bord n'écrit pas dans le journal");

    let lignes: Vec<String> = (1..=60).map(|n| ligne(n, 1000 + n as u64, ["SM", "claude-code", "lecture", "Lire"], None, ["liste", "lire", "ok"], "3 références", 3)).collect();
    std::fs::create_dir_all(&b.journal).unwrap();
    std::fs::write(b.journal.join("appels.jsonl"), lignes.join("\n") + "\n").unwrap();
    let r = tableau(&b, &[]);
    assert_eq!((r["chiffres"]["appels"].as_u64(), r["chiffres"]["pris"].as_u64()), (Some(60), Some(180)));
    let fil = r["fil"].as_array().unwrap();
    assert_eq!((fil.len(), fil[0]["id"].as_str(), fil[49]["id"].as_str()), (50, Some("RS-000060"), Some("RS-000011")));
}

#[test]
fn une_ia_qui_lit_le_tableau_de_bord_est_notee_sans_compter_comme_des_elements_pris() {
    let b = trois_references();
    journal_de_deux_outils(&b);

    assert!(b.commande(&["appels", "--ia", "codex", "--role", "lecture"]).reussie, "lire le tableau de bord est ouvert à tous les rôles");

    // Le journal de cet essai porte une ligne abîmée : la dernière se lit à la main.
    let journal = std::fs::read_to_string(b.journal.join("appels.jsonl")).unwrap();
    let derniere: Value = serde_json::from_str(journal.lines().last().unwrap()).unwrap();
    assert_eq!(json!([derniere["id"], derniere["commande"], derniere["categorie"], derniere["resultat"], derniere["pris"], derniere["projet"]]), json!(["RS-000010", "calls", "read", "ok", "9 calls", null]));
    let r = tableau(&b, &[]);
    assert_eq!((r["chiffres"]["appels"].as_u64(), r["chiffres"]["pris"].as_u64()), (Some(10), Some(16)));
}

#[test]
fn les_styles_et_l_origine_d_une_planche_sont_le_choix_de_la_personne_ou_d_un_pilote() {
    let b = trois_references();
    assert!(b.commande(&["planche", "Port de Brume"]).reussie);

    for (option, anglais, valeur) in [("--styles", "--styles", "une-balade"), ("--origine", "--origin", "SC-P03")] {
        let r = b.commande(&["--role", "assistant", "planche", "Port de Brume", option, valeur]);
        assert!(!r.reussie && r.erreur.starts_with(&format!("« board {anglais} » est fermé au rôle « assistant ».")), "{}", r.erreur);
    }
    assert_eq!(b.json("references/port-de-brume/reference.json").get("styles"), None);
    assert!(b.commande(&["--role", "pilote", "planche", "Port de Brume", "--styles", "une-balade", "--origine", "SC-P03"]).reussie);

    // Un appel qui désigne la planche par le code de son projet d'origine la vise : le journal note son code d'ici.
    assert!(b.commande(&["--ia", "codex", "fiche", "SC-P03"]).reussie);
    assert_eq!(b.appels().last().unwrap()["projet"], "RS-P04");
}

// C271 : « Brancher un outil ». La commande « roles » dit qui peut se brancher, ce que chaque rôle ouvre, et où est le programme.

#[test]
fn roles_dit_qui_peut_se_brancher_ce_que_chaque_role_ouvre_et_ou_est_le_programme() {
    let b = deux_videos();

    let rendu = b.commande(&["roles", "--json"]);
    assert!(rendu.reussie, "{}", rendu.erreur);
    let r: Value = serde_json::from_str(&rendu.sortie).unwrap();

    assert_eq!(r.as_object().unwrap().keys().collect::<Vec<_>>(), ["outil", "outils", "roles", "categories", "sans_role", "commande"]);
    assert_eq!((&r["outil"], &r["sans_role"]), (&json!("RS"), &json!("assistant")));
    // Les autres outils de la suite, avec le rôle qui leur va d'habitude ici : ils viennent chercher un style, ils lisent.
    let outils: Vec<String> = r["outils"].as_array().unwrap().iter().map(|o| ["code", "emoji", "nom", "role"].map(|cle| o[cle].as_str().unwrap()).join(" ")).collect();
    assert_eq!(outils, [
        "SV 🎬 Studio Vidéo read", "SC 📝 Studio Scénario read", "SB 🎬 Studio Storyboard images", "SI 🖼️ Studio Image images", "SM 🎞️ Studio Motion animation",
        "A3 🧊 Atelier 3D read", "SO 🎙️ Studio Son read", "SA 🗺️ Studio Atlas map", "HI 🧠 Hub IA assistant",
    ]);
    assert_eq!(r["roles"], json!([
        { "nom": "read", "ouvre": ["read"] }, { "nom": "parallax", "ouvre": ["read"] }, { "nom": "animation", "ouvre": ["read"] },
        { "nom": "map", "ouvre": ["read"] }, { "nom": "images", "ouvre": ["read"] },
        { "nom": "assistant", "ouvre": ["read", "propose", "deposit"] },
        { "nom": "pilot", "ouvre": ["read", "propose", "deposit", "edit"] },
    ]));
    // Les commandes de chaque catégorie : celles du schéma, dans le même ordre.
    let schema: Value = serde_json::from_str(&b.commande(&["schema"]).sortie).unwrap();
    let du_schema = |categorie: &str| -> Vec<Value> { schema["commandes"].as_array().unwrap().iter().filter(|c| c["categorie"] == categorie).map(|c| c["nom"].clone()).collect() };
    assert_eq!(r["categories"], json!(["read", "propose", "deposit", "edit"].map(|nom| json!({ "nom": nom, "commandes": du_schema(nom) }))));
    assert!(du_schema("read").contains(&json!("roles")) && du_schema("edit").contains(&json!("sort")));
    // Le programme qui tourne : c'est lui que la ligne à copier lance.
    let programme = r["commande"].as_str().unwrap();
    assert_eq!(std::fs::canonicalize(programme).unwrap(), std::fs::canonicalize(env!("CARGO_BIN_EXE_reference")).unwrap());

    // À lire : une ligne par rôle, une par outil, et la ligne qui branche.
    let texte = b.commande(&["roles"]).sortie;
    let lignes: Vec<&str> = texte.lines().collect();
    assert_eq!(lignes.len(), 18);
    assert_eq!((lignes[0], lignes[1], lignes[7], lignes[8]), ("Sans rôle dit : assistant", "read\tread", "pilot\tread, propose, deposit, edit", "SV\tStudio Vidéo\tread"));
    assert_eq!(lignes[17], format!("Pour brancher un outil : \"{programme}\" mcp --role <rôle> --for <code>"));

    // Une IA qui ne fait que lire peut le demander. C'est de l'aide : notée, sans compter comme des éléments pris.
    assert!(b.commande(&["roles", "--ia", "codex", "--role", "lecture"]).reussie);
    let derniere = b.appels().pop().unwrap();
    assert_eq!(json!([derniere["commande"], derniere["categorie"], derniere["resultat"], derniere["pris"]]), json!(["roles", "read", "ok", "7 roles"]));
    assert_eq!(tableau(&b, &[])["chiffres"]["pris"], 0);
}

// C287 : ce qui passe par chaque appel. Demande du 30 novembre 2026 : « quantifier le nombre de tokens, que je vois ce qui consomme
// le plus de tokens ». L'outil compte des octets et des images ; c'est le lanceur de la suite qui estime les jetons, à un seul endroit.

/// Une référence avec deux images dans le dépôt : dix octets et cinq octets.
fn deux_images() -> Banc {
    let b = Banc::nouveau();
    b.fiche("une-balade", r#"{ "plateforme": "youtube", "titre": "Une balade", "photos": { "pont.jpg": "moi" } }"#);
    b.ecrire("references/une-balade/images/000m04s.jpg", "0123456789");
    b.ecrire("references/une-balade/images/pont.jpg", "01234");
    b
}

/// Les quatre nombres de la ligne : le texte reçu, le texte rendu, les images montrées, leur poids.
fn passe(ligne: &Value) -> Value {
    json!([ligne["recu"], ligne["rendu"], ligne["images"], ligne["images_octets"]])
}

#[test]
fn chaque_appel_note_le_texte_recu_le_texte_rendu_et_les_images_que_la_reponse_montre() {
    let b = deux_images();
    const QUI: &str = " --ai codex --for SI --role read";
    // Les mots de la commande, tels qu'ils sont tapés, puis qui appelle.
    let ia = |mots: &str| b.anglais(&format!("{mots}{QUI}").split(' ').collect::<Vec<_>>());
    let recu = |mots: &str| mots.len() + QUI.len();

    // Les mots reçus, la réponse rendue. La liste ne fait que nommer la première image de chaque référence : elle n'en montre aucune.
    let r = ia("list --json");
    assert!(r.sortie.contains("une-balade/000m04s.jpg"), "{}", r.sortie);
    assert_eq!(passe(&b.appels()[0]), json!([recu("list --json"), r.sortie.len(), 0, 0]));
    // Du texte seulement : aucune image.
    let r = ia("categories --json");
    assert_eq!(passe(&b.appels()[1]), json!([recu("categories --json"), r.sortie.len(), 0, 0]));
    // Une fiche donne le dossier de ses images et leurs noms : une IA peut les ouvrir. Deux images, quinze octets, comptées une fois.
    let r = ia("show une-balade --json");
    assert_eq!(passe(&b.appels()[2]), json!([recu("show une-balade --json"), r.sortie.len(), 2, 15]));
    // En phrases, le texte rendu est plus court ; la fiche montre les mêmes images.
    let phrases = ia("show une-balade");
    assert!(phrases.sortie.len() < r.sortie.len());
    assert_eq!(passe(&b.appels()[3]), json!([recu("show une-balade"), phrases.sortie.len(), 2, 15]));
    // Une recherche nomme des images du dépôt (« reference/image.jpg ») : elles comptent aussi.
    let r = ia("search balade");
    assert_eq!(passe(&b.appels()[4]), json!([recu("search balade"), r.sortie.len(), 2, 15]));

    // Un refus, une panne, une ligne mal écrite : ce qui est rendu, c'est ce qui est dit du refus.
    for (rang, mots) in [(5, "sort une-balade --in Maps"), (6, "show nulle-part"), (7, "list --nope")] {
        let r = ia(mots);
        assert!(!r.reussie, "{mots}");
        assert_eq!(passe(&b.appels()[rang]), json!([recu(mots), r.erreur.trim_end().len(), 0, 0]), "{mots}");
    }
    // La description des commandes est le plus gros texte de l'outil : c'est elle qu'il faut voir. Le mode d'emploi aussi.
    for (rang, mots) in [(8, "schema"), (9, "schema show"), (10, "help")] {
        let r = ia(mots);
        assert_eq!(passe(&b.appels()[rang]), json!([recu(mots), r.sortie.len(), 0, 0]), "{mots}");
    }
    assert!(b.appels()[8]["rendu"].as_u64().unwrap() > 2 * b.appels()[9]["rendu"].as_u64().unwrap(), "tout ce que le rôle ouvre pèse bien plus qu'une seule commande");
    // Une image nommée qui n'est plus là n'est pas comptée.
    std::fs::remove_file(b.depot.join("references/une-balade/images/pont.jpg")).unwrap();
    b.fiche("une-balade", r#"{ "plateforme": "youtube", "titre": "Une balade", "photos": { "pont.jpg": "moi" } }"#);
    ia("show une-balade --json");
    let l = &b.appels()[11];
    assert_eq!((l["images"].clone(), l["images_octets"].clone()), (json!(1), json!(10)));
    // Une commande qui n'a rien à dire ne rend rien : zéro octet, pas même une ligne vide.
    let r = ia("images --source midjourney");
    assert_eq!((r.sortie.as_str(), passe(&b.appels()[12])), ("", json!([recu("images --source midjourney"), 0, 0, 0])));
    // Les images d'une provenance sont faites pour être regardées : la photo du pont, cinq octets (remise à sa place d'abord).
    std::fs::write(b.depot.join("references/une-balade/images/pont.jpg"), "12345").unwrap();
    let r = ia("images --source moi");
    assert_eq!((r.sortie.as_str(), passe(&b.appels()[13])), ("une-balade/pont.jpg\n", json!([recu("images --source moi"), r.sortie.len(), 1, 5])));
}

#[test]
fn par_le_mcp_chaque_commande_d_un_envoi_a_ses_quatre_nombres() {
    let b = deux_images();
    let commandes = json!([
        { "command": "list", "arguments": {} },
        { "command": "show", "arguments": { "name": "une-balade" } },
        { "command": "show", "arguments": { "name": "nulle-part" } },
    ]);
    let chercher = json!({ "words": "show" });
    // Un extrait animé, sur le PC : ses deux dessins, sept octets et trois octets, dans son dossier « poses ».
    let extrait = b.videos.join("une-balade/extraits/le-meunier");
    std::fs::create_dir_all(extrait.join("poses")).unwrap();
    std::fs::write(extrait.join("extrait.json"), r#"{ "element": "Le meunier", "genre": "boucle", "debut": 0, "fin": 2.6, "cadre": null, "images_par_seconde": 12, "poses": [{ "fichier": "01.png", "tenue": 4, "gardee": true }, { "fichier": "02.png", "tenue": 4, "gardee": true }], "suite": [1, 2], "cadence": 3, "sens": "rond", "ordre": [1, 2], "note": "", "cree_le": "2026-11-29" }"#).unwrap();
    std::fs::write(extrait.join("poses/01.png"), "1234567").unwrap();
    std::fs::write(extrait.join("poses/02.png"), "123").unwrap();

    let r = b.mcp_role("read", &[
        appel(1, "call", json!({ "calls": commandes })),
        appel(2, "search", chercher.clone()),
        appel(3, "call", json!({ "calls": [{ "command": "sort", "arguments": { "names": ["une-balade"], "in": "Maps" } }] })),
        appel(4, "call", json!({ "calls": [{ "command": "clips", "arguments": { "name": "une-balade" } }] })),
    ]);

    let (lignes, rendu) = (b.appels(), &r[0]["result"]["structuredContent"]);
    let octets = |valeur: &Value| valeur.to_string().len();
    // Chaque commande de l'envoi a sa ligne : ce qu'elle a reçu, ce qui lui a été rendu.
    // Par le MCP aussi, la liste nomme des images sans en montrer.
    assert_eq!(passe(&lignes[0]), json!([octets(&commandes[0]), octets(&rendu["resultats"][0]), 0, 0]));
    assert_eq!(passe(&lignes[1]), json!([octets(&commandes[1]), octets(&rendu["resultats"][1]), 2, 15]));
    // Une panne rend ce qu'elle dit : son message et son geste.
    let dit = |erreur: &Value| format!("{}\n{}", erreur["message"].as_str().unwrap(), erreur["geste"].as_str().unwrap()).trim_end().len();
    assert_eq!(passe(&lignes[2]), json!([octets(&commandes[2]), dit(&rendu["erreur"]), 0, 0]));
    // Chercher une commande : les mots reçus, la description rendue.
    assert_eq!(passe(&lignes[3]), json!([octets(&chercher), r[1]["result"]["content"][0]["text"].as_str().unwrap().len(), 0, 0]));
    // Un refus, vu avant de rien lancer, est mesuré lui aussi.
    let refus = &r[2]["result"]["structuredContent"]["erreur"];
    assert_eq!((lignes[4]["resultat"].clone(), passe(&lignes[4])), (json!("refuse"), json!([octets(&json!({ "command": "sort", "arguments": { "names": ["une-balade"], "in": "Maps" } })), dit(refus), 0, 0])));
    // Les dessins d'un extrait sont nommés à côté de son dossier : une IA peut les ouvrir.
    assert_eq!((lignes[5]["commande"].clone(), lignes[5]["images"].clone(), lignes[5]["images_octets"].clone()), (json!("clips"), json!(2), json!(10)));
}
