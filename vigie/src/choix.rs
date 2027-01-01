//! Ce qu'on choisit dans le menu : le personnage, sa taille, et ce que fait un modèle 3D. Retenu dans choix.json.
use crate::fans;
use crate::promenade::Mode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const FICHIER: &str = "choix.json";
/// Clé et nom dans le menu. Les mêmes clés que dans js/personnage.js.
pub const PERSONNAGES: [(&str, &str); 3] =
    [("gabie", "Gabie, la petite vigie"), ("aurelie", "Aurélie, la méduse"), ("miku", "Mini Miku")];
/// « modele:Nom » : un modèle 3D ajouté par l'utilisateur, voir modeles.rs. Le même préfixe que dans js/personnage.js.
pub const MODELE: &str = "modele:";
/// En pixels d'écran pour un pixel du dessin (64×64) : entiers, pour que les dessins restent nets. 4 pixels font 100 %.
pub const TAILLES: [u32; 9] = [2, 3, 4, 5, 6, 7, 8, 10, 12];
const TAILLE: &str = "taille-";
/// Clé, nom dans le menu, et de combien on écarte chaque pied d'un modèle 3D, en centièmes de sa hauteur.
pub const PIEDS: [(&str, &str, i32); 5] = [
    ("pieds-serres", "Serrés", -2),
    ("pieds-normal", "Normal", 0),
    ("pieds-ecartes", "Un peu écartés", 2),
    ("pieds-ecartes-2", "Écartés", 4),
    ("pieds-ecartes-3", "Très écartés", 7),
];
/// Clé, nom dans le menu, et ce que fait un modèle 3D. Les dessins restent où on les met.
pub const MODES: [(&str, &str, Mode); 6] = [
    ("mode-simple", "Simple : reste où on le met", Mode::Simple),
    ("mode-tete", "Tête : s'accoude à la barre des tâches", Mode::Tete),
    ("mode-fenetre", "Sur fenêtre : s'assoit où on le pose", Mode::Fenetre),
    ("mode-souris", "Suis-moi : marche vers la souris", Mode::Souris),
    ("mode-aventure", "Aventure : saute et grimpe partout", Mode::Aventure),
    ("mode-chipie", "Chipie : l'aventure, et des bêtises", Mode::Chipie),
];
/// Clé, nom dans le menu, et qui commande les ventilateurs. Le BIOS par défaut.
pub const VENTILATEURS: [(&str, &str, fans::Mode); 3] = [
    ("ventilateurs-silencieux", "Silencieux", fans::Mode::Quiet),
    ("ventilateurs-normal", "Normal", fans::Mode::Normal),
    (BIOS, "Laisser faire le BIOS", fans::Mode::Bios),
];
pub const BIOS: &str = "ventilateurs-bios";
const CALAGE_MAX: i32 = 600; // une minute
/// La lueur qui dit la température autour d'un modèle 3D : inutile à qui a déjà la LED.
pub const LUEUR: &str = "lueur";

/// Ce que le menu retient, dans choix.json.
#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Choix {
    pub personnage: String,
    /// Pour qui n'a pas la sienne dans `tailles`.
    taille: u32,
    /// Chaque personnage a la sienne : à taille égale, certains modèles 3D paraissent bien plus petits.
    tailles: BTreeMap<String, u32>,
    /// L'écart des pieds de chaque modèle 3D, s'il n'est pas normal.
    pieds: BTreeMap<String, i32>,
    /// De combien la musique de chaque danse part après elle, en dixièmes de seconde.
    calages: BTreeMap<String, i32>,
    mode: String,
    pub lueur: bool,
    ventilateurs: String,
}

impl Default for Choix {
    fn default() -> Self {
        Choix {
            personnage: "gabie".into(),
            taille: 4,
            tailles: BTreeMap::new(),
            pieds: BTreeMap::new(),
            calages: BTreeMap::new(),
            mode: MODES[0].0.into(),
            lueur: true,
            ventilateurs: BIOS.into(),
        }
    }
}

pub fn cle_taille(taille: u32) -> String {
    format!("{TAILLE}{taille}")
}

impl Choix {
    pub fn lire(dossier: &Path) -> Self {
        let texte = fs::read_to_string(dossier.join(FICHIER)).ok();
        texte.and_then(|texte| serde_json::from_str(&texte).ok()).unwrap_or_default()
    }

    pub fn garder(&self, dossier: &Path) {
        if let Ok(texte) = serde_json::to_string(self) {
            let _ = fs::write(dossier.join(FICHIER), texte);
        }
    }

    pub fn en_3d(&self) -> bool {
        self.personnage.starts_with(MODELE)
    }

    pub fn taille(&self) -> u32 {
        self.tailles.get(&self.personnage).copied().unwrap_or(self.taille)
    }

    pub fn pieds(&self) -> i32 {
        self.pieds.get(&self.personnage).copied().unwrap_or(0)
    }

    pub fn calage(&self, danse: &str) -> i32 {
        self.calages.get(danse).copied().unwrap_or(0)
    }

    /// 0 : comme au départ.
    pub fn caler(&mut self, danse: &str, de: i32) {
        let calage = if de == 0 { 0 } else { (self.calage(danse) + de).clamp(-CALAGE_MAX, CALAGE_MAX) };
        self.calages.insert(danse.into(), calage);
        self.calages.retain(|_, calage| *calage != 0);
    }

    pub fn mode(&self) -> Mode {
        MODES.iter().find(|(cle, ..)| self.en_3d() && *cle == self.mode).map_or(Mode::Simple, |m| m.2)
    }

    pub fn ventilation(&self) -> fans::Mode {
        VENTILATEURS.iter().find(|(cle, ..)| *cle == self.ventilateurs).map_or(fans::Mode::Bios, |v| v.2)
    }

    /// `false` si ce n'est ni un personnage, ni une taille, ni un écart des pieds, ni un mode, ni la lueur, ni les ventilateurs.
    pub fn appliquer(&mut self, id: &str) -> bool {
        if id.starts_with(MODELE) || PERSONNAGES.iter().any(|(cle, _)| *cle == id) {
            self.personnage = id.into();
        } else if let Some(taille) = TAILLES.into_iter().find(|t| id == cle_taille(*t)) {
            self.tailles.insert(self.personnage.clone(), taille);
        } else if let Some((.., ecart)) = PIEDS.iter().find(|(cle, ..)| *cle == id) {
            self.pieds.insert(self.personnage.clone(), *ecart);
        } else if MODES.iter().any(|(cle, ..)| *cle == id) {
            self.mode = id.into();
        } else if VENTILATEURS.iter().any(|(cle, ..)| *cle == id) {
            self.ventilateurs = id.into();
        } else if id == LUEUR {
            self.lueur = !self.lueur;
        } else {
            return false;
        }
        true
    }

    pub fn coche(&self, id: &str) -> bool {
        self.personnage == id
            || self.mode == id
            || self.ventilateurs == id
            || (id == LUEUR && self.lueur)
            || id == cle_taille(self.taille())
            || PIEDS.iter().any(|(cle, _, ecart)| *cle == id && *ecart == self.pieds())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_personnage_du_menu_est_dessine() {
        let pages = concat!(env!("CARGO_MANIFEST_DIR"), "/../pages/js");
        let liste = fs::read_to_string(format!("{pages}/personnage.js")).unwrap();
        for (cle, _) in PERSONNAGES {
            assert!(liste.contains(&format!("\"./personnages/{cle}.js\"")), "{cle}");
            assert!(fs::exists(format!("{pages}/personnages/{cle}.js")).unwrap(), "{cle}");
        }
    }

    #[test]
    fn les_ventilateurs_sont_au_bios_par_defaut_puis_retenus() {
        let mut choix: Choix = serde_json::from_str(r#"{"personnage":"gabie"}"#).unwrap();
        assert!(choix.ventilation() == fans::Mode::Bios && choix.coche(BIOS));
        assert!(choix.appliquer("ventilateurs-silencieux") && !choix.coche(BIOS));
        let relu: Choix = serde_json::from_str(&serde_json::to_string(&choix).unwrap()).unwrap();
        assert!(relu.ventilation() == fans::Mode::Quiet && relu.coche("ventilateurs-silencieux"));
    }

    #[test]
    fn choix_du_menu() {
        let mut choix: Choix = serde_json::from_str(r#"{"personnage":"aurelie","taille":3}"#).unwrap();
        assert!(choix.coche("taille-3") && Choix::default().coche("taille-4"));
        assert!(choix.appliquer("miku") && choix.appliquer("taille-12") && !choix.appliquer("quitter"));
        assert!(!choix.appliquer("taille-9") && !choix.appliquer("taille-"));
        let coches = |choix: &Choix| {
            let ids = PERSONNAGES.iter().map(|p| p.0.to_owned()).chain(TAILLES.map(cle_taille));
            ids.chain(PIEDS.iter().map(|p| p.0.to_owned())).filter(|id| choix.coche(id)).collect::<Vec<_>>()
        };
        assert_eq!(coches(&choix), ["miku", "taille-12", "pieds-normal"]);
        // La taille et l'écart des pieds sont propres à chacun
        assert!(!choix.en_3d() && choix.appliquer("modele:A") && choix.appliquer("pieds-ecartes") && choix.en_3d());
        assert_eq!(coches(&choix), ["taille-3", "pieds-ecartes"]);
        assert!(choix.appliquer("modele:B"));
        assert_eq!((choix.pieds(), choix.pieds.get("modele:A")), (0, Some(&2)));
        // Les modes ne servent qu'aux modèles 3D
        assert_eq!(choix.mode(), Mode::Simple);
        assert!(choix.appliquer("mode-aventure") && choix.coche("mode-aventure") && !choix.coche("mode-simple"));
        assert_eq!(choix.mode(), Mode::Aventure);
        assert!(choix.appliquer("gabie"));
        assert_eq!(choix.mode(), Mode::Simple);
        assert!(choix.appliquer("miku") && choix.taille() == 12);
        // Chaque danse a son calage
        [10, 10, -1].into_iter().for_each(|de| choix.caler("Valse", de));
        assert_eq!((choix.calage("Valse"), choix.calage("Polka")), (19, 0));
        choix.caler("Polka", -9999);
        assert_eq!(choix.calage("Polka"), -CALAGE_MAX);
        choix.caler("Polka", 0);
        assert!(choix.calages.len() == 1);
        // La lueur : allumée pour qui a un choix.json d'avant, puis retenue
        assert!(choix.coche(LUEUR) && choix.appliquer(LUEUR) && !choix.coche(LUEUR));
        let mut relu: Choix = serde_json::from_str(&serde_json::to_string(&choix).unwrap()).unwrap();
        assert!(!relu.lueur && relu.appliquer(LUEUR) && relu.lueur);
    }
}
