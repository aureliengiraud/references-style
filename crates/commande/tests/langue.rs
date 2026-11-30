//! C283 : les réponses de la commande et ses phrases d'erreur sont en anglais d'abord ; « --fr » rend le français, mot pour mot.
//! Les autres essais lancent tous la commande avec « --fr » (le banc l'ajoute) : ce sont eux qui gardent le français.
//! Ce qui ne dépend pas de la langue : les clés des réponses, les fichiers écrits, les codes, et les mots qu'on tape.
mod banc;

use banc::{ANGLAIS, Banc};
use serde_json::{Value, json};

fn appel(id: u32, arguments: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": "call", "arguments": arguments } }).to_string()
}

#[test]
fn la_commande_repond_en_anglais_et_fr_rend_le_francais_ou_qu_il_soit_sur_la_ligne() {
    let b = Banc::nouveau();
    assert_eq!(b.anglais(&["list", "--dan", "x"]).erreur, "Unknown option for “list”: --dan\nOptions of “list”: --in, --unsorted.\n");
    for ligne in [&["--fr", "list", "--dan", "x"][..], &["list", "--fr", "--dan", "x"], &["list", "--dan", "x", "--fr"]] {
        assert_eq!(b.anglais(ligne).erreur, "Option inconnue pour « list » : --dan\nOptions de « list » : --in, --unsorted.\n", "{ligne:?}");
    }
    // Le banc ajoute « --fr » : les essais d'avant lisent toujours le français.
    assert_eq!(b.commande(&["list", "--dan", "x"]).erreur, "Option inconnue pour « list » : --dan\nOptions de « list » : --in, --unsorted.\n");
}

#[test]
fn le_mcp_repond_en_anglais_et_mcp_fr_en_francais() {
    let b = Banc::nouveau();
    let mal_ecrit = [appel(1, json!({ "calls": [{ "command": "list", "arguments": { "dan": "x" } }] }))];
    let erreur = |r: &[Value]| r[0]["result"]["structuredContent"]["erreur"].clone();

    let anglais = b.mcp_lance(&[], &[ANGLAIS], &mal_ecrit);
    assert_eq!(erreur(&anglais), json!({ "appel": 1, "commande": "list", "message": "Unknown argument for “list”: dan", "geste": "Arguments of “list”: in, unsorted." }));
    let francais = b.mcp_lance(&["--fr"], &[ANGLAIS], &mal_ecrit);
    assert_eq!(erreur(&francais), json!({ "appel": 1, "commande": "list", "message": "Argument inconnu pour « list » : dan", "geste": "Arguments de « list » : in, unsorted." }));
}

#[test]
fn la_page_repond_dans_la_langue_que_l_ecran_annonce() {
    let b = Banc::nouveau();
    b.ecrire_page("index.html", "<p>la page</p>");
    let mal_ecrit = br#"{"dan":"x"}"#;
    let en_anglais = json!({ "erreur": "Unknown argument for “list”: dan", "geste": "Arguments of “list”: in, unsorted." });
    let en_francais = json!({ "erreur": "Argument inconnu pour « list » : dan", "geste": "Arguments de « list » : in, unsorted." });
    let demander = |page: &banc::Page, langue: Option<&str>| {
        let origine = format!("http://127.0.0.1:{}", page.port);
        let mut entetes = vec![("Content-Type", "application/json"), ("Origin", origine.as_str())];
        entetes.extend(langue.map(|langue| ("X-Langue", langue)));
        page.demander("POST", "/api/list", &entetes, mal_ecrit).json()
    };

    // La page s'ouvre en anglais ; l'écran dit sa langue à chaque appel, et un appel ne change pas la langue du suivant.
    let page = b.page_reglee(&[ANGLAIS]);
    assert_eq!(demander(&page, None), en_anglais);
    assert_eq!(demander(&page, Some("fr")), en_francais);
    assert_eq!(demander(&page, None), en_anglais);
    assert_eq!(demander(&page, Some("en")), en_anglais);
    // Lancée avec « --fr », elle parle français à qui ne dit rien, anglais à qui le demande.
    let page = b.page();
    assert_eq!(demander(&page, None), en_francais);
    assert_eq!(demander(&page, Some("en")), en_anglais);
    assert_eq!(demander(&page, None), en_francais);
}

/// Les textes entre guillemets d'un fichier Rust (début, fin), hors commentaires et hors essais du fichier.
fn textes(source: &str) -> Vec<(usize, usize)> {
    let s = source.as_bytes();
    let fin = source.find("#[cfg(test)]").unwrap_or(s.len());
    let (mut i, mut textes) = (0, Vec::new());
    while i < fin {
        if s[i..].starts_with(b"//") {
            i = source[i..].find('\n').map_or(fin, |n| i + n);
        } else if s[i..].starts_with(b"r#\"") {
            i = source[i..].find("\"#").map_or(fin, |n| i + n + 2);
        } else if s[i] == b'\'' {
            // Un caractère ('a', '\n', '«') s'enjambe d'un coup, pour qu'un guillemet entre apostrophes n'ouvre pas un texte.
            let reste = &source[i + 1..];
            let long = if reste.starts_with('\\') { 2 } else { reste.chars().next().map_or(1, char::len_utf8) };
            i += if reste.get(long..).is_some_and(|suite| suite.starts_with('\'')) { long + 2 } else { 1 };
        } else if s[i] == b'"' {
            let mut j = i + 1;
            while s[j] != b'"' {
                j += if s[j] == b'\\' { 2 } else { 1 };
            }
            textes.push((i, j + 1));
            i = j + 1;
        } else {
            i += 1;
        }
    }
    textes
}

/// Ce qui garde l'anglais d'abord dans la durée : une phrase française ne s'écrit que dans dire!("anglais", "français", …),
/// ou dans mot!("anglais", "français") pour un texte fixe. Le français gardé exprès (une donnée, un nom publié) le dit sur sa ligne ou celle d'avant : « // fr: pourquoi ».
#[test]
fn chaque_phrase_francaise_du_programme_a_son_jumeau_anglais() {
    let racine = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut seules = Vec::new();
    for dossier in [racine.join("src"), racine.join("../coeur/src")] {
        let mut fichiers: Vec<_> = std::fs::read_dir(dossier).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "rs")).collect();
        fichiers.sort();
        for fichier in fichiers {
            let source = std::fs::read_to_string(&fichier).unwrap();
            let textes = textes(&source);
            for (n, &(debut, fin)) in textes.iter().enumerate() {
                let texte = &source[debut + 1..fin - 1];
                if !texte.chars().any(|c| "àâäçéèêëîïôöùûüÿœÀÂÇÉÈÊËÎÏÔÖÙÛÜŒ«»".contains(c)) {
                    continue;
                }
                // La place du français : le deuxième texte de dire!(…).
                let avant = |n: usize| source[..textes[n].0].trim_end();
                let jumeau = n > 0 && source[textes[n - 1].1..debut].trim() == "," && (avant(n - 1).ends_with("dire!(") || avant(n - 1).ends_with("mot!("));
                let ligne = source[..debut].matches('\n').count();
                let garde = source.lines().skip(ligne.saturating_sub(1)).take(2).any(|l| l.contains("// fr:"));
                // Un invariant, pour qui programme : jamais montré.
                let invariant = source[..debut].trim_end().ends_with(".expect(");
                if !(jumeau || garde || invariant) {
                    seules.push(format!("{}:{} {texte}", fichier.file_name().unwrap().to_string_lossy(), ligne + 1));
                }
            }
        }
    }
    assert!(seules.is_empty(), "{} phrase(s) française(s) sans jumeau anglais :\n{}", seules.len(), seules.join("\n"));
}

#[test]
fn les_pannes_de_tous_les_jours_se_disent_en_anglais() {
    let vide = Banc::vide();
    assert_eq!(vide.anglais(&["list"]).erreur, format!("No library here: {}\nRun the command from the references-style repository, or give its folder in REFERENCES_DEPOT.\n", vide.depot.display()));
    let b = Banc::nouveau();
    assert_eq!(b.anglais(&["show", "nope"]).erreur, "Unknown reference: nope\nNames are those of the “list” command.\n");
    assert_eq!(b.anglais(&["batch", "https://example.org/x"]).erreur, "Link refused: https://example.org/x\nGive the link of a YouTube channel or playlist.\n");
    assert_eq!(b.anglais(&["batch", "https://www.youtube.com/@x", "--max=-1"]).erreur, "Number refused: -1\nGive the number of videos to take in this pass, for example 20; 0 counts without taking anything.\n");
}

#[cfg(unix)]
#[test]
fn status_dit_en_anglais_ce_qui_manque_et_le_geste_pour_l_installer() {
    let b = Banc::nouveau();
    let absents = [ANGLAIS, ("YT_DLP", "yt-dlp-absent"), ("DENO", "deno-absent"), ("FFMPEG", "ffmpeg-absent"), ("GALLERY_DL", "gallery-dl-absent")];
    let r = b.commande_reglee(&absents, &["status"]);
    assert_eq!(r.sortie, format!("\
missing  yt-dlp (fetch the video): missing, winget install yt-dlp.yt-dlp
missing  Deno (required by YouTube): missing, winget install DenoLand.Deno
missing  ffmpeg (cut the frames): missing, winget install Gyan.FFmpeg
missing  Whisper in ffmpeg (transcribe without subtitles): missing, winget install Gyan.FFmpeg (full build, 8 or later)
missing  Whisper model: missing, put a ggml-*.bin file from whisper.cpp in {}
missing  gallery-dl (read a linked Pinterest board): missing, winget install mikf.gallery-dl
", b.videos.parent().unwrap().join("modeles").display()));
    // Les clés et les valeurs que du code lit ne changent pas avec la langue ; seul ce qui se lit change.
    let json: Value = serde_json::from_str(&b.commande_reglee(&absents, &["status", "--json"]).sortie).unwrap();
    assert_eq!(json["pret"], false);
    assert_eq!(json["lignes"][0], json!({ "quoi": "yt-dlp (fetch the video)", "ok": false, "detail": "missing", "geste": "winget install yt-dlp.yt-dlp", "facultatif": false }));
}

#[test]
fn ranger_les_categories_la_provenance_et_la_fiche_parlent_anglais() {
    let b = Banc::nouveau();
    b.fiche("essai", r#"{ "plateforme": "images", "titre": "Essai" }"#);
    assert_eq!(b.anglais(&["sort", "essai"]).erreur, "The destination is missing.\nAdd --in \"Category\" or --in \"Category/Folder\".\n");
    assert_eq!(b.anglais(&["list", "--in", "Maps"]).erreur, "Unknown category: Maps\nCategories are listed by the “categories” command.\n");
    assert_eq!(b.anglais(&["category", "Maps"]).sortie, "Category created: Maps\n");
    assert_eq!(b.anglais(&["category", "Maps"]).sortie, "Maps: 0 references\n");
    assert_eq!(b.anglais(&["sort", "essai", "--in", "Maps"]).sortie, "1 reference sorted into Maps\n");
    assert_eq!(b.anglais(&["category", "Maps", "--remove"]).erreur, "Maps is not empty: 1 reference.\nFirst sort its references elsewhere, or put them back to unsorted with --in \"\".\n");
    assert_eq!(b.anglais(&["categories"]).sortie, "Maps\t1 reference\t\nUnsorted\t0 references\n");
    assert_eq!(b.anglais(&["provenance", "essai"]).erreur, "The source is missing.\nAdd --source followed by: pinterest, midjourney, web, fichier, moi.\n");
    assert_eq!(b.anglais(&["show", "essai", "--title", " "]).erreur, "The new title is missing.\nFor example: reference show vox-cartes --title \"Vox · animated maps\".\n");
    assert_eq!(b.anglais(&["show", "essai", "--why", &"x".repeat(2001)]).erreur.lines().next(), Some("This text is 2001 characters long: 2000 at most."));
    // En français, rien n'a bougé.
    assert_eq!(b.commande(&["categories"]).sortie, "Maps\t1 référence\t\nÀ ranger\t0 référence\n");
}

/// Le journal est lu par du code : il s'écrit en anglais, que l'appel soit fait en français ou en anglais. Qui le lit le lit dans sa langue,
/// ses lignes d'avant (en français) comme les nouvelles.
#[test]
fn le_code_mode_refuse_en_anglais_et_le_journal_s_ecrit_en_anglais_quelle_que_soit_la_langue() {
    let b = Banc::nouveau();
    b.fiche("essai", r#"{ "plateforme": "images", "titre": "Essai" }"#);
    b.ecrire("references/essai/images/a.jpg", "image");
    std::fs::create_dir_all(&b.journal).unwrap();
    // Une ligne d'avant le 30 novembre 2026, avec ses mots français.
    std::fs::write(b.journal.join("appels.jsonl"), json!({ "id": "RS-000001", "quand": "2026-11-29T00:16:41Z", "outil": "RS", "projet": null, "ia": "codex", "pour": "SI", "role": "lecture",
        "raison": "Lire", "commande": "ranger", "categorie": "monter", "resultat": "refuse", "pris": "rien : fermé au rôle lecture", "nombre": 0, "ms": 3, "t": 1001 }).to_string() + "\n").unwrap();
    let qui = ["--ai", "codex", "--for", "SI", "--reason", "Lire"];
    let en = |args: &[&str]| b.anglais(&[args, &qui].concat());

    assert_eq!(en(&["sort", "essai", "--in", "Maps", "--role", "read"]).erreur,
        "“sort” is closed to role “read”.\nThis role opens: read. “sort” is in “edit”: it takes the role pilot. The person chooses the role when plugging the tool in.\n");
    assert_eq!(en(&["describe", "essai/a.jpg", "--subject", "x", "--role", "read"]).erreur,
        "“describe” is closed to role “read”.\nThis role opens: read. “describe” is in “propose”: it takes the role assistant or pilot. The person chooses the role when plugging the tool in.\n");
    assert_eq!(en(&["list", "--role", "reader"]).erreur, "Unknown role: reader\nRoles: read, parallax, animation, map, images, assistant, pilot.\n");
    assert_eq!(en(&["describe", "essai/a.jpg", "--reviewed", "--role", "pilot"]).erreur,
        "“describe --reviewed” stays the person's gesture: no role opens it.\nThey do it themselves, in the page or with the command.\n");
    // Un appel en français, un appel en anglais : la même ligne au journal.
    b.commande(&[&["liste", "--role", "read"][..], &qui].concat());
    en(&["list", "--role", "read"]);
    en(&["show", "nope", "--role", "read"]);
    let notes: Vec<Value> = b.appels().iter().skip(1).map(|l| json!([l["commande"], l["resultat"], l["pris"], l["nombre"]])).collect();
    assert_eq!(notes, [
        json!(["sort", "refuse", "nothing: closed to role read", 0]),
        json!(["describe", "refuse", "nothing: closed to role read", 0]),
        json!(["list", "refuse", "nothing: unknown role", 0]),
        json!(["describe", "refuse", "nothing: the person's gesture", 0]),
        json!(["list", "ok", "1 reference", 1]),
        json!(["list", "ok", "1 reference", 1]),
        json!(["show", "erreur", "nothing", 0]),
    ]);

    // Le tableau de bord, dans la langue de qui lit.
    let anglais = b.anglais(&["calls"]).sortie;
    assert_eq!(anglais.lines().next(), Some("8 calls · 1 AI · 1 tool · 2 items taken · 0 files added · 0 proposals · 5 refusals"));
    for ligne in ["\tsort\tnothing: closed to role read\trefuse", "\tlist\t1 reference\tok", "\tshow\tnothing\terreur"] {
        assert_eq!(anglais.matches(ligne).count(), if ligne.contains("show") { 1 } else { 2 }, "{ligne} dans :\n{anglais}");
    }
    let francais = b.commande(&["appels"]).sortie;
    assert_eq!(francais.lines().next(), Some("8 appels · 1 IA · 1 outil · 2 éléments pris · 0 fichier déposé · 0 proposition · 5 refus"));
    for ligne in ["\tsort\trien : fermé au rôle read\trefuse", "\tlist\t1 référence\tok", "\tlist\trien : rôle inconnu\trefuse", "\tdescribe\trien : geste de la personne\trefuse", "\tshow\trien\terreur"] {
        assert!(francais.contains(ligne), "{ligne} dans :\n{francais}");
    }
    assert_eq!(b.anglais(&["calls", "--json"]).sortie.matches("\"pris\": \"1 reference\"").count(), 2);
    assert_eq!(b.commande(&["appels", "--json"]).sortie.matches("\"pris\": \"1 référence\"").count(), 2);

    // De quoi brancher un outil.
    let roles = b.anglais(&["roles"]).sortie;
    assert_eq!(roles.lines().next(), Some("When no role is given: assistant"));
    assert!(roles.trim_end().ends_with("mcp --role <role> --for <code>") && roles.contains("To plug a tool in: "), "{roles}");
    // Un code de projet inconnu.
    assert_eq!(b.anglais(&["show", "RS-P99"]).erreur, "Unknown code: RS-P99\n“reference list --json” gives the code of each reference.\n");
}

/// L'aide est en anglais, ligne pour ligne la même que la française, et dit comment avoir le français.
#[test]
fn l_aide_est_en_anglais_ligne_pour_ligne_et_dit_comment_avoir_le_francais() {
    let b = Banc::nouveau();
    let (anglaise, francaise) = (b.anglais(&[]).sortie, b.commande(&[]).sortie);
    assert_eq!(b.anglais(&["help"]).sortie, anglaise);
    for phrase in [
        "Style references, in Rust: the commands already moved over from the Node tool.\nThe words to type are in English. The old French words still pass, silently: they are no longer shown.\n\
         Answers are in English: add --fr, anywhere on the line, for French.\n",
        "\n  reference list [--in \"Category[/Folder]\" | --unsorted]\n      One line per reference: name, title, author, link, series.\n",
        "\n  reference status\n      What is installed on this PC and what is missing, with the gesture to install it.\n",
        "\n  reference mcp [--ai …] [--for SM] [--role parallax] [--reason \"…\"]\n      The MCP server, for an app without a terminal. Two tools: search, call.\n",
        "\n      When no role is given, it is assistant. Saying nothing about yourself, it is you in your terminal: nothing is closed, nothing is noted.\n",
        "\nThe screens of the page not redone yet are in: node outil/reference.mjs ui",
    ] {
        assert!(anglaise.contains(phrase), "il manque « {phrase} » dans : {anglaise}");
    }
    assert!(francaise.contains("\nLes réponses sont en anglais : ajoute --fr, où tu veux sur la ligne, pour le français.\n"), "{francaise}");
    // Les mêmes commandes, dans le même ordre, sur les mêmes lignes ; et plus un mot français dans l'aide anglaise.
    let commandes = |aide: &str| aide.lines().enumerate().filter(|(_, l)| l.starts_with("  reference ")).map(|(n, l)| (n, l.split_whitespace().nth(1).unwrap().to_string())).collect::<Vec<_>>();
    assert_eq!(commandes(&anglaise), commandes(&francaise));
    assert_eq!(commandes(&anglaise).len(), 35);
    assert_eq!(anglaise.lines().count(), francaise.lines().count());
    assert_eq!(anglaise.chars().filter(|c| "àâçéèêëîïôùûœÀÉÈ«»".contains(*c)).collect::<String>(), "");
}

/// Les refus de la ligne de commande, du MCP et de la page elle-même, en anglais.
#[test]
fn la_ligne_le_mcp_et_la_page_refusent_en_anglais() {
    let b = Banc::nouveau();
    assert_eq!(b.anglais(&["list", "--in"]).erreur, "The value of --in is missing.\n");
    assert_eq!(b.anglais(&["categories", "x"]).erreur, "“categories” takes no name: x\n");
    assert_eq!(b.anglais(&["show", "a", "b"]).erreur, "“show” takes a single name.\nPut it in quotes if it has several words.\n");
    assert_eq!(b.anglais(&["ui", "--port", "abc"]).erreur, "This port is not a number: abc\n");
    assert_eq!(b.anglais(&["ui", "--nope"]).erreur, "“ui” only takes --port <number>.\n");
    assert_eq!(b.anglais(&["ui", "--port", "5299"]).erreur, format!("The page is not built: {}\nIn the web folder: npm install, then npm run build.\n", b.page.display()));

    let erreur = |r: &[Value]| r[0]["result"]["structuredContent"]["erreur"].clone();
    let trop = (0..51).map(|_| json!({ "command": "list" })).collect::<Vec<_>>();
    assert_eq!(erreur(&b.mcp_lance(&[], &[ANGLAIS], &[appel(1, json!({}))])), json!({ "appel": 0, "commande": "", "message": "The calls are missing.", "geste": "Give “calls”: a list of { command, arguments }." }));
    assert_eq!(erreur(&b.mcp_lance(&[], &[ANGLAIS], &[appel(1, json!({ "calls": trop }))])), json!({ "appel": 0, "commande": "", "message": "Too many calls at once: 51.", "geste": "50 at most: split into several requests." }));
    let inconnue = json!({ "jsonrpc": "2.0", "id": 1, "method": "nope" }).to_string();
    assert_eq!(b.mcp_lance(&[], &[ANGLAIS], &[inconnue])[0]["error"]["message"], "Unknown method: nope");
    assert_eq!(b.mcp_lance(&[], &[ANGLAIS], &["{".to_string()])[0]["error"]["message"], "Unreadable message: it is not JSON.");

    b.ecrire_page("index.html", "<p>la page</p>");
    let page = b.page_reglee(&[ANGLAIS]);
    let origine = format!("http://127.0.0.1:{}", page.port);
    let r = page.demander("POST", "/api/import", &[("Content-Type", "application/json"), ("Origin", origine.as_str())], br#"{"paths":["C:\\x.jpg"],"name":"Essai"}"#).json();
    assert_eq!(r, json!({ "erreur": "“paths” cannot be given from the page: no path of this PC comes from the browser.", "geste": "Put the images in the folder to sort, or use the command." }));
    let r = page.demander("POST", "/api/list", &[("Content-Type", "application/json"), ("Origin", origine.as_str())], b"{").json();
    assert!(r["erreur"].as_str().unwrap().starts_with("This is not JSON: "), "{r}");
}
