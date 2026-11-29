//! La commande « reference » : une porte sur le cœur. Une commande fait un travail entier et répond en quelques lignes,
//! ou en JSON avec --json. Elle ne connaît aucune règle : elle traduit la ligne de commande en arguments, appelle le cœur
//! et met sa réponse en phrases.

mod mcp;
mod page;

use coeur::{Commande, Lieux, Rendu, Souci, appeler, catalogue, commande};
use serde_json::{Map, Value, json};
use std::process::ExitCode;

const MODE_D_EMPLOI: &str = "Références de style, en Rust : les commandes déjà passées de l'outil Node.

  reference liste [--dans \"Catégorie[/Dossier]\" | --a-ranger]
      Une ligne par référence : nom, titre, auteur, lien, série.
  reference ranger <nom…> [--serie \"<série>\"] --dans \"Catégorie[/Dossier]\"
      Range des références, ou toute une série. La catégorie et le dossier sont créés au besoin.
      --dans \"\" les remet à ranger. Aucun fichier ne bouge : la catégorie s'écrit dans la fiche.
  reference categories
      Les catégories, leurs dossiers, leur nombre de références, leur miniature, et ce qui reste à ranger.
  reference categorie \"Catégorie[/Dossier]\" [--titre \"<titre>\"] [--miniature <reference/image.jpg>] [--retirer]
      Crée une catégorie ou un dossier, change son titre ou sa miniature, le retire s'il est vide.
  reference images [--dans \"Catégorie[/Dossier]\"] [--source pinterest|video|moi|midjourney|web|fichier]
      Les images par provenance : Pinterest, autres vidéos, mon parcours. Avec --source : leurs noms, un par ligne.
  reference provenance <collection | reference/image.jpg …> --source pinterest|midjourney|web|fichier|moi
      Dit d'où vient une collection, ou une photo ajoutée à une vidéo. « moi » : tes propres photos.

  reference ui [--port 5200]
      La page, sur cette machine seulement. Elle sert ce que « npm run build » a construit dans web/dist.

  Pour une IA qui écrit un petit programme :
  --json, sur chaque commande : la réponse en JSON, toujours de la même forme.
  reference schema [commande]
      Ce que chaque commande attend et ce qu'elle rend, en JSON Schema.
  reference mcp
      Le serveur MCP, pour une appli sans terminal. Deux outils : chercher, appeler. Il ne supprime rien.

Le reste (ajouter, lot, decouper, importer, planche, extraire…) est encore dans : node outil/reference.mjs";

/// Traduit la ligne de commande en arguments : les mots sans tiret vont dans l'argument des cibles,
/// « --cle valeur » et « --cle=valeur » dans le leur, un drapeau vaut vrai. Rend aussi si la réponse est voulue en JSON.
fn lire(c: &Commande, args: &[String]) -> Rendu<(Value, bool)> {
    let proprietes = c.entree["properties"].as_object().expect("une entrée a des propriétés");
    let options: Vec<&String> = proprietes.keys().filter(|cle| c.cibles.is_none_or(|(cible, _)| cible != cle.as_str())).collect();
    let mut arguments = Map::new();
    let mut cibles = Vec::new();
    let mut en_json = false;
    let mut reste = args.iter();
    while let Some(arg) = reste.next() {
        let Some(option) = arg.strip_prefix("--") else {
            cibles.push(arg.clone());
            continue;
        };
        if option == "json" {
            en_json = true;
            continue;
        }
        let (option, collee) = match option.split_once('=') { Some((o, v)) => (o, Some(v)), None => (option, None) };
        let cle = option.replace('-', "_");
        if !options.iter().any(|o| **o == cle) {
            let permises: Vec<String> = options.iter().map(|o| format!("--{}", o.replace('_', "-"))).collect();
            return Err(Souci::new(format!("Option inconnue pour « {} » : --{option}", c.nom), format!("Options de « {} » : {}.", c.nom, permises.join(", "))));
        }
        let valeur = if proprietes[&cle]["type"] == "boolean" {
            json!(true)
        } else {
            match collee.map(String::from).or_else(|| reste.next().cloned()) {
                Some(v) => json!(v),
                None => return Err(Souci::new(format!("Il manque la valeur de --{option}."), "")),
            }
        };
        arguments.insert(cle, valeur);
    }
    match c.cibles {
        Some((cle, true)) => { arguments.insert(cle.into(), json!(cibles)); }
        Some((cle, false)) if cibles.len() == 1 => { arguments.insert(cle.into(), json!(cibles[0])); }
        Some((_, false)) if cibles.len() > 1 => return Err(Souci::new(format!("« {} » prend un seul nom.", c.nom), "Mets-le entre guillemets s'il a plusieurs mots.")),
        None if !cibles.is_empty() => return Err(Souci::new(format!("« {} » ne prend pas de nom : {}", c.nom, cibles[0]), "")),
        _ => {}
    }
    Ok((Value::Object(arguments), en_json))
}

fn pluriel(n: u64, mot: &str) -> String {
    format!("{n} {mot}{}", if n > 1 { "s" } else { "" })
}

/// La réponse du cœur, en lignes à lire.
fn dire(commande: &str, r: &Value) -> Vec<String> {
    let texte = |v: &Value| v.as_str().unwrap_or("").to_string();
    let liste = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let nombre = |v: &Value| v.as_u64().unwrap_or(0);
    match commande {
        "liste" => liste(&r["references"]).iter().map(|f| {
            let serie = texte(&f["serie"]);
            format!("{}\t{}\t{}\t{}{}", texte(&f["nom"]), texte(&f["titre"]), texte(&f["auteur"]), texte(&f["url"]), if serie.is_empty() { serie } else { format!("\t{serie}") })
        }).collect(),
        "ranger" => {
            let n = nombre(&r["nombre"]);
            let s = if n > 1 { "s" } else { "" };
            let mut lignes: Vec<String> = liste(&r["creations"]).iter().map(texte).collect();
            lignes.push(match r["ou"].as_str() {
                Some(ou) => format!("{} rangée{s} dans {ou}", pluriel(n, "référence")),
                None => format!("{} remise{s} à ranger", pluriel(n, "référence")),
            });
            lignes
        }
        "categories" => {
            let ligne = |chemin: String, c: &Value| format!("{chemin}\t{}\t{}", pluriel(nombre(&c["nombre"]), "référence"), texte(&c["miniature"]));
            let mut lignes = Vec::new();
            for c in liste(&r["categories"]) {
                lignes.push(ligne(texte(&c["titre"]), &c));
                lignes.extend(liste(&c["dossiers"]).iter().map(|d| ligne(format!("{}/{}", texte(&c["titre"]), texte(&d["titre"])), d)));
            }
            lignes.push(format!("À ranger\t{}", pluriel(nombre(&r["a_ranger"]), "référence")));
            lignes
        }
        "categorie" => vec![texte(&r["phrase"])],
        "images" => liste(&r["rangs"]).iter().flat_map(|rang| match rang.get("images") {
            Some(images) => liste(images).iter().map(texte).collect(),
            None => vec![format!("{}\t{}", texte(&rang["titre"]), pluriel(nombre(&rang["nombre"]), "image"))],
        }).collect(),
        "provenance" => {
            let n = nombre(&r["nombre"]);
            vec![format!("{} passe{} dans « {} »", pluriel(n, "image"), if n > 1 { "nt" } else { "" }, texte(&r["rang"]))]
        }
        _ => unreachable!("toute commande du catalogue a ses phrases"),
    }
}

fn en_json(valeur: &Value) -> String {
    serde_json::to_string_pretty(valeur).expect("une valeur JSON s'écrit toujours")
}

fn executer(args: &[String], lieux: &Lieux) -> Rendu<()> {
    let nom = args.first().map(String::as_str).unwrap_or("");
    if nom == "schema" {
        let choisies = match args.get(1) { Some(une) => vec![commande(une)?], None => catalogue() };
        let commandes: Vec<Value> = choisies.iter().map(|c| json!({ "nom": c.nom, "resume": c.resume, "entree": c.entree, "sortie": c.sortie })).collect();
        println!("{}", en_json(&json!({ "commandes": commandes })));
        return Ok(());
    }
    if nom == "mcp" {
        mcp::servir(lieux, std::io::stdin().lock(), std::io::stdout().lock());
        return Ok(());
    }
    if nom == "ui" {
        let port = match &args[1..] {
            [] => page::PORT,
            [option, port] if option == "--port" => port.parse().map_err(|_| Souci::new(format!("Ce port n'est pas un nombre : {port}"), ""))?,
            _ => return Err(Souci::new("« ui » ne prend que --port <numéro>.", "")),
        };
        return page::servir(lieux, port);
    }
    let Some(c) = catalogue().into_iter().find(|c| c.nom == nom) else {
        println!("{MODE_D_EMPLOI}");
        return Ok(());
    };
    let (arguments, json) = lire(&c, &args[1..])?;
    let reponse = appeler(lieux, nom, &arguments)?;
    if json {
        println!("{}", en_json(&reponse));
    } else {
        for ligne in dire(nom, &reponse) {
            println!("{ligne}");
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match executer(&args, &Lieux::de_l_environnement()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(souci) => {
            eprintln!("{souci}");
            ExitCode::FAILURE
        }
    }
}
