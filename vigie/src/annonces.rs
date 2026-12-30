//! Ce qu'on fait dire ou jouer au personnage : `Vigie.exe --action danser "…"`, un minuteur, le bilan d'une partie… Une
//! annonce à la fois.
use crate::commun::ouvrir;
use crate::{danses, ecran, fenetres, minuteur, telephone};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const LONGUEUR_MAX: usize = 200; // caractères : la bulle doit tenir au-dessus du personnage
const FILE_MAX: usize = 20; // un programme qui s'emballe ne doit pas la faire parler pendant une heure
const AU_CALME_MAX: usize = 3; // sinon, tout sortirait à la suite après une longue partie ; les plus récentes comptent
const PAUSE: Duration = Duration::from_millis(250);
const DUREE_ECLAT: Duration = Duration::from_secs(6);
const DUREE_ACTION: f64 = 7.0; // secondes : le plus long d'une action, où elle ne part pas en promenade
const DUREE_MESSAGE: f64 = 30.0; // secondes : le temps de le voir, et de répondre
const ATTENTE_MAX: Duration = Duration::from_secs(15); // qu'elle finisse de grimper ou de sauter

const CITEES: usize = 12; // toutes, elles ne tiendraient pas dans la bulle

const BETISE: &str = "betise";
/// Le mouvement d'un message du téléphone, si on n'en a pas choisi un autre.
const LECTURE: &str = "lit";

pub const COMMANDES: [&str; 2] = ["--action", "--minuteur"];

/// Ce qu'on peut demander, le mouvement de mouvements.js, et ce qu'en dit « --help ». « dire » n'a pas de mouvement, et la
/// bêtise est l'affaire de la promenade.
pub const ACTIONS: [(&str, &str, &str); 21] = [
    ("dire", "", "elle dit le texte, sans rien faire de spécial"),
    ("danser", "danse", "les poings en rythme"),
    ("disco", "disco", "un bras en l'air, puis l'autre"),
    ("chanter", "chante", "un micro à la main"),
    ("poireau", "poireau", "elle fait tournoyer un poireau, comme Miku"),
    ("sauter", "saute", "deux petits sauts de joie"),
    ("tourner", "tour", "un tour sur elle-même"),
    ("saluer", "coucou", "coucou de la main"),
    ("applaudir", "applaudit", "bravo !"),
    ("approuver", "approuve", "le pouce levé"),
    ("feter", "fete", "les poings en l'air, en sautant"),
    ("reprimander", "reprimande", "le doigt accusateur"),
    ("bouder", "boude", "fâchée, elle regarde ailleurs"),
    ("douter", "hausse", "elle hausse les épaules"),
    ("reflechir", "pense", "la main au menton"),
    ("guetter", "guette", "une longue-vue à l'œil"),
    ("lire", LECTURE, "elle lit son téléphone"),
    ("etirer", "etire", "les bras bien hauts"),
    ("paniquer", "agite", "elle agite les bras"),
    ("courir", "court", "elle court sur place"),
    (BETISE, "", "elle pousse ou réduit une fenêtre (modes Aventure et Chipie)"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quand {
    /// Même en plein écran, et même si on a caché le personnage : il se montre le temps de le dire.
    Aussitot,
    /// Attend la fin du plein écran, et que le personnage soit visible.
    AuCalme,
}

#[derive(Debug, PartialEq)]
struct Annonce {
    texte: String,
    /// Un mouvement de mouvements.js, vide pour « dire ». Les dessins n'en ont pas : ils disent seulement le texte. Rien : c'est la
    /// vigie qui annonce, avec un signe de la main.
    action: Option<&'static str>,
    quand: Quand,
    /// Un minuteur est arrivé au bout, ou le téléphone a envoyé un message : la page fait « dring ».
    sonne: bool,
    /// Le numéro d'un message du téléphone, voir telephone.rs : la bulle propose d'y répondre.
    message: Option<u64>,
}

impl Annonce {
    fn bouge(&self) -> bool {
        self.action.is_some_and(|mouvement| !mouvement.is_empty())
    }
}

static FILE: Mutex<VecDeque<Annonce>> = Mutex::new(VecDeque::new());
/// Jusqu'à quand la LED clignote.
static ECLAT: Mutex<Option<Instant>> = Mutex::new(None);
/// Une action attend ou se joue : la promenade s'arrête dès qu'elle peut, puis dit si elle est prête. Voir suivi.rs.
static EN_SCENE: AtomicBool = AtomicBool::new(false);
static PRETE: AtomicBool = AtomicBool::new(true);
static BETISE_DEMANDEE: AtomicBool = AtomicBool::new(false);
/// On a répondu au message : sa bulle peut partir.
static REPONDU: AtomicBool = AtomicBool::new(false);

/// Peut venir de n'importe quel programme : sur une ligne, et pas trop long.
pub fn nettoyer(texte: &str) -> String {
    let propre = texte.split(|c: char| c.is_whitespace() || c.is_control()).filter(|m| !m.is_empty());
    let propre = propre.collect::<Vec<_>>().join(" ");
    match propre.char_indices().nth(LONGUEUR_MAX) {
        Some((fin, _)) => format!("{}…", propre[..fin].trim_end()),
        None => propre,
    }
}

/// Le temps de la lire, en secondes.
fn duree(texte: &str) -> f64 {
    (5.0 + texte.chars().count() as f64 / 12.0).min(20.0)
}

pub fn annoncer(texte: &str, quand: Quand) {
    let annonce = Annonce { texte: nettoyer(texte), action: None, quand, sonne: false, message: None };
    ranger_une_fois(&mut ouvrir(&FILE), annonce);
}

/// La même phrase, déjà en attente, n'est pas redite : plusieurs audits de suite, par exemple.
fn ranger_une_fois(file: &mut VecDeque<Annonce>, annonce: Annonce) {
    if !file.contains(&annonce) {
        ranger(file, annonce);
    }
}

pub fn sonner(texte: &str) {
    let annonce = Annonce { texte: nettoyer(texte), action: None, quand: Quand::Aussitot, sonne: true, message: None };
    ranger(&mut ouvrir(&FILE), annonce);
}

/// Le mouvement d'une action demandée par le téléphone. Pas les bêtises : elles touchent aux fenêtres ouvertes.
pub fn a_distance(demande: &str) -> Option<&'static str> {
    reconnaitre(demande).filter(|(nom, _)| *nom != BETISE).map(|(_, mouvement)| mouvement)
}

/// Un message du téléphone. `false` : elle a déjà trop de choses à dire.
pub fn transmettre(id: u64, texte: &str, mouvement: &'static str) -> bool {
    let action = Some(if mouvement.is_empty() { LECTURE } else { mouvement });
    let (texte, quand) = (nettoyer(texte), Quand::Aussitot);
    ranger(&mut ouvrir(&FILE), Annonce { texte, action, quand, sonne: true, message: Some(id) })
}

pub fn est_repondu() {
    REPONDU.store(true, Relaxed);
}

pub fn en_scene() -> bool {
    EN_SCENE.load(Relaxed) || danses::en_cours()
}

/// Une seule fois par demande.
pub fn betise_demandee() -> bool {
    BETISE_DEMANDEE.swap(false, Relaxed)
}

/// Elle est debout, sans rien faire d'autre : elle peut jouer l'action.
pub fn est_prete(prete: bool) {
    PRETE.store(prete, Relaxed);
}

/// Grimpée à mi-hauteur, elle tomberait : elle finit d'abord, se pose et se lève. À appeler une fois `en_scene()` vrai.
pub fn attendre_qu_elle_soit_prete() {
    let limite = Instant::now() + ATTENTE_MAX;
    std::thread::sleep(PAUSE); // le temps que la promenade l'apprenne
    // En plein écran, la promenade est arrêtée : inutile d'attendre
    while !PRETE.load(Relaxed) && Instant::now() < limite && !ecran::plein_ecran() {
        std::thread::sleep(PAUSE / 5);
    }
}

/// `false` : la file est pleine, ou il n'y a rien à dire.
fn ranger(file: &mut VecDeque<Annonce>, annonce: Annonce) -> bool {
    let au_calme = |a: &Annonce| a.quand == Quand::AuCalme;
    if au_calme(&annonce) && file.iter().filter(|a| au_calme(a)).count() >= AU_CALME_MAX {
        file.iter().position(au_calme).and_then(|vieille| file.remove(vieille));
    }
    let retenue = (!annonce.texte.is_empty() || annonce.bouge()) && file.len() < FILE_MAX;
    if retenue {
        file.push_back(annonce);
    }
    retenue
}

/// La première annonce qui peut passer maintenant ; les autres gardent leur place.
fn suivante(file: &mut VecDeque<Annonce>, calme: impl FnOnce() -> bool) -> Option<Annonce> {
    let pressee = file.iter().position(|a| a.quand == Quand::Aussitot);
    let place = if file.is_empty() || pressee == Some(0) || !calme() { pressee? } else { 0 };
    file.remove(place)
}

/// La LED doit-elle clignoter ? Lu par led.rs.
pub fn eclat() -> bool {
    ouvrir(&ECLAT).is_some_and(|fin| Instant::now() < fin)
}

pub fn demarrer(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3)); // la page se prépare
        loop {
            std::thread::sleep(PAUSE);
            let Some(f) = app.get_webview_window(fenetres::PERSONNAGE) else { continue };
            let visible = f.is_visible().unwrap_or(false);
            let Some(annonce) = suivante(&mut ouvrir(&FILE), || visible && !ecran::plein_ecran()) else {
                continue;
            };
            let bouge = annonce.bouge();
            let Annonce { texte, action, quand, sonne, message } = annonce;
            let mut duree = duree(&texte);
            if !visible {
                let _ = f.show();
            }
            if bouge {
                duree = duree.max(DUREE_ACTION);
                EN_SCENE.store(true, Relaxed);
                attendre_qu_elle_soit_prete();
            }
            if message.is_some() {
                duree = DUREE_MESSAGE;
                EN_SCENE.store(true, Relaxed); // en promenade, on ne pourrait pas cliquer sur ses réponses
                REPONDU.store(false, Relaxed);
            }
            if quand == Quand::Aussitot && !texte.is_empty() {
                *ouvrir(&ECLAT) = Some(Instant::now() + DUREE_ECLAT);
            }
            let _ = f.emit_to(fenetres::PERSONNAGE, "annonce", (texte, duree, action, sonne, message.is_some()));
            if let Some(id) = message {
                telephone::est_dit(id);
            }
            let fin = Instant::now() + Duration::from_secs_f64(duree + 0.5);
            while Instant::now() < fin {
                if message.is_some() && REPONDU.load(Relaxed) {
                    let _ = f.emit_to(fenetres::PERSONNAGE, "repondu", ());
                    break;
                }
                std::thread::sleep(PAUSE);
            }
            EN_SCENE.store(false, Relaxed);
            if !visible {
                let _ = f.hide();
            }
        }
    });
}

// ---------------------------------------------------------------- la ligne de commande

#[derive(Debug, PartialEq)]
enum Commande {
    /// L'action telle qu'on l'a demandée, et le texte.
    Action(String, String),
    Minuteur(f64, String),
}

/// Sans guillemets autour du texte, ses mots arrivent séparés : on les rassemble.
fn comprendre(arguments: &[String]) -> Option<Commande> {
    let place = arguments.iter().position(|a| COMMANDES.contains(&a.as_str()))?;
    let suite = &arguments[place + 1..];
    let texte = suite.iter().skip(1).cloned().collect::<Vec<_>>().join(" ");
    if arguments[place] == "--action" {
        return Some(Commande::Action(suite.first().cloned().unwrap_or_default(), texte));
    }
    let minutes: f64 = suite.first()?.replace(',', ".").parse().ok()?;
    let correct = minutes > 0.0 && minutes <= 24.0 * 60.0;
    correct.then_some(Commande::Minuteur(minutes, texte))
}

/// « Réprimander » ou « reprimander » : les accents et les majuscules ne comptent pas.
fn reconnaitre(demande: &str) -> Option<(&'static str, &'static str)> {
    let simple = demande.trim().to_lowercase().replace(['é', 'è', 'ê'], "e");
    ACTIONS.iter().find(|(nom, ..)| *nom == simple).map(|(nom, mouvement, _)| (*nom, *mouvement))
}

/// Celui qui a tapé la commande n'a pas de fenêtre où lire une erreur : c'est elle qui répond.
fn inconnue(demande: &str) -> String {
    let noms = ACTIONS[..CITEES].iter().map(|(nom, ..)| *nom).collect::<Vec<_>>().join(", ");
    let demande: String = demande.chars().take(20).collect();
    let suite = format!("Je sais : {noms}… Tout est dans « --help ».");
    if demande.is_empty() { suite } else { format!("« {demande} » ? {suite}") }
}

/// S'adresse à la vigie déjà ouverte, sans jamais en ouvrir une.
pub fn est_commande(arguments: &[String]) -> bool {
    arguments.iter().any(|a| COMMANDES.contains(&a.as_str()))
}

pub fn executer(arguments: &[String]) {
    match comprendre(arguments) {
        Some(Commande::Action(demande, texte)) => {
            let (connue, quand) = (reconnaitre(&demande), Quand::Aussitot);
            let action = connue.map(|(_, mouvement)| mouvement);
            if connue.is_some_and(|(nom, _)| nom == BETISE) {
                BETISE_DEMANDEE.store(true, Relaxed);
            }
            let annonce = Annonce { texte: nettoyer(&texte), action, quand, sonne: false, message: None };
            ranger(&mut ouvrir(&FILE), annonce);
            if action.is_none() {
                annoncer(&inconnue(&demande), quand);
            }
        }
        Some(Commande::Minuteur(minutes, texte)) => minuteur::lancer(minutes, &texte),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(ligne: &[&str]) -> Vec<String> {
        ligne.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn lignes_de_commande() {
        let lire = |ligne: &[&str]| comprendre(&arguments(ligne));
        let action = |nom: &str, texte: &str| Some(Commande::Action(nom.into(), texte.into()));
        assert_eq!(lire(&["Vigie.exe", "--action", "dire", "Claude a fini"]), action("dire", "Claude a fini"));
        assert_eq!(lire(&["Vigie.exe", "--action", "danser", "Bravo", "à", "tous"]), action("danser", "Bravo à tous"));
        assert_eq!(lire(&["--action", "sauter"]), action("sauter", ""));
        assert_eq!(lire(&["--action"]), action("", ""));
        assert_eq!(lire(&["Vigie.exe", "--minuteur", "2,5"]), Some(Commande::Minuteur(2.5, String::new())));
        assert_eq!(
            lire(&["Vigie.exe", "--minuteur", "20", "les pâtes"]),
            Some(Commande::Minuteur(20.0, "les pâtes".into()))
        );
        for fausse in [&["Vigie.exe"][..], &["--minuteur"], &["--minuteur", "bientôt"], &["--minuteur", "-1"]] {
            assert_eq!(lire(fausse), None);
        }
        assert_eq!(lire(&["--minuteur", "NaN"]), None);
        assert!(est_commande(&arguments(&["Vigie.exe", "--action"])));
        assert!(est_commande(&arguments(&["Vigie.exe", "--minuteur"])) && !est_commande(&arguments(&["Vigie.exe"])));
    }

    #[test]
    fn chaque_action_a_son_mouvement() {
        let page = include_str!("../../pages/js/modele/mouvements.js");
        let mouvements = &page[page.find("export const ACTIONS").unwrap()..];
        let lisez_moi = include_str!("../../README.md");
        for (nom, joue, _) in ACTIONS {
            assert!(joue.is_empty() || mouvements.contains(&format!("\n  {joue}: {{")), "{joue}");
            assert!(lisez_moi.contains(&format!("`{nom}`")), "{nom}");
        }
        assert_eq!(reconnaitre("Réprimander"), Some(("reprimander", "reprimande")));
        assert_eq!((reconnaitre("Bêtise"), reconnaitre("voler")), (Some((BETISE, "")), None));
        assert!(inconnue(&"é".repeat(99)).chars().count() <= LONGUEUR_MAX && inconnue("").starts_with("Je sais"));
    }

    #[test]
    fn la_meme_phrase_n_attend_qu_une_fois() {
        let mut file = VecDeque::new();
        for texte in ["Audit fini", "Audit fini", "Autre chose", "Audit fini"] {
            let quand = Quand::Aussitot;
            let annonce = Annonce { texte: texte.into(), action: None, quand, sonne: false, message: None };
            ranger_une_fois(&mut file, annonce);
        }
        assert_eq!(file.iter().map(|a| a.texte.as_str()).collect::<Vec<_>>(), ["Audit fini", "Autre chose"]);
    }

    #[test]
    fn un_texte_venu_d_ailleurs_est_nettoye() {
        assert_eq!(nettoyer("  Compilation\r\n\tfinie \u{7} ! "), "Compilation finie !");
        let long = nettoyer(&"é".repeat(500));
        assert_eq!(long.chars().count(), LONGUEUR_MAX + 1);
        assert!(long.ends_with('…') && duree(&long) == 20.0 && duree("Bip") < 6.0);
    }

    #[test]
    fn ce_qui_peut_attendre_ne_bloque_pas_le_reste() {
        let annonce = |texte: &str, quand| {
            let texte = texte.to_string();
            Annonce { texte, action: None, quand, sonne: false, message: None }
        };
        let mut file = VecDeque::from([annonce("bilan", Quand::AuCalme), annonce("pâtes", Quand::Aussitot)]);
        assert_eq!(suivante(&mut file, || false).unwrap().texte, "pâtes");
        assert_eq!(suivante(&mut file, || false), None);
        assert_eq!(suivante(&mut file, || true).unwrap().texte, "bilan");
        assert_eq!(suivante(&mut file, || true), None);
        for n in 0..5 {
            ranger(&mut file, annonce(&format!("pause {n}"), Quand::AuCalme));
        }
        assert_eq!(file.iter().map(|a| a.texte.as_str()).collect::<Vec<_>>(), ["pause 2", "pause 3", "pause 4"]);
        assert!(
            ranger(&mut file, annonce("encore", Quand::Aussitot)) && !ranger(&mut file, annonce("", Quand::Aussitot))
        );
        for _ in 0..50 {
            ranger(&mut file, annonce("encore", Quand::Aussitot));
        }
        assert_eq!(file.len(), FILE_MAX);
        assert!(!ranger(&mut file, annonce("de trop", Quand::Aussitot)));
    }
}
