//! C277 à C282 : les mots en anglais (règle commune de la suite Studio du 30 novembre 2026). Ce qu'une IA tape passe en anglais :
//! se présenter, les rôles, les verbes, les options, les outils du MCP. L'ancien mot français passe encore, en silence : même
//! réponse, même ligne au journal. Le journal écrit le mot anglais dans « commande », « categorie » et « role », quel que soit
//! le mot tapé. Le schéma, l'aide et la notice ne montrent que l'anglais. Ce qui ne bouge pas : les clés des réponses, les
//! fichiers publiés, leurs champs, les valeurs « ok », « refuse », « erreur », « inconnu », les codes, et les données de la personne.
//! Les phrases restent en français pour l'instant (C283).
mod banc;
use banc::Banc;
use serde_json::{Value, json};
use std::fs;

/// Les trente commandes, dans l'ordre du catalogue : l'ancien mot, le mot anglais, sa catégorie, et ce qu'elle attend.
const COMMANDES: [(&str, &str, &str, &[&str]); 32] = [
    ("liste", "list", "read", &["in", "unsorted"]),
    ("ranger", "sort", "edit", &["names", "in", "series"]),
    ("categories", "categories", "read", &[]),
    ("categorie", "category", "edit", &["path", "title", "thumbnail", "remove"]),
    ("images", "images", "read", &["in", "source"]),
    ("provenance", "provenance", "edit", &["targets", "source"]),
    ("fiche", "show", "read", &["name", "title", "why", "images"]),
    ("renommer", "rename", "edit", &["name", "title"]),
    ("noter", "rate", "propose", &["name", "score", "why", "reviewed"]),
    ("decouper", "cut", "edit", &["name", "threshold"]),
    ("capturer", "capture", "edit", &["name", "second"]),
    ("transcrire", "transcribe", "edit", &["name"]),
    ("ajouter", "add", "deposit", &["link", "name", "why", "series", "text_only"]),
    ("importer", "import", "deposit", &["paths", "name", "source", "author", "element"]),
    ("lot", "batch", "deposit", &["link", "words", "max", "text_only", "series", "pause"]),
    ("decrire", "describe", "propose", &["image", "subject", "composition", "style", "art", "link", "categories", "use", "reviewed"]),
    ("grouper", "group", "propose", &["title", "images", "category", "use", "text", "replace"]),
    ("groupes", "groups", "read", &[]),
    ("chercher", "search", "read", &["words", "category", "use", "source"]),
    ("retirer", "remove", "edit", &["image", "group"]),
    ("lier", "link", "edit", &["name", "pinterest"]),
    ("synchroniser", "sync", "deposit", &["names"]),
    ("planche", "board", "propose", &["title", "elements", "remove", "element", "images", "styles", "origin"]),
    ("commons", "commons", "propose", &["board", "element", "words"]),
    ("prendre", "take", "deposit", &["board", "element", "photos"]),
    ("credits", "credits", "read", &["board"]),
    ("extraire", "extract", "edit", &["name", "element", "start", "end", "crop", "kind", "threshold", "replace"]),
    ("regler", "tune", "edit", &["name", "clip", "poses", "rate", "direction", "kind", "note", "element"]),
    ("extraits", "clips", "read", &["name", "clip", "remove"]),
    ("etat", "status", "read", &[]),
    ("appels", "calls", "read", &["since"]),
    ("roles", "roles", "read", &[]),
];

fn deux_videos() -> Banc {
    let b = Banc::nouveau();
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=b", "plateforme": "youtube", "titre": "Une balade" }"#);
    b.fiche("un-port", r#"{ "url": "https://www.youtube.com/watch?v=p", "plateforme": "youtube", "titre": "Un port" }"#);
    b
}

/// Une ligne du journal sans ce qui change d'un essai à l'autre (son numéro, l'heure, la durée).
fn stable(ligne: &Value) -> Value {
    let mut l = ligne.clone();
    for cle in ["id", "quand", "ms", "t", "recu", "rendu", "images", "images_octets"] {
        l.as_object_mut().unwrap().remove(cle);
    }
    l
}

fn en_json(r: banc::Rendu) -> Value {
    assert!(r.reussie, "{}", r.erreur);
    serde_json::from_str(&r.sortie).unwrap_or_else(|e| panic!("{e} : {}", r.sortie))
}

fn appel(id: u32, outil: &str, arguments: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": outil, "arguments": arguments } })
}

/// Ce qu'un outil du MCP a répondu, typé.
fn rendu(reponse: &Value) -> &Value {
    &reponse["result"]["structuredContent"]
}

#[test]
fn se_presenter_en_anglais_ou_par_les_anciens_mots_laisse_la_meme_ligne_au_journal() {
    let b = deux_videos();
    const QUI: [&str; 3] = ["claude-code", "SI", "Pick a style"];

    // Les mots anglais, sur la ligne puis par les variables ; les anciens, de même. Avant ou après le nom de la commande.
    assert!(b.commande(&["--ai", QUI[0], "--for", QUI[1], "--role", "read", "--reason", QUI[2], "list"]).reussie);
    assert!(b.commande(&["list", "--ai", QUI[0], "--for", QUI[1], "--role=read", "--reason", QUI[2]]).reussie);
    assert!(b.commande_reglee(&[("SUITE_AI", QUI[0]), ("SUITE_FOR", QUI[1]), ("SUITE_ROLE", "read"), ("SUITE_REASON", QUI[2])], &["list"]).reussie);
    assert!(b.commande(&["--ia", QUI[0], "--pour", QUI[1], "--role", "lecture", "--raison", QUI[2], "liste"]).reussie);
    assert!(b.commande_reglee(&[("SUITE_IA", QUI[0]), ("SUITE_POUR", QUI[1]), ("SUITE_ROLE", "lecture"), ("SUITE_RAISON", QUI[2])], &["liste"]).reussie);

    let lignes = b.appels();
    assert_eq!(lignes.len(), 5);
    for l in &lignes {
        // Les champs et la valeur « ok » ne bougent pas ; dans « role », « commande » et « categorie », c'est le mot anglais.
        assert_eq!(stable(l), json!({
            "outil": "RS", "projet": null, "ia": "claude-code", "pour": "SI", "role": "read", "raison": "Pick a style",
            "commande": "list", "categorie": "read", "resultat": "ok", "pris": "2 references", "nombre": 2,
        }));
    }

    // Dits ensemble, le nouveau mot gagne sur l'ancien, et l'option sur la variable. Ce qui manque reste « inconnu ».
    let r = b.commande_reglee(&[("SUITE_AI", "codex"), ("SUITE_IA", "gemini"), ("SUITE_FOR", "SM"), ("SUITE_POUR", "SV"), ("SUITE_REASON", "variable")],
        &["--raison", "ancienne", "--reason", "new", "categories"]);
    assert!(r.reussie, "{}", r.erreur);
    let l = b.appels().pop().unwrap();
    assert_eq!(json!([l["ia"], l["pour"], l["role"], l["raison"], l["commande"]]), json!(["codex", "SM", "inconnu", "new", "categories"]));
    // Une variable anglaise vide ne dit rien : l'ancienne parle encore.
    assert!(b.commande_reglee(&[("SUITE_AI", "  "), ("SUITE_IA", "gemini")], &["categories"]).reussie);
    assert_eq!(b.appels().pop().unwrap()["ia"], "gemini");
}

#[test]
fn for_dit_toujours_l_outil_servi_et_use_dit_l_usage() {
    let b = deux_videos();
    b.ecrire("references/une-balade/images/000m04s.jpg", "image");

    // « --for » n'a plus qu'un sens, où qu'il soit sur la ligne : l'outil pour lequel on travaille. L'usage se dit « --use ».
    let r = b.commande(&["describe", "une-balade/000m04s.jpg", "--subject", "A bridge", "--use", "parallaxe", "--ai", "codex", "--role", "assistant", "--for", "SM"]);
    assert!(r.reussie, "{}", r.erreur);
    let texte = b.json("references/une-balade/textes.json")["000m04s.jpg"].clone();
    assert_eq!((&texte["sujet"], &texte["pour"]), (&json!("A bridge"), &json!(["parallaxe"])), "les données gardent leurs noms");
    let l = b.appels().pop().unwrap();
    assert_eq!(json!([l["pour"], l["role"], l["commande"], l["categorie"], l["pris"]]), json!(["SM", "assistant", "describe", "propose", "1 proposal"]));

    assert_eq!(b.commande(&["search", "--use", "parallaxe", "--for", "SM", "--ai", "codex"]).sortie, "image\tune-balade/000m04s.jpg\tA bridge\n");
    assert_eq!(b.appels().pop().unwrap()["pour"], "SM");
    // L'ancien « --pour », après le nom d'une commande qui a un usage, dit encore l'usage ; avant le nom, l'outil servi.
    assert_eq!(b.commande(&["--pour", "SV", "--ia", "codex", "chercher", "--pour", "parallaxe"]).sortie, "image\tune-balade/000m04s.jpg\tA bridge\n");
    assert_eq!(b.appels().pop().unwrap()["pour"], "SV");
    assert_eq!(b.commande(&["search", "--use", "storyboard"]).sortie, "Rien trouvé.\n", "un autre usage ne trouve rien");
}

#[test]
fn le_schema_ne_montre_que_les_mots_anglais_et_l_ancien_nom_mene_a_la_meme_commande() {
    let b = deux_videos();
    let schema = en_json(b.commande(&["schema"]));
    let commandes = schema["commandes"].as_array().unwrap();

    let annoncees: Vec<(&str, &str, Vec<&str>)> = commandes.iter()
        .map(|c| (c["nom"].as_str().unwrap(), c["categorie"].as_str().unwrap(), c["entree"]["properties"].as_object().unwrap().keys().map(String::as_str).collect())).collect();
    let attendues: Vec<(&str, &str, Vec<&str>)> = COMMANDES.iter().map(|(_, anglais, categorie, options)| (*anglais, *categorie, options.to_vec())).collect();
    assert_eq!(annoncees, attendues);
    for c in commandes {
        // Ce qui est obligatoire se dit avec les mêmes mots que ce qui est attendu.
        let attendus = c["entree"]["properties"].as_object().unwrap();
        for requis in c["entree"]["required"].as_array().into_iter().flatten() {
            assert!(attendus.contains_key(requis.as_str().unwrap()), "{} : {requis} est obligatoire mais pas annoncé", c["nom"]);
        }
    }

    for (ancien, anglais, _, _) in COMMANDES {
        let une = en_json(b.commande(&["schema", anglais]));
        assert_eq!(une["commandes"][0]["nom"], anglais);
        assert_eq!(en_json(b.commande(&["schema", ancien])), une, "« {ancien} » mène à « {anglais} »");
    }
}

#[test]
fn les_options_anglaises_et_les_anciennes_font_la_meme_chose() {
    let b = deux_videos();
    let pilote = |args: &[&str]| b.commande(&[&["--ai", "codex", "--role", "pilot"], args].concat());

    let r = pilote(&["sort", "une-balade", "--in", "Voyages"]);
    assert!(r.reussie, "{}", r.erreur);
    let r = pilote(&["ranger", "un-port", "--dans", "Voyages"]);
    assert!(r.reussie, "{}", r.erreur);
    let liste = |args: &[&str]| -> Vec<String> { en_json(b.commande(&[args, &["--json"]].concat()))["references"].as_array().unwrap().iter().map(|f| f["nom"].as_str().unwrap().to_string()).collect() };
    assert_eq!(liste(&["list", "--in", "Voyages"]), ["un-port", "une-balade"]);
    assert_eq!(liste(&["liste", "--dans", "Voyages"]), ["un-port", "une-balade"]);
    assert_eq!(liste(&["list", "--unsorted"]), liste(&["liste", "--a-ranger"]));
    assert!(liste(&["list", "--unsorted"]).is_empty());
    // Au journal, le même verbe anglais pour les deux.
    let notes: Vec<Value> = b.appels().iter().map(|l| json!([l["role"], l["commande"], l["categorie"], l["pris"]])).collect();
    assert_eq!(notes, [json!(["pilot", "sort", "edit", "1 reference sorted"]), json!(["pilot", "sort", "edit", "1 reference sorted"])]);

    // Une option qui n'existe pas : celles qu'on montre sont les mots anglais.
    let r = b.commande(&["list", "--dedans", "Voyages"]);
    assert!(!r.reussie);
    assert_eq!(r.erreur, "Option inconnue pour « list » : --dedans\nOptions de « list » : --in, --unsorted.\n");
    // Une commande qui n'existe pas montre le mode d'emploi, comme « help » et l'ancien « aide ».
    let aide = b.commande(&["help"]).sortie;
    assert!(aide.contains("reference list"), "{aide}");
    assert_eq!(b.commande(&["aide"]).sortie, aide);
    assert_eq!(b.commande(&[]).sortie, aide);
}

#[test]
fn le_mcp_annonce_search_et_call_et_entend_encore_les_anciens_noms() {
    let b = deux_videos();
    assert!(b.commande(&["--role", "pilot", "--ai", "codex", "sort", "une-balade", "--in", "Voyages"]).reussie);
    let lignes = |messages: &[Value]| -> Vec<String> { messages.iter().map(Value::to_string).collect() };

    // La ligne que « Brancher un outil » donne : reference mcp --role images --for SI.
    let r = b.mcp_lance(&["--role", "images", "--for", "SI", "--reason", "Pick a style"], &[], &lignes(&[
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
        appel(2, "search", json!({})),
        appel(3, "search", json!({ "words": "show" })),
        appel(4, "chercher", json!({ "mots": "fiche" })),
        appel(5, "call", json!({ "calls": [{ "command": "list", "arguments": { "in": "Voyages" } }, { "command": "show", "arguments": { "name": "une-balade" } }] })),
        appel(6, "appeler", json!({ "appels": [{ "commande": "liste", "arguments": { "dans": "Voyages" } }, { "commande": "fiche", "arguments": { "nom": "une-balade" } }] })),
        // Dits ensemble, le nouveau mot gagne.
        appel(7, "call", json!({ "calls": [{ "command": "list", "commande": "categories", "arguments": { "in": "Voyages", "dans": "Ailleurs" } }] })),
        // Fermé à ce rôle : le refus nomme le verbe anglais.
        appel(8, "call", json!({ "calls": [{ "command": "sort", "arguments": { "names": ["un-port"], "in": "Voyages" } }] })),
        // Des mots : ils se cherchent dans le nom anglais et dans le résumé.
        appel(9, "search", json!({ "words": "clip" })),
        // Le nom anglais d'une commande : elle seule, même si d'autres résumés en parlent.
        appel(10, "search", json!({ "words": "list" })),
        // « calls » et l'ancien « appels » dits ensemble : c'est « calls » qui est lancé.
        appel(11, "call", json!({ "calls": [{ "command": "list" }], "appels": [{ "commande": "categories" }] })),
        // Un argument inconnu : ceux que la commande connaît sont redits en anglais.
        appel(12, "call", json!({ "calls": [{ "command": "list", "arguments": { "dan": "Voyages" } }] })),
    ]));

    // Deux outils, sous leur nom anglais, et ce qu'ils attendent en anglais.
    let outils = r[0]["result"]["tools"].as_array().unwrap();
    assert_eq!(outils.iter().map(|o| o["name"].as_str().unwrap()).collect::<Vec<_>>(), ["search", "call"]);
    assert_eq!(outils[0]["inputSchema"]["properties"].as_object().unwrap().keys().collect::<Vec<_>>(), ["words"]);
    assert_eq!(outils[1]["inputSchema"]["properties"].as_object().unwrap().keys().collect::<Vec<_>>(), ["calls"]);
    let un_appel = &outils[1]["inputSchema"]["properties"]["calls"]["items"];
    assert_eq!(un_appel["properties"].as_object().unwrap().keys().collect::<Vec<_>>(), ["command", "arguments"]);
    assert_eq!(un_appel["required"], json!(["command"]));
    assert_eq!(outils[1]["inputSchema"]["required"], json!(["calls"]));

    // La table : les commandes que le rôle ouvre, sous leur nom et leur catégorie en anglais. Les clés de la réponse ne bougent pas.
    let table = rendu(&r[1])["commandes"].as_array().unwrap();
    let lisent: Vec<&str> = COMMANDES.iter().filter(|c| c.2 == "read").map(|c| c.1).collect();
    assert_eq!(table.iter().map(|c| c["nom"].as_str().unwrap()).collect::<Vec<_>>(), lisent);
    assert!(table.iter().all(|c| c["categorie"] == "read" && c.as_object().unwrap().keys().collect::<Vec<_>>() == ["nom", "resume", "categorie"]));
    // Une commande par son nom, anglais ou ancien : la même, avec ce qu'elle attend en anglais.
    let une = rendu(&r[2]);
    assert_eq!(une["commandes"].as_array().unwrap().len(), 1);
    assert_eq!(une["commandes"][0]["nom"], "show");
    assert_eq!(une["commandes"][0]["entree"]["properties"].as_object().unwrap().keys().collect::<Vec<_>>(), ["name", "title", "why", "images"]);
    assert_eq!(rendu(&r[3]), une);

    // Les appels : la même réponse par les deux façons, et le verbe anglais redit dans la réponse.
    let faits = rendu(&r[4]);
    assert_eq!(faits["resultats"].as_array().unwrap().iter().map(|a| a["commande"].as_str().unwrap()).collect::<Vec<_>>(), ["list", "show"]);
    assert_eq!(faits["resultats"][0]["reponse"]["references"].as_array().unwrap().len(), 1);
    assert_eq!(faits["resultats"][1]["reponse"]["nom"], "une-balade");
    assert_eq!(rendu(&r[5]), faits);
    assert_eq!(rendu(&r[6])["resultats"][0]["commande"], "list");
    assert_eq!(rendu(&r[6])["resultats"][0]["reponse"]["references"].as_array().unwrap().len(), 1, "c'est « in » qui a été entendu");
    assert_eq!(r[7]["result"]["isError"], true);
    assert_eq!(rendu(&r[7])["erreur"]["commande"], "sort");
    assert_eq!(rendu(&r[7])["erreur"]["message"], "« sort » est fermé au rôle « images ».");
    let trouvees = |reponse: &Value| -> Vec<String> { rendu(reponse)["commandes"].as_array().unwrap().iter().map(|c| c["nom"].as_str().unwrap().to_string()).collect() };
    assert_eq!(trouvees(&r[8]), ["clips"]);
    assert_eq!(trouvees(&r[9]), ["list"]);
    assert_eq!(rendu(&r[10])["resultats"].as_array().unwrap().iter().map(|a| a["commande"].as_str().unwrap()).collect::<Vec<_>>(), ["list"]);
    assert_eq!(rendu(&r[11])["erreur"], json!({ "appel": 1, "commande": "list", "message": "Argument inconnu pour « list » : dan", "geste": "Arguments de « list » : in, unsorted." }));

    let notes: Vec<Value> = b.appels()[1..].iter().map(|l| json!([l["pour"], l["role"], l["raison"], l["commande"], l["categorie"], l["resultat"]])).collect();
    let note = |commande: &str, categorie: &str, resultat: &str| json!(["SI", "images", "Pick a style", commande, categorie, resultat]);
    assert_eq!(notes, [
        note("schema", "read", "ok"), note("schema", "read", "ok"), note("schema", "read", "ok"),
        note("list", "read", "ok"), note("show", "read", "ok"), note("list", "read", "ok"), note("show", "read", "ok"),
        note("list", "read", "ok"), note("sort", "edit", "refuse"), note("schema", "read", "ok"),
        note("schema", "read", "ok"), note("list", "read", "ok"), note("list", "read", "erreur"),
    ]);

    // Pour un pilote, le résumé de « capture » parle aussi de « show » : par son nom, « show » vient seule, sous ses deux mots.
    let pilote = b.mcp_role("pilot", &[appel(1, "search", json!({ "words": "show" })), appel(2, "search", json!({ "words": "fiche" })), appel(3, "search", json!({ "words": "show images" }))]);
    assert_eq!([trouvees(&pilote[0]), trouvees(&pilote[1])], [["show"], ["show"]]);
    assert_eq!(trouvees(&pilote[2]), ["show", "capture"], "deux mots : ce sont des mots cherchés, pas un nom");
}

#[test]
fn un_refus_dit_le_role_la_categorie_et_le_verbe_en_anglais() {
    let b = deux_videos();
    let avec = |role: &str, args: &[&str]| b.commande(&[&["--ai", "codex", "--role", role], args].concat());

    // Le même refus, que l'appelant ait dit l'ancien mot ou le nouveau.
    let ferme = "« sort » est fermé au rôle « read ».\nCe rôle ouvre : read. « sort » est dans « edit » : il faut le rôle pilot. La personne choisit le rôle en branchant l'outil.\n";
    assert_eq!(avec("read", &["sort", "une-balade", "--in", "Voyages"]).erreur, ferme);
    assert_eq!(avec("lecture", &["ranger", "une-balade", "--dans", "Voyages"]).erreur, ferme);
    for (ancien, anglais) in [("parallaxe", "parallax"), ("carte", "map"), ("animation", "animation"), ("images", "images")] {
        assert!(avec(anglais, &["list"]).reussie, "{anglais} lit");
        assert_eq!(avec(ancien, &["sort", "une-balade", "--in", "Voyages"]).erreur, ferme.replace("« read »", &format!("« {anglais} »")));
    }
    assert_eq!(avec("assistant", &["sort", "une-balade", "--in", "Voyages"]).erreur,
        "« sort » est fermé au rôle « assistant ».\nCe rôle ouvre : read, propose, deposit. « sort » est dans « edit » : il faut le rôle pilot. La personne choisit le rôle en branchant l'outil.\n");
    assert_eq!(avec("read", &["describe", "une-balade/000m04s.jpg", "--subject", "A bridge"]).erreur,
        "« describe » est fermé au rôle « read ».\nCe rôle ouvre : read. « describe » est dans « propose » : il faut le rôle assistant ou pilot. La personne choisit le rôle en branchant l'outil.\n");
    // Un argument qui réécrit ce qui est là, et le geste qui reste celui de la personne : nommés en anglais eux aussi.
    assert_eq!(avec("assistant", &["fiche", "une-balade", "--titre", "Autre"]).erreur,
        "« show --title » est fermé au rôle « assistant ».\nCe rôle ouvre : read, propose, deposit. « show --title » est dans « edit » : il faut le rôle pilot. La personne choisit le rôle en branchant l'outil.\n");
    assert_eq!(avec("pilot", &["describe", "une-balade/000m04s.jpg", "--reviewed"]).erreur,
        "« describe --reviewed » reste le geste de la personne : aucun rôle ne l'ouvre.\nElle le fait elle-même, dans la page ou par la commande.\n");
    assert_eq!(avec("pilote2", &["list"]).erreur, "Rôle inconnu : pilote2\nRôles : read, parallax, animation, map, images, assistant, pilot.\n");
    assert_eq!(b.json("references/une-balade/reference.json")["titre"], "Une balade", "un refus ne change rien");

    // Le pilote, sous les deux mots, peut tout.
    assert!(avec("pilot", &["sort", "une-balade", "--in", "Voyages"]).reussie);
    assert!(avec("pilote", &["show", "une-balade", "--title", "Une balade au port"]).reussie);

    let notes: Vec<Value> = b.appels().iter().map(|l| json!([l["role"], l["commande"], l["categorie"], l["resultat"], l["pris"]])).collect();
    assert_eq!(notes[..2], [json!(["read", "sort", "edit", "refuse", "nothing: closed to role read"]), json!(["read", "sort", "edit", "refuse", "nothing: closed to role read"])]);
    assert_eq!(notes[notes.len() - 3..], [
        json!(["pilote2", "list", "read", "refuse", "nothing: unknown role"]),
        json!(["pilot", "sort", "edit", "ok", "1 reference sorted"]),
        json!(["pilot", "show", "edit", "ok", "1 change"]),
    ]);
}

/// Une ligne du journal d'avant, avec ses mots français.
fn ancienne_ligne(n: u32, role: &str, commande: [&str; 3], pris: &str, nombre: u64) -> String {
    let [commande, categorie, resultat] = commande;
    json!({
        "id": format!("RS-{n:06}"), "quand": format!("2026-11-29T00:16:{:02}Z", 40 + n), "outil": "RS", "projet": null,
        "ia": "codex", "pour": "SI", "role": role, "raison": "Décrire les images", "commande": commande, "categorie": categorie, "resultat": resultat,
        "pris": pris, "nombre": nombre, "ms": 3, "t": 1000 + n,
    }).to_string()
}

#[test]
fn le_tableau_de_bord_et_roles_parlent_anglais_meme_sur_un_journal_d_avant() {
    let b = deux_videos();
    // Le journal n'est jamais réécrit : ses anciennes lignes gardent leurs mots, et se lisent comme les nouvelles.
    fs::create_dir_all(&b.journal).unwrap();
    fs::write(b.journal.join("appels.jsonl"), [
        ancienne_ligne(1, "pilote", ["liste", "lire", "ok"], "2 références", 2),
        ancienne_ligne(2, "pilote", ["importer", "deposer", "ok"], "4 images déposées", 4),
        ancienne_ligne(3, "pilote", ["decrire", "proposer", "ok"], "1 proposition", 1),
        ancienne_ligne(4, "pilote", ["ranger", "monter", "ok"], "2 références rangées", 2),
        ancienne_ligne(5, "pilote", ["aide", "lire", "ok"], "1 mode d'emploi", 1),
        ancienne_ligne(6, "lecture", ["ranger", "monter", "refuse"], "rien : fermé au rôle lecture", 0),
    ].join("\n") + "\n").unwrap();
    let avant = fs::read_to_string(b.journal.join("appels.jsonl")).unwrap();

    let t = en_json(b.commande(&["calls", "--json"]));
    assert_eq!(t, en_json(b.commande(&["appels", "--json"])));
    assert_eq!(fs::read_to_string(b.journal.join("appels.jsonl")).unwrap(), avant, "lire le journal ne le réécrit pas");
    // L'aide ne compte pas comme des éléments pris, sous son ancien nom non plus.
    assert_eq!(t["chiffres"], json!({ "appels": 6, "total": 6, "ia": 1, "outils": 1, "pris": 2, "deposes": 4, "propositions": 1, "refus": 1 }));
    assert_eq!(t["venus"][0]["role"], "read", "le rôle du dernier passage, en anglais");
    let fil: Vec<Value> = t["fil"].as_array().unwrap().iter().rev().map(|a| json!([a["commande"], a["categorie"], a["resultat"]])).collect();
    assert_eq!(fil, [
        json!(["list", "read", "ok"]), json!(["import", "deposit", "ok"]), json!(["describe", "propose", "ok"]),
        json!(["sort", "edit", "ok"]), json!(["help", "read", "ok"]), json!(["sort", "edit", "refuse"]),
    ]);
    assert_eq!(en_json(b.commande(&["calls", "--json", "--since", "1004"]))["chiffres"]["appels"], 3);
    assert_eq!(en_json(b.commande(&["appels", "--json", "--depuis", "1004"]))["chiffres"]["appels"], 3);

    // « roles » : de quoi brancher un outil, avec les mots qu'il devra taper.
    let r = en_json(b.commande(&["roles", "--json"]));
    let noms = |liste: &Value| -> Vec<String> { liste.as_array().unwrap().iter().map(|e| e["nom"].as_str().unwrap().to_string()).collect() };
    assert_eq!(noms(&r["roles"]), ["read", "parallax", "animation", "map", "images", "assistant", "pilot"]);
    assert_eq!(r["roles"][0]["ouvre"], json!(["read"]));
    assert_eq!(r["roles"][5]["ouvre"], json!(["read", "propose", "deposit"]));
    assert_eq!(r["roles"][6]["ouvre"], json!(["read", "propose", "deposit", "edit"]));
    assert_eq!(noms(&r["categories"]), ["read", "propose", "deposit", "edit"]);
    for categorie in r["categories"].as_array().unwrap() {
        let attendues: Vec<&str> = COMMANDES.iter().filter(|c| categorie["nom"] == c.2).map(|c| c.1).collect();
        assert_eq!(categorie["commandes"], json!(attendues));
    }
    assert_eq!(r["sans_role"], "assistant");
    let roles_des_outils: Vec<&str> = r["outils"].as_array().unwrap().iter().map(|o| o["role"].as_str().unwrap()).collect();
    assert_eq!(roles_des_outils, ["read", "read", "images", "images", "animation", "read", "read", "map", "assistant"]);
}

#[test]
fn la_page_entend_les_deux_mots_et_ne_laisse_toujours_entrer_aucun_chemin() {
    let b = deux_videos();
    b.ecrire_page("index.html", "<!doctype html>");
    assert!(b.commande(&["sort", "une-balade", "--in", "Voyages"]).reussie);
    let page = b.page();

    let anglais = page.appeler("list", json!({ "in": "Voyages" }));
    assert_eq!(anglais.statut, 200, "{}", anglais.texte());
    assert_eq!(anglais.json()["references"].as_array().unwrap().len(), 1);
    assert_eq!(page.appeler("liste", json!({ "dans": "Voyages" })).json(), anglais.json());
    // Aucun chemin de ce PC ne vient du navigateur, sous aucun des deux mots.
    for (commande, cle) in [("import", "paths"), ("importer", "chemins"), ("import", "chemins"), ("importer", "paths")] {
        let r = page.appeler(commande, json!({ cle: ["/etc/hostname"], "name": "essai" }));
        assert_eq!(r.statut, 400, "{commande} {cle}");
        assert!(r.texte().contains("aucun chemin de ce PC ne vient du navigateur"), "{}", r.texte());
    }
    assert!(!b.depot.join("references/essai").exists());
}

#[test]
fn l_aide_et_la_notice_ne_montrent_que_les_mots_anglais() {
    let b = deux_videos();
    let aide = b.commande(&["help"]).sortie;
    let notice = fs::read_to_string(b.suite.join("RS/notice.md")).unwrap();

    for (ancien, anglais, _, options) in COMMANDES {
        assert!(aide.contains(&format!("  reference {anglais}")), "l'aide ne dit pas « reference {anglais} »");
        assert!(notice.lines().any(|l| l.strip_prefix("  ").is_some_and(|l| l.split(' ').next() == Some(anglais))), "la notice ne dit pas « {anglais} »");
        if ancien != anglais {
            assert!(!aide.contains(&format!("reference {ancien} ")) && !aide.contains(&format!("reference {ancien}\n")), "l'aide montre encore « reference {ancien} »");
            assert!(!notice.lines().any(|l| l.strip_prefix("  ").is_some_and(|l| !l.starts_with(' ') && l.split(' ').next() == Some(ancien))), "la notice montre encore « {ancien} »");
        }
        // Ses options se disent en anglais. Le premier mot attendu se donne sans tiret, sauf pour les commandes qui ne prennent pas de nom.
        let sans_nom = ["list", "images", "calls"].contains(&anglais);
        for option in options.iter().skip(usize::from(!sans_nom)).map(|o| format!("--{}", o.replace('_', "-"))) {
            assert!(aide.contains(&option), "l'aide ne dit pas {option} (pour {anglais})");
        }
    }
    // Se présenter, les rôles et les catégories.
    for mot in ["--ai", "--for", "--role", "--reason", "SUITE_AI", "SUITE_FOR", "SUITE_ROLE", "SUITE_REASON", "read", "parallax", "map", "pilot"] {
        assert!(aide.contains(mot), "l'aide ne dit pas {mot}");
        assert!(notice.contains(mot) || mot.starts_with("SUITE_"), "la notice ne dit pas {mot}");
    }
    for ancien in ["--ia ", "--pour ", "--raison", "SUITE_IA", "SUITE_POUR", "SUITE_RAISON", "lecture,", "pilote", "--dans", "--a-ranger", "--titre", "--pourquoi", "--relu", "--textes", "--sujet"] {
        assert!(!aide.contains(ancien), "l'aide montre encore {ancien}");
        assert!(!notice.contains(ancien), "la notice montre encore {ancien}");
    }
    // Aucune option sous son ancien mot : « --nom » est un ancien mot, « --noms » en serait un autre, « --categories » n'en est pas un.
    for (ancien, _) in coeur::mots::OPTIONS.iter().chain(coeur::mots::PRESENTATION).filter(|(ancien, anglais)| ancien != anglais) {
        let option = format!("--{}", ancien.replace('_', "-"));
        for (ou, texte) in [("l'aide", &aide), ("la notice", &notice)] {
            let montree = texte.match_indices(&option).any(|(rang, _)| !texte[rang + option.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '-'));
            assert!(!montree, "{ou} montre encore {option}");
        }
    }
    // La boîte de questions de la suite : par le lanceur, jamais par un fichier à part.
    assert!(notice.contains("suite ask --from RS"), "{notice}");
    assert!(notice.contains("suite inbox --for RS"), "{notice}");
    // La table des films, tenue par le lanceur : on lui demande le film avant de créer une planche.
    assert!(notice.contains("suite film find \"<words of the title>\"") && notice.contains("suite film link <film code> <board code>"), "{notice}");
    // Les outils du MCP sous leur nom anglais.
    assert!(notice.contains("\"search\"") && notice.contains("\"call\"") && !notice.contains("chercher") && !notice.contains("appeler"));
}
