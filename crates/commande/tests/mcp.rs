//! C244 : le MCP, pour les applis sans terminal. Deux outils seulement, pensés pour le code mode :
//! « chercher » dit quelles commandes existent, « appeler » en lance une ou plusieurs d'un coup.
//! Il passe par le terminal (stdio) : aucune porte réseau. Il ne supprime rien.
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
    assert!(r[0]["result"]["instructions"].as_str().unwrap().contains("chercher"));
    assert_eq!(r[1], json!({ "jsonrpc": "2.0", "id": 2, "result": {} }));
    let outils = r[2]["result"]["tools"].as_array().unwrap();
    assert_eq!(outils.iter().map(|o| o["name"].as_str().unwrap()).collect::<Vec<_>>(), ["chercher", "appeler"]);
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
fn chercher_donne_la_table_des_commandes_puis_le_detail_d_une() {
    let b = Banc::nouveau();

    let r = b.mcp(&[appel(1, "chercher", json!({})), appel(2, "chercher", json!({ "mots": "ranger" })), appel(3, "chercher", json!({ "mots": "provenance pinterest" }))]);

    let table = r[0]["result"]["structuredContent"]["commandes"].as_array().unwrap();
    assert_eq!(table.len(), 14);
    assert_eq!(table[1].as_object().unwrap().keys().collect::<Vec<_>>(), ["nom", "resume"]); // la table reste courte : pas de schéma
    // Le nom exact d'une commande : elle seule, avec ce qu'elle attend et ce qu'elle rend.
    let detail = r[1]["result"]["structuredContent"]["commandes"].as_array().unwrap();
    assert_eq!(detail.len(), 1);
    assert_eq!(detail[0]["nom"], "ranger");
    assert_eq!(detail[0]["entree"]["required"], json!(["dans"]));
    assert!(detail[0]["sortie"]["properties"]["nombre"].is_object());
    // Des mots : les commandes qui en parlent.
    let trouvees: Vec<&str> = r[2]["result"]["structuredContent"]["commandes"].as_array().unwrap().iter().map(|c| c["nom"].as_str().unwrap()).collect();
    assert_eq!(trouvees, ["images"]);
    // Le texte dit la même chose que la réponse typée.
    assert_eq!(serde_json::from_str::<Value>(r[1]["result"]["content"][0]["text"].as_str().unwrap()).unwrap(), r[1]["result"]["structuredContent"]);
    assert_eq!(r[1]["result"]["isError"], false);
}

#[test]
fn appeler_range_vingt_videos_et_relit_les_categories_en_un_seul_appel() {
    let b = vingt();

    let r = b.mcp(&[appel(1, "appeler", json!({ "appels": [
        { "commande": "ranger", "arguments": { "serie": "Cartes", "dans": "Maps" } },
        { "commande": "categories" },
    ] }))]);

    let reponse = &r[0]["result"];
    assert_eq!(reponse["isError"], false, "{reponse}");
    let resultats = reponse["structuredContent"]["resultats"].as_array().unwrap();
    assert_eq!(resultats[0], json!({ "commande": "ranger", "reponse": { "nombre": 20, "ou": "Maps", "creations": ["Catégorie créée : Maps"] } }));
    assert_eq!(resultats[1]["reponse"]["categories"][0]["nombre"], 20);
    assert_eq!(resultats[1]["reponse"]["a_ranger"], 1);
    assert_eq!(b.json("references/carte-07/reference.json")["categorie"], "maps");
    assert_eq!(serde_json::from_str::<Value>(reponse["content"][0]["text"].as_str().unwrap()).unwrap(), reponse["structuredContent"]);
}

#[test]
fn appeler_s_arrete_a_la_premiere_panne_et_dit_laquelle() {
    let b = vingt();

    let r = b.mcp(&[appel(1, "appeler", json!({ "appels": [
        { "commande": "ranger", "arguments": { "noms": ["une-balade"], "dans": "Vidéo" } },
        { "commande": "ranger", "arguments": { "noms": ["inconnue"], "dans": "Vidéo" } },
        { "commande": "categorie", "arguments": { "chemin": "Jamais créée" } },
    ] }))]);

    let reponse = &r[0]["result"];
    assert_eq!(reponse["isError"], true);
    let dit = &reponse["structuredContent"];
    assert_eq!(dit["resultats"].as_array().unwrap().len(), 1);
    assert_eq!(dit["erreur"], json!({ "appel": 2, "commande": "ranger", "message": "Référence inconnue : inconnue", "geste": "Les noms sont ceux de la commande « liste »." }));
    assert_eq!(b.json("categories.json"), json!([{ "nom": "video", "titre": "Vidéo" }]));
}

#[test]
fn appeler_refuse_avant_de_rien_lancer_ce_qui_est_mal_ecrit() {
    let b = vingt();
    let appeler = |appels: Value| {
        let r = b.mcp(&[appel(1, "appeler", appels)]);
        assert_eq!(r[0]["result"]["isError"], true, "{}", r[0]);
        assert_eq!(r[0]["result"]["structuredContent"]["resultats"], json!([]));
        r[0]["result"]["structuredContent"]["erreur"].clone()
    };
    let ranger = json!({ "commande": "ranger", "arguments": { "noms": ["une-balade"], "dans": "Vidéo" } });

    assert_eq!(appeler(json!({ "appels": [ranger, { "commande": "liste", "arguments": { "dan": "Vidéo" } }] }))["message"], "Argument inconnu pour « liste » : dan");
    assert_eq!(appeler(json!({ "appels": [ranger, { "commande": "ranger", "arguments": { "noms": "une-balade", "dans": "Vidéo" } }] }))["message"], "L'argument « noms » de « ranger » doit être une liste de textes.");
    assert_eq!(appeler(json!({ "appels": [ranger, { "commande": "effacer-tout" }] }))["message"], "Commande inconnue : effacer-tout");
    assert_eq!(appeler(json!({ "appels": [] }))["message"], "Il manque les appels.");
    assert_eq!(appeler(json!({ "appels": "ranger" }))["message"], "Il manque les appels.");
    assert_eq!(appeler(json!({ "appels": vec![ranger.clone(); 51] }))["message"], "Trop d'appels d'un coup : 51.");
    // Rien n'a été lancé : la référence n'est toujours pas rangée.
    assert_eq!(b.json("references/une-balade/reference.json").get("categorie"), None);
}

#[test]
fn le_mcp_ne_supprime_rien() {
    let b = vingt();
    b.commande(&["categorie", "Brouillon"]);

    let r = b.mcp(&[appel(1, "appeler", json!({ "appels": [{ "commande": "categorie", "arguments": { "chemin": "Brouillon", "retirer": true } }] }))]);

    assert_eq!(r[0]["result"]["isError"], true);
    assert_eq!(r[0]["result"]["structuredContent"]["erreur"], json!({
        "appel": 1, "commande": "categorie",
        "message": "« retirer » reste un geste de la personne : il ne passe pas par le MCP.",
        "geste": "Elle le fait elle-même, par la commande ou dans la page.",
    }));
    assert_eq!(b.json("categories.json"), json!([{ "nom": "brouillon", "titre": "Brouillon" }]));
}

#[test]
fn le_mcp_lit_une_fiche_sans_reecrire_ses_mots() {
    let b = vingt();
    b.fiche("une-balade", r#"{ "plateforme": "youtube", "titre": "Une balade", "pourquoi": "Le rythme des plans." }"#);
    let fiche = |arguments: Value| appel(1, "appeler", json!({ "appels": [{ "commande": "fiche", "arguments": arguments }] }));

    let r = b.mcp(&[fiche(json!({ "nom": "une-balade" })), fiche(json!({ "nom": "une-balade", "pourquoi": "" })), fiche(json!({ "nom": "une-balade", "titre": "Autre" }))]);

    assert_eq!(r[0]["result"]["structuredContent"]["resultats"][0]["reponse"]["pourquoi"], "Le rythme des plans.");
    // Ce qu'il aime dans un style, ce sont ses mots : une IA branchée par le MCP les lit, elle ne les efface ni ne les remplace.
    assert_eq!(r[1]["result"]["isError"], true);
    assert_eq!(r[1]["result"]["structuredContent"]["erreur"]["message"], "« pourquoi » reste un geste de la personne : il ne passe pas par le MCP.");
    assert_eq!(b.json("references/une-balade/reference.json")["pourquoi"], "Le rythme des plans.");
    // Renommer déplace ses dossiers : c'est aussi son geste à lui.
    assert_eq!(r[2]["result"]["structuredContent"]["erreur"]["message"], "« titre » reste un geste de la personne : il ne passe pas par le MCP.");
    assert_eq!(b.json("references/une-balade/reference.json")["titre"], "Une balade");
    // Choisir ses images en écarte d'autres du dépôt : le MCP ne supprime rien.
    b.ecrire("references/une-balade/images/000m04s.jpg", "image");
    let r = b.mcp(&[fiche(json!({ "nom": "une-balade", "images": [] }))]);
    assert_eq!(r[0]["result"]["structuredContent"]["erreur"]["message"], "« images » reste un geste de la personne : il ne passe pas par le MCP.");
    assert!(b.depot.join("references/une-balade/images/000m04s.jpg").is_file());
}

#[test]
fn le_mcp_ne_lance_aucun_programme_sur_le_pc() {
    let b = vingt();
    let appeler = |commande: &str, arguments: Value| appel(1, "appeler", json!({ "appels": [{ "commande": commande, "arguments": arguments }] }));

    let r = b.mcp(&[
        appel(1, "chercher", json!({})), appel(2, "chercher", json!({ "mots": "decouper" })), appel(3, "chercher", json!({ "mots": "ffmpeg" })),
        appeler("decouper", json!({ "nom": "une-balade" })), appeler("capturer", json!({ "nom": "une-balade", "seconde": 2 })),
        appeler("transcrire", json!({ "nom": "une-balade" })), appel(6, "chercher", json!({ "mots": "whisper" })),
        appeler("ajouter", json!({ "lien": "https://www.youtube.com/watch?v=abc" })), appel(8, "chercher", json!({ "mots": "yt-dlp" })),
        appeler("importer", json!({ "nom": "Essai" })), appel(10, "chercher", json!({ "mots": "importer" })),
        appeler("lot", json!({ "lien": "https://www.youtube.com/@carto" })), appel(12, "chercher", json!({ "mots": "chaîne" })),
        appeler("lier", json!({ "nom": "une-balade", "tableau": "https://www.pinterest.com/ana-lune/affiches/" })), appeler("synchroniser", json!({})),
        appel(15, "chercher", json!({ "mots": "gallery-dl" })),
    ]);

    // Découper ou capturer lance ffmpeg sur son PC et remplace ses images gardées : ces commandes ne sont ni annoncées ni lancées par le MCP.
    let table: Vec<&str> = r[0]["result"]["structuredContent"]["commandes"].as_array().unwrap().iter().map(|c| c["nom"].as_str().unwrap()).collect();
    assert_eq!(table, ["liste", "ranger", "categories", "categorie", "images", "provenance", "fiche", "decrire", "grouper", "groupes", "chercher", "planche", "credits", "extraits"]);
    assert_eq!(r[1]["result"]["structuredContent"]["commandes"], json!([]));
    assert_eq!(r[2]["result"]["structuredContent"]["commandes"], json!([]));
    assert_eq!(r[6]["result"]["structuredContent"]["commandes"], json!([]));
    // Télécharger une vidéo se décide lien par lien : c'est lui qui le fait.
    assert_eq!(r[8]["result"]["structuredContent"]["commandes"], json!([]));
    // Faire entrer des fichiers de son PC dans la bibliothèque aussi.
    assert_eq!(r[10]["result"]["structuredContent"]["commandes"], json!([]));
    // Les vidéos d'une chaîne : un passage à la fois, et c'est lui qui le lance.
    assert_eq!(r[12]["result"]["structuredContent"]["commandes"], json!([]));
    // Lier un tableau Pinterest remplace celui qu'il avait choisi ; y prendre des épingles lance gallery-dl et télécharge.
    assert_eq!(r[15]["result"]["structuredContent"]["commandes"], json!([]));
    for (reponse, commande) in [(&r[3], "decouper"), (&r[4], "capturer"), (&r[5], "transcrire"), (&r[7], "ajouter"), (&r[9], "importer"), (&r[11], "lot"), (&r[13], "lier"), (&r[14], "synchroniser")] {
        assert_eq!(reponse["result"]["isError"], true);
        assert_eq!(reponse["result"]["structuredContent"]["erreur"]["message"], format!("« {commande} » reste un geste de la personne : il ne passe pas par le MCP."));
    }
    assert!(!b.depot.join("references/une-balade/pinterest.json").exists());
}

#[test]
fn par_le_mcp_une_ia_ecrit_le_texte_d_une_image_et_range_dans_un_groupe_sans_rien_effacer_ni_toucher_a_ce_qui_est_relu() {
    let b = Banc::nouveau();
    b.fiche("essai", r#"{ "plateforme": "images", "titre": "Essai" }"#);
    b.ecrire("references/essai/images/digue.jpg", "image");
    b.ecrire("references/essai/images/canal.jpg", "image");
    b.ecrire("references/essai/textes.json", r#"{ "canal.jpg": { "sujet": "Un canal", "relu": true } }"#);
    let appeler = |commande: &str, arguments: Value| appel(1, "appeler", json!({ "appels": [{ "commande": commande, "arguments": arguments }] }));

    let r = b.mcp(&[
        appeler("decrire", json!({ "image": "essai/digue.jpg", "sujet": "Un cycliste" })),
        appeler("decrire", json!({ "image": "essai/digue.jpg", "relu": true })),
        appeler("decrire", json!({ "image": "essai/canal.jpg", "sujet": "Autre chose" })),
        appeler("grouper", json!({ "titre": "Brume", "images": ["essai/digue.jpg"], "categorie": "style" })),
        appeler("grouper", json!({ "titre": "Brume", "texte": "Des mots à lui" })),
        appeler("grouper", json!({ "titre": "Brume", "images": [], "remplacer": true })),
        appeler("retirer", json!({ "image": "essai/digue.jpg" })),
        appel(8, "chercher", json!({ "mots": "retirer" })),
        appeler("chercher", json!({ "mots": ["cycliste"] })),
    ]);
    let erreur = |i: usize| r[i]["result"]["structuredContent"]["erreur"]["message"].as_str().unwrap_or("").to_string();
    let reserve = |quoi: &str| format!("« {quoi} » reste un geste de la personne : il ne passe pas par le MCP.");

    // Une IA écrit un texte, qui reste « pas relu » ; elle ne peut ni le dire relu ni changer un texte qu'il a relu.
    assert_eq!(r[0]["result"]["structuredContent"]["resultats"][0]["reponse"]["relu"], false, "{}", r[0]);
    assert_eq!(erreur(1), reserve("relu"));
    assert_eq!(erreur(2), "Le texte de essai/canal.jpg est relu : il ne se change pas par mégarde.");
    assert_eq!(b.json("references/essai/textes.json")["canal.jpg"]["sujet"], "Un canal");
    // Elle range des images dans un groupe ; les mots du groupe, sortir des images d'un groupe et retirer restent ses gestes à lui.
    assert_eq!(r[3]["result"]["isError"], false, "{}", r[3]);
    assert_eq!(erreur(4), reserve("texte"));
    assert_eq!(erreur(5), reserve("remplacer"));
    assert_eq!(erreur(6), reserve("retirer"));
    assert_eq!(r[7]["result"]["structuredContent"]["commandes"], json!([]));
    assert_eq!(b.json("groupes/brume.json"), json!({ "titre": "Brume", "categorie": "style", "pour": [], "texte": "", "images": ["essai/digue.jpg"] }));
    assert!(b.depot.join("references/essai/images/digue.jpg").is_file());
    // Elle cherche dans la bibliothèque.
    assert_eq!(r[8]["result"]["structuredContent"]["resultats"][0]["reponse"]["images"][0]["id"], "essai/digue.jpg", "{}", r[8]);
}

#[test]
fn par_le_mcp_une_ia_prepare_une_planche_sans_retirer_d_element_et_sans_jamais_appeler_internet() {
    let b = Banc::nouveau();
    let appeler = |commande: &str, arguments: Value| appel(1, "appeler", json!({ "appels": [{ "commande": commande, "arguments": arguments }] }));

    let r = b.mcp(&[
        appeler("planche", json!({ "titre": "Port de Brume", "elements": ["Le phare=phare des Sablons", "Les barques"] })),
        appeler("planche", json!({ "titre": "Port de Brume", "retirer": "Les barques" })),
        appeler("commons", json!({ "planche": "port-de-brume", "element": "Le phare" })),
        appeler("prendre", json!({ "planche": "port-de-brume", "element": "Le phare", "photos": ["11"] })),
        appeler("credits", json!({ "planche": "port-de-brume" })),
        appel(6, "chercher", json!({ "mots": "prendre" })), appel(7, "chercher", json!({ "mots": "commons" })),
    ]);
    let erreur = |i: usize| r[i]["result"]["structuredContent"]["erreur"]["message"].as_str().unwrap_or("").to_string();
    let reserve = |quoi: &str| format!("« {quoi} » reste un geste de la personne : il ne passe pas par le MCP.");

    // Elle crée la planche et ses éléments ; retirer un élément reste son geste à lui.
    assert_eq!(r[0]["result"]["isError"], false, "{}", r[0]);
    assert_eq!(erreur(1), reserve("retirer"));
    assert_eq!(b.json("references/port-de-brume/reference.json")["elements"], json!([
        { "nom": "Le phare", "mots": "phare des Sablons", "images": [] }, { "nom": "Les barques", "mots": "Les barques", "images": [] },
    ]));
    // Chercher sur Wikimedia Commons et y prendre des photos, c'est aller sur Internet : ni annoncé, ni lancé.
    assert_eq!(erreur(2), reserve("commons"));
    assert_eq!(erreur(3), reserve("prendre"));
    assert_eq!(r[5]["result"]["structuredContent"]["commandes"], json!([]));
    let trouvees: Vec<&str> = r[6]["result"]["structuredContent"]["commandes"].as_array().unwrap().iter().map(|c| c["nom"].as_str().unwrap()).collect();
    assert_eq!(trouvees, ["credits"], "seuls les crédits, qui se lisent sur ce PC, parlent de Commons");
    assert_eq!(r[4]["result"]["structuredContent"]["resultats"][0]["reponse"], json!({ "photos": 0, "texte": "" }), "{}", r[4]);
}

#[test]
fn par_le_mcp_une_ia_lit_les_extraits_animes_sans_en_decouper_en_regler_ni_en_retirer() {
    let b = Banc::nouveau();
    b.fiche("une-balade", r#"{ "url": "https://www.youtube.com/watch?v=b", "plateforme": "youtube", "titre": "Une balade" }"#);
    let dossier = b.videos.join("une-balade/extraits/le-meunier");
    std::fs::create_dir_all(&dossier).unwrap();
    let fiche = r#"{ "element": "Le meunier", "genre": "boucle", "debut": 0, "fin": 2.6, "cadre": null, "images_par_seconde": 12, "poses": [{ "fichier": "01.png", "tenue": 4, "gardee": true }, { "fichier": "02.png", "tenue": 4, "gardee": true }], "suite": [1, 2], "cadence": 3, "sens": "rond", "ordre": [1, 2], "note": "", "cree_le": "2026-11-29" }"#;
    std::fs::write(dossier.join("extrait.json"), fiche).unwrap();
    let appeler = |commande: &str, arguments: Value| appel(1, "appeler", json!({ "appels": [{ "commande": commande, "arguments": arguments }] }));

    let r = b.mcp(&[
        appeler("extraits", json!({ "nom": "une-balade" })),
        appeler("extraits", json!({ "nom": "une-balade", "retirer": "le-meunier" })),
        appeler("regler", json!({ "nom": "une-balade", "extrait": "le-meunier", "cadence": 6 })),
        appeler("extraire", json!({ "nom": "une-balade", "element": "Le meunier", "debut": 0, "fin": 1 })),
        appel(5, "chercher", json!({ "mots": "extrait" })),
    ]);
    let erreur = |i: usize| r[i]["result"]["structuredContent"]["erreur"]["message"].as_str().unwrap_or("").to_string();
    let reserve = |quoi: &str| format!("« {quoi} » reste un geste de la personne : il ne passe pas par le MCP.");

    // Elle lit les extraits, avec les demandes prêtes pour les autres outils.
    let lu = &r[0]["result"]["structuredContent"]["resultats"][0]["reponse"]["extraits"][0];
    assert_eq!((&lu["nom"], &lu["detail"]), (&json!("le-meunier"), &json!("2 poses · 3 dessins par seconde · 2,6 s")), "{}", r[0]);
    assert!(lu["demandes"]["motion"].as_str().unwrap().starts_with("Pose mes 2 dessins de « Le meunier »"), "{lu}");
    // Retirer un extrait, le régler (ses poses gardées, sa cadence) et en découper un (ffmpeg) restent ses gestes à lui.
    assert_eq!(erreur(1), reserve("retirer"));
    assert_eq!(erreur(2), reserve("regler"));
    assert_eq!(erreur(3), reserve("extraire"));
    let trouvees: Vec<&str> = r[4]["result"]["structuredContent"]["commandes"].as_array().unwrap().iter().map(|c| c["nom"].as_str().unwrap()).collect();
    assert_eq!(trouvees, ["extraits"]);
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
