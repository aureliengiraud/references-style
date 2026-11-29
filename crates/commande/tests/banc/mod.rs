//! Le banc d'essai : une bibliothèque jetable, la commande Rust et l'outil Node lancés dessus.
#![allow(dead_code)]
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
        let b = Banc { depot: racine.join("depot"), videos: racine.join("videos"), page: racine.join("page") };
        fs::create_dir_all(&b.depot).unwrap();
        fs::create_dir_all(&b.videos).unwrap();
        b
    }

    /// Un fichier de la page construite.
    pub fn ecrire_page(&self, chemin: &str, contenu: &str) {
        fs::create_dir_all(&self.page).unwrap();
        fs::write(self.page.join(chemin), contenu).unwrap();
    }

    /// Lance « reference ui » sur ce dépôt et attend qu'elle dise son adresse.
    pub fn page(&self) -> Page {
        let mut serveur = self.avec_les_lieux(Command::new(env!("CARGO_BIN_EXE_reference")).args(["ui", "--port", "0"]))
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

    /// La commande Rust, sur ce dépôt.
    pub fn commande(&self, args: &[&str]) -> Rendu {
        self.lancer(Command::new(env!("CARGO_BIN_EXE_reference")).args(args))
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

    pub fn mcp_brut(&self, lignes: &[String]) -> Vec<serde_json::Value> {
        let mut serveur = self.avec_les_lieux(Command::new(env!("CARGO_BIN_EXE_reference")).arg("mcp"))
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
