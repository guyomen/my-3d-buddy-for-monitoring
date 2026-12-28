//! Ce qu'on fait dire ou jouer au personnage : `Vigie.exe --action danser --dire "…"`, un minuteur, le bilan d'une partie… Une
//! annonce à la fois.
use crate::{ecran, fenetres, minuteur};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const LONGUEUR_MAX: usize = 200; // caractères : la bulle doit tenir au-dessus du personnage
const FILE_MAX: usize = 20; // un programme qui s'emballe ne doit pas la faire parler pendant une heure
const AU_CALME_MAX: usize = 3; // sinon, tout sortirait à la suite après une longue partie ; les plus récentes comptent
const PAUSE: Duration = Duration::from_millis(250);
const DUREE_ECLAT: Duration = Duration::from_secs(6);
const DUREE_ACTION: f64 = 7.0; // secondes : le plus long d'une action, où elle ne part pas en promenade
const ATTENTE_MAX: Duration = Duration::from_secs(15); // qu'elle finisse de grimper ou de sauter

pub const COMMANDES: [&str; 3] = ["--dire", "--action", "--minuteur"];

/// Ce qu'on peut demander, et le mouvement de mouvements.js.
const ACTIONS: [(&str, &str); 15] = [
    ("danser", "danse"),
    ("disco", "disco"),
    ("sauter", "saute"),
    ("tourner", "tour"),
    ("saluer", "coucou"),
    ("applaudir", "applaudit"),
    ("approuver", "approuve"),
    ("feter", "fete"),
    ("reprimander", "reprimande"),
    ("bouder", "boude"),
    ("douter", "hausse"),
    ("reflechir", "pense"),
    ("etirer", "etire"),
    ("paniquer", "agite"),
    ("courir", "court"),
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
    /// Un mouvement de mouvements.js. Les dessins n'en ont pas : ils disent seulement le texte.
    action: Option<&'static str>,
    quand: Quand,
}

static FILE: Mutex<VecDeque<Annonce>> = Mutex::new(VecDeque::new());
/// Jusqu'à quand la LED clignote.
static ECLAT: Mutex<Option<Instant>> = Mutex::new(None);
/// Une action attend ou se joue : la promenade s'arrête dès qu'elle peut, puis dit si elle est prête. Voir fenetres.rs.
static EN_SCENE: AtomicBool = AtomicBool::new(false);
static PRETE: AtomicBool = AtomicBool::new(true);

fn ouvrir<T>(verrou: &'static Mutex<T>) -> MutexGuard<'static, T> {
    verrou.lock().unwrap_or_else(|e| e.into_inner())
}

/// Peut venir de n'importe quel programme : sur une ligne, et pas trop long.
fn nettoyer(texte: &str) -> String {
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
    ranger(&mut ouvrir(&FILE), Annonce { texte: nettoyer(texte), action: None, quand });
}

pub fn en_scene() -> bool {
    EN_SCENE.load(Relaxed)
}

/// Elle est debout, sans rien faire d'autre : elle peut jouer l'action.
pub fn est_prete(prete: bool) {
    PRETE.store(prete, Relaxed);
}

/// Grimpée à mi-hauteur, elle tomberait : elle finit d'abord, se pose et se lève.
fn attendre_qu_elle_soit_prete() {
    let limite = Instant::now() + ATTENTE_MAX;
    EN_SCENE.store(true, Relaxed);
    std::thread::sleep(PAUSE); // le temps que la promenade l'apprenne
    // En plein écran, la promenade est arrêtée : inutile d'attendre
    while !PRETE.load(Relaxed) && Instant::now() < limite && !ecran::plein_ecran() {
        std::thread::sleep(PAUSE / 5);
    }
}

fn ranger(file: &mut VecDeque<Annonce>, annonce: Annonce) {
    let au_calme = |a: &Annonce| a.quand == Quand::AuCalme;
    if au_calme(&annonce) && file.iter().filter(|a| au_calme(a)).count() >= AU_CALME_MAX {
        file.iter().position(au_calme).and_then(|vieille| file.remove(vieille));
    }
    if (!annonce.texte.is_empty() || annonce.action.is_some()) && file.len() < FILE_MAX {
        file.push_back(annonce);
    }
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
            let Annonce { texte, action, quand } = annonce;
            let mut duree = duree(&texte);
            if !visible {
                let _ = f.show();
            }
            if action.is_some() {
                duree = duree.max(DUREE_ACTION);
                attendre_qu_elle_soit_prete();
            }
            if quand == Quand::Aussitot && !texte.is_empty() {
                *ouvrir(&ECLAT) = Some(Instant::now() + DUREE_ECLAT);
            }
            let _ = f.emit_to(fenetres::PERSONNAGE, "annonce", (texte, duree, action));
            std::thread::sleep(Duration::from_secs_f64(duree + 0.5));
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
    /// Le texte, et l'action telle qu'on l'a demandée.
    Dire(String, Option<String>),
    Minuteur(f64, String),
}

/// Sans guillemets autour du texte, ses mots arrivent séparés : on les rassemble.
fn comprendre(arguments: &[String]) -> Option<Commande> {
    let mut arguments = arguments.to_vec();
    // « --action danser » se met avant ou après « --dire … »
    let action = arguments.iter().position(|a| a == "--action").map(|place| {
        let nommee = arguments.get(place + 1).is_some_and(|a| !a.starts_with("--"));
        arguments.drain(place..=place + usize::from(nommee)).nth(1).unwrap_or_default()
    });
    let Some(place) = arguments.iter().position(|a| a == "--dire" || a == "--minuteur") else {
        return action.map(|a| Commande::Dire(String::new(), Some(a)));
    };
    let suite = &arguments[place + 1..];
    if arguments[place] == "--dire" {
        return Some(Commande::Dire(suite.join(" "), action));
    }
    let minutes: f64 = suite.first()?.replace(',', ".").parse().ok()?;
    let correct = minutes > 0.0 && minutes <= 24.0 * 60.0;
    correct.then(|| Commande::Minuteur(minutes, suite[1..].join(" ")))
}

pub fn noms_des_actions() -> [&'static str; ACTIONS.len()] {
    ACTIONS.map(|(nom, _)| nom)
}

/// « Réprimander » ou « reprimander » : les accents et les majuscules ne comptent pas.
fn mouvement(demande: &str) -> Option<&'static str> {
    let simple = demande.trim().to_lowercase().replace(['é', 'è', 'ê'], "e");
    ACTIONS.iter().find(|(nom, _)| *nom == simple).map(|(_, mouvement)| *mouvement)
}

/// Celui qui a tapé la commande n'a pas de fenêtre où lire une erreur : c'est elle qui répond.
fn inconnue(demande: &str) -> String {
    let noms = noms_des_actions().join(", ");
    let demande: String = demande.chars().take(20).collect();
    if demande.is_empty() { format!("Je sais : {noms}.") } else { format!("« {demande} » ? Je sais : {noms}.") }
}

/// « --dire », « --action » ou « --minuteur » : s'adresse à la vigie déjà ouverte, sans jamais en ouvrir une.
pub fn est_commande(arguments: &[String]) -> bool {
    arguments.iter().any(|a| COMMANDES.contains(&a.as_str()))
}

pub fn executer(app: &AppHandle, arguments: &[String]) {
    match comprendre(arguments) {
        Some(Commande::Dire(texte, demande)) => {
            let action = demande.as_deref().and_then(mouvement);
            let quand = Quand::Aussitot;
            ranger(&mut ouvrir(&FILE), Annonce { texte: nettoyer(&texte), action, quand });
            if let (None, Some(demande)) = (action, demande) {
                annoncer(&inconnue(&demande), quand);
            }
        }
        Some(Commande::Minuteur(minutes, texte)) => minuteur::lancer(app, minutes, &texte),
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
        assert_eq!(lire(&["Vigie.exe", "--dire", "Claude a fini"]), Some(Commande::Dire("Claude a fini".into(), None)));
        assert_eq!(
            lire(&["Vigie.exe", "--dire", "Claude", "a", "fini"]),
            Some(Commande::Dire("Claude a fini".into(), None))
        );
        assert_eq!(lire(&["Vigie.exe", "--minuteur", "2,5"]), Some(Commande::Minuteur(2.5, String::new())));
        assert_eq!(
            lire(&["Vigie.exe", "--minuteur", "20", "les pâtes"]),
            Some(Commande::Minuteur(20.0, "les pâtes".into()))
        );
        for fausse in [&["Vigie.exe"][..], &["--minuteur"], &["--minuteur", "bientôt"], &["--minuteur", "-1"]] {
            assert_eq!(lire(fausse), None);
        }
        assert_eq!(lire(&["--minuteur", "NaN"]), None);
        let bravo = Some(Commande::Dire("Bravo à tous".into(), Some("danser".into())));
        assert_eq!(lire(&["Vigie.exe", "--action", "danser", "--dire", "Bravo", "à", "tous"]), bravo);
        assert_eq!(lire(&["Vigie.exe", "--dire", "Bravo à tous", "--action", "danser"]), bravo);
        assert_eq!(lire(&["--action", "sauter"]), Some(Commande::Dire(String::new(), Some("sauter".into()))));
        assert_eq!(lire(&["--action"]), Some(Commande::Dire(String::new(), Some(String::new()))));
        assert_eq!(lire(&["--action", "--dire", "Oups"]), Some(Commande::Dire("Oups".into(), Some(String::new()))));
        assert!(est_commande(&arguments(&["Vigie.exe", "--action"])));
        assert!(est_commande(&arguments(&["Vigie.exe", "--minuteur"])) && !est_commande(&arguments(&["Vigie.exe"])));
    }

    #[test]
    fn chaque_action_a_son_mouvement() {
        let page = include_str!("../../pages/js/modele/mouvements.js");
        let mouvements = &page[page.find("export const ACTIONS").unwrap()..];
        let lisez_moi = include_str!("../../README.md");
        for (nom, joue) in ACTIONS {
            assert!(mouvements.contains(&format!("\n  {joue}: {{")), "{joue}");
            assert!(lisez_moi.contains(&format!("`{nom}`")), "{nom}");
        }
        assert_eq!((mouvement("Réprimander"), mouvement("voler")), (Some("reprimande"), None));
        assert!(inconnue(&"é".repeat(99)).chars().count() <= LONGUEUR_MAX && inconnue("").starts_with("Je sais"));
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
        let annonce = |texte: &str, quand| Annonce { texte: texte.to_string(), action: None, quand };
        let mut file = VecDeque::from([annonce("bilan", Quand::AuCalme), annonce("pâtes", Quand::Aussitot)]);
        assert_eq!(suivante(&mut file, || false).unwrap().texte, "pâtes");
        assert_eq!(suivante(&mut file, || false), None);
        assert_eq!(suivante(&mut file, || true).unwrap().texte, "bilan");
        assert_eq!(suivante(&mut file, || true), None);
        for n in 0..5 {
            ranger(&mut file, annonce(&format!("pause {n}"), Quand::AuCalme));
        }
        assert_eq!(file.iter().map(|a| a.texte.as_str()).collect::<Vec<_>>(), ["pause 2", "pause 3", "pause 4"]);
        (0..50).for_each(|_| ranger(&mut file, annonce("encore", Quand::Aussitot)));
        assert_eq!(file.len(), FILE_MAX);
    }
}
