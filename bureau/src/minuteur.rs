//! Les minuteurs et le rappel de pause.
use crate::annonces::{Quand, annoncer};
use crate::ecran;
use crate::moniteur::Vue;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::menu::{IsMenuItem, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager, Wry};

const PREFIXE: &str = "minuteur-";
const ANNULER: &str = "minuteur-annuler";
const DUREES: [u32; 4] = [5, 10, 20, 45]; // minutes proposées dans le menu
const MAXIMUM: usize = 10;
const TOUR: Duration = Duration::from_secs(1);
/// Un tour aussi long veut dire que le PC a dormi.
const VEILLE: Duration = Duration::from_secs(30);
const ABSENCE: f64 = 5.0 * 60.0; // secondes sans toucher au PC : la pause est prise
const PAUSES: [&str; 4] = [
    "Ça fait un moment qu'on est devant l'écran. On s'étire un peu ?",
    "Petite pause ? Lève-toi deux minutes, je garde le PC !",
    "C'est l'heure de boire un verre d'eau ! Je t'attends ici ♪",
    "Et si tu reposais tes yeux ? Regarde au loin un petit moment.",
];

/// Rien sur le disque : quitter la vigie les oublie.
static MINUTEURS: Mutex<Minuteurs> = Mutex::new(Minuteurs(Vec::new()));

fn ouvrir() -> MutexGuard<'static, Minuteurs> {
    MINUTEURS.lock().unwrap_or_else(|e| e.into_inner())
}

struct Minuteur {
    /// À l'heure de l'horloge : un minuteur échu pendant une veille sonne au réveil.
    fin: SystemTime,
    minutes: f64,
    texte: String,
}

struct Minuteurs(Vec<Minuteur>);

impl Minuteurs {
    /// Ce qu'il faut répondre.
    fn ajouter(&mut self, minutes: f64, texte: &str, maintenant: SystemTime) -> String {
        if self.0.len() >= MAXIMUM {
            return format!("J'ai déjà {MAXIMUM} minuteurs en tête, je ne peux pas en retenir plus !");
        }
        let texte = texte.trim().trim_end_matches(['.', '!']).trim_end().to_string();
        let sujet = if texte.is_empty() { String::new() } else { format!("{texte}, ") };
        let reponse = format!("C'est noté : {sujet}dans {} !", duree(minutes));
        let fin = maintenant + Duration::from_secs_f64(minutes * 60.0);
        self.0.push(Minuteur { fin, minutes, texte });
        reponse
    }

    /// Retire ceux qui sont arrivés au bout, et dit quoi annoncer, le plus ancien d'abord.
    fn echus(&mut self, maintenant: SystemTime) -> Vec<String> {
        let (mut echus, restent): (Vec<_>, _) =
            std::mem::take(&mut self.0).into_iter().partition(|m| m.fin <= maintenant);
        self.0 = restent;
        echus.sort_by_key(|m| m.fin);
        echus.iter().map(|m| sonnerie(m, maintenant.duration_since(m.fin).unwrap_or_default())).collect()
    }

    fn annuler(&mut self) -> String {
        let nombre = self.0.len();
        self.0.clear();
        match nombre {
            0 => "Il n'y avait aucun minuteur à annuler.".into(),
            1 => "J'ai annulé 1 minuteur.".into(),
            n => format!("J'ai annulé {n} minuteurs."),
        }
    }
}

/// « 1 minute », « 2,5 minutes » : en français, le pluriel commence à 2.
fn duree(minutes: f64) -> String {
    let nombre = format!("{minutes:.2}");
    let nombre = nombre.trim_end_matches('0').trim_end_matches('.').replace('.', ",");
    format!("{nombre} minute{}", if minutes >= 2.0 { "s" } else { "" })
}

fn sonnerie(m: &Minuteur, retard: Duration) -> String {
    let passees = match m.minutes {
        1.0 => "La minute est passée".into(),
        n if n < 2.0 => format!("{} est passée", duree(n)),
        n => format!("Les {} sont passées", duree(n)),
    };
    // Une minute de grâce : au-delà, c'est que le PC dormait
    let depuis = if retard > Duration::from_secs(60) {
        format!(" depuis {}", duree((retard.as_secs() / 60) as f64))
    } else {
        String::new()
    };
    let sujet = if m.texte.is_empty() { String::new() } else { format!(" : {}", m.texte) };
    format!("Dring ! {passees}{depuis}{sujet} !")
}

/// Le temps passé devant le PC depuis la dernière pause, en secondes.
#[derive(Default)]
struct Pause(f64);

impl Pause {
    /// `true` : c'est le moment d'en proposer une. `calme` : sinon on la garde pour plus tard, au lieu d'empiler
    /// les rappels pendant tout un jeu en plein écran.
    fn tour(&mut self, ecoule: Duration, inactivite: f64, minutes: f64, calme: impl FnOnce() -> bool) -> bool {
        if minutes <= 0.0 || inactivite >= ABSENCE || ecoule >= VEILLE {
            self.0 = 0.0;
            return false;
        }
        self.0 += ecoule.as_secs_f64();
        let proposer = self.0 >= minutes * 60.0 && calme();
        if proposer {
            self.0 = 0.0;
        }
        proposer
    }
}

pub fn demarrer(vue: Vue) {
    std::thread::spawn(move || {
        let (mut pause, mut avant) = (Pause::default(), SystemTime::now());
        loop {
            std::thread::sleep(TOUR);
            let maintenant = SystemTime::now();
            let ecoule = maintenant.duration_since(avant).unwrap_or_default();
            avant = maintenant;
            let sonneries = ouvrir().echus(maintenant);
            for texte in sonneries {
                annoncer(&texte, Quand::Aussitot);
            }
            if pause.tour(ecoule, ecran::inactivite(), vue.cfg().annonces.pause, || !ecran::plein_ecran()) {
                let hasard = maintenant.duration_since(UNIX_EPOCH).map_or(0, |d| d.subsec_micros() as usize);
                annoncer(PAUSES[hasard % PAUSES.len()], Quand::AuCalme);
            }
        }
    });
}

/// Son sous-menu.
pub fn menu<M: Manager<Wry>>(app: &M) -> tauri::Result<Submenu<Wry>> {
    let ligne = |id: &str, texte: &str| MenuItem::with_id(app, id, texte, true, None::<&str>);
    let durees = DUREES.iter().map(|d| ligne(&format!("{PREFIXE}{d}"), &duree(f64::from(*d))));
    let durees = durees.collect::<Result<Vec<_>, _>>()?;
    let lignes: Vec<_> = durees.iter().map(|l| l as &dyn IsMenuItem<Wry>).collect();
    let menu = Submenu::with_items(app, "Minuteur", true, &lignes)?;
    menu.append_items(&[&PredefinedMenuItem::separator(app)?, &ligne(ANNULER, "Annuler les minuteurs")?])?;
    Ok(menu)
}

/// La durée d'une ligne du menu qui en lance un.
fn duree_choisie(id: &str) -> Option<u32> {
    let minutes = id.strip_prefix(PREFIXE)?.parse().ok()?;
    DUREES.contains(&minutes).then_some(minutes)
}

/// `false` si cette ligne du menu n'est pas à lui.
pub fn choisir(app: &AppHandle, id: &str) -> bool {
    if id == ANNULER {
        let reponse = ouvrir().annuler();
        annoncer(&reponse, Quand::Aussitot);
    } else if let Some(minutes) = duree_choisie(id) {
        lancer(app, f64::from(minutes), "");
    } else {
        return false;
    }
    true
}

/// Aussi par la ligne de commande : `Vigie.exe --minuteur 20 "les pâtes"`. `texte` peut être vide.
pub fn lancer(_app: &AppHandle, minutes: f64, texte: &str) {
    let reponse = ouvrir().ajouter(minutes, texte, SystemTime::now());
    annoncer(&reponse, Quand::Aussitot);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apres(secondes: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(secondes)
    }

    #[test]
    fn plusieurs_minuteurs_sonnent_chacun_a_leur_heure() {
        let mut m = Minuteurs(Vec::new());
        assert_eq!(m.ajouter(20.0, "les pâtes !", apres(0)), "C'est noté : les pâtes, dans 20 minutes !");
        assert_eq!(m.ajouter(1.0, "  ", apres(0)), "C'est noté : dans 1 minute !");
        assert_eq!(m.ajouter(2.5, "", apres(0)), "C'est noté : dans 2,5 minutes !");
        assert!(m.echus(apres(59)).is_empty());
        assert_eq!(m.echus(apres(60)), ["Dring ! La minute est passée !"]);
        assert_eq!(m.echus(apres(150)), ["Dring ! Les 2,5 minutes sont passées !"]);
        assert_eq!(m.echus(apres(1200)), ["Dring ! Les 20 minutes sont passées : les pâtes !"]);
        assert!(m.echus(apres(9999)).is_empty());
    }

    #[test]
    fn apres_une_veille_il_dit_son_retard() {
        let mut m = Minuteurs(Vec::new());
        m.ajouter(20.0, "les pâtes", apres(0));
        m.ajouter(5.0, "", apres(0));
        assert_eq!(
            m.echus(apres(32 * 60)),
            [
                "Dring ! Les 5 minutes sont passées depuis 27 minutes !",
                "Dring ! Les 20 minutes sont passées depuis 12 minutes : les pâtes !",
            ]
        );
    }

    #[test]
    fn annulation_et_limite() {
        let mut m = Minuteurs(Vec::new());
        assert_eq!(m.annuler(), "Il n'y avait aucun minuteur à annuler.");
        m.ajouter(5.0, "", apres(0));
        assert_eq!(m.annuler(), "J'ai annulé 1 minuteur.");
        for _ in 0..MAXIMUM {
            m.ajouter(5.0, "", apres(0));
        }
        assert!(m.ajouter(5.0, "", apres(0)).starts_with("J'ai déjà 10 minuteurs"));
        assert_eq!(m.annuler(), "J'ai annulé 10 minuteurs.");
        assert!(m.echus(apres(9999)).is_empty());
    }

    #[test]
    fn seules_ses_lignes_de_menu() {
        assert_eq!(duree_choisie("minuteur-45"), Some(45));
        assert_eq!(duree_choisie(ANNULER), None);
        assert_eq!(duree_choisie("minuteur-7"), None);
        assert_eq!(duree_choisie("mesures"), None);
    }

    #[test]
    fn la_pause_vient_apres_assez_d_activite() {
        let (mut pause, seconde) = (Pause::default(), Duration::from_secs(1));
        let mut tours = |n: u32, inactivite, minutes, calme| {
            (0..n).filter(|_| pause.tour(seconde, inactivite, minutes, || calme)).count()
        };
        assert_eq!(tours(59, 0.0, 1.0, true), 0);
        assert_eq!(tours(1, 299.0, 1.0, true), 1);
        // Une absence remet à zéro
        assert_eq!(tours(59, 0.0, 1.0, true) + tours(1, 300.0, 1.0, true) + tours(59, 0.0, 1.0, true), 0);
        // En plein écran, un seul rappel, après
        assert_eq!(tours(500, 0.0, 1.0, false), 0);
        assert_eq!(tours(2, 0.0, 1.0, true), 1);
        // Désactivée
        assert_eq!(tours(500, 0.0, 0.0, true), 0);
        assert_eq!(tours(59, 0.0, 1.0, true), 0);
        // Après une veille aussi
        assert!(!pause.tour(Duration::from_secs(3600), 0.0, 1.0, || true));
        assert_eq!(pause.0, 0.0);
    }
}
