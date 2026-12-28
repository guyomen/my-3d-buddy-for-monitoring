//! Ce qu'on fait dire au personnage : `Vigie.exe --dire "…"`, un minuteur, le bilan d'une partie… Une annonce à la fois.
use crate::{ecran, fenetres, minuteur};
use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const LONGUEUR_MAX: usize = 200; // caractères : la bulle doit tenir au-dessus du personnage
const FILE_MAX: usize = 20; // un programme qui s'emballe ne doit pas la faire parler pendant une heure
const AU_CALME_MAX: usize = 3; // sinon, tout sortirait à la suite après une longue partie ; les plus récentes comptent
const PAUSE: Duration = Duration::from_millis(250);
const DUREE_ECLAT: Duration = Duration::from_secs(6);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quand {
    /// Même en plein écran, et même si on a caché le personnage : il se montre le temps de le dire.
    Aussitot,
    /// Attend la fin du plein écran, et que le personnage soit visible.
    AuCalme,
}

static FILE: Mutex<VecDeque<(String, Quand)>> = Mutex::new(VecDeque::new());
/// Jusqu'à quand la LED clignote.
static ECLAT: Mutex<Option<Instant>> = Mutex::new(None);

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
    ranger(&mut ouvrir(&FILE), nettoyer(texte), quand);
}

fn ranger(file: &mut VecDeque<(String, Quand)>, texte: String, quand: Quand) {
    let au_calme = |(_, q): &(String, Quand)| *q == Quand::AuCalme;
    if quand == Quand::AuCalme && file.iter().filter(|a| au_calme(a)).count() >= AU_CALME_MAX {
        file.iter().position(au_calme).and_then(|vieille| file.remove(vieille));
    }
    if !texte.is_empty() && file.len() < FILE_MAX {
        file.push_back((texte, quand));
    }
}

/// La première annonce qui peut passer maintenant ; les autres gardent leur place.
fn suivante(file: &mut VecDeque<(String, Quand)>, calme: impl FnOnce() -> bool) -> Option<(String, Quand)> {
    let pressee = file.iter().position(|(_, quand)| *quand == Quand::Aussitot);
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
            let Some((texte, quand)) = suivante(&mut ouvrir(&FILE), || visible && !ecran::plein_ecran()) else {
                continue;
            };
            let duree = duree(&texte);
            if quand == Quand::Aussitot {
                *ouvrir(&ECLAT) = Some(Instant::now() + DUREE_ECLAT);
            }
            if !visible {
                let _ = f.show();
            }
            let _ = f.emit_to(fenetres::PERSONNAGE, "annonce", (texte, duree));
            std::thread::sleep(Duration::from_secs_f64(duree + 0.5));
            if !visible {
                let _ = f.hide();
            }
        }
    });
}

// ---------------------------------------------------------------- la ligne de commande

#[derive(Debug, PartialEq)]
enum Commande {
    Dire(String),
    Minuteur(f64, String),
}

/// Sans guillemets autour du texte, ses mots arrivent séparés : on les rassemble.
fn comprendre(arguments: &[String]) -> Option<Commande> {
    let place = arguments.iter().position(|a| a == "--dire" || a == "--minuteur")?;
    let suite = &arguments[place + 1..];
    if arguments[place] == "--dire" {
        return Some(Commande::Dire(suite.join(" ")));
    }
    let minutes: f64 = suite.first()?.replace(',', ".").parse().ok()?;
    let correct = minutes > 0.0 && minutes <= 24.0 * 60.0;
    correct.then(|| Commande::Minuteur(minutes, suite[1..].join(" ")))
}

/// « --dire » ou « --minuteur » : s'adresse à la vigie déjà ouverte, sans jamais en ouvrir une.
pub fn est_commande(arguments: &[String]) -> bool {
    arguments.iter().any(|a| a == "--dire" || a == "--minuteur")
}

pub fn executer(app: &AppHandle, arguments: &[String]) {
    match comprendre(arguments) {
        Some(Commande::Dire(texte)) => annoncer(&texte, Quand::Aussitot),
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
        assert_eq!(lire(&["Vigie.exe", "--dire", "Claude a fini"]), Some(Commande::Dire("Claude a fini".into())));
        assert_eq!(lire(&["Vigie.exe", "--dire", "Claude", "a", "fini"]), Some(Commande::Dire("Claude a fini".into())));
        assert_eq!(lire(&["Vigie.exe", "--minuteur", "2,5"]), Some(Commande::Minuteur(2.5, String::new())));
        assert_eq!(
            lire(&["Vigie.exe", "--minuteur", "20", "les pâtes"]),
            Some(Commande::Minuteur(20.0, "les pâtes".into()))
        );
        for fausse in [&["Vigie.exe"][..], &["--minuteur"], &["--minuteur", "bientôt"], &["--minuteur", "-1"]] {
            assert_eq!(lire(fausse), None);
        }
        assert_eq!(lire(&["--minuteur", "NaN"]), None);
        assert!(est_commande(&arguments(&["Vigie.exe", "--minuteur"])) && !est_commande(&arguments(&["Vigie.exe"])));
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
        let annonce = |texte: &str, quand| (texte.to_string(), quand);
        let mut file = VecDeque::from([annonce("bilan", Quand::AuCalme), annonce("pâtes", Quand::Aussitot)]);
        assert_eq!(suivante(&mut file, || false).unwrap().0, "pâtes");
        assert_eq!(suivante(&mut file, || false), None);
        assert_eq!(suivante(&mut file, || true).unwrap().0, "bilan");
        assert_eq!(suivante(&mut file, || true), None);
        for n in 0..5 {
            ranger(&mut file, format!("pause {n}"), Quand::AuCalme);
        }
        assert_eq!(file.iter().map(|a| a.0.as_str()).collect::<Vec<_>>(), ["pause 2", "pause 3", "pause 4"]);
        (0..50).for_each(|_| ranger(&mut file, "encore".into(), Quand::Aussitot));
        assert_eq!(file.len(), FILE_MAX);
    }
}
