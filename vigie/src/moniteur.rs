//! La boucle de surveillance : relève les capteurs, en déduit l'état, garde l'historique des courbes.
use crate::capteurs::{self, Mesures, Releve};
use crate::commun::ouvrir;
use crate::config::{Config, Etats, Seuils};
use crate::etat::{Chaleur, Etat, Surveillant};
use crate::memoire::{self, Programme, Systeme};
use crate::phrases;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const ECHECS_TOLERES: u32 = 2; // relevés manqués (PC très chargé) avant d'annoncer que les capteurs ont disparu
const DUREE_FIGEE: f64 = 20.0; // secondes sans qu'aucun chiffre ne bouge : LibreHardwareMonitor est figé
const DUREE_PROGRAMMES: f64 = 10.0; // secondes entre deux recherches de qui utilise la mémoire
const DUREE_PHRASE: f64 = 40.0; // secondes avant de dire autre chose quand rien ne change

#[derive(Clone, Serialize)]
pub struct Instantane {
    t: f64,
    #[serde(flatten)]
    pub etat: Etat,
    pub chaleur: Option<usize>,
    pub mesures: Mesures,
    pub releve: Option<Releve>,
    phrase: String,
    /// Problème de mémoire : les deux programmes qui en prennent le plus.
    gourmands: Option<String>,
    pub programmes: Vec<Programme>,
}

impl Instantane {
    /// Change à chaque relevé.
    pub fn horodatage(&self) -> f64 {
        self.t
    }
}

#[derive(Clone, Serialize)]
pub struct Point {
    t: f64,
    #[serde(flatten)]
    mesures: Mesures,
}

#[derive(Serialize)]
pub struct Historique {
    intervalle: f64,
    duree: f64,
    points: Vec<Point>,
}

/// Ce que lisent les fenêtres.
struct Partage {
    dernier: Instantane,
    points: VecDeque<Point>,
}

#[derive(Clone)]
pub struct Vue {
    cfg: Arc<Mutex<Config>>,
    partage: Arc<Mutex<Partage>>,
}

impl Vue {
    fn ouvrir(&self) -> MutexGuard<'_, Partage> {
        ouvrir(&self.partage)
    }

    /// Les réglages du moment : à relire à chaque tour, sans les garder.
    pub fn cfg(&self) -> Config {
        ouvrir(&self.cfg).clone()
    }

    /// La fenêtre des réglages vient d'enregistrer : chacun les relira à son prochain tour.
    pub fn changer(&self, cfg: Config) {
        *ouvrir(&self.cfg) = cfg;
    }

    pub fn instantane(&self) -> Instantane {
        self.ouvrir().dernier.clone()
    }

    /// La pire valeur tenue de chaque mesure, et les minutes que couvrent les points qui ont servi.
    pub fn pires(&self) -> (Mesures, f64) {
        let cfg = self.cfg();
        let c = &cfg.capteurs;
        // Après une mise en veille, des points bien plus vieux que les courbes restent en mémoire
        let depuis = maintenant() - c.duree();
        let partage = self.ouvrir();
        let recents: Vec<_> = partage.points.iter().filter(|p| p.t >= depuis).map(|p| &p.mesures).collect();
        // Comme pour les alertes : une valeur ne compte que si elle dure `delai`
        let n = (cfg.etats.delai / c.intervalle).ceil().max(1.0) as usize;
        (tenues(&recents, n), recents.len() as f64 * c.intervalle / 60.0)
    }

    pub fn historique(&self) -> Historique {
        let c = self.cfg().capteurs;
        Historique {
            intervalle: c.intervalle,
            duree: c.duree(),
            points: self.ouvrir().points.iter().cloned().collect(),
        }
    }
}

/// Pour chaque mesure, la plus haute valeur tenue `n` relevés de suite. Avec moins de `n` points, la plus basse.
fn tenues(points: &[&Mesures], n: usize) -> Mesures {
    let mut tenues = Mesures::new();
    for &mesure in points.iter().flat_map(|p| p.keys()) {
        tenues.entry(mesure).or_insert_with(|| {
            let valeurs: Vec<_> = points.iter().map(|p| p.get(mesure).copied().flatten()).collect();
            // Si on a moins de points que demandé, un relevé sans la mesure ne doit pas tout faire perdre
            if points.len() < n {
                return valeurs.into_iter().flatten().reduce(f64::min);
            }
            let tenue =
                |suite: &[Option<f64>]| suite.iter().copied().collect::<Option<Vec<_>>>()?.into_iter().reduce(f64::min);
            valeurs.windows(n).filter_map(tenue).reduce(f64::max)
        });
    }
    tenues
}

pub struct Moniteur {
    pub vue: Vue,
    systeme: Box<dyn Systeme>,
    programmes: Vec<Programme>,
    age_programmes: f64,
    surveillant: Surveillant,
    chaleur: Chaleur,
    regles: Regles,
    precedent: Option<Releve>,
    age_releve: f64,
    echecs: u32,
    sujet: String,
    modele: &'static str,
    age_phrase: f64,
}

/// Ce dont dépendent l'état et la couleur.
type Regles = (Etats, Seuils, f64);

fn regles(cfg: &Config) -> Regles {
    (cfg.etats.clone(), cfg.seuils.clone(), cfg.capteurs.intervalle)
}

fn maintenant() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

impl Moniteur {
    pub fn new(cfg: Config, systeme: Box<dyn Systeme>) -> Self {
        let dernier = Instantane {
            t: maintenant(),
            etat: Etat::simple("deconnecte"),
            chaleur: None,
            mesures: Mesures::new(),
            releve: None,
            phrase: "J'allume les capteurs…".into(),
            gourmands: None,
            programmes: vec![],
        };
        let partage = Arc::new(Mutex::new(Partage { dernier, points: VecDeque::new() }));
        Moniteur {
            systeme,
            programmes: vec![],
            age_programmes: DUREE_PROGRAMMES,
            surveillant: Surveillant::new(&cfg),
            chaleur: Chaleur::new(cfg.clone()),
            regles: regles(&cfg),
            vue: Vue { cfg: Arc::new(Mutex::new(cfg)), partage },
            precedent: None,
            age_releve: 0.0,
            echecs: 0,
            sujet: String::new(),
            modele: "",
            age_phrase: 0.0,
        }
    }

    /// Repartir de zéro seulement si le jugement change : régler la LED ne doit pas faire oublier une alerte.
    fn suivre_les_reglages(&mut self, cfg: &Config) {
        if regles(cfg) != self.regles {
            self.regles = regles(cfg);
            self.surveillant = Surveillant::new(cfg);
            self.chaleur = Chaleur::new(cfg.clone());
        }
    }

    pub fn noter(&mut self, lecture: Result<Releve, String>) {
        let cfg = self.vue.cfg();
        self.suivre_les_reglages(&cfg);
        let intervalle = cfg.capteurs.intervalle;
        if let Ok(releve) = &lecture {
            // Sans les commandes : les nôtres ne doivent pas faire croire qu'un LibreHardwareMonitor figé vit encore
            let releve = Releve { commandes: vec![], ..releve.clone() };
            let fige = self.precedent.as_ref() == Some(&releve);
            self.age_releve = if fige { self.age_releve + intervalle } else { 0.0 };
            self.precedent = Some(releve);
        }
        match lecture {
            Ok(_) if self.age_releve >= DUREE_FIGEE => self.perdre_les_capteurs(),
            Ok(releve) => {
                self.echecs = 0;
                let mesures = capteurs::mesures(&releve);
                self.age_programmes += intervalle;
                if self.age_programmes >= DUREE_PROGRAMMES {
                    (self.programmes, self.age_programmes) = (self.systeme.programmes(), 0.0);
                }
                let totale = |m: &Option<capteurs::Memoire>| m.as_ref().and_then(|m| m.totale);
                let extensible = totale(&releve.ram)
                    .zip(totale(&releve.virtuelle))
                    .is_some_and(|(ram, virtuelle)| self.systeme.fichier_extensible(ram, virtuelle));
                let etat = self.surveillant.observer(&mesures, extensible);
                self.publier(etat, mesures, Some(releve));
            }
            Err(_) => {
                self.echecs += 1;
                if self.echecs > ECHECS_TOLERES || self.vue.ouvrir().dernier.releve.is_none() {
                    self.perdre_les_capteurs();
                }
            }
        }
    }

    fn perdre_les_capteurs(&mut self) {
        self.surveillant = Surveillant::new(&self.vue.cfg());
        self.publier(Etat::simple("deconnecte"), Mesures::new(), None);
    }

    fn publier(&mut self, etat: Etat, mesures: Mesures, releve: Option<Releve>) {
        let (sujet, c) = (phrases::sujet(&etat), self.vue.cfg().capteurs);
        self.age_phrase += c.intervalle;
        if sujet != self.sujet || self.age_phrase >= DUREE_PHRASE || phrases::dire(self.modele, &mesures).is_none() {
            self.modele = phrases::choisir(&sujet, &mesures, self.modele);
            (self.sujet, self.age_phrase) = (sujet, 0.0);
        }
        let (t, phrase) = (maintenant(), phrases::dire(self.modele, &mesures).unwrap_or_default());
        let place = ((c.duree() / c.intervalle).round() as usize).max(2);
        let gourmands = etat.problemes.first().and_then(|p| memoire::gourmands(&self.programmes, p.mesure));
        let programmes = self.programmes.clone();
        let chaleur = self.chaleur.observer(&mesures); // sans mesures, il oublie et repart de zéro
        let mut p = self.vue.ouvrir();
        if releve.is_some() {
            p.points.push_back(Point { t, mesures: mesures.clone() });
            while p.points.len() > place {
                p.points.pop_front();
            }
        }
        p.dernier = Instantane { t, etat, chaleur, mesures, releve, phrase, gourmands, programmes };
    }

    pub fn demarrer(mut self) {
        std::thread::spawn(move || {
            // Une seule fois : si on le ferme ensuite, c'est voulu
            if capteurs::lire(&self.vue.cfg().capteurs.url).is_err() {
                capteurs::lancer();
            }
            loop {
                let url = self.vue.cfg().capteurs.url;
                self.noter(capteurs::lire(&url).and_then(|arbre| capteurs::extraire(&arbre)));
                // Par petits sommeils : un intervalle raccourci n'attend pas la fin de l'ancien
                let debut = Instant::now();
                loop {
                    let reste = self.vue.cfg().capteurs.intervalle - debut.elapsed().as_secs_f64();
                    if reste <= 0.0 {
                        break;
                    }
                    std::thread::sleep(Duration::from_secs_f64(reste.min(0.5)));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capteurs::{extraire, tests::arbre};

    struct Faux;

    impl Systeme for Faux {
        fn programmes(&mut self) -> Vec<Programme> {
            vec![Programme { nom: "pnj".into(), virtuelle: 10.0, ram: 5.0, detail: vec![] }]
        }
        fn fichier_extensible(&self, _: f64, _: f64) -> bool {
            true
        }
    }

    fn moniteur(cfg: Config) -> Moniteur {
        Moniteur::new(cfg, Box::new(Faux))
    }

    fn json(m: &Moniteur) -> serde_json::Value {
        serde_json::to_value(m.vue.instantane()).unwrap()
    }

    #[test]
    fn du_capteur_a_la_fenetre() {
        let mut m = moniteur(Config::default());
        assert_eq!(json(&m)["etat"], "deconnecte"); // avant le premier relevé
        for _ in 0..3 {
            m.noter(extraire(&arbre("93,0 °C", "63,2 %")));
        }
        let e = json(&m);
        assert_eq!((&e["etat"], &e["problemes"][0]["niveau"]), (&"alerte".into(), &2.into()));
        assert!(e["phrase"].as_str().unwrap().contains("93 °C"));
        assert_eq!((e["gourmands"].is_null(), &e["programmes"][0]["nom"]), (true, &"pnj".into()));
        assert_eq!(e["chaleur"], 3);
        assert_eq!(e["releve"]["disques"][0]["temperature"], 44.0);
        let h = serde_json::to_value(m.vue.historique()).unwrap();
        assert_eq!((h["points"].as_array().unwrap().len(), &h["points"][0]["cpu_temperature"]), (3, &93.0.into()));
    }

    #[test]
    fn capteurs_figes() {
        let mut m = moniteur(Config::default());
        let etats = |m: &mut Moniteur, cpu: &str, n: usize| {
            (0..n).for_each(|_| m.noter(extraire(&arbre(cpu, "63,2 %"))));
            json(m)["etat"].clone()
        };
        assert_eq!(etats(&mut m, "50,0 °C", 10), "tranquille");
        assert_eq!(etats(&mut m, "50,0 °C", 1), "deconnecte"); // 20 secondes sans le moindre changement
        assert_eq!(etats(&mut m, "50,1 °C", 1), "tranquille");
    }

    #[test]
    fn une_commande_ne_cache_pas_des_capteurs_figes() {
        let mut m = moniteur(Config::default());
        for tour in 0..12 {
            let mut releve = extraire(&arbre("50,0 °C", "63,2 %")).unwrap();
            let valeur = Some(f64::from(tour));
            releve.commandes = vec![capteurs::Commande { id: "x".into(), valeur, ..capteurs::Commande::default() }];
            m.noter(Ok(releve));
        }
        assert_eq!(json(&m)["etat"], "deconnecte");
    }

    #[test]
    fn panne_puis_retour() {
        let (mut m, bon) = (moniteur(Config::default()), || extraire(&arbre("58,0 °C", "63,2 %")));
        m.noter(bon());
        m.noter(Err("éteint".into()));
        m.noter(Err("éteint".into()));
        assert_eq!(json(&m)["etat"], "tranquille"); // deux relevés manqués : on garde le dernier
        m.noter(Err("éteint".into()));
        assert_eq!((&json(&m)["etat"], json(&m)["releve"].is_null()), (&"deconnecte".into(), true));
        m.noter(bon());
        assert_eq!(json(&m)["etat"], "tranquille");
        assert_eq!(m.vue.historique().points.len(), 2); // pas de point inventé pendant la panne
    }

    #[test]
    fn la_phrase_suit_le_chiffre_sans_changer() {
        let mut m = moniteur(Config::default());
        for _ in 0..3 {
            m.noter(extraire(&arbre("58,0 °C", "96,0 %")));
        }
        let avant = m.vue.instantane().phrase;
        assert_eq!(json(&m)["gourmands"], "pnj (5,0 Go)"); // la RAM manque : c'est elle qu'on compte
        m.noter(extraire(&arbre("58,0 °C", "97,0 %")));
        assert_eq!(m.vue.instantane().phrase, avant.replace("96 %", "97 %"));
        assert_ne!(m.vue.instantane().phrase, avant);
    }

    #[test]
    fn des_reglages_changes_servent_des_le_releve_suivant() {
        let mut m = moniteur(Config::default());
        let relever = |m: &mut Moniteur| (0..3).for_each(|_| m.noter(extraire(&arbre("58,0 °C", "63,2 %"))));
        relever(&mut m);
        assert_eq!(json(&m)["etat"], "tranquille");
        let mut cfg = Config::default();
        cfg.seuils.cpu_temperature = vec![50.0];
        m.vue.changer(cfg.clone());
        relever(&mut m);
        assert_eq!((&json(&m)["etat"], &json(&m)["chaleur"]), (&"attention".into(), &3.into()));
        assert_eq!(m.vue.historique().points.len(), 6); // les courbes restent
        cfg.led.active = true; // sans rapport avec le jugement : le problème reste signalé
        m.vue.changer(cfg);
        m.noter(extraire(&arbre("58,0 °C", "63,2 %")));
        assert_eq!(json(&m)["etat"], "attention");
    }

    #[test]
    fn une_valeur_ne_compte_que_si_elle_dure() {
        let tenue = |valeurs: &[Option<f64>], n| {
            let points: Vec<_> = valeurs.iter().map(|v| Mesures::from([("cpu_temperature", *v)])).collect();
            tenues(&points.iter().collect::<Vec<_>>(), n).get("cpu_temperature").copied().flatten()
        };
        let v = |l: &[f64]| l.iter().copied().map(Some).collect::<Vec<_>>();
        assert_eq!(tenue(&v(&[50.0, 99.0, 99.0, 50.0]), 3), Some(50.0)); // une pointe trop courte
        assert_eq!(tenue(&v(&[50.0, 91.0, 93.0, 92.0, 50.0]), 3), Some(91.0));
        assert_eq!(tenue(&v(&[50.0, 93.0, 50.0]), 1), Some(93.0));
        // Un relevé sans la mesure coupe la suite
        assert_eq!(tenue(&[Some(90.0), Some(90.0), None, Some(90.0), Some(40.0), Some(40.0)], 3), Some(40.0));
        assert_eq!(tenue(&[Some(90.0), None, Some(90.0), None], 3), None);
        assert_eq!(tenue(&[Some(90.0), None, Some(90.0)], 3), None); // juste assez de points : la règle normale
        // Moins de points que demandé : le plus petit de ceux qu'on a
        assert_eq!(tenue(&v(&[93.0, 60.0]), 3), Some(60.0));
        assert_eq!(tenue(&[None, Some(70.0)], 3), Some(70.0));
        assert_eq!(tenue(&[], 3), None);
    }

    #[test]
    fn les_pires_des_points_recents() {
        let mut m = moniteur(Config::default()); // 6 secondes à tenir, un relevé toutes les 2, 10 minutes gardées
        assert_eq!(m.vue.pires(), (Mesures::new(), 0.0));
        for cpu in ["93,0 °C", "93,0 °C", "93,0 °C", "60,0 °C", "99,0 °C", "99,0 °C", "58,0 °C", "58,0 °C", "58,0 °C"]
        {
            m.noter(extraire(&arbre(cpu, "63,2 %")));
        }
        let (pires, minutes) = m.vue.pires();
        assert_eq!((pires["cpu_temperature"], pires["gpu_point_chaud"]), (Some(93.0), None));
        assert_eq!(minutes, 0.3);
        // Les trois premiers datent d'avant une longue veille
        m.vue.ouvrir().points.iter_mut().take(3).for_each(|p| p.t -= 3600.0);
        let (pires, minutes) = m.vue.pires();
        assert_eq!((pires["cpu_temperature"], minutes), (Some(60.0), 0.2));
    }

    #[test]
    fn historique_borne() {
        let mut cfg = Config::default();
        cfg.capteurs.historique = 0.1;
        let mut m = moniteur(cfg);
        for _ in 0..10 {
            m.noter(extraire(&arbre("58,0 °C", "63,2 %")));
        }
        assert_eq!(m.vue.historique().points.len(), 3);
    }
}
