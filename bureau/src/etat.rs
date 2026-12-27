//! De mesures brutes à un état : repos, tranquille, occupe, attention ou alerte.
//!
//! Le personnage ne connaît que cet état : c'est le point de branchement du futur modèle 3D.
use crate::{capteurs::Mesures, config::Config, config::SURVEILLEES};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Probleme {
    pub mesure: &'static str,
    pub niveau: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Etat {
    pub etat: &'static str,
    pub problemes: Vec<Probleme>,
    pub occupes: Vec<&'static str>,
}

impl Etat {
    pub fn simple(etat: &'static str) -> Self {
        Etat { etat, problemes: vec![], occupes: vec![] }
    }
}

/// Un seuil qui ne se déclenche qu'après plusieurs relevés de suite, et ne retombe que nettement en dessous.
/// On compte des relevés, pas des secondes : après une mise en veille du PC, l'attente repart normalement.
struct Palier {
    seuil: f64,
    releves: u32,
    marge: f64,
    actif: bool,
    suite: u32,
}

impl Palier {
    fn new(seuil: f64, duree: f64, intervalle: f64, marge: f64) -> Self {
        Palier { seuil, releves: (duree / intervalle).ceil().max(1.0) as u32, marge, actif: false, suite: 0 }
    }

    fn observer(&mut self, valeur: Option<f64>) -> bool {
        (self.actif, self.suite) = match valeur {
            None => (false, 0),
            Some(v) if self.actif => (v >= self.seuil - self.marge, 0),
            Some(v) if v >= self.seuil => (self.suite + 1 >= self.releves, self.suite + 1),
            Some(_) => (false, 0),
        };
        self.actif
    }
}

pub struct Surveillant {
    paliers: Vec<(&'static str, Vec<Palier>)>,
    travail: [(&'static str, &'static str, Palier); 2],
    calme: Palier,
}

impl Surveillant {
    pub fn new(cfg: &Config) -> Self {
        let (e, intervalle) = (&cfg.etats, cfg.capteurs.intervalle);
        let seuils = |m| cfg.seuils.de(m).iter().map(|s| Palier::new(*s, e.delai, intervalle, e.marge)).collect();
        let travail = || Palier::new(e.occupe, e.delai, intervalle, 15.0);
        Surveillant {
            paliers: SURVEILLEES.iter().map(|m| (*m, seuils(m))).collect(),
            travail: [("cpu", "cpu_charge", travail()), ("gpu", "gpu_charge", travail())],
            // Palier inversé : le repos, c'est une charge qui reste *sous* le seuil
            calme: Palier::new(-e.repos, e.delai_repos, intervalle, 10.0),
        }
    }

    /// `extensible` : Windows peut encore agrandir le fichier d'échange. La mémoire virtuelle frôle alors 100 % sans danger,
    /// ce n'est donc jamais une alerte.
    pub fn observer(&mut self, mesures: &Mesures, extensible: bool) -> Etat {
        let valeur = |m: &str| mesures.get(m).copied().flatten();
        let mut problemes = vec![];
        for (mesure, paliers) in &mut self.paliers {
            let mut niveau = 0;
            for (i, palier) in paliers.iter_mut().enumerate() {
                if palier.observer(valeur(mesure)) {
                    niveau = i + 1;
                }
            }
            if *mesure == "memoire_virtuelle" && extensible {
                niveau = niveau.min(1);
            }
            if niveau > 0 {
                problemes.push(Probleme { mesure, niveau });
            }
        }
        problemes.sort_by_key(|p| std::cmp::Reverse(p.niveau)); // tri stable : à égalité, l'ordre de SURVEILLEES
        let mut occupes = vec![];
        for (qui, mesure, palier) in &mut self.travail {
            if palier.observer(valeur(mesure)) {
                occupes.push(*qui);
            }
        }
        let charge = [valeur("cpu_charge"), valeur("gpu_charge")].into_iter().flatten().reduce(f64::max);
        let calme = self.calme.observer(charge.map(|c| -c));
        let etat = match problemes.first() {
            Some(p) if p.niveau >= 2 => "alerte",
            Some(_) => "attention",
            None if !occupes.is_empty() => "occupe",
            None if calme => "repos",
            None => "tranquille",
        };
        Etat { etat, problemes, occupes }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn suite(s: &mut Surveillant, n: usize, valeurs: &[(&'static str, f64)]) -> Etat {
        let mut m =
            Mesures::from([("cpu_temperature", Some(50.0)), ("cpu_charge", Some(30.0)), ("gpu_charge", Some(5.0))]);
        m.extend(valeurs.iter().map(|(k, v)| (*k, Some(*v))));
        (0..n).map(|_| s.observer(&m, false)).last().unwrap()
    }

    #[test]
    fn une_pointe_ne_declenche_rien() {
        let mut s = Surveillant::new(&Config::default());
        assert_eq!(suite(&mut s, 2, &[("cpu_temperature", 95.0)]).etat, "tranquille");
        assert_eq!(suite(&mut s, 1, &[]).etat, "tranquille");
        assert_eq!(suite(&mut s, 2, &[("cpu_temperature", 95.0)]).etat, "tranquille"); // le compte est reparti de zéro
    }

    #[test]
    fn chaleur_durable_puis_retombee() {
        let mut s = Surveillant::new(&Config::default());
        for (n, temperature, attendu) in [
            (3, 85.0, "attention"),
            (3, 93.0, "alerte"),
            (1, 89.0, "alerte"),
            (1, 87.0, "attention"),
            (1, 75.0, "tranquille"),
        ] {
            assert_eq!(suite(&mut s, n, &[("cpu_temperature", temperature)]).etat, attendu, "{temperature}");
        }
    }

    #[test]
    fn le_plus_grave_passe_devant() {
        let r = suite(
            &mut Surveillant::new(&Config::default()),
            3,
            &[("cpu_temperature", 85.0), ("ram", 97.0), ("gpu_charge", 99.0)],
        );
        assert_eq!(r.etat, "alerte");
        assert_eq!(r.problemes.iter().map(|p| p.mesure).collect::<Vec<_>>(), ["ram", "cpu_temperature"]);
    }

    #[test]
    fn travail_et_repos() {
        let mut s = Surveillant::new(&Config::default());
        assert_eq!(suite(&mut s, 3, &[("gpu_charge", 90.0)]).occupes, ["gpu"]);
        assert_eq!(suite(&mut s, 59, &[("cpu_charge", 5.0)]).etat, "tranquille");
        assert_eq!(suite(&mut s, 1, &[("cpu_charge", 5.0)]).etat, "repos");
        assert_eq!(suite(&mut s, 1, &[("cpu_charge", 20.0)]).etat, "repos"); // un sursaut ne la réveille pas
        assert_eq!(suite(&mut s, 1, &[("cpu_charge", 40.0)]).etat, "tranquille");
    }

    #[test]
    fn memoire_virtuelle_pleine_mais_extensible() {
        for (extensible, attendu) in [(true, "attention"), (false, "alerte")] {
            let (mut s, m) = (Surveillant::new(&Config::default()), Mesures::from([("memoire_virtuelle", Some(99.0))]));
            assert_eq!((0..3).map(|_| s.observer(&m, extensible)).last().unwrap().etat, attendu);
        }
    }

    #[test]
    fn capteurs_absents() {
        let mut s = Surveillant::new(&Config::default());
        assert_eq!((0..5).map(|_| s.observer(&Mesures::new(), false)).last().unwrap(), Etat::simple("tranquille"));
    }
}
