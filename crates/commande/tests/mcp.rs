//! C244 : le MCP, pour les applis sans terminal. Deux outils seulement, pensés pour le code mode :
//! « chercher » dit quelles commandes existent, « appeler » en lance une ou plusieurs d'un coup.
//! Il passe par le terminal (stdio) : aucune porte réseau.
//! C280 : les deux outils s'annoncent « search » et « call », et ce qu'ils montrent est en anglais. Ces essais les appellent
//! encore par leurs anciens noms, avec les anciens verbes et les anciens arguments : c'est la preuve que l'ancien mot passe.
//! C267 : tout se commande par le MCP comme par la commande ; c'est le rôle donné par la personne qui ouvre ou ferme.
//! Sans rôle dit, l'outil branché est un assistant : il lit, propose et dépose.
mod banc;
use banc::Banc;
use serde_json::{Value, json};

fn appel(id: u32, outil: &str, arguments: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": outil, "arguments": arguments } })
}

fn vingt() -> Banc {
    let b = Banc::nouveau();
    for n in 1..=20 {
        b.fiche(&format!("carte-{n:02}"), &format!(r#"{{ "url": "https://www.youtube.com/watch?v=c{n}", "plateforme": "youtube", "titre": "Carte {n}", "serie": "Cartes" }}"#));
    }
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=b", "plateforme": "youtube", "titre": "Une balade" }"#);
    b
}

#[test]
fn le_serveur_se_presente_et_annonce_deux_outils() {
    let b = Banc::nouveau();

    let r = b.mcp(&[
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "essai", "version": "1" } } }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }),
    ]);

    // Une annonce sans numéro ne reçoit pas de réponse : trois réponses pour quatre messages.
    assert_eq!(r.len(), 3);
    assert_eq!((&r[0]["jsonrpc"], &r[0]["id"]), (&json!("2.0"), &json!(1)));
    assert_eq!(r[0]["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(r[0]["result"]["serverInfo"]["name"], "reference");
    assert!(r[0]["result"]["capabilities"]["tools"].is_object());
    assert!(r[0]["result"]["instructions"].as_str().unwrap().contains("search"));
    assert_eq!(r[1], json!({ "jsonrpc": "2.0", "id": 2, "result": {} }));
    let outils = r[2]["result"]["tools"].as_array().unwrap();
    assert_eq!(outils.iter().map(|o| o["name"].as_str().unwrap()).collect::<Vec<_>>(), ["search", "call"]);
    for outil in outils {
        assert!(outil["description"].as_str().unwrap().len() > 20);
        assert_eq!(outil["inputSchema"]["type"], "object");
    }
    // Annoncer deux outils doit rester court : c'est ce que l'IA relit à chaque conversation.
    assert!(r[2]["result"].to_string().len() < 2500, "{} caractères", r[2]["result"].to_string().len());
}

#[test]
fn une_version_inconnue_recoit_celle_du_serveur() {
    let b = Banc::nouveau();

    let r = b.mcp(&[json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "1999-01-01" } })]);

    assert_eq!(r[0]["result"]["protocolVersion"], "2025-06-18");
}

#[test]
fn chercher_donne_la_table_des_commandes_que_le_role_ouvre_puis_le_detail_d_une() {
    let b = Banc::nouveau();
    let demandes = [appel(1, "chercher", json!({})), appel(2, "chercher", json!({ "mots": "ranger" })), appel(3, "chercher", json!({ "mots": "source pinterest" })), appel(4, "chercher", json!({ "mots": "sort" }))];
    let noms = |reponse: &Value| -> Vec<String> { reponse["result"]["structuredContent"]["commandes"].as_array().unwrap().iter().map(|c| c["nom"].as_str().unwrap().to_string()).collect() };

    let r = b.mcp_role("pilote", &demandes);

    let table = r[0]["result"]["structuredContent"]["commandes"].as_array().unwrap();
    assert_eq!(table.len(), 31, "le pilote voit toutes les commandes : tout se commande par le MCP");
    assert_eq!(table[1].as_object().unwrap().keys().collect::<Vec<_>>(), ["nom", "resume", "categorie"]); // la table reste courte : pas de schéma
    assert_eq!(table[1]["categorie"], "edit");
    // Le nom exact d'une commande : elle seule, avec ce qu'elle attend et ce qu'elle rend.
    let detail = r[1]["result"]["structuredContent"]["commandes"].as_array().unwrap();
    assert_eq!(detail.len(), 1);
    assert_eq!(detail[0]["nom"], "sort");
    assert_eq!(detail[0]["entree"]["required"], json!(["in"]));
    assert!(detail[0]["sortie"]["properties"]["nombre"].is_object());
    // Des mots : les commandes qui en parlent.
    assert_eq!(noms(&r[2]), ["images"]);
    // Le texte dit la même chose que la réponse typée.
    assert_eq!(serde_json::from_str::<Value>(r[1]["result"]["content"][0]["text"].as_str().unwrap()).unwrap(), r[1]["result"]["structuredContent"]);
    assert_eq!(r[1]["result"]["isError"], false);

    // Un rôle de lecture ne voit que ce qui se lit : on ne lui annonce que cela, et il ne perd pas un appel à essayer le reste.
    let r = b.mcp_role("lecture", &demandes);
    assert_eq!(noms(&r[0]), ["list", "categories", "images", "show", "groups", "search", "credits", "clips", "status", "calls", "roles"]);
    assert_eq!(noms(&r[1]), [] as [&str; 0], "« sort » n'est pas annoncée, sous son ancien mot non plus");
    assert_eq!(noms(&r[3]), ["list", "categories"], "il reste les commandes qui en parlent, dans leurs résumés en anglais");
    // Un assistant voit aussi ce qu'il peut proposer et déposer ; sans rôle dit, l'outil branché est un assistant.
    for r in [b.mcp_role("assistant", &demandes), b.mcp(&demandes)] {
        assert_eq!(noms(&r[0]).len(), 20);
        assert!(!noms(&r[0]).contains(&"sort".to_string()));
    }
}

#[test]
fn appeler_range_vingt_videos_et_relit_les_categories_en_un_seul_appel() {
    let b = vingt();

    let r = b.mcp_role("pilote", &[appel(1, "appeler", json!({ "appels": [
        { "commande": "ranger", "arguments": { "serie": "Cartes", "dans": "Maps" } },
        { "commande": "categories" },
    ] }))]);

    let reponse = &r[0]["result"];
    assert_eq!(reponse["isError"], false, "{reponse}");
    let resultats = reponse["structuredContent"]["resultats"].as_array().unwrap();
    assert_eq!(resultats[0], json!({ "commande": "sort", "reponse": { "nombre": 20, "ou": "Maps", "creations": ["Catégorie créée : Maps"] } }));
    assert_eq!(resultats[1]["reponse"]["categories"][0]["nombre"], 20);
    assert_eq!(resultats[1]["reponse"]["a_ranger"], 1);
    assert_eq!(b.json("references/carte-07/reference.json")["categorie"], "maps");
    assert_eq!(serde_json::from_str::<Value>(reponse["content"][0]["text"].as_str().unwrap()).unwrap(), reponse["structuredContent"]);
}

#[test]
fn appeler_s_arrete_a_la_premiere_panne_et_dit_laquelle() {
    let b = vingt();

    let r = b.mcp_role("pilote", &[appel(1, "appeler", json!({ "appels": [
        { "commande": "ranger", "arguments": { "noms": ["une-balade"], "dans": "Vidéo" } },
        { "commande": "ranger", "arguments": { "noms": ["inconnue"], "dans": "Vidéo" } },
        { "commande": "categorie", "arguments": { "chemin": "Jamais créée" } },
    ] }))]);

    let reponse = &r[0]["result"];
    assert_eq!(reponse["isError"], true);
    let dit = &reponse["structuredContent"];
    assert_eq!(dit["resultats"].as_array().unwrap().len(), 1);
    assert_eq!(dit["erreur"], json!({ "appel": 2, "commande": "sort", "message": "Référence inconnue : inconnue", "geste": "Les noms sont ceux de la commande « list »." }));
    assert_eq!(b.json("categories.json"), json!([{ "nom": "video", "titre": "Vidéo" }]));
}

#[test]
fn appeler_refuse_avant_de_rien_lancer_ce_qui_est_mal_ecrit() {
    let b = vingt();
    let appeler = |appels: Value| {
        let r = b.mcp_role("pilote", &[appel(1, "appeler", appels)]);
        assert_eq!(r[0]["result"]["isError"], true, "{}", r[0]);
        assert_eq!(r[0]["result"]["structuredContent"]["resultats"], json!([]));
        r[0]["result"]["structuredContent"]["erreur"].clone()
    };
    let ranger = json!({ "commande": "ranger", "arguments": { "noms": ["une-balade"], "dans": "Vidéo" } });

    assert_eq!(appeler(json!({ "appels": [ranger, { "commande": "liste", "arguments": { "dan": "Vidéo" } }] }))["message"], "Argument inconnu pour « list » : dan");
    assert_eq!(appeler(json!({ "appels": [ranger, { "commande": "ranger", "arguments": { "noms": "une-balade", "dans": "Vidéo" } }] }))["message"], "L'argument « names » de « sort » doit être une liste de textes.");
    assert_eq!(appeler(json!({ "appels": [ranger, { "commande": "effacer-tout" }] }))["message"], "Commande inconnue : effacer-tout");
    assert_eq!(appeler(json!({ "appels": [] }))["message"], "Il manque les appels.");
    assert_eq!(appeler(json!({ "appels": "ranger" }))["message"], "Il manque les appels.");
    assert_eq!(appeler(json!({ "appels": vec![ranger.clone(); 51] }))["message"], "Trop d'appels d'un coup : 51.");
    // Rien n'a été lancé : la référence n'est toujours pas rangée.
    assert_eq!(b.json("references/une-balade/reference.json").get("categorie"), None);
}

/// Un seul appel dans l'envoi.
fn un(commande: &str, arguments: Value) -> Value {
    appel(1, "appeler", json!({ "appels": [{ "commande": commande, "arguments": arguments }] }))
}

fn message(reponse: &Value) -> String {
    reponse["result"]["structuredContent"]["erreur"]["message"].as_str().unwrap_or("").to_string()
}

#[test]
fn le_role_lecture_ne_fait_que_lire_par_le_mcp() {
    let b = vingt();
    b.commande(&["categorie", "Brouillon"]);
    b.fiche("une-balade", r#"{ "plateforme": "youtube", "titre": "Une balade", "pourquoi": "Le rythme des plans." }"#);
    b.ecrire("references/une-balade/images/000m04s.jpg", "image");

    let r = b.mcp_role("lecture", &[
        un("fiche", json!({ "nom": "une-balade" })),
        un("fiche", json!({ "nom": "une-balade", "pourquoi": "" })),
        un("fiche", json!({ "nom": "une-balade", "titre": "Autre" })),
        un("fiche", json!({ "nom": "une-balade", "images": [] })),
        un("ranger", json!({ "noms": ["une-balade"], "dans": "Vidéo" })),
        un("categorie", json!({ "chemin": "Brouillon", "retirer": true })),
        un("decrire", json!({ "image": "une-balade/000m04s.jpg", "sujet": "Un pont" })),
        un("ajouter", json!({ "lien": "https://www.youtube.com/watch?v=abc" })),
        un("commons", json!({ "planche": "port", "element": "Le phare" })),
        un("lier", json!({ "nom": "une-balade", "tableau": "https://www.pinterest.com/ana-lune/affiches/" })),
    ]);

    assert_eq!(r[0]["result"]["structuredContent"]["resultats"][0]["reponse"]["pourquoi"], "Le rythme des plans.");
    // Ce qu'il aime dans un style, ce sont ses mots : un outil branché pour lire les lit, il ne les efface ni ne les remplace.
    assert_eq!(r[1]["result"]["isError"], true);
    assert_eq!(r[1]["result"]["structuredContent"]["erreur"], json!({
        "appel": 1, "commande": "show",
        "message": "« show --why » est fermé au rôle « read ».",
        "geste": "Ce rôle ouvre : read. « show --why » est dans « edit » : il faut le rôle pilot. La personne choisit le rôle en branchant l'outil.",
    }));
    for (reponse, quoi) in [(&r[2], "show --title"), (&r[3], "show --images"), (&r[4], "sort"), (&r[5], "category --remove"), (&r[6], "describe"), (&r[7], "add"), (&r[8], "commons"), (&r[9], "link")] {
        assert_eq!(message(reponse), format!("« {quoi} » est fermé au rôle « read »."));
    }
    assert_eq!(r[6]["result"]["structuredContent"]["erreur"]["geste"], "Ce rôle ouvre : read. « describe » est dans « propose » : il faut le rôle assistant ou pilot. La personne choisit le rôle en branchant l'outil.");
    // Rien n'a bougé.
    assert_eq!(b.json("references/une-balade/reference.json"), json!({ "plateforme": "youtube", "titre": "Une balade", "pourquoi": "Le rythme des plans." }));
    assert_eq!(b.json("categories.json"), json!([{ "nom": "brouillon", "titre": "Brouillon" }]));
    assert!(b.depot.join("references/une-balade/images/000m04s.jpg").is_file());
    assert!(!b.depot.join("references/une-balade/textes.json").exists());
    assert!(!b.depot.join("references/une-balade/pinterest.json").exists());
}

#[test]
fn sans_role_dit_l_outil_branche_est_un_assistant() {
    let b = vingt();
    b.ecrire("references/une-balade/images/000m04s.jpg", "image");

    let r = b.mcp(&[
        un("decrire", json!({ "image": "une-balade/000m04s.jpg", "sujet": "Un pont" })),
        un("ranger", json!({ "noms": ["une-balade"], "dans": "Vidéo" })),
    ]);

    assert_eq!(r[0]["result"]["isError"], false, "il propose : {}", r[0]);
    assert_eq!(b.json("references/une-balade/textes.json")["000m04s.jpg"]["sujet"], "Un pont");
    assert_eq!(r[1]["result"]["structuredContent"]["erreur"], json!({
        "appel": 1, "commande": "sort",
        "message": "« sort » est fermé au rôle « assistant », celui d'un appelant qui ne dit pas son rôle.",
        "geste": "Ce rôle ouvre : read, propose, deposit. « sort » est dans « edit » : il faut le rôle pilot. La personne choisit le rôle en branchant l'outil.",
    }));
    assert_eq!(b.json("references/une-balade/reference.json").get("categorie"), None, "il ne range pas");
}

#[test]
fn un_assistant_propose_par_le_mcp_sans_rien_effacer_ni_toucher_a_ce_qui_est_relu() {
    let b = Banc::nouveau();
    b.fiche("essai", r#"{ "plateforme": "images", "titre": "Essai" }"#);
    b.ecrire("references/essai/images/digue.jpg", "image");
    b.ecrire("references/essai/images/canal.jpg", "image");
    b.ecrire("references/essai/textes.json", r#"{ "canal.jpg": { "sujet": "Un canal", "relu": true } }"#);

    let r = b.mcp_role("assistant", &[
        un("decrire", json!({ "image": "essai/digue.jpg", "sujet": "Un cycliste" })),
        un("decrire", json!({ "image": "essai/digue.jpg", "relu": true })),
        un("decrire", json!({ "image": "essai/canal.jpg", "sujet": "Autre chose" })),
        un("grouper", json!({ "titre": "Brume", "images": ["essai/digue.jpg"], "categorie": "style" })),
        un("grouper", json!({ "titre": "Brume", "texte": "Des mots à lui" })),
        un("grouper", json!({ "titre": "Brume", "images": [], "remplacer": true })),
        un("retirer", json!({ "image": "essai/digue.jpg" })),
        appel(8, "chercher", json!({ "mots": "retirer" })),
        un("chercher", json!({ "mots": ["cycliste"] })),
        un("planche", json!({ "titre": "Port de Brume", "elements": ["Le phare=phare des Sablons", "Les barques"] })),
        un("planche", json!({ "titre": "Port de Brume", "retirer": "Les barques" })),
        un("credits", json!({ "planche": "port-de-brume" })),
    ]);
    let ferme = |quoi: &str| format!("« {quoi} » est fermé au rôle « assistant ».");

    // Une IA écrit un texte, qui reste « pas relu » ; elle ne peut ni le dire relu ni changer un texte qu'il a relu.
    assert_eq!(r[0]["result"]["structuredContent"]["resultats"][0]["reponse"]["relu"], false, "{}", r[0]);
    assert_eq!(message(&r[1]), "« describe --reviewed » reste le geste de la personne : aucun rôle ne l'ouvre.");
    assert_eq!(message(&r[2]), "Le texte de essai/canal.jpg est relu : il ne se change pas par mégarde.");
    assert_eq!(b.json("references/essai/textes.json")["canal.jpg"]["sujet"], "Un canal");
    // Elle range des images dans un groupe ; réécrire les mots du groupe, sortir des images d'un groupe et retirer changent ce qui est là.
    assert_eq!(r[3]["result"]["isError"], false, "{}", r[3]);
    assert_eq!(message(&r[4]), ferme("group --text"));
    assert_eq!(message(&r[5]), ferme("group --replace"));
    assert_eq!(message(&r[6]), ferme("remove"));
    assert_eq!(r[7]["result"]["structuredContent"]["commandes"], json!([]));
    assert_eq!(b.json("groupes/brume.json"), json!({ "titre": "Brume", "categorie": "style", "pour": [], "texte": "", "images": ["essai/digue.jpg"] }));
    assert!(b.depot.join("references/essai/images/digue.jpg").is_file());
    // Elle cherche dans la bibliothèque.
    assert_eq!(r[8]["result"]["structuredContent"]["resultats"][0]["reponse"]["images"][0]["id"], "essai/digue.jpg", "{}", r[8]);
    // Elle prépare une planche et ses éléments ; retirer un élément change ce qui est là.
    assert_eq!(r[9]["result"]["isError"], false, "{}", r[9]);
    assert_eq!(message(&r[10]), ferme("board --remove"));
    assert_eq!(b.json("references/port-de-brume/reference.json")["elements"], json!([
        { "nom": "Le phare", "mots": "phare des Sablons", "images": [] }, { "nom": "Les barques", "mots": "Les barques", "images": [] },
    ]));
    assert_eq!(r[11]["result"]["structuredContent"]["resultats"][0]["reponse"], json!({ "photos": 0, "texte": "" }), "{}", r[11]);
}

#[test]
fn un_pilote_fait_tout_par_le_mcp_sauf_dire_qu_un_texte_est_relu() {
    let b = Banc::nouveau();
    b.fiche("essai", r#"{ "plateforme": "images", "titre": "Essai" }"#);
    b.ecrire("references/essai/images/digue.jpg", "image");
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=b", "plateforme": "youtube", "titre": "Une balade" }"#);

    let r = b.mcp_role("pilote", &[
        un("fiche", json!({ "nom": "essai", "pourquoi": "Les couleurs" })),
        un("grouper", json!({ "titre": "Brume", "images": ["essai/digue.jpg"], "texte": "La brume du matin" })),
        un("decrire", json!({ "image": "essai/digue.jpg", "sujet": "Un cycliste" })),
        un("decrire", json!({ "image": "essai/digue.jpg", "relu": true })),
        un("decouper", json!({ "nom": "une-balade" })),
        un("retirer", json!({ "image": "essai/digue.jpg" })),
    ]);

    assert_eq!(r[0]["result"]["isError"], false, "{}", r[0]);
    assert_eq!(b.json("references/essai/reference.json")["pourquoi"], "Les couleurs");
    assert_eq!(r[1]["result"]["isError"], false, "{}", r[1]);
    assert_eq!(b.json("groupes/brume.json")["texte"], "La brume du matin");
    // Dire qu'un texte est relu reste sa marque à lui, quel que soit le rôle.
    assert_eq!(message(&r[3]), "« describe --reviewed » reste le geste de la personne : aucun rôle ne l'ouvre.");
    assert_eq!(r[2]["result"]["structuredContent"]["resultats"][0]["reponse"]["relu"], false, "{}", r[2]);
    // Une commande qui lance un programme sur le PC est lancée : ici elle dit ce qui manque, elle n'est pas refusée.
    assert_eq!(message(&r[4]), "La vidéo de une-balade n'est pas sur ce PC.");
    // Retirer passe aussi : l'image quitte la référence et le groupe.
    assert_eq!(r[5]["result"]["isError"], false, "{}", r[5]);
    assert!(!b.depot.join("references/essai/images/digue.jpg").exists());
    assert_eq!(b.json("groupes/brume.json")["images"], json!([]));
}

#[test]
fn un_role_de_lecture_lit_les_extraits_animes_sans_en_decouper_en_regler_ni_en_retirer() {
    let b = Banc::nouveau();
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=b", "plateforme": "youtube", "titre": "Une balade" }"#);
    let dossier = b.videos.join("une-balade/extraits/le-meunier");
    std::fs::create_dir_all(&dossier).unwrap();
    let fiche = r#"{ "element": "Le meunier", "genre": "boucle", "debut": 0, "fin": 2.6, "cadre": null, "images_par_seconde": 12, "poses": [{ "fichier": "01.png", "tenue": 4, "gardee": true }, { "fichier": "02.png", "tenue": 4, "gardee": true }], "suite": [1, 2], "cadence": 3, "sens": "rond", "ordre": [1, 2], "note": "", "cree_le": "2026-11-29" }"#;
    std::fs::write(dossier.join("extrait.json"), fiche).unwrap();

    let r = b.mcp_role("lecture", &[
        un("extraits", json!({ "nom": "une-balade" })),
        un("extraits", json!({ "nom": "une-balade", "retirer": "le-meunier" })),
        un("regler", json!({ "nom": "une-balade", "extrait": "le-meunier", "cadence": 6 })),
        un("extraire", json!({ "nom": "une-balade", "element": "Le meunier", "debut": 0, "fin": 1 })),
        appel(5, "chercher", json!({ "mots": "animated clips" })),
    ]);
    let ferme = |quoi: &str| format!("« {quoi} » est fermé au rôle « read ».");

    // Elle lit les extraits, avec les demandes prêtes pour les autres outils.
    let lu = &r[0]["result"]["structuredContent"]["resultats"][0]["reponse"]["extraits"][0];
    assert_eq!((&lu["nom"], &lu["detail"]), (&json!("le-meunier"), &json!("2 poses · 3 dessins par seconde · 2,6 s")), "{}", r[0]);
    assert!(lu["demandes"]["motion"].as_str().unwrap().starts_with("Pose mes 2 dessins de « Le meunier »"), "{lu}");
    // Retirer un extrait, le régler (ses poses gardées, sa cadence) et en découper un (ffmpeg) changent ce qui est là.
    assert_eq!(message(&r[1]), ferme("clips --remove"));
    assert_eq!(message(&r[2]), ferme("tune"));
    assert_eq!(message(&r[3]), ferme("extract"));
    let trouvees: Vec<&str> = r[4]["result"]["structuredContent"]["commandes"].as_array().unwrap().iter().map(|c| c["nom"].as_str().unwrap()).collect();
    assert_eq!(trouvees, ["clips"]);
    assert_eq!(std::fs::read_to_string(dossier.join("extrait.json")).unwrap(), fiche);
}

#[test]
fn ce_qui_n_est_pas_compris_recoit_une_erreur_json_rpc() {
    let b = Banc::nouveau();

    let r = b.mcp_brut(&[
        "ceci n'est pas du json".into(),
        json!({ "jsonrpc": "2.0", "id": 7, "method": "ressources/inventer" }).to_string(),
        appel(8, "detruire", json!({})).to_string(),
        json!({ "jsonrpc": "2.0", "method": "notifications/inconnue" }).to_string(),
        String::new(),
    ]);

    assert_eq!(r.len(), 3);
    assert_eq!((&r[0]["id"], &r[0]["error"]["code"]), (&Value::Null, &json!(-32700)));
    assert_eq!((&r[1]["id"], &r[1]["error"]["code"]), (&json!(7), &json!(-32601)));
    assert_eq!((&r[2]["id"], &r[2]["error"]["code"]), (&json!(8), &json!(-32602)));
    assert_eq!(r[2]["error"]["message"], "Outil inconnu : detruire");
}
