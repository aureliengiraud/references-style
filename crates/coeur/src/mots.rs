//! Les mots qu'une IA tape (règle commune de la suite Studio du 30 novembre 2026) : l'anglais est le mot officiel, l'ancien mot
//! français passe encore, en silence. Dans le programme, les commandes et leurs arguments gardent leur ancien nom : c'est aux
//! portes (la commande, le MCP, la page) qu'un mot tapé redevient ce nom, et que ce qu'on montre ou note devient le mot anglais.
//! Les clés des réponses, les fichiers publiés et les données de la personne ne passent pas par ici : ils ne changent pas.
// ponytail: retirer les anciens mots (sur le mot de la personne seulement), c'est vider la première colonne de ces tables.

use serde_json::{Map, Value};

/// L'ancien mot, puis le mot officiel.
type Mots = [(&'static str, &'static str)];

pub const VERBES: &Mots = &[
    ("liste", "list"), ("ranger", "sort"), ("categorie", "category"), ("fiche", "show"), ("renommer", "rename"), ("noter", "rate"), ("decouper", "cut"), ("capturer", "capture"),
    ("transcrire", "transcribe"), ("ajouter", "add"), ("importer", "import"), ("lot", "batch"), ("decrire", "describe"), ("grouper", "group"),
    ("groupes", "groups"), ("chercher", "search"), ("retirer", "remove"), ("lier", "link"), ("synchroniser", "sync"), ("planche", "board"),
    ("prendre", "take"), ("extraire", "extract"), ("regler", "tune"), ("extraits", "clips"), ("etat", "status"), ("appels", "calls"), ("aide", "help"),
];

pub const OPTIONS: &Mots = &[
    ("a_ranger", "unsorted"), ("auteur", "author"), ("cadence", "rate"), ("cadre", "crop"), ("categorie", "category"), ("chemin", "path"),
    ("chemins", "paths"), ("cibles", "targets"), ("dans", "in"), ("debut", "start"), ("depuis", "since"), ("extrait", "clip"), ("fin", "end"),
    ("genre", "kind"), ("groupe", "group"), ("interet", "score"), ("lien", "link"), ("miniature", "thumbnail"), ("mots", "words"), ("nom", "name"), ("noms", "names"),
    ("origine", "origin"), ("planche", "board"), ("pour", "use"), ("pourquoi", "why"), ("relu", "reviewed"), ("remplacer", "replace"),
    ("retirer", "remove"), ("seconde", "second"), ("sens", "direction"), ("serie", "series"), ("seuil", "threshold"), ("sujet", "subject"),
    ("tableau", "pinterest"), ("texte", "text"), ("textes", "text_only"), ("titre", "title"),
];

pub const CATEGORIES: &Mots = &[("lire", "read"), ("proposer", "propose"), ("deposer", "deposit"), ("monter", "edit")];

pub const ROLES: &Mots = &[("lecture", "read"), ("parallaxe", "parallax"), ("carte", "map"), ("pilote", "pilot")];

/// Se présenter : l'IA, l'outil servi, le rôle, la raison. Sur la ligne (--ai) comme dans les variables (SUITE_AI).
pub const PRESENTATION: &Mots = &[("ia", "ai"), ("pour", "for"), ("role", "role"), ("raison", "reason")];

/// Le nom que le programme donne à un mot tapé, qu'il soit anglais ou ancien. Un mot qui n'est pas dans la table reste tel quel.
pub fn ancien<'a>(table: &Mots, mot: &'a str) -> &'a str {
    table.iter().find(|(_, officiel)| *officiel == mot).map_or(mot, |(ancien, _)| ancien)
}

/// Le mot officiel, en anglais : celui qu'on montre et qu'on note. Un mot qui n'est pas dans la table reste tel quel.
pub fn officiel<'a>(table: &Mots, mot: &'a str) -> &'a str {
    table.iter().find(|(ancien, _)| *ancien == mot).map_or(mot, |(_, officiel)| officiel)
}

/// Les arguments tels que le programme les lit : chaque clé anglaise redevient l'ancien nom. Dits ensemble, le mot anglais gagne.
pub fn entendus(arguments: &Value) -> Value {
    let Some(objet) = arguments.as_object() else { return arguments.clone() };
    let est_officiel = |cle: &str| OPTIONS.iter().any(|(_, officiel)| *officiel == cle);
    let mut entendus = Map::new();
    // Les anciens mots d'abord, puis les mots anglais par-dessus.
    for (cle, valeur) in objet.iter().filter(|(cle, _)| !est_officiel(cle)).chain(objet.iter().filter(|(cle, _)| est_officiel(cle))) {
        entendus.insert(ancien(OPTIONS, cle).to_string(), valeur.clone());
    }
    Value::Object(entendus)
}

/// Ce qu'une commande attend, tel qu'on l'annonce : les mêmes arguments sous leur mot anglais.
pub fn annoncee(entree: &Value) -> Value {
    let mut entree = entree.clone();
    if let Some(Value::Object(proprietes)) = entree.get_mut("properties") {
        *proprietes = std::mem::take(proprietes).into_iter().map(|(cle, schema)| (officiel(OPTIONS, &cle).to_string(), schema)).collect();
    }
    if let Some(Value::Array(requis)) = entree.get_mut("required") {
        for cle in requis.iter_mut() {
            *cle = cle.as_str().map(|cle| officiel(OPTIONS, cle)).unwrap_or_default().into();
        }
    }
    entree
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn chaque_table_va_dans_les_deux_sens_sans_qu_un_mot_en_cache_un_autre() {
        for table in [VERBES, OPTIONS, CATEGORIES, ROLES, PRESENTATION] {
            for (un, autre) in table {
                assert_eq!(officiel(table, un), *autre);
                assert_eq!(ancien(table, autre), *un);
                // Un mot déjà traduit ne bouge plus : traduire deux fois ne change rien.
                assert_eq!(ancien(table, un), *un, "« {un} » est aussi le mot anglais d'un autre");
                assert_eq!(officiel(table, autre), *autre, "« {autre} » est aussi l'ancien mot d'un autre");
            }
        }
    }
}
