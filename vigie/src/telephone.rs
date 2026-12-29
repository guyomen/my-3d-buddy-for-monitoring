//! Le téléphone : une page web servie sur le réseau de la maison, pour voir le PC et faire parler la vigie. Éteint au départ.
//! La fenêtre « Téléphone… » l'allume, montre le QR code, et permet de répondre.
use crate::annonces;
use crate::commun::ouvrir;
use crate::fenetres::Bureau;
use crate::moniteur::Vue;
use crate::serveur::{Demande, Ecoute, Reponse};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::net::{IpAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};

const FENETRE: &str = "telephone";
const FICHIER: &str = "telephone.json";
const PORT: u16 = 8765;
const TEXTE_MAX: usize = 140; // caractères : avec le nom et les boutons, la bulle doit tenir au-dessus du personnage
const NOM_MAX: usize = 16;
const RETENUS: usize = 30; // messages
const EN_ATTENTE_MAX: usize = 3; // au-delà, elle parlerait sans s'arrêter

/// Ce que le téléphone voit du PC. Ni les programmes ouverts, ni le nom d'un modèle 3D.
const PARTAGE: [&str; 7] = ["t", "etat", "problemes", "chaleur", "mesures", "releve", "phrase"];

macro_rules! pages {
    ($($nom:literal),* $(,)?) => { [$(($nom, include_bytes!(concat!("../../pages/", $nom)) as &[u8])),*] };
}
/// Tout ce qu'on peut télécharger, et rien d'autre. Ces pages sont publiques : le code n'est demandé que pour les données.
const PAGES: [(&str, &[u8]); 14] = pages![
    "mobile.html",
    "mobile.css",
    "style.css",
    "icone.png",
    "js/mobile.js",
    "js/cartes.js",
    "js/dessin.js",
    "js/dom.js",
    "js/format.js",
    "js/humeurs.js",
    "js/personnage.js",
    "js/personnages/aurelie.js",
    "js/personnages/gabie.js",
    "js/personnages/miku.js",
];
/// Importé par personnage.js, mais il parle à l'application : sur le téléphone, il n'y a pas de modèle 3D à lire.
const SOURCE: (&str, &[u8]) = ("js/source.js", b"export const lireModele = async () => { throw new Error(); };\n");

// ---------------------------------------------------------------- la conversation

#[derive(Clone, Serialize)]
struct Message {
    id: u64,
    du_pc: bool,
    nom: String,
    texte: String,
    /// Telle que la page la nomme ; vide si elle dit seulement le texte.
    action: String,
    t: f64,
    /// La vigie l'a dit.
    dit: bool,
}

/// Rien sur le disque : quitter la vigie l'oublie.
struct Conversation {
    prochain: u64,
    messages: VecDeque<Message>,
}

static CONVERSATION: Mutex<Conversation> = Mutex::new(Conversation { prochain: 1, messages: VecDeque::new() });

impl Conversation {
    fn noter(&mut self, du_pc: bool, nom: &str, texte: &str, action: &str) -> u64 {
        let (id, t) = (self.prochain, SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()));
        self.prochain += 1;
        let (nom, texte, action) = (nom.into(), texte.into(), action.into());
        self.messages.push_back(Message { id, du_pc, nom, texte, action, t, dit: false });
        while self.messages.len() > RETENUS {
            self.messages.pop_front();
        }
        id
    }

    fn en_attente(&self) -> usize {
        self.messages.iter().filter(|m| !m.du_pc && !m.dit).count()
    }

    fn est_dit(&mut self, id: u64) {
        self.messages.iter_mut().filter(|m| m.id == id).for_each(|m| m.dit = true);
    }
}

/// La vigie vient de montrer ce message.
pub fn est_dit(id: u64) {
    ouvrir(&CONVERSATION).est_dit(id);
}

/// Ce qu'envoie la page du téléphone.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Envoi {
    nom: String,
    texte: String,
    action: String,
}

impl Envoi {
    /// `Err` : ce qu'il faut répondre à la page.
    fn verifier(corps: &[u8]) -> Result<(Self, &'static str), &'static str> {
        let envoi: Envoi = serde_json::from_slice(corps).map_err(|_| "Je n'ai pas compris ce message.")?;
        let (nom, texte) = (annonces::nettoyer(&envoi.nom), annonces::nettoyer(&envoi.texte));
        if nom.chars().count() > NOM_MAX || texte.chars().count() > TEXTE_MAX {
            return Err("C'est trop long pour ma bulle !");
        }
        let mouvement = annonces::a_distance(&envoi.action).ok_or("Ça, je ne le fais pas à distance.")?;
        if texte.is_empty() && mouvement.is_empty() {
            return Err("Il me faut quelque chose à dire !");
        }
        Ok((Envoi { nom, texte, action: envoi.action }, mouvement))
    }

    fn a_dire(&self) -> String {
        match (self.nom.is_empty(), self.texte.is_empty()) {
            (true, _) => self.texte.clone(),
            (false, true) => format!("De la part de {} !", self.nom),
            (false, false) => format!("{} : {}", self.nom, self.texte),
        }
    }
}

fn recevoir(corps: &[u8]) -> Result<(), (u16, &'static str)> {
    let (envoi, mouvement) = Envoi::verifier(corps).map_err(|raison| (400, raison))?;
    let mut conversation = ouvrir(&CONVERSATION);
    if conversation.en_attente() >= EN_ATTENTE_MAX {
        return Err((429, "Doucement ! J'ai encore des messages à dire."));
    }
    let id = conversation.noter(false, &envoi.nom, &envoi.texte, &envoi.action);
    if !annonces::transmettre(id, &envoi.a_dire(), mouvement) {
        conversation.messages.pop_back();
        return Err((429, "J'ai trop de choses à dire, réessaie dans un moment."));
    }
    Ok(())
}

// ---------------------------------------------------------------- ce que le serveur répond

/// Compare tout, même après une différence : le temps de réponse n'apprend rien sur le code.
fn meme_code(donne: &str, attendu: &str) -> bool {
    let ecart = donne.bytes().zip(attendu.bytes()).fold(0, |ecart, (a, b)| ecart | (a ^ b));
    !attendu.is_empty() && donne.len() == attendu.len() && ecart == 0
}

fn genre(nom: &str) -> &'static str {
    match nom.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("png") => "image/png",
        _ => "text/javascript; charset=utf-8",
    }
}

fn repondre_a(demande: &Demande, code: &str, etat: impl FnOnce() -> Value) -> Reponse {
    let refus = |statut, raison: &str| Reponse::json(statut, &json!({ "erreur": raison }));
    let chemin = demande.chemin.trim_start_matches('/');
    if !chemin.starts_with("api/") {
        let nom = if chemin.is_empty() { "mobile.html" } else { chemin };
        let page = PAGES.iter().chain([&SOURCE]).find(|(page, _)| *page == nom && demande.methode == "GET");
        return page.map_or_else(
            || refus(404, "Il n'y a rien ici."),
            |(nom, octets)| Reponse { statut: 200, genre: genre(nom), corps: octets.to_vec() },
        );
    }
    if !meme_code(&demande.code, code) {
        return refus(401, "Ce code n'est pas, ou plus, le bon.");
    }
    match (demande.methode.as_str(), chemin) {
        ("GET", "api/etat") => Reponse::json(200, &etat()),
        ("POST", "api/message") => match recevoir(&demande.corps) {
            Ok(()) => Reponse::json(200, &etat()),
            Err((statut, raison)) => refus(statut, raison),
        },
        _ => refus(404, "Il n'y a rien ici."),
    }
}

fn etat_partage(instantane: Value, choix: (&str, bool)) -> Value {
    let (personnage, en_3d) = choix;
    let mut etat: serde_json::Map<String, Value> = match instantane {
        Value::Object(tout) => tout.into_iter().filter(|(cle, _)| PARTAGE.contains(&cle.as_str())).collect(),
        _ => Default::default(),
    };
    // Les modèles 3D restent sur le PC
    etat.insert("personnage".into(), if en_3d { "gabie" } else { personnage }.into());
    etat.insert("messages".into(), json!(ouvrir(&CONVERSATION).messages));
    etat.into()
}

// ---------------------------------------------------------------- allumer, éteindre

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
struct Reglage {
    actif: bool,
    port: u16,
    code: String,
}

impl Default for Reglage {
    fn default() -> Self {
        Reglage { actif: false, port: PORT, code: String::new() }
    }
}

impl Reglage {
    fn lire(dossier: &Path) -> Self {
        let texte = fs::read_to_string(dossier.join(FICHIER)).ok();
        texte.and_then(|texte| serde_json::from_str(&texte).ok()).unwrap_or_default()
    }

    fn garder(&self, dossier: &Path) -> io::Result<()> {
        fs::write(dossier.join(FICHIER), serde_json::to_string(self)?)
    }
}

/// Impossible à deviner : 128 bits tirés par Windows.
fn nouveau_code() -> Result<String, String> {
    let mut hasard = [0u8; 16];
    getrandom::fill(&mut hasard).map_err(|e| format!("Windows ne me donne pas de code : {e}"))?;
    Ok(hasard.iter().map(|o| format!("{o:02x}")).collect())
}

pub struct Telephone {
    dossier: PathBuf,
    reglage: Mutex<Reglage>,
    ecoute: Mutex<Option<Ecoute>>,
    erreur: Mutex<Option<String>>,
}

impl Telephone {
    fn regler(&self, app: &AppHandle, changer: impl FnOnce(&mut Reglage)) -> Result<(), String> {
        let voulu = {
            let mut reglage = ouvrir(&self.reglage);
            let mut nouveau = reglage.clone();
            changer(&mut nouveau);
            if nouveau.code.is_empty() {
                nouveau.code = nouveau_code()?;
            }
            nouveau.garder(&self.dossier).map_err(|e| format!("Impossible d'écrire {FICHIER} : {e}"))?;
            *reglage = nouveau.clone();
            nouveau
        };
        self.appliquer(app, &voulu);
        Ok(())
    }

    fn appliquer(&self, app: &AppHandle, voulu: &Reglage) {
        let mut ecoute = ouvrir(&self.ecoute);
        if !voulu.actif {
            *ecoute = None;
        }
        if voulu.actif == ecoute.is_some() {
            *ouvrir(&self.erreur) = None;
            return;
        }
        let app = app.clone();
        let essai = Ecoute::ouvrir(voulu.port, move |demande| {
            let code = ouvrir(&app.state::<Telephone>().reglage).code.clone();
            repondre_a(&demande, &code, || {
                let choix = ouvrir(&app.state::<Bureau>().choix).clone();
                let instantane = serde_json::to_value(app.state::<Vue>().instantane()).unwrap_or_default();
                etat_partage(instantane, (&choix.personnage, choix.en_3d()))
            })
        });
        let raison = |e| format!("Je ne peux pas ouvrir le port {} : {e}", voulu.port);
        let (ouverte, erreur) = match essai {
            Ok(ouverte) => (Some(ouverte), None),
            Err(e) => (None, Some(raison(e))),
        };
        *ecoute = ouverte;
        *ouvrir(&self.erreur) = erreur;
    }
}

pub fn demarrer(app: &AppHandle, dossier: &Path) {
    let reglage = Reglage::lire(dossier);
    app.manage(Telephone {
        dossier: dossier.into(),
        reglage: Mutex::new(reglage.clone()),
        ecoute: Mutex::new(None),
        erreur: Mutex::new(None),
    });
    if reglage.actif && !reglage.code.is_empty() {
        app.state::<Telephone>().appliquer(app, &reglage);
    }
}

/// L'adresse du PC sur son réseau : celle par où il sortirait. Rien n'est envoyé.
fn adresse() -> Option<IpAddr> {
    let sonde = UdpSocket::bind("0.0.0.0:0").ok()?;
    sonde.connect("192.0.2.1:9").ok()?; // une adresse réservée aux exemples
    sonde.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_unspecified() && !ip.is_loopback())
}

// ---------------------------------------------------------------- la fenêtre et ses commandes

#[derive(Serialize)]
pub struct Fiche {
    actif: bool,
    /// Le code est après le « # » : le navigateur ne l'envoie pas en demandant la page.
    lien: Option<String>,
    /// Une image SVG.
    qr: Option<String>,
    erreur: Option<String>,
    messages: Vec<Message>,
}

pub fn montrer(app: &AppHandle) {
    let app = app.clone();
    // Comme pour les mesures : sous Windows, créer une fenêtre depuis un code synchrone bloque l'application
    tauri::async_runtime::spawn(async move {
        if let Some(f) = app.get_webview_window(FENETRE) {
            let _ = f.unminimize().and_then(|()| f.set_focus());
            return;
        }
        let fenetre = WebviewWindowBuilder::new(&app, FENETRE, WebviewUrl::App("telephone.html".into()))
            .title("La vigie sur le téléphone")
            .inner_size(520.0, 720.0)
            .min_inner_size(380.0, 400.0)
            .center()
            .always_on_top(true) // comme le personnage, sinon il la cacherait
            .build();
        if let Err(e) = fenetre {
            eprintln!("fenêtre du téléphone : {e}");
        }
    });
}

#[tauri::command]
pub fn lire_telephone(telephone: State<'_, Telephone>) -> Fiche {
    let reglage = ouvrir(&telephone.reglage).clone();
    let ouvert = ouvrir(&telephone.ecoute).is_some();
    let lien = adresse().filter(|_| ouvert).map(|ip| format!("http://{ip}:{}/#{}", reglage.port, reglage.code));
    let qr = lien.as_ref().and_then(|lien| qrcode::QrCode::new(lien).ok());
    Fiche {
        actif: reglage.actif,
        qr: qr.map(|qr| qr.render::<qrcode::render::svg::Color>().min_dimensions(220, 220).build()),
        lien,
        erreur: ouvrir(&telephone.erreur).clone(),
        messages: ouvrir(&CONVERSATION).messages.iter().cloned().collect(),
    }
}

#[tauri::command]
pub async fn activer_telephone(actif: bool, app: AppHandle) -> Result<(), String> {
    app.state::<Telephone>().regler(&app, |r| r.actif = actif)
}

/// Les téléphones déjà reliés devront lire le nouveau QR code.
#[tauri::command]
pub async fn changer_code(app: AppHandle) -> Result<(), String> {
    app.state::<Telephone>().regler(&app, |r| r.code.clear())
}

/// Depuis la bulle, ou depuis la fenêtre.
#[tauri::command]
pub fn repondre(texte: String) {
    let texte = annonces::nettoyer(&texte);
    if !texte.is_empty() {
        ouvrir(&CONVERSATION).noter(true, "", &texte, "");
        annonces::est_repondu();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demande(methode: &str, chemin: &str, code: &str, corps: &str) -> Demande {
        Demande { methode: methode.into(), chemin: chemin.into(), code: code.into(), corps: corps.into() }
    }

    #[test]
    fn sans_le_code_on_ne_voit_que_la_page() {
        let statut =
            |methode, chemin, code| repondre_a(&demande(methode, chemin, code, "{}"), "secret", || json!({})).statut;
        assert_eq!((statut("GET", "/", ""), statut("GET", "/js/mobile.js", "")), (200, 200));
        for code in ["", "secre", "secret2", "Secret"] {
            assert_eq!((statut("GET", "/api/etat", code), statut("POST", "/api/message", code)), (401, 401), "{code}");
        }
        assert_eq!((statut("GET", "/api/etat", "secret"), statut("GET", "/api/autre", "secret")), (200, 404));
        for chemin in ["/reglages.html", "/../vigie/Cargo.toml", "/js/", "/js/compagnon.js"] {
            assert_eq!(statut("GET", chemin, "secret"), 404, "{chemin}");
        }
        assert!(!meme_code("", "")); // pas encore de code : personne n'entre
    }

    #[test]
    fn la_page_a_tout_ce_qu_elle_importe() {
        for (nom, octets) in PAGES.iter().filter(|(nom, _)| nom.ends_with(".js")) {
            let dossier = nom.rsplit_once('/').unwrap().0;
            for ligne in std::str::from_utf8(octets).unwrap().lines().filter(|l| l.starts_with("import ")) {
                let importe = ligne.split('"').nth(1).unwrap();
                let importe = match importe.strip_prefix("../") {
                    Some(reste) => format!("js/{reste}"),
                    None => format!("{dossier}/{}", importe.trim_start_matches("./")),
                };
                assert!(PAGES.iter().chain([&SOURCE]).any(|(page, _)| *page == importe), "{nom} : {importe}");
            }
        }
    }

    #[test]
    fn un_envoi_est_verifie() {
        let lire = |corps: Value| Envoi::verifier(corps.to_string().as_bytes()).map(|(e, m)| (e.a_dire(), m));
        let repas = json!({ "nom": "Zoé", "texte": "viens\nmanger", "action": "reprimander" });
        assert_eq!(lire(repas), Ok(("Zoé : viens manger".into(), "reprimande")));
        assert_eq!(lire(json!({ "texte": "Coucou", "action": "dire" })), Ok(("Coucou".into(), "")));
        assert_eq!(lire(json!({ "nom": "Zoé", "action": "danser" })), Ok(("De la part de Zoé !".into(), "danse")));
        for faux in [
            json!({ "texte": "x", "action": "betise" }), // elle toucherait aux fenêtres
            json!({ "texte": "x", "action": "Bêtise" }),
            json!({ "texte": "x", "action": "voler" }),
            json!({ "texte": " \n", "action": "dire" }),
            json!({ "texte": "é".repeat(TEXTE_MAX + 1), "action": "dire" }),
            json!({ "nom": "n".repeat(NOM_MAX + 1), "texte": "x", "action": "dire" }),
            json!(["pas un message"]),
        ] {
            assert!(lire(faux.clone()).is_err(), "{faux}");
        }
    }

    #[test]
    fn la_page_connait_les_actions_et_les_limites() {
        let page = include_str!("../../pages/js/mobile.js");
        let actions = page.split("const ACTIONS = {").nth(1).unwrap().split("};").next().unwrap();
        let noms: Vec<_> = actions.lines().filter_map(|a| a.split_once(": ")).map(|(nom, _)| nom.trim()).collect();
        assert!(noms.len() > 10 && noms.iter().all(|nom| annonces::a_distance(nom).is_some()), "{noms:?}");
        let html = include_str!("../../pages/mobile.html");
        assert!(
            html.contains(&format!("maxlength=\"{TEXTE_MAX}\"")) && html.contains(&format!("maxlength=\"{NOM_MAX}\""))
        );
    }

    #[test]
    fn les_programmes_restent_sur_le_pc() {
        let tout = json!({ "etat": "occupe", "phrase": "…", "programmes": [{ "nom": "jeu" }], "gourmands": "jeu" });
        let partage = etat_partage(tout, ("modele:Secret", true));
        assert_eq!((&partage["etat"], &partage["personnage"]), (&"occupe".into(), &"gabie".into()));
        let texte = partage.to_string();
        assert!(!texte.contains("jeu") && !texte.contains("Secret"), "{texte}");
    }

    #[test]
    fn la_conversation_reste_courte() {
        let mut c = Conversation { prochain: 1, messages: VecDeque::new() };
        let premier = c.noter(false, "Zoé", "À table !", "dire");
        c.noter(true, "", "J'arrive !", "");
        assert_eq!(c.en_attente(), 1); // une réponse n'attend rien
        c.est_dit(premier);
        assert_eq!(c.en_attente(), 0);
        for _ in 0..50 {
            c.noter(true, "", "encore", "");
        }
        assert_eq!((c.messages.len(), c.messages.back().unwrap().id), (RETENUS, 52));
    }

    #[test]
    fn un_code_different_a_chaque_fois() {
        let (a, b) = (nouveau_code().unwrap(), nouveau_code().unwrap());
        assert!(a.len() == 32 && a != b && meme_code(&a, &a.clone()) && !meme_code(&a, &b));
    }
}
