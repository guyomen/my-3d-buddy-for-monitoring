//! Suit la souris 25 fois par seconde : la fenêtre du personnage devient cliquable ou traversable, et la promenade avance.
use crate::annonces::Quand;
use crate::commun::ouvrir;
use crate::fenetres::{Bureau, PERSONNAGE};
use crate::monde::{Gabarit, Monde};
use crate::moniteur::Vue;
use crate::promenade::{Farce, Geste, Mode, Moment, Promeneur, Trace};
use crate::{annonces, ecran};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager, PhysicalPosition, WebviewWindow};
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect, IsWindowVisible};

const POSITION: &str = "position.json";
const PAS_DE_BETISE: &str = "Une bêtise ? Il me faut un modèle 3D, en mode Aventure ou Chipie !";

/// Où sont les pixels du personnage dans sa fenêtre, en pixels CSS. Une ligne = « 0011100… ».
#[derive(Default, Deserialize)]
pub struct Masque {
    x: f64,
    y: f64,
    cellule: f64,
    lignes: Vec<String>,
    /// Les réponses proposées dans la bulle : gauche, haut, largeur, hauteur.
    boutons: Option<[f64; 4]>,
}

impl Masque {
    fn touche(&self, x: f64, y: f64) -> bool {
        if self.boutons.is_some_and(|[gauche, haut, l, h]| x >= gauche && x < gauche + l && y >= haut && y < haut + h) {
            return true;
        }
        let (colonne, ligne) = ((x - self.x) / self.cellule, (y - self.y) / self.cellule);
        colonne >= 0.0
            && ligne >= 0.0
            && self.lignes.get(ligne as usize).and_then(|l| l.as_bytes().get(colonne as usize)) == Some(&b'1')
    }
}

/// Le modèle 3D dans sa fenêtre, en pixels CSS depuis le haut : par où la promenade le pose.
#[derive(Clone, Copy, Default, Deserialize)]
pub struct Reperes {
    pieds: f64,
    siege: f64,
    prise: f64,
    tete: f64,
    /// Sa vitesse en marchant, par seconde : elle dépend de ses jambes.
    allure: f64,
}

impl Reperes {
    /// En pixels d'écran.
    fn gabarit(&self, echelle: f64) -> Gabarit {
        Gabarit {
            pieds: self.pieds * echelle,
            siege: self.siege * echelle,
            prise: self.prise * echelle,
            taille: (self.pieds - self.tete) * echelle,
            allure: self.allure * echelle,
        }
    }
}

/// Là où elle était la dernière fois, si un écran est encore à cet endroit.
pub fn placer(f: &WebviewWindow, dossier: &Path) -> tauri::Result<(i32, i32)> {
    let taille = f.outer_size()?;
    let (l, h) = (taille.width as i32, taille.height as i32);
    let ecrans = f.available_monitors()?;
    let visible = |&(x, y): &(i32, i32)| {
        let (cx, cy) = (x + l / 2, y + h * 3 / 4); // le personnage est en bas de sa fenêtre
        ecrans.iter().any(|e| {
            let (p, t) = (e.position(), e.size());
            (p.x..p.x + t.width as i32).contains(&cx) && (p.y..p.y + t.height as i32).contains(&cy)
        })
    };
    let gardee = fs::read_to_string(dossier.join(POSITION)).ok().and_then(|t| serde_json::from_str(&t).ok());
    let position = match (gardee.filter(visible), f.primary_monitor()?) {
        (Some(p), _) => p,
        (None, Some(ecran)) => {
            let z = ecran.work_area(); // sans la barre des tâches
            (z.position.x + z.size.width as i32 - l - 16, z.position.y + z.size.height as i32 - h)
        }
        (None, None) => (100, 100),
    };
    f.set_position(PhysicalPosition::new(position.0, position.1))?;
    Ok(position)
}

/// Suit la souris, et promène le personnage selon son mode.
///
/// Windows ne sait pas laisser passer les clics au pixel près dans une page web : on regarde où est la souris, et la
/// fenêtre entière devient cliquable ou traversable selon qu'elle est sur le personnage ou à côté.
pub fn suivre(f: WebviewWindow, dossier: &Path, ecrite: (i32, i32)) -> tauri::Result<()> {
    let fenetre = f.hwnd()?.0 as isize;
    let mut position = Position { fichier: dossier.join(POSITION), ecrite, precedente: ecrite, stable: 0.0 };
    std::thread::spawn(move || {
        let bureau = f.state::<Bureau>();
        let (mut dessus, mut vue, mut regard) = (false, None, 0.0);
        let mut promenade = Promenade::new(fenetre);
        let mut avant = Instant::now();
        loop {
            // Tenu à la souris, on la suit de près : son élan se mesure sur quelques images
            let vif = promenade.porte || promenade.promeneur.bouge();
            std::thread::sleep(Duration::from_millis(if vif { 16 } else { 40 }));
            let dt = avant.elapsed().as_secs_f64().min(0.1);
            avant = Instant::now();
            let Some(mut releve) = Releve::lire(fenetre) else { continue };
            let tenue = *ouvrir(&bureau.tenue);
            releve.appuye |= tenue.is_some();
            let Releve { souris, cadre, echelle, appuye } = releve;
            promenade.avancer(&f, dt, &releve, tenue, dessus && regard < 3.0);
            // Accoudé, il s'est déjà placé lui-même, le long de la barre des tâches
            if let Some((dx, dy)) = tenue.filter(|_| !promenade.promeneur.actif()) {
                ecran::placer(fenetre, souris.x - dx, souris.y - dy);
            }
            // Bouton enfoncé : un déplacement est en cours (d'elle, ou de quelque chose qui passe au-dessus)
            if appuye {
                vue = None;
                continue;
            }
            let (x, y) = ((souris.x - cadre.left) as f64 / echelle, (souris.y - cadre.top) as f64 / echelle);
            let touche = ouvrir(&bureau.masque).touche(x, y);
            if touche != dessus && f.set_ignore_cursor_events(!touche).is_ok() {
                dessus = touche;
                let _ = f.emit_to(PERSONNAGE, "survol", touche);
            }
            // Un modèle 3D suit la souris des yeux : 8 fois par seconde suffisent
            regard += dt;
            if regard > 0.12 && vue != Some((souris.x, souris.y)) {
                (vue, regard) = (Some((souris.x, souris.y)), 0.0);
                let en_3d = ouvrir(&bureau.choix).en_3d();
                if en_3d {
                    let _ = f.emit_to(PERSONNAGE, "souris", (x, y));
                }
            }
            // Accoudée, elle reste où on l'a glissée ; en promenade, le disque écrirait à chaque pas
            let a_garder = !promenade.promeneur.actif() || ouvrir(&bureau.choix).mode() == Mode::Tete;
            position.noter(dt, (cadre.left, cadre.top), a_garder);
        }
    });
    Ok(())
}

/// La souris et la fenêtre du personnage, à un instant donné.
struct Releve {
    souris: POINT,
    cadre: RECT,
    /// Pixels d'écran pour un pixel CSS.
    echelle: f64,
    /// Un bouton de la souris est enfoncé.
    appuye: bool,
}

impl Releve {
    /// Rien si le personnage est caché.
    fn lire(fenetre: isize) -> Option<Self> {
        let hwnd = fenetre as _;
        let (mut souris, mut cadre) = (POINT { x: 0, y: 0 }, RECT { left: 0, top: 0, right: 0, bottom: 0 });
        // SAFETY : simples lectures ; une fenêtre fermée fait échouer l'appel, sans autre effet
        let (lu, appuye, echelle) = unsafe {
            let lu =
                IsWindowVisible(hwnd) != 0 && GetCursorPos(&mut souris) != 0 && GetWindowRect(hwnd, &mut cadre) != 0;
            let appuye = GetAsyncKeyState(VK_LBUTTON as i32) < 0 || GetAsyncKeyState(VK_RBUTTON as i32) < 0;
            (lu, appuye, GetDpiForWindow(hwnd) as f64 / 96.0)
        };
        (lu && echelle > 0.0).then_some(Releve { souris, cadre, echelle, appuye })
    }

    fn largeur(&self) -> f64 {
        f64::from(self.cadre.right - self.cadre.left)
    }

    fn milieu(&self) -> f64 {
        f64::from(self.cadre.left + self.cadre.right) / 2.0
    }
}

/// Retient où est le personnage, dans position.json, dès qu'il n'a pas bougé pendant une seconde.
struct Position {
    fichier: PathBuf,
    ecrite: (i32, i32),
    precedente: (i32, i32),
    stable: f64,
}

impl Position {
    fn noter(&mut self, dt: f64, position: (i32, i32), a_garder: bool) {
        self.stable = if position == self.precedente { self.stable + dt } else { 0.0 };
        self.precedente = position;
        if self.stable > 1.0
            && position != self.ecrite
            && a_garder
            && fs::write(&self.fichier, format!("[{},{}]", position.0, position.1)).is_ok()
        {
            self.ecrite = position;
        }
    }
}

/// Le lien entre la promenade, la vraie fenêtre et la page.
struct Promenade {
    fenetre: isize,
    promeneur: Promeneur,
    monde: Monde,
    age_monde: f64,
    porte: bool,
    trace: Trace,
    geste: Option<Geste>,
    excuse: Option<&'static str>,
    plafond: i32,
}

impl Promenade {
    fn new(fenetre: isize) -> Self {
        let graine = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        Promenade {
            fenetre,
            promeneur: Promeneur::new(graine),
            monde: Monde::default(),
            age_monde: f64::INFINITY,
            porte: false,
            trace: Trace::default(),
            geste: None,
            excuse: None,
            plafond: 0,
        }
    }

    /// `prise` : on la tient à la souris, voir `Bureau::tenue`. `retenu` : la souris est sur elle.
    fn avancer(&mut self, f: &WebviewWindow, dt: f64, releve: &Releve, prise: Option<(i32, i32)>, retenu: bool) {
        let Releve { souris, cadre, echelle, .. } = *releve;
        self.trace.noter(dt, souris.x.into(), souris.y.into());
        let bureau = f.state::<Bureau>();
        let (mode, en_3d) = {
            let choix = ouvrir(&bureau.choix);
            (choix.mode(), choix.en_3d())
        };
        let g = ouvrir(&bureau.reperes).gabarit(echelle);
        if g.taille < 1.0 {
            // Un dessin, ou un modèle 3D qui se prépare : pas de promenade
            self.promeneur.changer_mode(Mode::Simple);
            self.porte = prise.is_some();
            annonces::est_prete(true);
            if !en_3d && annonces::betise_demandee() {
                annonces::annoncer(PAS_DE_BETISE, Quand::Aussitot);
            }
            return;
        }
        if !self.promeneur.actif() {
            self.promeneur.placer(releve.milieu(), f64::from(cadre.top), &g);
        }
        self.promeneur.changer_mode(mode);
        if annonces::betise_demandee() && !self.promeneur.demander_une_betise() {
            annonces::annoncer(PAS_DE_BETISE, Quand::Aussitot);
        }
        if mode != Mode::Simple {
            self.regarder_le_bureau(dt);
        }
        self.tenir(mode, prise, releve, &g);
        if !self.monde.plein_ecran {
            let etat = f.state::<Vue>().instantane().etat.etat;
            let moment = Moment {
                grave: matches!(etat, "attention" | "alerte" | "deconnecte"),
                sieste: etat == "repos",
                retenu,
                en_scene: annonces::en_scene(),
                personne: !releve.appuye && ecran::inactivite() > 4.0,
                souris: souris.x.into(),
            };
            match self.promeneur.pas(dt, &self.monde, &g, moment) {
                Some(Farce::Reduire(id)) => ecran::reduire(id),
                Some(Farce::Glisser(id, x)) => ecran::glisser(id, x),
                None => {}
            }
        }
        if self.promeneur.actif() {
            let x = (self.promeneur.x - releve.largeur() / 2.0).round() as i32;
            let y = self.promeneur.haut(&g).round() as i32;
            if (x, y) != (cadre.left, cadre.top) {
                ecran::placer(self.fenetre, x, y);
            }
        }
        self.raconter(f, releve);
    }

    fn regarder_le_bureau(&mut self, dt: f64) {
        self.age_monde += dt;
        if self.age_monde <= 0.15 {
            return ecran::rafraichir(&mut self.monde);
        }
        (self.monde, self.age_monde) = (ecran::lire(self.fenetre), 0.0);
        // La barre des tâches est « toujours devant », elle aussi : un clic dessus lui cacherait les jambes
        if self.promeneur.actif() && self.promeneur.au_sol() && !self.monde.plein_ecran {
            ecran::devant_la_barre(self.fenetre);
        }
    }

    /// On la prend à la souris, puis on la lâche. Accoudée, elle glisse sans se soulever.
    fn tenir(&mut self, mode: Mode, prise: Option<(i32, i32)>, releve: &Releve, g: &Gabarit) {
        let (p, tenue) = (&mut self.promeneur, prise.is_some());
        let change = std::mem::replace(&mut self.porte, tenue) != tenue;
        if mode == Mode::Tete {
            if let Some((dx, _)) = prise {
                p.glisser(f64::from(releve.souris.x - dx) + releve.largeur() / 2.0, &self.monde, g);
            }
        } else if change && tenue {
            p.saisir();
        } else if change {
            p.lancer(&self.monde, g, self.trace.vitesse(), releve.echelle);
        }
    }

    /// Dit à la page ce qui a changé.
    fn raconter(&mut self, f: &WebviewWindow, releve: &Releve) {
        let p = &mut self.promeneur;
        let geste = p.geste();
        if self.geste != Some(geste) && f.emit_to(PERSONNAGE, "geste", geste).is_ok() {
            self.geste = Some(geste);
        }
        annonces::est_prete(p.pret()); // après son geste : la page doit savoir qu'elle s'est arrêtée
        if p.se_fache() {
            let _ = f.emit_to(PERSONNAGE, "fachee", ());
        }
        if p.revient_bredouille() {
            annonces::annoncer(
                "Pas moyen de faire une bêtise : je n'ai pas trouvé de fenêtre où grimper !",
                Quand::Aussitot,
            );
        }
        let excuse = p.excuse();
        if excuse != self.excuse {
            self.excuse = excuse;
            if let Some(excuse) = excuse {
                let _ = f.emit_to(PERSONNAGE, "excuse", excuse);
            }
        }
        // Tout en haut de l'écran, la bulle descend pour rester lisible
        let milieu = releve.milieu();
        let haut = self.monde.ecrans.iter().map(|e| e.cadre).find(|c| c.gauche <= milieu && milieu < c.droite);
        let cache = haut.map_or(0.0, |c| (c.haut - f64::from(releve.cadre.top)).max(0.0) / releve.echelle);
        let plafond = if p.actif() { cache.round() as i32 } else { 0 };
        if plafond != self.plafond && f.emit_to(PERSONNAGE, "plafond", plafond).is_ok() {
            self.plafond = plafond;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_masque_suit_les_pixels() {
        let m = Masque { x: 10.0, y: 20.0, cellule: 3.0, lignes: vec!["010".into(), "111".into()], boutons: None };
        for (x, y, attendu) in [
            (14.0, 21.0, true),
            (11.0, 21.0, false),
            (11.0, 24.0, true),
            (9.0, 24.0, false),
            (14.0, 19.0, false),
            (20.0, 24.0, false),
            (14.0, 27.0, false),
        ] {
            assert_eq!(m.touche(x, y), attendu, "{x},{y}");
        }
        let bulle = Masque { boutons: Some([5.0, 2.0, 20.0, 8.0]), ..m };
        assert!(bulle.touche(6.0, 3.0) && bulle.touche(14.0, 21.0) && !bulle.touche(6.0, 11.0));
        assert!(!Masque::default().touche(0.0, 0.0)); // avant la première image, rien n'est cliquable
    }
}
