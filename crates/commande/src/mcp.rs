//! Le serveur MCP : la porte des applis sans terminal. Il parle par l'entrée et la sortie du programme (stdio),
//! donc il n'ouvre aucune porte réseau. Deux outils seulement, pour que les annoncer coûte peu :
//! « search » dit quelles commandes existent et ce qu'elles attendent, « call » en lance une ou plusieurs d'un coup.
//! Leurs anciens noms (« chercher », « appeler ») et leurs anciens arguments passent encore, sans être annoncés.
//! Tout se commande par ici comme par la commande : c'est le rôle que la personne donne à l'outil en le branchant
//! (« reference mcp --role parallax », ou SUITE_ROLE) qui ouvre ou ferme. Sans rôle dit, c'est un assistant : il lit, propose et dépose.
//! Dire qu'un texte est relu reste le geste de la personne, quel que soit le rôle. Chaque appel est noté dans le journal du PC.

use coeur::mots::{VERBES, ancien, officiel};
use coeur::{dire, mot};
use coeur::{Appelant, Commande, Lieux, Souci, annonce, appeler_note, commande, commandes_ouvertes, note, noter_l_aide, sans_accent, verifier_note};
use serde_json::{Value, json};
use std::io::{BufRead, Write};

/// Les versions du protocole que ce serveur sait parler ; à un client qui en demande une autre, il propose la sienne.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const NOTRE_VERSION: &str = "2025-06-18";
const MAX_APPELS: usize = 50;

fn erreur(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn outils() -> Value {
    json!([
        {
            "name": "search",
            "description": "Library of style references. Tells which commands your role opens. Without \"words\": the table (name, summary, category). With the name of a command, or words: what it takes and what it returns, as JSON Schema. Call it before \"call\".",
            "inputSchema": { "type": "object", "properties": { "words": { "type": "string", "description": "The name of a command, or words to find." } } },
            "annotations": { "readOnlyHint": true },
        },
        {
            "name": "call",
            "description": "Runs one or several commands of the library, in order, in a single request. Stops at the first failure and says which one. Answers are short and typed: names, numbers, never an image. What is open depends on the role the person gave this tool when plugging it in; with no role it is an assistant: it reads, proposes and deposits. Marking a text as reviewed stays the person's own gesture. Every call is noted in the journal on their PC.",
            "inputSchema": {
                "type": "object",
                "properties": { "calls": { "type": "array", "minItems": 1, "maxItems": MAX_APPELS, "items": {
                    "type": "object",
                    "properties": { "command": { "type": "string" }, "arguments": { "type": "object" } },
                    "required": ["command"],
                } } },
                "required": ["calls"],
            },
        },
    ])
}

/// Sans mot : la table des commandes. Le nom d'une commande : elle seule. Des mots : celles qui en parlent. Avec leurs schémas.
fn chercher(lieux: &Lieux, qui: &Appelant, mots: &str, recu: u64) -> Value {
    // Une commande que le rôle n'ouvre pas n'est pas annoncée : une IA ne perd pas un appel à l'essayer.
    let toutes: Vec<Commande> = commandes_ouvertes(qui);
    let mots = sans_accent(mots);
    let mots: Vec<&str> = mots.split_whitespace().collect();
    let commandes: Vec<Value> = if mots.is_empty() {
        toutes.iter().map(|c| annonce(c, false)).collect()
    } else {
        // Le nom d'une commande, en anglais ou par l'ancien mot : elle seule.
        let exacte = match mots[..] { [un] => toutes.iter().find(|c| c.nom == ancien(VERBES, un)).map(|c| c.nom), _ => None };
        toutes.iter()
            .filter(|c| match exacte {
                Some(nom) => c.nom == nom,
                None => { let foin = sans_accent(&format!("{} {}", officiel(VERBES, c.nom), c.resume)); mots.iter().all(|m| foin.contains(m)) }
            })
            .map(|c| annonce(c, true))
            .collect()
    };
    let reponse = json!({ "commandes": commandes });
    noter_l_aide(lieux, qui, "schema", note(commandes.len() as u64, "command"), recu, reponse.to_string().len() as u64);
    reponse
}

/// Le poids d'un morceau de JSON, en octets, tel qu'il s'écrit sur une ligne.
fn octets(valeur: &Value) -> u64 {
    valeur.to_string().len() as u64
}

/// Lance les appels dans l'ordre. Tout ce qui peut se vérifier l'est avant le premier lancement : ce qui est mal écrit, et ce que le rôle n'ouvre pas.
/// Rend ce qui a été fait, la panne s'il y en a une, et si l'ensemble est en panne.
fn appeler_plusieurs(lieux: &Lieux, qui: &Appelant, arguments: &Value) -> (Value, bool) {
    let panne = |resultats: Vec<Value>, appel: usize, nom: &str, s: Souci| {
        (json!({ "resultats": resultats, "erreur": { "appel": appel, "commande": nom, "message": s.message, "geste": s.geste } }), true)
    };
    // « calls » et « command » ; les anciens « appels » et « commande » passent encore. Dits ensemble, le mot anglais gagne.
    let Some(appels) = arguments.get("calls").or_else(|| arguments.get("appels")).and_then(Value::as_array).filter(|a| !a.is_empty()) else {
        return panne(Vec::new(), 0, "", Souci::new(mot!("The calls are missing.", "Il manque les appels."), mot!("Give “calls”: a list of { command, arguments }.", "Donne « calls » : une liste de { command, arguments }.")));
    };
    if appels.len() > MAX_APPELS {
        return panne(Vec::new(), 0, "", Souci::new(dire!("Too many calls at once: {}.", "Trop d'appels d'un coup : {}.", appels.len()), dire!("{MAX_APPELS} at most: split into several requests.", "{MAX_APPELS} au plus : découpe en plusieurs envois.")));
    }
    // Le verbe est redit en anglais, quel que soit le mot donné ; un nom inconnu est redit tel quel.
    let nom_de = |appel: &Value| {
        let dit = appel.get("command").or_else(|| appel.get("commande")).and_then(Value::as_str).unwrap_or("");
        commande(dit).map_or(dit, |c| officiel(VERBES, c.nom)).to_string()
    };
    for (rang, appel) in appels.iter().enumerate() {
        let nom = nom_de(appel);
        if let Err(souci) = verifier_note(lieux, qui, &nom, &appel["arguments"], octets(appel)) {
            return panne(Vec::new(), rang + 1, &nom, souci);
        }
    }
    let mut resultats = Vec::new();
    for (rang, appel) in appels.iter().enumerate() {
        let nom = nom_de(appel);
        // Ce que cette commande a reçu et ce qui lui est rendu : sa part de l'envoi, et sa part de la réponse.
        let mut rendue = Value::Null;
        match appeler_note(lieux, qui, &nom, &appel["arguments"], octets(appel), |reponse| {
            rendue = json!({ "commande": nom, "reponse": reponse });
            octets(&rendue)
        }) {
            Ok(_) => resultats.push(rendue),
            Err(souci) => return panne(resultats, rang + 1, &nom, souci),
        }
    }
    (json!({ "resultats": resultats }), false)
}

fn appel_d_outil(lieux: &Lieux, qui: &Appelant, params: &Value) -> Result<Value, (i64, String)> {
    let nom = params.get("name").and_then(Value::as_str).unwrap_or("");
    let arguments = params.get("arguments").unwrap_or(&Value::Null);
    let (contenu, en_panne) = match nom {
        "search" | "chercher" => (chercher(lieux, qui, arguments.get("words").or_else(|| arguments.get("mots")).and_then(Value::as_str).unwrap_or(""), octets(arguments)), false),
        "call" | "appeler" => appeler_plusieurs(lieux, qui, arguments),
        _ => return Err((-32602, dire!("Unknown tool: {nom}", "Outil inconnu : {nom}"))),
    };
    // Le texte redit la réponse typée, pour les clients qui ne lisent que lui.
    Ok(json!({ "content": [{ "type": "text", "text": contenu.to_string() }], "structuredContent": contenu, "isError": en_panne }))
}

/// Un message du protocole entre, sa réponse sort. Une annonce (sans numéro) ne reçoit jamais de réponse et ne lance rien.
/// En se présentant, l'appli branchée donne son nom : c'est l'IA du journal, si SUITE_IA ne l'a pas déjà dite.
pub fn repondre(lieux: &Lieux, qui: &mut Appelant, message: &Value) -> Option<Value> {
    let id = message.get("id").filter(|id| !id.is_null())?.clone();
    let methode = message.get("method").and_then(Value::as_str).unwrap_or("");
    let params = message.get("params").unwrap_or(&Value::Null);
    let resultat = match methode {
        "initialize" => {
            let demandee = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
            if let Some(appli) = params["clientInfo"]["name"].as_str().filter(|_| qui.ia == "inconnu") {
                qui.se_nomme(appli);
            }
            Ok(json!({
                "protocolVersion": if VERSIONS.contains(&demandee) { demandee } else { NOTRE_VERSION },
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "reference", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Library of style references: videos and images, filed in categories and folders. First \"search\" to learn the commands your role opens, then \"call\" with one or several commands at once.",
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": outils() })),
        "tools/call" => appel_d_outil(lieux, qui, params),
        _ => Err((-32601, dire!("Unknown method: {methode}", "Méthode inconnue : {methode}"))),
    };
    Some(match resultat {
        Ok(resultat) => json!({ "jsonrpc": "2.0", "id": id, "result": resultat }),
        Err((code, message)) => erreur(id, code, &message),
    })
}

/// Sert jusqu'à la fermeture de l'entrée : un message JSON par ligne, une réponse par ligne.
pub fn servir(lieux: &Lieux, mut qui: Appelant, entree: impl BufRead, mut sortie: impl Write) {
    for ligne in entree.lines() {
        let Ok(ligne) = ligne else { break };
        if ligne.trim().is_empty() {
            continue;
        }
        let reponse = match serde_json::from_str::<Value>(&ligne) {
            Ok(message) => repondre(lieux, &mut qui, &message),
            Err(_) => Some(erreur(Value::Null, -32700, mot!("Unreadable message: it is not JSON.", "Message illisible : ce n'est pas du JSON."))),
        };
        if let Some(reponse) = reponse {
            // Si le client est parti, écrire échoue : il n'y a plus personne à servir.
            if writeln!(sortie, "{reponse}").and_then(|()| sortie.flush()).is_err() {
                break;
            }
        }
    }
}
