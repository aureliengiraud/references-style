//! Le banc d'essai : une bibliothèque jetable, la commande Rust et l'outil Node lancés dessus.
#![allow(dead_code)]
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

pub struct Banc {
    pub depot: PathBuf,
    pub videos: PathBuf,
}

pub struct Rendu {
    pub reussie: bool,
    pub sortie: String,
    pub erreur: String,
}

static NUMERO: AtomicU32 = AtomicU32::new(0);

impl Banc {
    /// Un dépôt avec son dossier « references », encore sans fiche.
    pub fn nouveau() -> Banc {
        let b = Banc::vide();
        fs::create_dir_all(b.depot.join("references")).unwrap();
        b
    }

    /// Un dossier qui n'est pas une bibliothèque.
    pub fn vide() -> Banc {
        let racine = std::env::temp_dir().join(format!("reference-banc-{}-{}", std::process::id(), NUMERO.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&racine);
        let b = Banc { depot: racine.join("depot"), videos: racine.join("videos") };
        fs::create_dir_all(&b.depot).unwrap();
        fs::create_dir_all(&b.videos).unwrap();
        b
    }

    pub fn fiche(&self, nom: &str, json: &str) {
        self.ecrire(&format!("references/{nom}/reference.json"), json);
    }

    pub fn ecrire(&self, chemin: &str, contenu: &str) {
        let fichier = self.depot.join(chemin);
        fs::create_dir_all(fichier.parent().unwrap()).unwrap();
        fs::write(fichier, contenu).unwrap();
    }

    pub fn lire(&self, chemin: &str) -> String {
        fs::read_to_string(self.depot.join(chemin)).unwrap()
    }

    pub fn json(&self, chemin: &str) -> serde_json::Value {
        serde_json::from_str(&self.lire(chemin)).unwrap()
    }

    /// La commande Rust, sur ce dépôt.
    pub fn commande(&self, args: &[&str]) -> Rendu {
        self.lancer(Command::new(env!("CARGO_BIN_EXE_reference")).args(args))
    }

    /// L'outil Node, sur ce même dépôt.
    pub fn node(&self, node: &Path, args: &[&str]) -> Rendu {
        self.lancer(Command::new(node).arg(outil_node()).args(args))
    }

    /// Le serveur MCP de la commande : les messages entrent un par ligne, puis l'entrée se ferme ; rend ses réponses.
    pub fn mcp(&self, messages: &[serde_json::Value]) -> Vec<serde_json::Value> {
        let lignes: Vec<String> = messages.iter().map(|m| m.to_string()).collect();
        self.mcp_brut(&lignes)
    }

    pub fn mcp_brut(&self, lignes: &[String]) -> Vec<serde_json::Value> {
        use std::io::Write;
        use std::process::Stdio;
        let mut serveur = Command::new(env!("CARGO_BIN_EXE_reference")).arg("mcp")
            .env("REFERENCES_DEPOT", &self.depot).env("REFERENCES_VIDEOS", &self.videos)
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let mut entree = serveur.stdin.take().unwrap();
        for ligne in lignes {
            writeln!(entree, "{ligne}").unwrap();
        }
        drop(entree);
        let r = serveur.wait_with_output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        String::from_utf8(r.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e} : {l}"))).collect()
    }

    fn lancer(&self, commande: &mut Command) -> Rendu {
        let r = commande.env("REFERENCES_DEPOT", &self.depot).env("REFERENCES_VIDEOS", &self.videos).output().unwrap();
        Rendu { reussie: r.status.success(), sortie: String::from_utf8(r.stdout).unwrap(), erreur: String::from_utf8(r.stderr).unwrap() }
    }
}

impl Drop for Banc {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.depot.parent().unwrap());
    }
}

fn outil_node() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../outil/reference.mjs")
}

/// Node, s'il est sur cette machine et tant que l'outil Node existe : la comparaison s'éteint avec lui.
pub fn node() -> Option<PathBuf> {
    if !outil_node().exists() {
        return None;
    }
    let node = PathBuf::from(std::env::var("NODE").unwrap_or_else(|_| "node".into()));
    Command::new(&node).arg("--version").output().ok().filter(|r| r.status.success()).map(|_| node)
}
