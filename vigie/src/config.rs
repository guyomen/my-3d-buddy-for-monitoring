//! Réglages : config.toml dans %APPDATA%\Vigie, créé au premier lancement.
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

pub const EXEMPLE: &str = include_str!("../config.toml.example");

/// The places of a case a fan can sit in: key in config.toml, name in a fan's `nom`, and whether its air goes in or out.
pub const PLACES: [(&str, &str, bool); 6] = [
    ("haut", "haut", true),
    ("bas", "bas", true),
    ("arriere", "arrière", true),
    ("avant", "avant", true),
    ("processeur", "processeur", false),
    ("gpu", "carte graphique", false),
];

/// Les mesures comparées à des seuils, de la plus à la moins prioritaire.
pub const SURVEILLEES: [&str; 8] = [
    "cpu_temperature",
    "gpu_temperature",
    "gpu_point_chaud",
    "disque_temperature",
    "ram",
    "memoire_virtuelle",
    "gpu_memoire",
    "disque_espace",
];

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub capteurs: Capteurs,
    pub etats: Etats,
    pub seuils: Seuils,
    pub led: Led,
    pub annonces: Annonces,
    pub sons: Sons,
    pub ia: Ia,
    /// Aucun par défaut : la vigie ne commande que ce qu'on lui décrit.
    pub ventilateurs: Vec<Ventilateur>,
    /// Where the fans sit, for the fans window only: fans.rs never reads it, it drives from `ventilateurs`.
    pub emplacements: Vec<Place>,
}

/// One `[[emplacements]]` table. Its fields are the keys of config.toml.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub place: String,
    pub nombre: i64,
    /// "entre" or "sort"; none for the processor and the graphics card.
    #[serde(default)]
    pub sens: Option<String>,
    #[serde(default)]
    pub commande: Option<String>,
}

/// Un ventilateur à commander, une table `[[ventilateurs]]`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ventilateur {
    /// L'identifiant de sa commande dans LibreHardwareMonitor.
    pub commande: String,
    pub nom: String,
    /// « processeur » ou « boitier ».
    pub genre: String,
    /// En % : jamais moins, sauf arrêt.
    pub minimum: f64,
    #[serde(default)]
    pub arret: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Capteurs {
    pub url: String,
    pub intervalle: f64,
    pub historique: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Etats {
    pub occupe: f64,
    pub repos: f64,
    pub delai: f64,
    pub delai_repos: f64,
    pub marge: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Seuils {
    pub cpu_temperature: Vec<f64>,
    pub gpu_temperature: Vec<f64>,
    pub gpu_point_chaud: Vec<f64>,
    pub disque_temperature: Vec<f64>,
    pub ram: Vec<f64>,
    pub memoire_virtuelle: Vec<f64>,
    pub gpu_memoire: Vec<f64>,
    pub disque_espace: Vec<f64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Led {
    pub active: bool,
    pub adresse: String,
    pub intensite: f64,
}

/// Ce que le personnage dit de lui-même, en plus de l'état du PC.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Annonces {
    pub bilan: bool,
    pub nouvelle_version: bool,
    /// Minutes d'activité avant de proposer une pause ; 0 : jamais.
    pub pause: f64,
}

/// Joués par la page du personnage, voir sons.js.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sons {
    /// Les minuteurs et les problèmes.
    pub signaux: bool,
    pub voix: bool,
    pub volume: f64,
}

/// L'IA sur ce PC qui explique l'audit ; sans modèle, elle est éteinte.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ia {
    pub modele: String,
}

impl Seuils {
    pub fn de(&self, mesure: &str) -> &[f64] {
        match mesure {
            "cpu_temperature" => &self.cpu_temperature,
            "gpu_temperature" => &self.gpu_temperature,
            "gpu_point_chaud" => &self.gpu_point_chaud,
            "disque_temperature" => &self.disque_temperature,
            "ram" => &self.ram,
            "memoire_virtuelle" => &self.memoire_virtuelle,
            "gpu_memoire" => &self.gpu_memoire,
            "disque_espace" => &self.disque_espace,
            _ => &[],
        }
    }
}

impl Capteurs {
    /// Ce que couvrent les courbes, en secondes.
    pub fn duree(&self) -> f64 {
        self.historique * 60.0
    }
}

impl Default for Capteurs {
    fn default() -> Self {
        Capteurs { url: "http://127.0.0.1:8085/data.json".into(), intervalle: 2.0, historique: 10.0 }
    }
}

impl Default for Etats {
    fn default() -> Self {
        Etats { occupe: 60.0, repos: 15.0, delai: 6.0, delai_repos: 120.0, marge: 4.0 }
    }
}

impl Default for Seuils {
    fn default() -> Self {
        Seuils {
            cpu_temperature: vec![80.0, 92.0],
            gpu_temperature: vec![80.0, 90.0],
            gpu_point_chaud: vec![95.0, 105.0],
            disque_temperature: vec![70.0, 80.0],
            ram: vec![88.0, 95.0],
            memoire_virtuelle: vec![90.0, 97.0],
            gpu_memoire: vec![97.0],
            disque_espace: vec![90.0, 96.0],
        }
    }
}

impl Default for Led {
    fn default() -> Self {
        Led { active: false, adresse: "jdr-station.local".into(), intensite: 100.0 }
    }
}

impl Default for Annonces {
    fn default() -> Self {
        Annonces { bilan: true, nouvelle_version: true, pause: 0.0 }
    }
}

impl Default for Sons {
    fn default() -> Self {
        Sons { signaux: true, voix: true, volume: 50.0 }
    }
}

pub fn lire(texte: &str) -> Result<Config, String> {
    let cfg: Config = toml::from_str(texte).map_err(|e| e.to_string())?;
    let positifs = [
        ("[capteurs] intervalle", cfg.capteurs.intervalle),
        ("[capteurs] historique", cfg.capteurs.historique),
        ("[etats] occupe", cfg.etats.occupe),
        ("[etats] repos", cfg.etats.repos),
        ("[etats] delai", cfg.etats.delai),
        ("[etats] delai_repos", cfg.etats.delai_repos),
        ("[etats] marge", cfg.etats.marge),
    ];
    if let Some((nom, _)) = positifs.iter().find(|(_, v)| !(v.is_finite() && *v > 0.0)) {
        return Err(format!("{nom} : un nombre positif est attendu."));
    }
    if !(1.0..=100.0).contains(&cfg.led.intensite) {
        return Err("[led] intensite : un nombre de 1 à 100 est attendu.".into());
    }
    if !(cfg.annonces.pause.is_finite() && cfg.annonces.pause >= 0.0) {
        return Err("[annonces] pause : un nombre de minutes est attendu, ou 0 pour ne rien rappeler.".into());
    }
    if !(0.0..=100.0).contains(&cfg.sons.volume) {
        return Err("[sons] volume : un nombre de 0 à 100 est attendu.".into());
    }
    if cfg.led.adresse.is_empty() || cfg.led.adresse.contains(['/', ' ']) {
        return Err("[led] adresse : un nom ou une adresse IP est attendu, sans « http:// ».".into());
    }
    for mesure in SURVEILLEES {
        let seuils = cfg.seuils.de(mesure);
        if seuils.len() > 2 || !seuils.is_sorted() {
            return Err(format!("[seuils] {mesure} : [attention, alerte] est attendu, du plus petit au plus grand."));
        }
    }
    for (i, v) in cfg.ventilateurs.iter().enumerate() {
        let faux = |quoi| Err(format!("[[ventilateurs]] « {} » : {quoi}", v.nom));
        if !est_une_commande(&v.commande) {
            return faux(COMMANDE_ATTENDUE);
        }
        if cfg.ventilateurs[..i].iter().any(|autre| autre.commande == v.commande) {
            return faux("cette commande est déjà décrite plus haut.");
        }
        if !["processeur", "boitier"].contains(&v.genre.as_str()) {
            return faux("genre attend \"processeur\" ou \"boitier\".");
        }
        if !(1.0..=100.0).contains(&v.minimum) {
            return faux("minimum attend un nombre de 1 à 100.");
        }
        if v.arret && v.genre == "processeur" {
            return faux("un ventilateur du processeur ne s'arrête jamais : retirez arret.");
        }
    }
    verifier_les_emplacements(&cfg.emplacements)?;
    Ok(cfg)
}

const COMMANDE_ATTENDUE: &str = "commande attend un identifiant comme « /lpc/it8689e/0/control/0 ».";

fn est_une_commande(commande: &str) -> bool {
    commande.starts_with('/') && commande.contains("/control/")
}

fn verifier_les_emplacements(emplacements: &[Place]) -> Result<(), String> {
    for (i, e) in emplacements.iter().enumerate() {
        let faux = |quoi: &str| Err(format!("[[emplacements]] « {} » : {quoi}", e.place));
        let Some(&(cle, _, boitier)) = PLACES.iter().find(|p| p.0 == e.place) else {
            return faux("place attend \"haut\", \"bas\", \"arriere\", \"avant\", \"processeur\" ou \"gpu\".");
        };
        if emplacements[..i].iter().any(|autre| autre.place == e.place) {
            return faux("cette place est déjà décrite plus haut.");
        }
        if !(1..=6).contains(&e.nombre) {
            return faux("nombre attend un nombre de ventilateurs, de 1 à 6 ; sans ventilateur, retirez la table.");
        }
        match e.sens.as_deref() {
            Some("entre" | "sort") if boitier => {}
            _ if boitier => return faux("sens attend \"entre\" ou \"sort\"."),
            Some(_) => return faux("retirez sens : il ne sert que pour haut, bas, arriere et avant."),
            None => {}
        }
        if let Some(commande) = &e.commande {
            if cle == "gpu" {
                return faux("retirez commande : la carte graphique règle ses ventilateurs toute seule.");
            }
            if !est_une_commande(commande) {
                return faux(COMMANDE_ATTENDUE);
            }
        }
    }
    Ok(())
}

/// Un fichier illisible n'empêche pas de surveiller : on prend les valeurs par défaut, et l'erreur est affichée.
pub fn charger(dossier: &Path) -> (Config, Option<String>) {
    let fichier = dossier.join("config.toml");
    if !fichier.exists() {
        let _ = fs::create_dir_all(dossier).and_then(|()| fs::write(&fichier, EXEMPLE));
    }
    match fs::read_to_string(&fichier).map_err(|e| e.to_string()).and_then(|texte| lire(&texte)) {
        Ok(cfg) => (cfg, None),
        Err(e) => (Config::default(), Some(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_exemple_donne_les_valeurs_par_defaut() {
        assert_eq!(format!("{:?}", lire(EXEMPLE).unwrap()), format!("{:?}", Config::default()));
    }

    #[test]
    fn un_fichier_partiel_est_complete() {
        let cfg = lire("[seuils]\nram = [50]").unwrap();
        assert_eq!((cfg.seuils.ram, cfg.etats.occupe), (vec![50.0], 60.0));
        assert!(!cfg.led.active); // un fichier d'avant la LED reste valable
        assert_eq!(cfg.ia.modele, ""); // et d'avant l'IA
        assert_eq!(lire("[ia]\nmodele = \"petit:1b\"").unwrap().ia.modele, "petit:1b");
    }

    #[test]
    fn les_ventilateurs() {
        let table = |commande: &str, genre: &str, minimum: &str, arret: bool| {
            format!(
                "[[ventilateurs]]\ncommande = \"{commande}\"\nnom = \"x\"\ngenre = \"{genre}\"\n\
                 minimum = {minimum}\narret = {arret}\n"
            )
        };
        assert!(Config::default().ventilateurs.is_empty());
        let bon =
            table("/lpc/a/control/0", "processeur", "20", false) + &table("/lpc/a/control/3", "boitier", "50", true);
        assert_eq!(lire(&bon).unwrap().ventilateurs.len(), 2);
        // L'exemple en commentaire est valable une fois décommenté
        let exemple: String = EXEMPLE
            .lines()
            .skip_while(|l| !l.starts_with("# [[ventilateurs]]"))
            .filter_map(|l| l.strip_prefix("# ").filter(|l| l.starts_with('[') || l.contains(" = ")))
            .map(|l| format!("{l}\n"))
            .collect();
        let exemple = lire(&exemple).unwrap();
        assert!(!exemple.ventilateurs.is_empty() && !exemple.emplacements.is_empty());
        for (texte, message) in [
            (table("/lpc/a/fan/0", "boitier", "20", false), "identifiant"),
            (table("/a/control/0", "boitier", "20", false).repeat(2), "déjà décrite"),
            (table("/a/control/0", "gpu", "20", false), "\"processeur\" ou \"boitier\""),
            (table("/a/control/0", "boitier", "0", false), "de 1 à 100"),
            (table("/a/control/0", "boitier", "101", false), "de 1 à 100"),
            (table("/a/control/0", "processeur", "20", true), "ne s'arrête jamais"),
            ("[[ventilateurs]]\nnom = \"x\"".into(), "commande"),
        ] {
            let erreur = lire(&texte).unwrap_err();
            assert!(erreur.contains(message), "{erreur}");
        }
    }

    #[test]
    fn the_places() {
        let table = |place: &str, rest: &str| format!("[[emplacements]]\nplace = \"{place}\"\n{rest}\n");
        let good = table("haut", "nombre = 2\nsens = \"sort\"\ncommande = \"/a/control/2\"")
            + &table("bas", "nombre = 6\nsens = \"entre\"\ncommande = \"/a/control/2\"")
            + &table("processeur", "nombre = 1\ncommande = \"/a/control/0\"")
            + &table("gpu", "nombre = 3");
        assert_eq!(lire(&good).unwrap().emplacements.len(), 4);
        for (text, message) in [
            (table("gauche", "nombre = 1"), "place attend"),
            (table("gpu", "nombre = 1").repeat(2), "déjà décrite"),
            (table("gpu", "nombre = 0"), "de 1 à 6"),
            (table("gpu", "nombre = 7"), "de 1 à 6"),
            (table("gpu", "nombre = -1"), "de 1 à 6"),
            (table("avant", "nombre = 1"), "sens attend"),
            (table("avant", "nombre = 1\nsens = \"dehors\""), "sens attend"),
            (table("processeur", "nombre = 1\nsens = \"sort\""), "retirez sens"),
            (table("gpu", "nombre = 1\nsens = \"sort\""), "retirez sens"),
            (table("avant", "nombre = 1\nsens = \"entre\"\ncommande = \"/a/fan/0\""), "identifiant"),
            (table("gpu", "nombre = 1\ncommande = \"/gpu-amd/0/control/0\""), "toute seule"),
        ] {
            let error = lire(&text).unwrap_err();
            assert!(error.contains(message), "{error}");
        }
    }

    #[test]
    fn les_erreurs_disent_quoi_corriger() {
        for (texte, message) in [
            ("[seuils]\nram = [95, 80]", "du plus petit au plus grand"),
            ("[seuils]\nrame = [80]", "rame"),
            ("[capteurs]\nintervalle = 0", "nombre positif"),
            ("[led]\nintensite = 0", "de 1 à 100"),
            ("[led]\nadresse = \"http://jdr-station.local\"", "sans « http:// »"),
            ("[annonces]\npause = -1", "nombre de minutes"),
            ("[sons]\nvolume = 101", "de 0 à 100"),
            ("[seuils", ""),
        ] {
            let erreur = lire(texte).unwrap_err();
            assert!(erreur.contains(message), "{erreur}");
        }
    }
}
