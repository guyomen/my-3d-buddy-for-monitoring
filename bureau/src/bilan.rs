//! Le bilan d'une partie, dit à la sortie du plein écran.
use crate::annonces::{Quand, annoncer};
use crate::ecran;
use crate::moniteur::{Instantane, Vue};
use std::time::{Duration, Instant};

const TOUR: Duration = Duration::from_secs(2);
const TROU: f64 = 30.0; // secondes entre deux tours : le PC dormait, ce n'était pas du jeu
const SORTIE: f64 = 60.0; // secondes hors du plein écran avant de dire la partie finie : un Alt-Tab ne la coupe pas
// Une vidéo ou une présentation est plus courte, ou fait à peine travailler la carte graphique
const DUREE_MIN: f64 = 10.0 * 60.0;
const CHARGE_MIN: f64 = 30.0; // % en moyenne

/// Le peu d'un relevé qui compte pour le bilan.
#[derive(Clone, Copy, Default)]
struct Vu {
    cpu: Option<f64>,
    gpu: Option<f64>,
    charge: Option<f64>,
    /// Le pire niveau dû à la chaleur : 0, 1 (attention) ou 2 (alerte).
    chaleur: usize,
}

impl From<&Instantane> for Vu {
    fn from(i: &Instantane) -> Self {
        let mesure = |m: &str| i.mesures.get(m).copied().flatten();
        // Pas le disque : la phrase n'en parle pas
        let chaud = |m: &str| matches!(m, "cpu_temperature" | "gpu_temperature" | "gpu_point_chaud");
        Vu {
            cpu: mesure("cpu_temperature"),
            gpu: mesure("gpu_temperature"),
            charge: mesure("gpu_charge"),
            chaleur: i.etat.problemes.iter().filter(|p| chaud(p.mesure)).map(|p| p.niveau).max().unwrap_or(0),
        }
    }
}

#[derive(Debug, PartialEq)]
struct Bilan {
    duree: f64,
    cpu: Option<f64>,
    gpu: Option<f64>,
    chaleur: usize,
}

#[derive(Default)]
struct Partie {
    duree: f64,
    dehors: f64,
    /// Charge × secondes, et les secondes où la charge était connue.
    travail: f64,
    mesure: f64,
    cpu: Option<f64>,
    gpu: Option<f64>,
    chaleur: usize,
}

impl Partie {
    fn jouer(&mut self, dt: f64, vu: Vu) {
        self.dehors = 0.0;
        self.duree += dt;
        if let Some(charge) = vu.charge {
            self.travail += charge * dt;
            self.mesure += dt;
        }
        let max = |a: Option<f64>, b: Option<f64>| a.into_iter().chain(b).reduce(f64::max);
        (self.cpu, self.gpu) = (max(self.cpu, vu.cpu), max(self.gpu, vu.gpu));
        self.chaleur = self.chaleur.max(vu.chaleur);
    }

    fn bilan(self) -> Option<Bilan> {
        let jeu = self.duree >= DUREE_MIN && self.mesure > 0.0 && self.travail / self.mesure >= CHARGE_MIN;
        jeu.then_some(Bilan { duree: self.duree, cpu: self.cpu, gpu: self.gpu, chaleur: self.chaleur })
    }
}

#[derive(Default)]
struct Suivi {
    partie: Option<Partie>,
}

impl Suivi {
    /// `dt` : secondes depuis le tour précédent.
    fn noter(&mut self, dt: f64, plein_ecran: bool, vu: Vu) -> Option<Bilan> {
        if plein_ecran {
            let dt = if dt > TROU { 0.0 } else { dt };
            self.partie.get_or_insert_default().jouer(dt, vu);
            return None;
        }
        let partie = self.partie.as_mut()?;
        partie.dehors += dt;
        if partie.dehors < SORTIE {
            return None;
        }
        self.partie.take()?.bilan()
    }
}

/// « 45 min », « 2 h », « 2 h 05 ».
fn lisible(secondes: f64) -> String {
    let minutes = (secondes / 60.0).round() as u64;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m:02}"),
    }
}

fn phrase(b: &Bilan, variante: usize) -> String {
    let duree = lisible(b.duree);
    let debut = match variante % 3 {
        0 => format!("{duree} de jeu !"),
        1 => format!("Fin de partie après {duree} !"),
        _ => format!("Belle partie de {duree} !"),
    };
    let temperatures = match (b.gpu, b.cpu) {
        (Some(g), Some(c)) => format!(" Carte graphique à {g:.0} °C au plus, processeur à {c:.0} °C"),
        (Some(g), None) => format!(" Carte graphique à {g:.0} °C au plus"),
        (None, Some(c)) => format!(" Processeur à {c:.0} °C au plus"),
        (None, None) => return debut,
    };
    let fin = match b.chaleur {
        0 => "tout va bien ♪",
        1 => "ça a chauffé.",
        _ => "ça a trop chauffé, pense aux ventilateurs !",
    };
    format!("{debut}{temperatures} : {fin}")
}

pub fn demarrer(vue: Vue) {
    std::thread::spawn(move || {
        let (mut suivi, mut avant, mut dites) = (Suivi::default(), Instant::now(), 0);
        loop {
            std::thread::sleep(TOUR);
            let dt = avant.elapsed().as_secs_f64();
            avant = Instant::now();
            if !vue.cfg().annonces.bilan {
                suivi = Suivi::default(); // coupé en cours de partie : rien à dire ensuite
                continue;
            }
            if let Some(bilan) = suivi.noter(dt, ecran::plein_ecran(), Vu::from(&vue.instantane())) {
                annoncer(&phrase(&bilan, dites), Quand::AuCalme);
                dites += 1;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const JEU: Vu = Vu { cpu: Some(60.0), gpu: Some(70.0), charge: Some(90.0), chaleur: 0 };

    /// Des tours de 2 secondes pendant tant de minutes ; rend les bilans tombés.
    fn passer(s: &mut Suivi, minutes: f64, plein_ecran: bool, vu: Vu) -> Vec<Bilan> {
        (0..(minutes * 30.0).round() as usize).filter_map(|_| s.noter(2.0, plein_ecran, vu)).collect()
    }

    /// Une partie de tant de minutes, puis on en sort.
    fn partie(minutes: f64, vu: Vu) -> Vec<Bilan> {
        let mut s = Suivi::default();
        assert!(passer(&mut s, minutes, true, vu).is_empty());
        passer(&mut s, 5.0, false, Vu::default())
    }

    #[test]
    fn une_partie_normale_est_resumee_une_fois() {
        let mut s = Suivi::default();
        assert!(passer(&mut s, 5.0, false, JEU).is_empty()); // rien avant le plein écran
        passer(&mut s, 100.0, true, JEU);
        passer(&mut s, 25.0, true, Vu { cpu: Some(71.0), gpu: Some(78.0), ..JEU });
        assert!(passer(&mut s, 0.9, false, Vu::default()).is_empty());
        let bilans = passer(&mut s, 5.0, false, Vu::default());
        assert_eq!(bilans, [Bilan { duree: 125.0 * 60.0, cpu: Some(71.0), gpu: Some(78.0), chaleur: 0 }]);
    }

    #[test]
    fn ni_video_ni_partie_eclair_ni_capteur_absent() {
        assert!(partie(90.0, Vu { charge: Some(12.0), ..JEU }).is_empty());
        assert!(partie(90.0, Vu { charge: None, ..JEU }).is_empty());
        assert!(partie(9.0, JEU).is_empty());
        assert_eq!(partie(11.0, JEU).len(), 1);
    }

    #[test]
    fn un_alt_tab_ne_coupe_pas_et_ne_compte_pas() {
        let mut s = Suivi::default();
        passer(&mut s, 6.0, true, JEU);
        // Ce qui chauffe dehors n'est pas la faute du jeu
        assert!(passer(&mut s, 0.8, false, Vu { cpu: Some(99.0), chaleur: 2, ..JEU }).is_empty());
        passer(&mut s, 6.0, true, JEU);
        assert!(passer(&mut s, 0.8, false, JEU).is_empty()); // la minute repart de zéro
        passer(&mut s, 1.0, true, JEU);
        let bilans = passer(&mut s, 2.0, false, JEU);
        assert_eq!(bilans, [Bilan { duree: 13.0 * 60.0, cpu: Some(60.0), gpu: Some(70.0), chaleur: 0 }]);
    }

    #[test]
    fn la_mise_en_veille_ne_compte_pas() {
        let mut s = Suivi::default();
        passer(&mut s, 20.0, true, JEU);
        assert_eq!(s.noter(8.0 * 3600.0, true, JEU), None); // réveil, le jeu est toujours là
        assert_eq!(passer(&mut s, 2.0, false, JEU)[0].duree, 20.0 * 60.0);
        passer(&mut s, 20.0, true, JEU);
        // Réveil hors du jeu : la partie est finie depuis longtemps
        assert_eq!(s.noter(3600.0, false, JEU).map(|b| b.duree), Some(20.0 * 60.0));
    }

    #[test]
    fn la_pire_chaleur_est_retenue() {
        let mut s = Suivi::default();
        passer(&mut s, 5.0, true, Vu { chaleur: 2, ..JEU });
        passer(&mut s, 10.0, true, Vu { chaleur: 1, ..JEU });
        assert_eq!(passer(&mut s, 2.0, false, JEU)[0].chaleur, 2);
    }

    #[test]
    fn les_phrases() {
        let durees = [45.0, 59.8, 125.0, 180.0].map(|m| lisible(m * 60.0));
        assert_eq!(durees, ["45 min", "1 h", "2 h 05", "3 h"]);
        let mut b = Bilan { duree: 7500.0, cpu: Some(71.2), gpu: Some(77.8), chaleur: 0 };
        assert_eq!(
            phrase(&b, 0),
            "2 h 05 de jeu ! Carte graphique à 78 °C au plus, processeur à 71 °C : tout va bien ♪"
        );
        b.chaleur = 1;
        assert!(phrase(&b, 1).ends_with("ça a chauffé."));
        (b.chaleur, b.gpu) = (2, None);
        assert!(phrase(&b, 2).contains("Processeur à 71 °C au plus : ça a trop chauffé, pense aux ventilateurs"));
        b.cpu = None;
        assert_eq!(phrase(&b, 0), "2 h 05 de jeu !");
    }
}
