//! Le banc d'essai : une bibliothèque jetable, la commande Rust et l'outil Node lancés dessus.
#![allow(dead_code)]
use serde_json::json;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

pub struct Banc {
    pub depot: PathBuf,
    pub videos: PathBuf,
    /// Le dossier de la page construite (ce que « npm run build » range dans web/dist).
    pub page: PathBuf,
    /// Là où vont le journal des appels et les codes des projets (sur le PC, c'est le dossier des vidéos).
    pub journal: PathBuf,
    /// Le dossier commun de la suite Studio, où l'outil publie pour le lanceur. Jetable lui aussi : aucun essai n'écrit dans le vrai.
    pub suite: PathBuf,
}

/// La page de la commande, lancée pour de vrai sur un port libre. Elle s'arrête avec le test.
pub struct Page {
    serveur: Child,
    pub port: u16,
}

pub struct Reponse {
    pub statut: u16,
    pub entetes: Vec<(String, String)>,
    pub corps: Vec<u8>,
}

impl Reponse {
    pub fn entete(&self, nom: &str) -> &str {
        self.entetes.iter().find(|(n, _)| n == nom).map(|(_, v)| v.as_str()).unwrap_or("")
    }

    pub fn texte(&self) -> String {
        String::from_utf8(self.corps.clone()).unwrap()
    }

    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.corps).unwrap_or_else(|e| panic!("{e} : {}", String::from_utf8_lossy(&self.corps)))
    }
}

impl Page {
    /// Une demande HTTP écrite à la main, pour pouvoir envoyer ce qu'un navigateur honnête n'enverrait pas.
    /// Sans en-tête « Host » donné, c'est celui de la page.
    pub fn demander(&self, methode: &str, chemin: &str, entetes: &[(&str, &str)], corps: &[u8]) -> Reponse {
        let mut demande = format!("{methode} {chemin} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n", corps.len());
        if !entetes.iter().any(|(nom, _)| nom.eq_ignore_ascii_case("host")) {
            demande += &format!("Host: 127.0.0.1:{}\r\n", self.port);
        }
        for (nom, valeur) in entetes {
            demande += &format!("{nom}: {valeur}\r\n");
        }
        let mut fil = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        fil.write_all(demande.as_bytes()).unwrap();
        fil.write_all(b"\r\n").unwrap();
        // Un refus peut fermer le fil avant d'avoir tout lu : ce qui compte est la réponse.
        let _ = fil.write_all(corps);
        let mut tout = Vec::new();
        let _ = fil.read_to_end(&mut tout);
        let coupe = tout.windows(4).position(|w| w == b"\r\n\r\n").unwrap_or_else(|| panic!("pas de réponse HTTP : {}", String::from_utf8_lossy(&tout)));
        let tete = String::from_utf8_lossy(&tout[..coupe]).to_string();
        let mut lignes = tete.lines();
        let statut = lignes.next().unwrap().split(' ').nth(1).unwrap().parse().unwrap();
        let entetes = lignes.filter_map(|l| l.split_once(':')).map(|(n, v)| (n.trim().to_lowercase(), v.trim().to_string())).collect();
        Reponse { statut, entetes, corps: tout[coupe + 4..].to_vec() }
    }

    pub fn lire(&self, chemin: &str) -> Reponse {
        self.demander("GET", chemin, &[], b"")
    }

    /// Le numéro du processus de la page.
    pub fn pid(&self) -> u32 {
        self.serveur.id()
    }

    /// Arrête la page comme la personne le fait dans son terminal (Ctrl+C) et attend sa fin. Vrai si elle finit sans erreur.
    #[cfg(unix)]
    pub fn arreter(mut self) -> bool {
        assert!(Command::new("kill").args(["-INT", &self.pid().to_string()]).status().unwrap().success());
        self.serveur.wait().unwrap().success()
    }

    /// Ce que la page envoie pour une commande : du JSON, depuis sa propre adresse.
    pub fn appeler(&self, commande: &str, arguments: serde_json::Value) -> Reponse {
        let origine = format!("http://127.0.0.1:{}", self.port);
        self.demander("POST", &format!("/api/{commande}"), &[("Content-Type", "application/json"), ("Origin", &origine)], arguments.to_string().as_bytes())
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        let _ = self.serveur.kill();
        let _ = self.serveur.wait();
    }
}

pub struct Rendu {
    pub reussie: bool,
    pub sortie: String,
    pub erreur: String,
}

/// Le réglage qui demande au banc de ne pas ajouter « --fr » : la commande, le MCP ou la page parlent alors anglais.
pub const ANGLAIS: (&str, &str) = ("BANC_ANGLAIS", "1");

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
        let b = Banc { depot: racine.join("depot"), videos: racine.join("videos"), page: racine.join("page"), journal: racine.join("journal"), suite: racine.join("suite") };
        fs::create_dir_all(&b.depot).unwrap();
        fs::create_dir_all(&b.videos).unwrap();
        b
    }

    /// Un fichier de la page construite.
    pub fn ecrire_page(&self, chemin: &str, contenu: &str) {
        fs::create_dir_all(&self.page).unwrap();
        fs::write(self.page.join(chemin), contenu).unwrap();
    }

    /// Lance le banc d'essai de l'écran (examples/banc_page.rs) sur ce dépôt et attend qu'il dise son adresse. Ce n'est pas l'outil :
    /// l'outil n'ouvre aucun port. Le banc sert aux essais ce que l'écran de la fenêtre demande au cœur, par la même porte.
    pub fn page(&self) -> Page {
        self.page_reglee(&[])
    }

    /// La page, avec des réglages de plus dans son environnement.
    pub fn page_reglee(&self, reglages: &[(&str, &str)]) -> Page {
        let mut serveur = self.avec_les_lieux(Command::new(banc_page()).args(["--port", "0"]).envs(reglages.iter().copied()))
            .stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn().unwrap();
        let mut ligne = String::new();
        BufReader::new(serveur.stdout.take().unwrap()).read_line(&mut ligne).unwrap();
        let port = ligne.trim().strip_prefix("http://127.0.0.1:").and_then(|p| p.parse().ok());
        let page = Page { serveur, port: port.unwrap_or(0) };
        assert!(port.is_some(), "la page n'a pas dit son adresse, mais : {ligne}");
        page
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

    /// Le journal des appels : une ligne JSON par appel, dans l'ordre.
    pub fn appels(&self) -> Vec<serde_json::Value> {
        fs::read_to_string(self.journal.join("appels.jsonl")).unwrap_or_default().lines().map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e} : {l}"))).collect()
    }

    /// La commande Rust, sur ce dépôt.
    pub fn commande(&self, args: &[&str]) -> Rendu {
        self.lancer(Command::new(env!("CARGO_BIN_EXE_reference")).args(args))
    }

    /// La commande Rust telle qu'elle parle d'abord : en anglais, sans le « --fr » que le banc ajoute.
    pub fn anglais(&self, args: &[&str]) -> Rendu {
        self.commande_reglee(&[ANGLAIS], args)
    }

    /// La commande Rust, avec un réglage de plus dans son environnement (par exemple un autre ffmpeg).
    pub fn commande_avec(&self, reglage: (&str, &str), args: &[&str]) -> Rendu {
        self.commande_reglee(&[reglage], args)
    }

    /// La commande Rust, avec plusieurs réglages de plus dans son environnement.
    pub fn commande_reglee(&self, reglages: &[(&str, &str)], args: &[&str]) -> Rendu {
        self.lancer(Command::new(env!("CARGO_BIN_EXE_reference")).args(args).envs(reglages.iter().copied()))
    }

    /// Un petit film fabriqué par ffmpeg, posé comme la vidéo d'une référence sur le PC.
    pub fn film(&self, nom: &str, plans: &[&str]) {
        fabriquer_film(&self.videos.join(nom).join("video.mkv"), plans);
    }

    /// Les fichiers d'un dossier, par nom.
    pub fn noms(dossier: &Path) -> Vec<String> {
        let mut noms: Vec<String> = fs::read_dir(dossier).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned()).collect();
        noms.sort();
        noms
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

    /// Le serveur MCP, branché avec ce rôle : c'est la personne qui le choisit, par SUITE_ROLE.
    pub fn mcp_role(&self, role: &str, messages: &[serde_json::Value]) -> Vec<serde_json::Value> {
        let lignes: Vec<String> = messages.iter().map(|m| m.to_string()).collect();
        self.mcp_regle(&[("SUITE_ROLE", role)], &lignes)
    }

    pub fn mcp_brut(&self, lignes: &[String]) -> Vec<serde_json::Value> {
        self.mcp_regle(&[], lignes)
    }

    /// Le serveur MCP, avec des réglages de plus dans son environnement.
    pub fn mcp_regle(&self, reglages: &[(&str, &str)], lignes: &[String]) -> Vec<serde_json::Value> {
        self.mcp_lance(&[], reglages, lignes)
    }

    /// Le serveur MCP, lancé avec des options sur sa ligne (« reference mcp --role parallaxe ») et des réglages dans son environnement.
    pub fn mcp_lance(&self, options: &[&str], reglages: &[(&str, &str)], lignes: &[String]) -> Vec<serde_json::Value> {
        let mut serveur = self.avec_les_lieux(Command::new(env!("CARGO_BIN_EXE_reference")).arg("mcp").args(options).envs(reglages.iter().copied()))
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

    fn avec_les_lieux<'a>(&self, commande: &'a mut Command) -> &'a mut Command {
        // La commande répond en anglais d'abord (C283). Les essais écrits en français la lancent avec « --fr », où qu'il soit sur la
        // ligne ; un essai qui veut l'anglais le dit par le réglage BANC_ANGLAIS, que seul le banc lit.
        if (commande.get_program() == env!("CARGO_BIN_EXE_reference") || commande.get_program() == banc_page().as_os_str()) && !commande.get_envs().any(|(cle, _)| cle == "BANC_ANGLAIS") {
            commande.arg("--fr");
        }
        // Le banc ne se présente que si l'essai le demande : ce que la machine d'essai dit d'elle ne compte pas.
        for variable in ["SUITE_IA", "SUITE_POUR", "SUITE_ROLE", "SUITE_RAISON", "SUITE_AI", "SUITE_FOR", "SUITE_REASON"] {
            if !commande.get_envs().any(|(cle, _)| cle == variable) {
                commande.env_remove(variable);
            }
        }
        if !commande.get_envs().any(|(cle, _)| cle == "REFERENCES_JOURNAL") {
            commande.env("REFERENCES_JOURNAL", &self.journal);
        }
        if !commande.get_envs().any(|(cle, _)| cle == "SUITE_DOSSIER") {
            commande.env("SUITE_DOSSIER", &self.suite);
        }
        commande.env("REFERENCES_DEPOT", &self.depot).env("REFERENCES_VIDEOS", &self.videos).env("REFERENCES_PAGE", &self.page)
    }

    fn lancer(&self, commande: &mut Command) -> Rendu {
        let r = self.avec_les_lieux(commande).output().unwrap();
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

/// Le faux programme qui note ses arguments dans FAUX_VU : il tient lieu du reg.exe de Windows et du navigateur. Pas sous Windows.
/// Le banc d'essai de l'écran, que « cargo test » construit avec les exemples, à côté du programme.
pub fn banc_page() -> std::path::PathBuf {
    Path::new(env!("CARGO_BIN_EXE_reference")).with_file_name("examples").join(format!("banc_page{}", std::env::consts::EXE_SUFFIX))
}

pub fn faux_note() -> String {
    format!("{}/../../test/faux/note", env!("CARGO_MANIFEST_DIR"))
}

/// Le faux yt-dlp : un script sh qui écrit ce que le vrai écrirait, sans réseau. Il ne tourne pas sous Windows.
pub fn faux_yt_dlp() -> String {
    format!("{}/../../test/faux/yt-dlp", env!("CARGO_MANIFEST_DIR"))
}

/// Une bibliothèque vide avec son modèle de fiche, un film prêt à être « téléchargé », et le faux yt-dlp.
pub struct FauxYtDlp {
    pub b: Banc,
    pub film: String,
    vu: String,
}

impl FauxYtDlp {
    /// Rien sans ffmpeg : c'est lui qui fabrique le film et découpe les images.
    pub fn nouveau() -> Option<FauxYtDlp> {
        if !ffmpeg() {
            return None;
        }
        let b = Banc::nouveau();
        b.ecrire("references/_modele/style.md", &fs::read_to_string(format!("{}/../../references/_modele/style.md", env!("CARGO_MANIFEST_DIR"))).unwrap());
        let racine = b.videos.parent().unwrap().to_path_buf();
        fabriquer_film(&racine.join("film.mkv"), &["color=black:s=320x240:r=10:d=2", "color=white:s=320x240:r=10:d=2", "smptebars=s=320x240:r=10:d=2"]);
        Some(FauxYtDlp { film: racine.join("film.mkv").display().to_string(), vu: racine.join("appels.txt").display().to_string(), b })
    }

    /// La commande, avec le faux yt-dlp réglé pour ce cas (FAUX_ERREUR, FAUX_SANS_SOUS_TITRES, FAUX_FICHE, FAUX_LISTE…).
    pub fn commande(&self, faux: &[(&str, &str)], args: &[&str]) -> Rendu {
        let yt_dlp = faux_yt_dlp();
        let mut reglages = vec![("YT_DLP", yt_dlp.as_str()), ("FAUX_FILM", self.film.as_str()), ("FAUX_VU", self.vu.as_str())];
        reglages.extend_from_slice(faux);
        self.b.commande_reglee(&reglages, args)
    }

    /// La réponse en JSON d'une commande qui doit réussir.
    pub fn json(&self, faux: &[(&str, &str)], args: &[&str]) -> serde_json::Value {
        let r = self.commande(faux, &[args, &["--json"]].concat());
        assert!(r.reussie, "{}", r.erreur);
        serde_json::from_str(&r.sortie).unwrap_or_else(|e| panic!("{e} : {}", r.sortie))
    }

    /// Ce que yt-dlp a été appelé à faire, dans l'ordre : « liste <lien> », « video <lien> » ou « textes <lien> ».
    pub fn appels(&self) -> Vec<String> {
        fs::read_to_string(&self.vu).unwrap_or_default().lines().map(String::from).collect()
    }
}

/// Un petit film fabriqué par ffmpeg : des images de synthèse qui se suivent.
pub fn fabriquer_film(fichier: &Path, plans: &[&str]) {
    fs::create_dir_all(fichier.parent().unwrap()).unwrap();
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg.args(["-v", "error"]);
    for plan in plans {
        ffmpeg.args(["-f", "lavfi", "-i", plan]);
    }
    let r = ffmpeg.args(["-filter_complex", &format!("concat=n={}[v]", plans.len()), "-map", "[v]", "-c:v", "mpeg4", "-y"]).arg(fichier).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
}

/// Une image d'essai fabriquée par ffmpeg (un aplat rouge), dans ce dossier, créé au besoin. Rend son chemin.
pub fn fabriquer_image(dossier: &Path, nom: &str, taille: &str) -> String {
    fs::create_dir_all(dossier).unwrap();
    let fichier = dossier.join(nom);
    let r = Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", &format!("color=red:s={taille}"), "-frames:v", "1", "-y"]).arg(&fichier).output().unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    fichier.display().to_string()
}

/// ffmpeg est-il sur cette machine ? Les essais qui découpent un vrai film sautent sans lui.
pub fn ffmpeg() -> bool {
    Command::new("ffmpeg").arg("-version").output().is_ok_and(|r| r.status.success())
}

/// Node, s'il est sur cette machine et tant que l'outil Node existe : la comparaison s'éteint avec lui.
pub fn node() -> Option<PathBuf> {
    if !outil_node().exists() {
        return None;
    }
    let node = PathBuf::from(std::env::var("NODE").unwrap_or_else(|_| "node".into()));
    Command::new(&node).arg("--version").output().ok().filter(|r| r.status.success()).map(|_| node)
}

/// Le faux gallery-dl : un script sh qui écrit ce que le vrai écrirait pour un tableau, sans réseau. Il ne tourne pas sous Windows.
pub fn faux_gallery_dl() -> String {
    format!("{}/../../test/faux/gallery-dl", env!("CARGO_MANIFEST_DIR"))
}

/// Un petit site d'essai, sur cette machine : il sert une image sous « /images/… », une image annoncée trop lourde, une autre
/// trop lourde sans le dire, une image perdue (404), et pour le reste une page qui n'est pas une image.
pub struct Site {
    pub adresse: String,
    vues: Arc<Mutex<Vec<String>>>,
}

impl Site {
    pub fn nouveau(image: Vec<u8>) -> Site {
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = format!("http://{}", ecoute.local_addr().unwrap());
        let vues = Arc::new(Mutex::new(Vec::new()));
        let notees = vues.clone();
        std::thread::spawn(move || {
            for fil in ecoute.incoming().flatten() {
                let mut demande = BufReader::new(fil);
                let (mut premiere, mut ligne) = (String::new(), String::new());
                let _ = demande.read_line(&mut premiere);
                while demande.read_line(&mut ligne).is_ok_and(|lus| lus > 2) {
                    ligne.clear();
                }
                let chemin = premiere.split(' ').nth(1).unwrap_or("").to_string();
                notees.lock().unwrap().push(chemin.clone());
                let (statut, genre, taille, corps): (&str, &str, Option<usize>, Vec<u8>) = match chemin.as_str() {
                    c if c.starts_with("/images/") => ("200 OK", "image/png", Some(image.len()), image.clone()),
                    "/lourde.png" => ("200 OK", "image/png", Some(50_000_000), b"x".to_vec()),
                    "/sans-taille.png" => ("200 OK", "image/png", None, vec![0; 31_000_000]),
                    "/perdue.png" => ("404 Not Found", "image/png", Some(0), Vec::new()),
                    _ => ("200 OK", "text/html; charset=utf-8", Some(15), b"<p>une page</p>".to_vec()),
                };
                let taille = taille.map(|t| format!("Content-Length: {t}\r\n")).unwrap_or_default();
                let mut fil = demande.into_inner();
                // Celui qui demande peut raccrocher avant la fin (une image trop lourde) : ce n'est pas une panne du site.
                let _ = fil.write_all(format!("HTTP/1.1 {statut}\r\nContent-Type: {genre}\r\n{taille}Connection: close\r\n\r\n").as_bytes()).and_then(|()| fil.write_all(&corps));
            }
        });
        Site { adresse, vues }
    }

    /// Ce qu'on lui a demandé, dans l'ordre : les chemins.
    pub fn vues(&self) -> Vec<String> {
        self.vues.lock().unwrap().clone()
    }
}

/// Ce qu'on a demandé au faux Commons : le chemin, les réglages de la demande, et le nom que l'outil s'est donné.
#[derive(Clone)]
pub struct Demande {
    pub chemin: String,
    reglages: Vec<(String, String)>,
    pub agent: String,
}

impl Demande {
    /// Un réglage de la demande (« gsrsearch », « pageids »…), vide s'il n'est pas donné.
    pub fn q(&self, cle: &str) -> &str {
        self.reglages.iter().find(|(c, _)| c == cle).map_or("", |(_, v)| v.as_str())
    }
}

/// Un faux Wikimedia Commons, sur cette machine : la recherche d'un élément, les fiches par numéro, les images réduites.
/// Quatre fichiers répondent à toute recherche : deux photos (11, 12), une carte postale en TIFF (13), un PDF (14).
/// Trois autres ne se trouvent que par leur numéro : le 15, dont l'image réduite est perdue ; le 16, dont la page n'est pas une
/// adresse du web ; le 17, dont l'image réduite n'en est pas une non plus. Les mots « rien », « panne », « refus » et « erreur » jouent ces cas.
pub struct Commons {
    /// L'adresse à donner à l'outil, dans la variable COMMONS.
    pub api: String,
    site: String,
    demandes: Arc<Mutex<Vec<Demande>>>,
}

/// Comme « encodeURIComponent » : ce que Commons fait des noms de fichiers dans ses adresses.
fn encode(texte: &str) -> String {
    texte.bytes().map(|c| if c.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&c) { (c as char).to_string() } else { format!("%{c:02X}") }).collect()
}

fn decode(texte: &str, plus: bool) -> String {
    let (mut octets, mut reste) = (Vec::new(), texte.as_bytes());
    while let Some((&c, suite)) = reste.split_first() {
        match (c, suite.get(..2).and_then(|h| u8::from_str_radix(&String::from_utf8_lossy(h), 16).ok())) {
            (b'%', Some(octet)) => {
                octets.push(octet);
                reste = &suite[2..];
            }
            _ => {
                octets.push(if plus && c == b'+' { b' ' } else { c });
                reste = suite;
            }
        }
    }
    String::from_utf8_lossy(&octets).into_owned()
}

/// La page d'un fichier sur le vrai Commons : c'est elle qui est notée comme origine d'une photo.
pub fn page_commons(fichier: &str) -> String {
    format!("https://commons.wikimedia.org/wiki/File:{}", encode(fichier))
}

impl Commons {
    /// « image » : ce que le faux sert comme image réduite, quel que soit le fichier.
    pub fn nouveau(image: Vec<u8>) -> Commons {
        // Rendues dans le désordre, comme Commons : c'est « index » qui donne le rang d'une recherche.
        // Le numéro, le fichier, son genre, sa largeur, sa hauteur, son auteur et sa licence tels que Commons les écrit.
        type Fichier = (u64, &'static str, &'static str, u32, u32, Option<&'static str>, Option<&'static str>);
        const FICHES: [Fichier; 7] = [
            (13, "Carte postale de 1910.tif", "image/tiff", 1500, 960, None, Some("Public domain")),
            (14, "Plan du phare.pdf", "application/pdf", 1240, 1754, None, None),
            (11, "Le phare vu de la jetée.jpg", "image/jpeg", 4000, 3000, Some("<a href=\"//commons.wikimedia.org/wiki/User:Tessier\" title=\"User:Tessier\">M. Tessier</a>"), Some("CC BY-SA 4.0")),
            (12, "Phare, côté port.png", "image/png", 2400, 1600, Some("P.&nbsp;Varenne\n"), Some("CC BY-SA 3.0")),
            (15, "Quai sans image.jpg", "image/jpeg", 800, 600, Some("L. Brun"), Some("CC0")),
            (16, "Page tordue.jpg", "image/jpeg", 800, 600, Some("L. Brun"), Some("CC0")),
            (17, "Image tordue.jpg", "image/jpeg", 800, 600, Some("L. Brun"), Some("CC0")),
        ];
        const RANG: [u64; 4] = [11, 12, 13, 14];
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let site = format!("http://{}", ecoute.local_addr().unwrap());
        let demandes = Arc::new(Mutex::new(Vec::new()));
        let (notees, base) = (demandes.clone(), site.clone());
        std::thread::spawn(move || {
            for fil in ecoute.incoming().flatten() {
                let mut demande = BufReader::new(fil);
                let (mut premiere, mut ligne, mut agent) = (String::new(), String::new(), String::new());
                let _ = demande.read_line(&mut premiere);
                while demande.read_line(&mut ligne).is_ok_and(|lus| lus > 2) {
                    if let Some((nom, valeur)) = ligne.split_once(':') && nom.eq_ignore_ascii_case("user-agent") {
                        agent = valeur.trim().to_string();
                    }
                    ligne.clear();
                }
                let cible = premiere.split(' ').nth(1).unwrap_or("");
                let (chemin, suite) = cible.split_once('?').unwrap_or((cible, ""));
                let reglages: Vec<(String, String)> = suite.split('&').filter_map(|paire| paire.split_once('=')).map(|(c, v)| (decode(c, true), decode(v, true))).collect();
                let vu = Demande { chemin: decode(chemin, false), reglages, agent };
                notees.lock().unwrap().push(vu.clone());
                let (statut, genre, corps): (&str, &str, Vec<u8>) = match (vu.chemin.as_str(), vu.q("gsrsearch")) {
                    (c, _) if c.starts_with("/reduites/") && !c.contains("Quai sans image") => ("200 OK", "image/png", image.clone()),
                    ("/w/api.php", "refus") => ("403 Forbidden", "text/plain", b"qui es-tu ?".to_vec()),
                    ("/w/api.php", "erreur") => ("200 OK", "application/json", json!({ "error": { "code": "internal", "info": "la recherche est fermée" } }).to_string().into_bytes()),
                    ("/w/api.php", mots) if mots != "panne" => {
                        let voulues: Vec<u64> = match (vu.q("pageids"), mots) {
                            ("", "rien") => Vec::new(),
                            ("", _) => RANG.to_vec(),
                            (numeros, _) => numeros.split('|').filter_map(|n| n.parse().ok()).collect(),
                        };
                        let mut pages: Vec<serde_json::Value> = FICHES.iter().filter(|f| voulues.contains(&f.0)).map(|&(id, fichier, mime, largeur, hauteur, auteur, licence)| {
                            let mut meta = serde_json::Map::new();
                            meta.extend(auteur.map(|a| ("Artist".to_string(), json!({ "value": a }))));
                            meta.extend(licence.map(|l| ("LicenseShortName".to_string(), json!({ "value": l }))));
                            let mut page = json!({ "pageid": id, "ns": 6, "title": format!("File:{fichier}"), "imageinfo": [{
                                "width": largeur, "height": hauteur, "mime": mime, "url": format!("{base}/originaux/{}", encode(fichier)),
                                "thumburl": if id == 17 { "file:///C:/Windows/win.ini".to_string() } else { format!("{base}/reduites/{}px-{}.png", vu.q("iiurlwidth"), encode(fichier)) },
                                "descriptionurl": if id == 16 { "javascript:alert(1)".to_string() } else { page_commons(&fichier.replace(' ', "_")) }, "extmetadata": meta,
                            }] });
                            if !vu.q("generator").is_empty() {
                                page["index"] = json!(RANG.iter().position(|r| *r == id).map_or(0, |rang| rang + 1));
                            }
                            page
                        }).collect();
                        pages.extend(voulues.iter().filter(|id| !FICHES.iter().any(|f| f.0 == **id)).map(|id| json!({ "pageid": id, "missing": true })));
                        let reponse = if pages.is_empty() { json!({ "batchcomplete": true }) } else { json!({ "batchcomplete": true, "query": { "pages": pages } }) };
                        ("200 OK", "application/json", reponse.to_string().into_bytes())
                    }
                    // Une panne qui répond quand même du JSON : c'est le code de la réponse qui dit la panne.
                    _ => ("503 Service Unavailable", "application/json", json!({ "batchcomplete": true }).to_string().into_bytes()),
                };
                let mut fil = demande.into_inner();
                let _ = fil.write_all(format!("HTTP/1.1 {statut}\r\nContent-Type: {genre}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corps.len()).as_bytes()).and_then(|()| fil.write_all(&corps));
            }
        });
        Commons { api: format!("{site}/w/api.php"), site, demandes }
    }

    /// Ce qu'on lui a demandé, dans l'ordre.
    pub fn demandes(&self) -> Vec<Demande> {
        self.demandes.lock().unwrap().clone()
    }

    /// L'adresse de l'image réduite d'un fichier, à cette largeur.
    pub fn reduite(&self, largeur: u32, fichier: &str) -> String {
        format!("{}/reduites/{largeur}px-{}.png", self.site, encode(fichier))
    }
}
