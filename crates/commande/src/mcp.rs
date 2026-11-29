//! Le serveur MCP : la porte des applis sans terminal. Il parle par l'entrée et la sortie du programme (stdio),
//! donc il n'ouvre aucune porte réseau. Deux outils seulement, pour que les annoncer coûte peu :
//! « chercher » dit quelles commandes existent et ce qu'elles attendent, « appeler » en lance une ou plusieurs d'un coup.
//! Tout se commande par ici comme par la commande : c'est le rôle que la personne donne à l'outil en le branchant
//! (« reference mcp --role parallaxe », ou SUITE_ROLE) qui ouvre ou ferme. Sans rôle dit, c'est un assistant : il lit, propose et dépose.
//! Dire qu'un texte est relu reste le geste de la personne, quel que soit le rôle. Chaque appel est noté dans le journal du PC.

use coeur::{Appelant, Commande, Lieux, Souci, appeler_note, commandes_ouvertes, compte, noter_l_aide, sans_accent, verifier_note};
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
            "name": "chercher",
            "description": "Bibliothèque de références de style. Dit quelles commandes ton rôle ouvre. Sans « mots » : la table (nom, résumé, catégorie). Avec le nom d'une commande ou des mots : ce qu'elle attend et ce qu'elle rend, en JSON Schema. À appeler avant « appeler ».",
            "inputSchema": { "type": "object", "properties": { "mots": { "type": "string", "description": "Le nom d'une commande, ou des mots à trouver." } }, "additionalProperties": false },
            "annotations": { "readOnlyHint": true },
        },
        {
            "name": "appeler",
            "description": "Lance une ou plusieurs commandes de la bibliothèque, dans l'ordre, en un seul envoi. S'arrête à la première panne et dit laquelle. Les réponses sont courtes et typées : des noms, des nombres, jamais une image. Ce qui est ouvert dépend du rôle que la personne a donné à cet outil en le branchant ; sans rôle dit, c'est un assistant : il lit, propose et dépose. Dire qu'un texte est relu reste son geste. Chaque appel est noté dans le journal de son PC.",
            "inputSchema": {
                "type": "object",
                "properties": { "appels": { "type": "array", "minItems": 1, "maxItems": MAX_APPELS, "items": {
                    "type": "object",
                    "properties": { "commande": { "type": "string" }, "arguments": { "type": "object" } },
                    "required": ["commande"],
                } } },
                "required": ["appels"],
            },
        },
    ])
}

/// Sans mot : la table des commandes. Le nom d'une commande : elle seule. Des mots : celles qui en parlent. Avec leurs schémas.
fn chercher(lieux: &Lieux, qui: &Appelant, mots: &str) -> Value {
    // Une commande que le rôle n'ouvre pas n'est pas annoncée : une IA ne perd pas un appel à l'essayer.
    let toutes: Vec<Commande> = commandes_ouvertes(qui);
    let mots = sans_accent(mots);
    let mots: Vec<&str> = mots.split_whitespace().collect();
    let commandes: Vec<Value> = if mots.is_empty() {
        toutes.iter().map(|c| json!({ "nom": c.nom, "resume": c.resume, "categorie": c.categorie })).collect()
    } else {
        let exacte = toutes.iter().any(|c| [c.nom] == mots[..]);
        toutes.iter()
            .filter(|c| if exacte { [c.nom] == mots[..] } else { let foin = sans_accent(&format!("{} {}", c.nom, c.resume)); mots.iter().all(|m| foin.contains(m)) })
            .map(|c| json!({ "nom": c.nom, "resume": c.resume, "categorie": c.categorie, "entree": c.entree, "sortie": c.sortie }))
            .collect()
    };
    noter_l_aide(lieux, qui, "schema", compte(commandes.len() as u64, "commande", "commandes"));
    json!({ "commandes": commandes })
}

/// Lance les appels dans l'ordre. Tout ce qui peut se vérifier l'est avant le premier lancement : ce qui est mal écrit, et ce que le rôle n'ouvre pas.
/// Rend ce qui a été fait, la panne s'il y en a une, et si l'ensemble est en panne.
fn appeler_plusieurs(lieux: &Lieux, qui: &Appelant, arguments: &Value) -> (Value, bool) {
    let panne = |resultats: Vec<Value>, appel: usize, nom: &str, s: Souci| {
        (json!({ "resultats": resultats, "erreur": { "appel": appel, "commande": nom, "message": s.message, "geste": s.geste } }), true)
    };
    let Some(appels) = arguments.get("appels").and_then(Value::as_array).filter(|a| !a.is_empty()) else {
        return panne(Vec::new(), 0, "", Souci::new("Il manque les appels.", "Donne « appels » : une liste de { commande, arguments }."));
    };
    if appels.len() > MAX_APPELS {
        return panne(Vec::new(), 0, "", Souci::new(format!("Trop d'appels d'un coup : {}.", appels.len()), format!("{MAX_APPELS} au plus : découpe en plusieurs envois.")));
    }
    let nom_de = |appel: &Value| appel.get("commande").and_then(Value::as_str).unwrap_or("").to_string();
    for (rang, appel) in appels.iter().enumerate() {
        let nom = nom_de(appel);
        if let Err(souci) = verifier_note(lieux, qui, &nom, &appel["arguments"]) {
            return panne(Vec::new(), rang + 1, &nom, souci);
        }
    }
    let mut resultats = Vec::new();
    for (rang, appel) in appels.iter().enumerate() {
        let nom = nom_de(appel);
        match appeler_note(lieux, qui, &nom, &appel["arguments"]) {
            Ok(reponse) => resultats.push(json!({ "commande": nom, "reponse": reponse })),
            Err(souci) => return panne(resultats, rang + 1, &nom, souci),
        }
    }
    (json!({ "resultats": resultats }), false)
}

fn appel_d_outil(lieux: &Lieux, qui: &Appelant, params: &Value) -> Result<Value, (i64, String)> {
    let nom = params.get("name").and_then(Value::as_str).unwrap_or("");
    let arguments = params.get("arguments").unwrap_or(&Value::Null);
    let (contenu, en_panne) = match nom {
        "chercher" => (chercher(lieux, qui, arguments.get("mots").and_then(Value::as_str).unwrap_or("")), false),
        "appeler" => appeler_plusieurs(lieux, qui, arguments),
        _ => return Err((-32602, format!("Outil inconnu : {nom}"))),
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
                "instructions": "Bibliothèque de références de style : des vidéos et des images, rangées en catégories et en dossiers. D'abord « chercher » pour connaître les commandes que ton rôle ouvre, puis « appeler » avec une ou plusieurs commandes d'un coup.",
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": outils() })),
        "tools/call" => appel_d_outil(lieux, qui, params),
        _ => Err((-32601, format!("Méthode inconnue : {methode}"))),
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
            Err(_) => Some(erreur(Value::Null, -32700, "Message illisible : ce n'est pas du JSON.")),
        };
        if let Some(reponse) = reponse {
            // Si le client est parti, écrire échoue : il n'y a plus personne à servir.
            if writeln!(sortie, "{reponse}").and_then(|()| sortie.flush()).is_err() {
                break;
            }
        }
    }
}
