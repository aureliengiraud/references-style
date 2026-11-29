//! La commande « reference » : une porte sur le cœur. Une commande fait un travail entier et répond en quelques lignes.

use coeur::{Lieux, Ou, Reglage, Rendu, Souci, categories, changer_provenance, images, ranger, rangs, regler_categorie, selection};
use std::collections::HashMap;
use std::process::ExitCode;

/// Chaque commande, ses options (qui prennent une valeur) et ses drapeaux (qui n'en prennent pas).
const COMMANDES: &[(&str, &[&str], &[&str])] = &[
    ("liste", &["dans"], &["a-ranger"]),
    ("ranger", &["dans", "serie"], &[]),
    ("categories", &[], &[]),
    ("categorie", &["titre", "miniature"], &["retirer"]),
    ("images", &["dans", "source"], &[]),
    ("provenance", &["source"], &[]),
];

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

Le reste (ajouter, lot, decouper, importer, planche, extraire…) est encore dans : node outil/reference.mjs";

struct Demande {
    cibles: Vec<String>,
    options: HashMap<String, String>,
}

impl Demande {
    fn option(&self, nom: &str) -> Option<&str> {
        self.options.get(nom).map(String::as_str)
    }
}

/// Les mots sans tiret sont les cibles ; « --cle valeur » et « --cle=valeur » sont les options ; un drapeau vaut « oui ».
fn lire(commande: &str, options: &[&str], drapeaux: &[&str], args: &[String]) -> Rendu<Demande> {
    let mut demande = Demande { cibles: Vec::new(), options: HashMap::new() };
    let mut reste = args.iter();
    while let Some(arg) = reste.next() {
        let Some(cle) = arg.strip_prefix("--") else {
            demande.cibles.push(arg.clone());
            continue;
        };
        let (cle, collee) = match cle.split_once('=') { Some((c, v)) => (c, Some(v)), None => (cle, None) };
        let valeur = if drapeaux.contains(&cle) {
            "oui".to_string()
        } else if options.contains(&cle) {
            match collee.map(String::from).or_else(|| reste.next().cloned()) {
                Some(v) => v,
                None => return Err(Souci::new(format!("Il manque la valeur de --{cle}."), "")),
            }
        } else {
            let permises: Vec<String> = options.iter().chain(drapeaux).map(|o| format!("--{o}")).collect();
            return Err(Souci::new(format!("Option inconnue pour « {commande} » : --{cle}"), format!("Options de « {commande} » : {}.", permises.join(", "))));
        };
        demande.options.insert(cle.to_string(), valeur);
    }
    Ok(demande)
}

fn pluriel(n: usize, mot: &str) -> String {
    format!("{n} {mot}{}", if n > 1 { "s" } else { "" })
}

fn executer(args: &[String], lieux: &Lieux) -> Rendu<()> {
    let commande = args.first().map(String::as_str).unwrap_or("");
    let Some((_, options, drapeaux)) = COMMANDES.iter().find(|(nom, ..)| *nom == commande) else {
        println!("{MODE_D_EMPLOI}");
        return Ok(());
    };
    let d = lire(commande, options, drapeaux, &args[1..])?;
    let depot = &lieux.depot;
    match commande {
        "liste" => {
            let ou = match (d.option("dans"), d.option("a-ranger")) {
                (Some(chemin), _) => Ou::Dans(chemin),
                (None, Some(_)) => Ou::ARanger,
                (None, None) => Ou::Partout,
            };
            for r in selection(depot, ou)? {
                let serie = r.texte("serie");
                println!("{}\t{}\t{}\t{}{}", r.nom, r.texte("titre"), r.texte("auteur"), r.texte("url"), if serie.is_empty() { String::new() } else { format!("\t{serie}") });
            }
        }
        "ranger" => {
            let r = ranger(depot, &d.cibles, d.option("serie"), d.option("dans"))?;
            for creation in &r.creations {
                println!("{creation}");
            }
            let s = if r.nombre > 1 { "s" } else { "" };
            match r.ou {
                Some(ou) => println!("{} rangée{s} dans {ou}", pluriel(r.nombre, "référence")),
                None => println!("{} remise{s} à ranger", pluriel(r.nombre, "référence")),
            }
        }
        "categories" => {
            let r = categories(depot)?;
            for c in &r.categories {
                println!("{}\t{}\t{}", c.titre, pluriel(c.nombre, "référence"), c.miniature.as_deref().unwrap_or(""));
                for dossier in &c.dossiers {
                    println!("{}/{}\t{}\t{}", c.titre, dossier.titre, pluriel(dossier.nombre, "référence"), dossier.miniature.as_deref().unwrap_or(""));
                }
            }
            println!("À ranger\t{}", pluriel(r.a_ranger, "référence"));
        }
        "categorie" => {
            let chemin = d.cibles.first().ok_or_else(|| Souci::new("Il manque le nom de la catégorie.", "Par exemple : reference categorie \"Maps\"."))?;
            let reglage = Reglage { titre: d.option("titre"), miniature: d.option("miniature"), retirer: d.option("retirer").is_some() };
            println!("{}", regler_categorie(depot, chemin, reglage)?.phrase);
        }
        "images" => {
            let toutes = images(depot, d.option("dans").map_or(Ou::Partout, Ou::Dans))?;
            match d.option("source") {
                Some(source) => toutes.iter().filter(|i| i.source == source).for_each(|i| println!("{}", i.id)),
                None => rangs(toutes).iter().for_each(|r| println!("{}\t{}", r.titre, pluriel(r.images.len(), "image"))),
            }
        }
        "provenance" => {
            let (nombre, rang) = changer_provenance(depot, &d.cibles, d.option("source"))?;
            println!("{} passe{} dans « {rang} »", pluriel(nombre, "image"), if nombre > 1 { "nt" } else { "" });
        }
        _ => unreachable!("toute commande de la table a son code"),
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
