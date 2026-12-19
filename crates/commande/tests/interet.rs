//! C380 : la note d'intérêt d'une référence. Une IA propose une note de 1 à 5 et dit pourquoi ; la note reste « pas relue »
//! tant que la personne ne l'a pas dite relue elle-même. La fiche la montre.
mod banc;
use banc::Banc;
use serde_json::{Value, json};

fn reel() -> Banc {
    let b = Banc::nouveau();
    b.fiche("trois-plans", r#"{ "url": "https://www.instagram.com/reel/abc/", "plateforme": "instagram", "titre": "Trois plans de parallaxe", "auteur": "Lina Arroyo" }"#);
    b
}

fn json_de(b: &Banc, args: &[&str]) -> Value {
    let r = b.commande(args);
    assert!(r.reussie, "{}", r.erreur);
    serde_json::from_str(&r.sortie).unwrap_or_else(|e| panic!("{e} : {}", r.sortie))
}

#[test]
fn rate_ecrit_une_note_proposee_que_la_fiche_montre() {
    let b = reel();

    let r = json_de(&b, &["rate", "trois-plans", "--score", "4", "--why", "Une parallaxe en trois calques, refaisable.", "--json"]);

    let note = json!({ "note": 4, "pourquoi": "Une parallaxe en trois calques, refaisable.", "relu": false });
    assert_eq!(r, json!({ "nom": "trois-plans", "interet": note }));
    assert_eq!(b.json("references/trois-plans/reference.json")["interet"], note);
    assert_eq!(json_de(&b, &["show", "trois-plans", "--json"])["interet"], note);
    // Sans rien donner, la note se lit telle qu'elle est ; une fiche sans note n'en montre pas.
    assert_eq!(json_de(&b, &["rate", "trois-plans", "--json"])["interet"], note);
    b.fiche("autre", r#"{ "plateforme": "youtube", "titre": "Autre" }"#);
    assert_eq!(json_de(&b, &["show", "autre", "--json"])["interet"], Value::Null);
}

#[test]
fn rate_se_lit_en_une_ligne_et_refuse_une_note_hors_de_1_a_5() {
    let b = reel();

    assert_eq!(b.commande(&["rate", "trois-plans", "--score", "3"]).sortie, "trois-plans : 3/5 (à relire)\n");
    for faux in ["0", "6"] {
        let r = b.commande(&["rate", "trois-plans", "--score", faux]);
        assert!(!r.reussie);
        assert_eq!(r.erreur, format!("La note {faux} n'existe pas : c'est de 1 à 5.\nPar exemple : reference rate trois-plans --score 4 --why \"Ce qui m'intéresse\".\n"));
    }
    assert_eq!(b.json("references/trois-plans/reference.json")["interet"]["note"], 3);
}

#[test]
fn une_note_relue_ne_se_change_pas_sans_redire_relue() {
    let b = reel();
    json_de(&b, &["rate", "trois-plans", "--score", "2", "--reviewed", "--json"]);

    let r = b.commande(&["rate", "trois-plans", "--score", "5"]);

    assert!(!r.reussie);
    assert!(r.erreur.starts_with("La note de trois-plans est relue : elle ne se change pas par mégarde."), "{}", r.erreur);
    assert_eq!(b.json("references/trois-plans/reference.json")["interet"], json!({ "note": 2, "pourquoi": "", "relu": true }));
}

#[test]
fn par_le_mcp_un_assistant_propose_une_note_mais_ne_la_dit_pas_relue() {
    let b = reel();
    let un = |arguments: Value| json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "call",
        "arguments": { "appels": [{ "commande": "rate", "arguments": arguments }] } } });

    let r = b.mcp_role("assistant", &[
        un(json!({ "name": "trois-plans", "score": 4, "why": "Du motion design en code." })),
        un(json!({ "name": "trois-plans", "reviewed": true })),
    ]);

    assert_eq!(r[0]["result"]["structuredContent"]["resultats"][0]["reponse"]["interet"]["relu"], false, "{}", r[0]);
    assert_eq!(r[1]["result"]["structuredContent"]["erreur"]["message"], "« rate --reviewed » reste le geste de la personne : aucun rôle ne l'ouvre.", "{}", r[1]);
}
