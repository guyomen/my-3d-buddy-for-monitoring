//! La promenade d'un modèle 3D : où il va, et ce qu'il fait en chemin. Rien de Windows ici : le bureau lui est décrit par un
//! `Monde` (voir ecran.rs), ce qui permet de l'essayer sur de faux bureaux.
//!
//! Le haut des fenêtres et le bas de l'écran sont des appuis. Le personnage passe devant les fenêtres : il peut donc grimper
//! n'importe où sur leur face. (x, y) est le point par lequel il tient à son appui : ses pieds, ou son siège quand il est assis.
use std::collections::VecDeque;
use std::f64::consts::TAU;

const ESCALADE: f64 = 0.45; // hauteurs de personnage par seconde
const CAP: f64 = 1.25; // en marchant, de combien il est tourné : le même que dans mouvements.js
const ARRET: f64 = 0.4; // à quelle distance de la souris il s'arrête, et repart, en hauteurs de personnage
const DEPART: f64 = 0.6;
const REGARD: f64 = 0.8; // avant de s'asseoir, il regarde où
const DUREE_HISSE: f64 = 1.1; // la même que dans mouvements.js
const PESANTEUR: f64 = 9.0;
const CHUTE_MAX: f64 = 7.0;
const PORTEE: f64 = 2.2; // le plus long saut à plat
const HAUTEUR_SAUT: f64 = 0.9; // jusqu'où il saute sans s'aider des mains
const HAUTEUR_ACCROCHE: f64 = 1.7; // jusqu'où il attrape un rebord en sautant
// Le lancer. Les vitesses sont en pixels CSS par seconde : la main va aussi vite, quelle que soit la taille du personnage
const SEUIL_LANCER: f64 = 800.0; // en dessous, on l'a posé
const VITESSE_MAX: f64 = 3000.0;
const REBOND: f64 = 0.45; // ce qu'il reste de vitesse après un bord d'écran : un rebond mou
const BOUDERIE: f64 = 5.5; // secondes sur place après s'être cogné : le temps de protester
const MEMOIRE: f64 = 0.08; // secondes de trajet de la souris qui font son élan

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// Il reste où on le met.
    Simple,
    /// On ne voit que sa tête et ses épaules, accoudé à la barre des tâches.
    Tete,
    /// Il s'assoit sur la fenêtre où on le pose.
    Fenetre,
    /// Il marche vers la souris.
    Souris,
    Aventure,
    /// L'aventure, et des bêtises.
    Chipie,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cadre {
    pub gauche: f64,
    pub haut: f64,
    pub droite: f64,
    pub bas: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Fenetre {
    pub id: isize,
    pub cadre: Cadre,
    pub reductible: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Ecran {
    pub cadre: Cadre,
    /// Sans la barre des tâches.
    pub travail: Cadre,
}

#[derive(Clone, Debug, Default)]
pub struct Monde {
    /// De la plus proche à la plus lointaine.
    pub fenetres: Vec<Fenetre>,
    pub ecrans: Vec<Ecran>,
    /// Un jeu, une vidéo ou une présentation : ce n'est pas le moment.
    pub plein_ecran: bool,
}

/// Le personnage dans sa propre fenêtre, en pixels depuis le haut. `taille` : des pieds à la tête.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gabarit {
    pub pieds: f64,
    pub siege: f64,
    pub prise: f64,
    pub taille: f64,
    /// En marchant, en pixels par seconde. C'est la page qui la calcule, pour que les pieds ne glissent pas.
    pub allure: f64,
}

/// Le même que dans squelette.js : la fenêtre et la pose changent ensemble.
#[derive(Default)]
struct Ressort {
    x: f64,
    v: f64,
}

impl Ressort {
    fn pas(&mut self, cible: f64, frequence: f64, dt: f64) {
        let w = TAU * frequence;
        for _ in 0..4 {
            self.v += (w * w * (cible - self.x) - 2.0 * w * self.v) * dt / 4.0;
            self.x += self.v * dt / 4.0;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Id {
    Fenetre(isize),
    /// Le bas d'un écran, au-dessus de la barre des tâches.
    Sol(usize),
}

/// Un endroit où se tenir : la partie visible du haut d'une fenêtre.
#[derive(Clone, Copy, Debug)]
struct Appui {
    id: Id,
    y: f64,
    gauche: f64,
    droite: f64,
    bas: f64,
}

impl Monde {
    fn appuis(&self, taille: f64) -> Vec<Appui> {
        let mut appuis = vec![];
        for (n, ecran) in self.ecrans.iter().enumerate() {
            let t = ecran.travail;
            appuis.push(Appui { id: Id::Sol(n), y: t.bas, gauche: t.gauche, droite: t.droite, bas: f64::INFINITY });
            for (rang, f) in self.fenetres.iter().enumerate() {
                let c = f.cadre;
                // La tête doit rester dans l'écran : pas de place au-dessus d'une fenêtre agrandie
                if c.haut < ecran.cadre.haut + 0.9 * taille || c.haut > t.bas - 0.3 * taille {
                    continue;
                }
                let mut libres = vec![(c.gauche.max(t.gauche), c.droite.min(t.droite))];
                for d in self.fenetres[..rang].iter().map(|d| d.cadre).filter(|d| d.haut <= c.haut && c.haut < d.bas) {
                    libres =
                        libres.iter().flat_map(|&(g, dr)| [(g, dr.min(d.gauche)), (g.max(d.droite), dr)]).collect();
                    libres.retain(|(g, dr)| dr > g);
                }
                for (gauche, droite) in libres.into_iter().filter(|(g, d)| d - g > 0.6 * taille) {
                    appuis.push(Appui { id: Id::Fenetre(f.id), y: c.haut, gauche, droite, bas: c.bas });
                }
            }
        }
        appuis
    }

    fn fenetre(&self, id: isize) -> Option<&Fenetre> {
        self.fenetres.iter().find(|f| f.id == id)
    }

    /// Ce point est sur un écran, hors de la barre des tâches.
    fn contient(&self, x: f64, y: f64) -> bool {
        let dans = |c: Cadre| c.gauche <= x && x <= c.droite && c.haut <= y && y <= c.bas;
        self.ecrans.iter().any(|e| dans(e.travail))
    }

    /// Des pieds à la tête et d'un flanc à l'autre, on le voit en entier, quitte à être à cheval sur deux écrans.
    fn tient(&self, x: f64, y: f64, taille: f64) -> bool {
        let (flanc, milieu) = (0.25 * taille, y - 0.5 * taille);
        self.contient(x, y)
            && self.contient(x, y - taille)
            && self.contient(x - flanc, milieu)
            && self.contient(x + flanc, milieu)
    }

    /// La place la plus proche où on le voit en entier.
    fn ramener(&self, x: f64, y: f64, taille: f64) -> (f64, f64) {
        if self.tient(x, y, taille) {
            return (x, y);
        }
        let places = self.ecrans.iter().map(|e| {
            let (t, flanc) = (e.travail, 0.25 * taille);
            (x.max(t.gauche + flanc).min(t.droite - flanc), y.max(t.haut + taille).min(t.bas))
        });
        let loin = |p: &(f64, f64)| (p.0 - x).hypot(p.1 - y);
        places.min_by(|a, b| loin(a).total_cmp(&loin(b))).unwrap_or((x, y))
    }

    /// Le coin d'où l'on mesure : quand la fenêtre bouge, ce qui est dessus bouge avec.
    fn origine(&self, id: Id) -> Option<(f64, f64)> {
        match id {
            Id::Fenetre(id) => self.fenetre(id).map(|f| (f.cadre.gauche, f.cadre.haut)),
            Id::Sol(n) => self.ecrans.get(n).map(|e| (e.travail.gauche, e.travail.bas)),
        }
    }
}

/// Un point sur un appui, qui suit sa fenêtre.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cible {
    id: Id,
    dx: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Puis {
    Rien,
    Sauter(Cible),
    Grimper(Cible),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Betise {
    Reduire,
    Secouer,
    Surfer(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Etat {
    /// Là où on l'a mis, sans appui.
    Libre,
    Porte,
    Debout {
        reste: f64,
    },
    /// Il regarde où il va s'asseoir, puis s'assoit pour `puis` secondes.
    Regarde {
        reste: f64,
        puis: f64,
    },
    Assis {
        reste: f64,
    },
    Marche {
        vers: f64,
        puis: Puis,
    },
    Saut {
        de: (f64, f64),
        cible: Cible,
        t: f64,
        duree: f64,
        fleche: f64,
        accroche: bool,
    },
    Chute {
        vitesse: f64,
    },
    /// On l'a lancé : en pixels par seconde.
    Vol {
        vx: f64,
        vy: f64,
    },
    Grimpe {
        cible: Cible,
    },
    Suspendu {
        cible: Cible,
        reste: f64,
    },
    Hisse {
        cible: Cible,
        t: f64,
    },
    Betise {
        genre: Betise,
        depart: f64,
        t: f64,
    },
}

/// Où est passée la souris depuis peu : sa vitesse au moment où elle lâche.
#[derive(Default)]
pub struct Trace {
    /// (quand, x, y)
    points: VecDeque<(f64, f64, f64)>,
    t: f64,
}

impl Trace {
    pub fn noter(&mut self, dt: f64, x: f64, y: f64) {
        self.t += dt;
        self.points.push_back((self.t, x, y));
        // Il reste un point d'au moins MEMOIRE secondes : d'où elle vient
        while self.points.len() > 2 && self.points[1].0 <= self.t - MEMOIRE {
            self.points.pop_front();
        }
    }

    /// En pixels par seconde.
    pub fn vitesse(&self) -> (f64, f64) {
        match (self.points.front(), self.points.back()) {
            (Some(a), Some(b)) if b.0 > a.0 => ((b.1 - a.1) / (b.0 - a.0), (b.2 - a.2) / (b.0 - a.0)),
            _ => (0.0, 0.0),
        }
    }
}

/// Ce que le reste de l'application sait du moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    /// Il se passe quelque chose de grave : il reste où il est, bien visible.
    pub grave: bool,
    /// Le PC ne fait rien : il va s'asseoir et dort.
    pub sieste: bool,
    /// La souris est sur lui : il ne s'en va pas.
    pub retenu: bool,
    /// On lui demande une action : il finit ce qu'il fait en l'air, se met debout et ne bouge plus.
    pub en_scene: bool,
    /// Personne n'a touché au clavier ni à la souris depuis un moment : une bêtise ne gênera pas une phrase en cours.
    pub personne: bool,
    /// Où est la souris, de gauche à droite.
    pub souris: f64,
}

/// Ce qu'une bêtise fait à une fenêtre. Toujours réparable d'un clic.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Farce {
    Reduire(isize),
    /// Le bord gauche de la fenêtre.
    Glisser(isize, f64),
}

/// Ce que la page doit jouer : un mouvement de mouvements.js, ou rien de spécial.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Geste {
    pub geste: Option<&'static str>,
    /// -1 : vers la gauche de l'écran, 1 : vers la droite.
    pub sens: i32,
    pub assise: bool,
}

pub struct Promeneur {
    mode: Mode,
    etat: Etat,
    pub x: f64,
    pub y: f64,
    appui: Option<Id>,
    /// Où était l'appui au pas précédent.
    origine: (f64, f64),
    precedent: Option<Id>,
    /// 0 debout, 1 assis ; même fréquence que dans corps.js.
    assise: Ressort,
    /// 0 arrêté, 1 à pleine allure ; même fréquence que la marche, dans mouvements.js.
    elan: Ressort,
    /// Vers où il est tourné ; même fréquence que dans corps.js. En se tournant, il avance moins vite à l'écran.
    cap: Ressort,
    /// Lâché un peu à côté du rebord, il y glisse au lieu d'y sauter.
    ecart: Ressort,
    sens: i32,
    /// Il vient de s'asseoir : il fait autre chose avant de recommencer.
    repose: bool,
    /// Il s'est cogné pendant ce vol.
    cogne: bool,
    /// Il vient de retomber après s'être cogné.
    fache: bool,
    prochaine_betise: f64,
    porte_par_l_appui: f64,
    graine: u64,
}

fn adoucir(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

impl Promeneur {
    pub fn new(graine: u64) -> Self {
        Promeneur {
            mode: Mode::Simple,
            etat: Etat::Libre,
            x: 0.0,
            y: 0.0,
            appui: None,
            origine: (0.0, 0.0),
            precedent: None,
            assise: Ressort::default(),
            elan: Ressort::default(),
            cap: Ressort::default(),
            ecart: Ressort::default(),
            sens: 1,
            repose: false,
            cogne: false,
            fache: false,
            prochaine_betise: 30.0,
            porte_par_l_appui: 0.0,
            graine: graine | 1,
        }
    }

    /// xorshift : bien assez de hasard pour une promenade.
    fn hasard(&mut self, a: f64, b: f64) -> f64 {
        self.graine ^= self.graine << 13;
        self.graine ^= self.graine >> 7;
        self.graine ^= self.graine << 17;
        a + (b - a) * (self.graine >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn changer_mode(&mut self, mode: Mode) {
        if mode == self.mode {
            return;
        }
        let promeneur = |m| matches!(m, Mode::Souris | Mode::Aventure | Mode::Chipie);
        if !(promeneur(mode) && promeneur(self.mode)) && self.etat != Etat::Porte {
            // En mode Fenêtre, il cherche tout de suite une fenêtre sous lui ; en promenade, il tombe dessus ; une tête, tout en bas
            self.etat = if promeneur(mode) || mode == Mode::Tete { Etat::Chute { vitesse: 0.0 } } else { Etat::Libre };
            self.appui = None;
        }
        self.mode = mode;
    }

    /// Il se tient quelque part : sa fenêtre doit suivre (x, y). Sinon, c'est (x, y) qui suit sa fenêtre.
    pub fn actif(&self) -> bool {
        self.mode != Mode::Simple && !matches!(self.etat, Etat::Libre | Etat::Porte)
    }

    /// Il faut des images fluides.
    pub fn bouge(&self) -> bool {
        self.actif()
            && (!matches!(self.etat, Etat::Debout { .. } | Etat::Assis { .. })
                || self.porte_par_l_appui > 0.0
                || self.elan.x > 0.01
                || self.ecart.x.abs() > 0.5
                || self.assise.v.abs() > 0.01)
    }

    /// Debout et arrêté, ou là où on l'a mis : il peut jouer une action.
    pub fn pret(&self) -> bool {
        let debout = matches!(self.etat, Etat::Debout { .. }) && self.elan.x < 0.1 && self.assise.x < 0.1;
        debout || self.mode == Mode::Simple || self.etat == Etat::Libre
    }

    pub fn au_sol(&self) -> bool {
        matches!(self.appui, Some(Id::Sol(_)))
    }

    /// Le haut de sa fenêtre.
    pub fn haut(&self, g: &Gabarit) -> f64 {
        self.y + self.ecart.x - (g.pieds + (g.siege - g.pieds) * self.assise.x)
    }

    /// Sa fenêtre est ailleurs que là où on la croyait.
    pub fn placer(&mut self, x: f64, haut: f64, g: &Gabarit) {
        self.x = x;
        self.y = haut + g.pieds + (g.siege - g.pieds) * self.assise.x;
        self.ecart = Ressort::default();
    }

    pub fn saisir(&mut self) {
        self.etat = Etat::Porte;
        self.appui = None;
        (self.cogne, self.fache) = (false, false);
    }

    /// Accoudé, on ne le soulève pas : il glisse le long de la barre des tâches, d'un écran à l'autre s'il le faut.
    pub fn glisser(&mut self, x: f64, monde: &Monde, g: &Gabarit) {
        let loin = |a: &Appui| ((a.gauche - x).max(x - a.droite).max(0.0), (a.y - self.y).abs());
        let sols = monde.appuis(g.taille).into_iter().filter(|a| matches!(a.id, Id::Sol(_)));
        let Some(sol) = sols.min_by(|a, b| loin(a).partial_cmp(&loin(b)).unwrap_or(std::cmp::Ordering::Equal)) else {
            return;
        };
        self.x = x.clamp(sol.gauche, sol.droite);
        self.poser(sol, monde);
        self.etat = Etat::Debout { reste: 1.0 };
    }

    pub fn lacher(&mut self, monde: &Monde, g: &Gabarit) {
        self.etat = Etat::Libre;
        match self.mode {
            Mode::Simple => {}
            Mode::Tete | Mode::Souris | Mode::Aventure | Mode::Chipie => self.etat = Etat::Chute { vitesse: 0.0 },
            Mode::Fenetre => self.chercher_un_siege(monde, g),
        }
    }

    /// Lâché en plein mouvement, pendant une promenade, il garde l'élan de la souris ; sinon, comme `lacher`.
    pub fn lancer(&mut self, monde: &Monde, g: &Gabarit, (vx, vy): (f64, f64), echelle: f64) {
        self.lacher(monde, g);
        let vitesse = vx.hypot(vy);
        // Seuls les modes qui promènent le font tomber quand on le lâche
        if !matches!(self.etat, Etat::Chute { .. }) || vitesse < SEUIL_LANCER * echelle || monde.ecrans.is_empty() {
            return;
        }
        let bride = (VITESSE_MAX * echelle / vitesse).min(1.0);
        // Lâché à moitié dehors, il rentre d'abord
        (self.x, self.y) = monde.ramener(self.x, self.y, g.taille);
        if vx != 0.0 {
            self.sens = if vx > 0.0 { 1 } else { -1 };
        }
        self.etat = Etat::Vol { vx: vx * bride, vy: vy * bride };
    }

    /// Le rebord le plus proche de son siège, entre sa poitrine et un peu sous ses pieds.
    fn chercher_un_siege(&mut self, monde: &Monde, g: &Gabarit) {
        let haut = self.haut(g);
        let pieds = haut + g.pieds;
        let siege = pieds - (g.pieds - g.siege);
        let proche = monde
            .appuis(g.taille)
            .into_iter()
            .filter(|a| a.gauche <= self.x && self.x <= a.droite)
            .filter(|a| a.y > pieds - 0.7 * g.taille && a.y < pieds + 0.25 * g.taille)
            .min_by(|a, b| (a.y - siege).abs().total_cmp(&(b.y - siege).abs()));
        if let Some(a) = proche {
            self.poser(a, monde);
            // Posé debout sur le rebord, il regarde avant de s'asseoir ; posé assis, il l'est déjà
            self.etat = if (a.y - pieds).abs() < (a.y - siege).abs() {
                Etat::Regarde { reste: REGARD, puis: f64::INFINITY }
            } else {
                Etat::Assis { reste: f64::INFINITY }
            };
            self.ecart.x = haut - self.haut(g);
        }
    }

    fn poser(&mut self, a: Appui, monde: &Monde) {
        self.y = a.y;
        if self.appui != Some(a.id) {
            self.precedent = self.appui;
        }
        self.appui = Some(a.id);
        self.origine = monde.origine(a.id).unwrap_or((a.gauche, a.y));
    }

    fn sur(&self, appuis: &[Appui], id: Id, x: f64, marge: f64) -> Option<Appui> {
        appuis.iter().find(|a| a.id == id && a.gauche - marge <= x && x <= a.droite + marge).copied()
    }

    fn atterrir(&mut self, a: Appui, monde: &Monde) {
        self.poser(a, monde);
        self.etat = if self.mode == Mode::Fenetre {
            Etat::Regarde { reste: 0.6 + REGARD, puis: f64::INFINITY } // le temps de se remettre de sa chute
        } else {
            Etat::Debout { reste: self.hasard(0.7, 2.5) }
        };
        if std::mem::take(&mut self.cogne) {
            self.fache = true;
            self.etat = Etat::Debout { reste: BOUDERIE };
        }
    }

    pub fn geste(&self) -> Geste {
        let geste = match self.etat {
            Etat::Marche { .. } => Some("marche"),
            Etat::Regarde { reste, .. } if reste <= REGARD => Some("vise"),
            Etat::Saut { .. } => Some("saut"),
            Etat::Chute { .. } => Some("chute"),
            Etat::Vol { vy, .. } => Some(if vy < 0.0 { "saut" } else { "chute" }),
            Etat::Grimpe { .. } => Some("grimpe"),
            Etat::Suspendu { .. } => Some("suspendue"),
            Etat::Hisse { .. } => Some("hisse"),
            _ => None,
        };
        Geste { geste, sens: self.sens, assise: matches!(self.etat, Etat::Assis { .. }) }
    }

    pub fn pas(&mut self, dt: f64, monde: &Monde, g: &Gabarit, moment: Moment) -> Option<Farce> {
        self.assise.pas(if matches!(self.etat, Etat::Assis { .. }) { 1.0 } else { 0.0 }, 0.7, dt);
        self.ecart.pas(0.0, 1.2, dt);
        match self.etat {
            Etat::Marche { .. } => self.elan.pas(1.0, 3.0, dt),
            Etat::Debout { .. } => self.elan.pas(0.0, 3.0, dt),
            _ => self.elan = Ressort::default(),
        }
        let cap = if matches!(self.etat, Etat::Marche { .. }) { CAP * f64::from(self.sens) } else { 0.0 };
        self.cap.pas(cap, 1.8, dt);
        if self.mode == Mode::Simple || monde.ecrans.is_empty() || g.taille < 1.0 {
            return None;
        }
        self.prochaine_betise -= dt;
        self.porte_par_l_appui -= dt;
        let mut appuis = monde.appuis(g.taille);
        if self.mode == Mode::Tete {
            appuis.retain(|a| matches!(a.id, Id::Sol(_)));
        }
        self.suivre_l_appui(monde, &appuis);
        let point = |c: Cible| monde.origine(c.id).map(|(x, y)| (x + c.dx, y));
        let prise = g.pieds - g.prise; // des pieds aux mains, quand il est suspendu
        // Vers la droite si c'est positif : pendant un demi-tour, il finit d'abord son mouvement
        let avance = g.allure * self.elan.x.max(0.0) * self.cap.x.sin() / CAP.sin() * dt;
        if moment.en_scene && matches!(self.etat, Etat::Marche { .. } | Etat::Regarde { .. } | Etat::Assis { .. }) {
            self.etat = Etat::Debout { reste: 1.0 };
        }
        match self.etat {
            Etat::Libre | Etat::Porte => {}
            Etat::Debout { reste } => {
                // Il finit son dernier pas
                if let Some(a) = self.appui.and_then(|id| self.sur(&appuis, id, self.x, 2.0)) {
                    self.x = (self.x + avance).clamp(a.gauche, a.droite);
                }
                let presse = if moment.sieste { 4.0 } else { 1.0 };
                self.etat = Etat::Debout { reste: reste - dt * presse };
                if moment.en_scene {
                    self.etat = Etat::Debout { reste: reste.max(1.0) };
                } else if self.mode == Mode::Fenetre {
                    self.etat = Etat::Regarde { reste: REGARD, puis: f64::INFINITY }; // l'action est finie : il se rassoit
                } else if self.mode == Mode::Souris {
                    if let (true, Some((vers, puis))) =
                        (reste <= 0.0, self.vers_la_souris(monde, &appuis, g, moment.souris, DEPART))
                    {
                        self.etat = Etat::Marche { vers, puis };
                    }
                } else if self.mode != Mode::Tete && reste <= 0.0 && !moment.grave && !moment.retenu {
                    self.decider(monde, &appuis, g, moment);
                }
            }
            Etat::Regarde { reste, puis } => {
                let etat = Etat::Regarde { reste: reste - dt, puis };
                self.etat = if reste > 0.0 { etat } else { Etat::Assis { reste: puis } };
            }
            Etat::Assis { reste } => {
                let attend = moment.sieste || moment.grave || moment.retenu;
                self.etat = Etat::Assis { reste: if attend { reste.max(3.0) } else { reste - dt } };
                if reste <= 0.0 {
                    self.etat = Etat::Debout { reste: self.hasard(1.0, 2.0) };
                }
            }
            Etat::Marche { vers, puis } => {
                let suit = self.mode == Mode::Souris;
                let (vers, puis) = match suit.then(|| self.vers_la_souris(monde, &appuis, g, moment.souris, ARRET)) {
                    Some(None) => (self.x, Puis::Rien),
                    Some(Some(voyage)) => voyage,
                    None => (vers, puis),
                };
                self.etat = Etat::Marche { vers, puis };
                let reste = vers - self.x;
                if !suit && (moment.grave || moment.retenu) {
                    self.etat = Etat::Debout { reste: 1.5 };
                } else if reste.abs() > (g.allure * dt).max(1.0) {
                    self.sens = if reste > 0.0 { 1 } else { -1 };
                    self.x = (self.x + avance).clamp(self.x.min(vers) - 0.2 * g.taille, self.x.max(vers));
                } else if puis == Puis::Rien {
                    self.x += avance; // il ralentit en finissant son pas
                    self.etat = Etat::Debout { reste: if suit { 0.2 } else { self.hasard(2.0, 8.0) } };
                } else {
                    self.x = vers;
                    match puis {
                        Puis::Rien => {}
                        Puis::Sauter(c) => self.sauter(monde, c, g),
                        // La fenêtre a pu bouger pendant qu'il marchait
                        Puis::Grimper(cible) => {
                            let la = point(cible).filter(|p| (p.0 - self.x).abs() < 0.1 * g.taille);
                            self.etat = match la {
                                Some((_, y)) if y + prise <= self.y => Etat::Grimpe { cible },
                                _ => Etat::Debout { reste: 1.0 },
                            };
                        }
                    }
                }
            }
            Etat::Saut { de, cible, t, duree, fleche, accroche } => {
                let (t, arrivee) = (t + dt, point(cible).filter(|p| self.sur(&appuis, cible.id, p.0, 1.0).is_some()));
                // La fenêtre visée a disparu en plein saut
                let Some((x, y)) = arrivee else {
                    self.etat = Etat::Chute { vitesse: 0.0 };
                    return None;
                };
                let (u, y) = ((t / duree).min(1.0), if accroche { y + prise } else { y });
                self.x = de.0 + (x - de.0) * u;
                self.y = de.1 + (y - de.1) * u - 4.0 * fleche * u * (1.0 - u);
                self.etat = Etat::Saut { de, cible, t, duree, fleche, accroche };
                if u >= 1.0 {
                    if accroche {
                        self.etat = Etat::Suspendu { cible, reste: self.hasard(0.5, 1.4) };
                    } else if let Some(a) = self.sur(&appuis, cible.id, x, 1.0) {
                        self.atterrir(a, monde);
                    }
                }
            }
            Etat::Chute { vitesse } => self.tomber(dt, vitesse, monde, &appuis, g),
            Etat::Vol { vx, vy } => self.voler(dt, (vx, vy), monde, &appuis, g),
            Etat::Grimpe { cible } | Etat::Suspendu { cible, .. } | Etat::Hisse { cible, .. } => {
                let Some(((x, y), a)) = point(cible).and_then(|p| Some((p, self.sur(&appuis, cible.id, p.0, 1.0)?)))
                else {
                    self.etat = Etat::Chute { vitesse: 0.0 };
                    return None;
                };
                self.x = x;
                match self.etat {
                    Etat::Suspendu { reste, .. } => {
                        self.y = y + prise;
                        let etat = Etat::Suspendu { cible, reste: reste - dt };
                        self.etat = if reste > 0.0 { etat } else { Etat::Hisse { cible, t: 0.0 } };
                    }
                    Etat::Hisse { t, .. } => {
                        self.y = y + prise * (1.0 - adoucir(t / DUREE_HISSE));
                        self.etat = Etat::Hisse { cible, t: t + dt };
                        if t >= DUREE_HISSE {
                            self.atterrir(a, monde);
                        }
                    }
                    _ => {
                        self.y = (self.y - ESCALADE * g.taille * dt).max(y + prise);
                        if self.y <= y + prise {
                            self.etat = Etat::Suspendu { cible, reste: self.hasard(0.3, 1.0) };
                        }
                    }
                }
            }
            Etat::Betise { genre, depart, t } => return self.faire_une_betise(genre, depart, t + dt, moment),
        }
        None
    }

    /// Une fenêtre qui bouge emporte ce qui est dessus ; fermée, réduite ou recouverte, elle le laisse tomber.
    fn suivre_l_appui(&mut self, monde: &Monde, appuis: &[Appui]) {
        if !matches!(
            self.etat,
            Etat::Debout { .. } | Etat::Regarde { .. } | Etat::Assis { .. } | Etat::Marche { .. } | Etat::Betise { .. }
        ) {
            return;
        }
        let Some(id) = self.appui else {
            self.etat = Etat::Chute { vitesse: 0.0 };
            return;
        };
        if let Some(origine) = monde.origine(id) {
            let (dx, dy) = (origine.0 - self.origine.0, origine.1 - self.origine.1);
            if dx != 0.0 || dy != 0.0 {
                self.porte_par_l_appui = 0.5;
                self.x += dx;
                if let Etat::Marche { vers, .. } = &mut self.etat {
                    *vers += dx;
                }
            }
            self.origine = origine;
        }
        match self.sur(appuis, id, self.x, 2.0) {
            Some(a) => {
                (self.x, self.y) = (self.x.clamp(a.gauche, a.droite), a.y);
                if let Etat::Marche { vers, .. } = &mut self.etat {
                    *vers = vers.clamp(a.gauche, a.droite);
                }
            }
            None => {
                self.etat = Etat::Chute { vitesse: 0.0 };
                self.appui = None;
            }
        }
    }

    fn tomber(&mut self, dt: f64, vitesse: f64, monde: &Monde, appuis: &[Appui], g: &Gabarit) {
        let vitesse = (vitesse + PESANTEUR * dt).min(CHUTE_MAX);
        let y = self.y + vitesse * g.taille * dt;
        // Hors de tout écran, il revient au-dessus du sol le plus proche
        let ecart = |a: &Appui| (a.gauche - self.x).max(self.x - a.droite).max(0.0);
        let sols = appuis.iter().filter(|a| matches!(a.id, Id::Sol(_)));
        let Some(sol) = sols.min_by(|a, b| ecart(a).total_cmp(&ecart(b))).copied() else { return };
        self.x = self.x.clamp(sol.gauche, sol.droite);
        let dessous = appuis
            .iter()
            .filter(|a| a.gauche <= self.x && self.x <= a.droite && self.y <= a.y + 1.0 && a.y <= y)
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .copied();
        match dessous {
            Some(a) => self.atterrir(a, monde),
            None if y >= sol.y => self.atterrir(sol, monde),
            None => {
                self.y = y;
                self.etat = Etat::Chute { vitesse };
            }
        }
    }

    /// En cloche, en rebondissant sur les bords des écrans ; en redescendant, il se pose comme après une chute.
    fn voler(&mut self, dt: f64, (mut vx, mut vy): (f64, f64), monde: &Monde, appuis: &[Appui], g: &Gabarit) {
        // Un écran a disparu en plein vol
        if !monde.contient(self.x, self.y) {
            self.etat = Etat::Chute { vitesse: 0.0 };
            return;
        }
        vy = (vy + PESANTEUR * g.taille * dt).min(CHUTE_MAX * g.taille);
        // Par petits pas : il rebondit au bord même, sans le traverser
        let pas = (vx.hypot(vy) * dt / (0.05 * g.taille)).ceil().max(1.0);
        for _ in 0..pas as usize {
            let x = self.x + vx * dt / pas;
            // Déjà à cheval sur un bord, il a le droit de s'en dégager ; ses pieds, eux, ne sortent jamais
            if monde.contient(x, self.y) && (monde.tient(x, self.y, g.taille) || !monde.tient(self.x, self.y, g.taille))
            {
                self.x = x;
            } else {
                vx *= -REBOND;
                self.cogne = true;
                self.sens = -self.sens;
            }
            let y = self.y + vy * dt / pas;
            if vy > 0.0 {
                let dessous = appuis
                    .iter()
                    .filter(|a| a.gauche <= self.x && self.x <= a.droite && self.y <= a.y + 1.0 && a.y <= y)
                    .min_by(|a, b| a.y.total_cmp(&b.y));
                if let Some(a) = dessous {
                    return self.atterrir(*a, monde);
                }
            }
            if monde.contient(self.x, y) && (vy > 0.0 || monde.contient(self.x, y - g.taille)) {
                self.y = y;
            } else {
                vy *= -REBOND;
                self.cogne = true;
            }
        }
        self.etat = Etat::Vol { vx, vy };
    }

    fn decider(&mut self, monde: &Monde, appuis: &[Appui], g: &Gabarit, moment: Moment) {
        let Some(ici) = self.appui.and_then(|id| self.sur(appuis, id, self.x, 2.0)) else { return };
        if moment.sieste {
            self.etat = Etat::Regarde { reste: REGARD, puis: 10.0 };
            return;
        }
        if self.mode == Mode::Chipie && self.prochaine_betise <= 0.0 && moment.personne && self.tenter_une_betise(monde)
        {
            return;
        }
        let envie = self.hasard(0.0, 1.0);
        // La barre des tâches est son banc préféré
        if !std::mem::take(&mut self.repose) && envie < if self.au_sol() { 0.4 } else { 0.22 } {
            self.repose = true;
            self.etat = Etat::Regarde { reste: REGARD, puis: self.hasard(12.0, 45.0) };
        } else if let (true, Some((depart, puis))) = (envie < 0.85, self.choisir_un_voyage(monde, appuis, ici, g)) {
            self.etat = Etat::Marche { vers: depart, puis };
        } else {
            let (a, b) = marges(&ici, g);
            let vers = self.hasard(a.max(self.x - 4.0 * g.taille), b.min(self.x + 4.0 * g.taille));
            self.etat = Etat::Marche { vers, puis: Puis::Rien };
        }
    }

    /// Où aller pour être à côté de la souris ; rien s'il y est déjà. Il quitte sa fenêtre, ou change d'écran, en sautant.
    fn vers_la_souris(
        &self,
        monde: &Monde,
        appuis: &[Appui],
        g: &Gabarit,
        souris: f64,
        distance: f64,
    ) -> Option<(f64, Puis)> {
        let ici = self.sur(appuis, self.appui?, self.x, 2.0)?;
        let ((a, b), cote) = (marges(&ici, g), (souris - self.x).signum());
        if (souris - self.x).abs() <= distance * g.taille {
            return None;
        }
        let vers = souris - cote * ARRET * g.taille;
        let bord = vers.clamp(a, b);
        let sol = appuis.iter().find(|s| matches!(s.id, Id::Sol(_)) && s.gauche <= souris && souris <= s.droite);
        if let (true, Some(sol)) = ((vers - bord).abs() > 0.2 * g.taille, sol.filter(|s| s.id != ici.id)) {
            let (c, d) = marges(sol, g);
            let arrivee = (bord + cote * 0.6 * g.taille).clamp(c, d);
            let (trou, monte) = ((arrivee - bord).abs() / g.taille, (ici.y - sol.y) / g.taille);
            if monte <= HAUTEUR_ACCROCHE && trou <= PORTEE + (-monte).max(0.0) * 0.4 {
                return Some((bord, Puis::Sauter(Cible { id: sol.id, dx: arrivee - monde.origine(sol.id)?.0 })));
            }
        }
        // Au bout de son appui, il attend
        ((bord - self.x).abs() > 0.1 * g.taille).then_some((bord, Puis::Rien))
    }

    /// D'où partir, et comment : un appui à portée de saut, ou une fenêtre à escalader.
    fn choisir_un_voyage(&mut self, monde: &Monde, appuis: &[Appui], ici: Appui, g: &Gabarit) -> Option<(f64, Puis)> {
        let (a, b) = marges(&ici, g);
        let mut voyages = vec![];
        for la in appuis.iter().filter(|la| !(la.id == ici.id && la.gauche == ici.gauche)) {
            let (c, d) = marges(la, g);
            let au_hasard = self.x + self.hasard(-1.5, 1.5) * g.taille;
            let arrivee = au_hasard.clamp(c, d);
            let depart = arrivee.clamp(a, b);
            let (trou, monte) = ((arrivee - depart).abs() / g.taille, (ici.y - la.y) / g.taille);
            let Some((x, _)) = monde.origine(la.id) else { continue };
            let cible = Cible { id: la.id, dx: arrivee - x };
            if monte <= HAUTEUR_ACCROCHE && trou <= PORTEE + (-monte).max(0.0) * 0.4 {
                voyages.push((la.id, depart, Puis::Sauter(cible)));
            } else if trou < 0.05 && la.bas > ici.y - 1.1 * g.taille {
                voyages.push((la.id, depart, Puis::Grimper(cible)));
            }
        }
        // Pas d'aller-retour s'il y a mieux à faire
        if voyages.iter().any(|v| Some(v.0) != self.precedent) {
            voyages.retain(|v| Some(v.0) != self.precedent);
        }
        let n = self.hasard(0.0, voyages.len() as f64) as usize;
        voyages.get(n).map(|v| (v.1, v.2))
    }

    fn sauter(&mut self, monde: &Monde, cible: Cible, g: &Gabarit) {
        let portee = |x: f64, y: f64| {
            let (trou, monte) = ((x - self.x).abs() / g.taille, (self.y - y) / g.taille);
            monte <= HAUTEUR_ACCROCHE + 0.1 && trou <= PORTEE + 0.1 + (-monte).max(0.0) * 0.4
        };
        let la = monde.origine(cible.id).map(|(x, y)| (x + cible.dx, y)).filter(|&(x, y)| portee(x, y));
        let Some((x, y)) = la else {
            self.etat = Etat::Debout { reste: 1.0 };
            return;
        };
        let accroche = self.y - y > HAUTEUR_SAUT * g.taille;
        let y = if accroche { y + g.pieds - g.prise } else { y };
        let longueur = (x - self.x).hypot(y - self.y) / g.taille;
        if (x - self.x).abs() > 1.0 {
            self.sens = if x > self.x { 1 } else { -1 };
        }
        self.etat = Etat::Saut {
            de: (self.x, self.y),
            cible,
            t: 0.0,
            duree: (0.45 + 0.14 * longueur).min(1.3),
            fleche: g.taille * (0.3 + 0.08 * longueur.min(3.0)),
            accroche,
        };
        self.precedent = self.appui.take();
    }

    // ------------------------------------------------------------ le mode chipie

    fn tenter_une_betise(&mut self, monde: &Monde) -> bool {
        let Some(Id::Fenetre(id)) = self.appui else { return false };
        let Some(f) = monde.fenetre(id) else { return false };
        let ecran = monde.ecrans.iter().map(|e| e.travail).find(|t| t.gauche <= self.x && self.x <= t.droite);
        let Some(ecran) = ecran else { return false };
        let genre = match self.hasard(0.0, 3.0) as u8 {
            0 if f.reductible => Betise::Reduire,
            1 => Betise::Secouer,
            // Elle surfe vers le côté où il y a de la place : la fenêtre reste dans l'écran
            _ => {
                let (gauche, droite) = (f.cadre.gauche - ecran.gauche, ecran.droite - f.cadre.droite);
                let place = gauche.max(droite).min(320.0);
                if place < 60.0 {
                    return false;
                }
                self.sens = if droite >= gauche { 1 } else { -1 };
                Betise::Surfer(place * f64::from(self.sens))
            }
        };
        self.etat = Etat::Betise { genre, depart: f.cadre.gauche, t: 0.0 };
        self.prochaine_betise = self.hasard(120.0, 300.0);
        true
    }

    fn faire_une_betise(&mut self, genre: Betise, depart: f64, t: f64, moment: Moment) -> Option<Farce> {
        self.etat = Etat::Betise { genre, depart, t };
        let id = match self.appui {
            Some(Id::Fenetre(id)) => id,
            _ => {
                self.etat = Etat::Debout { reste: 1.0 };
                return None;
            }
        };
        let (fini, farce) = match genre {
            // La personne revient : elle n'ose plus, et ne lui dispute pas la fenêtre
            _ if !moment.personne => (true, None),
            // Le temps de lire sa bulle
            Betise::Reduire if t < 1.2 => (false, None),
            Betise::Reduire => (true, Some(Farce::Reduire(id))),
            Betise::Secouer => {
                let force = 14.0 * (1.0 - t / 1.2).max(0.0);
                (t >= 1.2, Some(Farce::Glisser(id, depart + (force * (t * TAU * 6.0).sin()).round())))
            }
            Betise::Surfer(d) => (t >= 1.8, Some(Farce::Glisser(id, depart + (d * adoucir(t / 1.8)).round()))),
        };
        if fini {
            self.etat = Etat::Debout { reste: self.hasard(1.5, 4.0) };
        }
        farce
    }

    /// Une seule fois par chute : il proteste.
    pub fn se_fache(&mut self) -> bool {
        std::mem::take(&mut self.fache)
    }

    /// Ce qu'elle dit de sa bêtise en cours.
    pub fn excuse(&self) -> Option<&'static str> {
        match self.etat {
            Etat::Betise { genre: Betise::Reduire, .. } => Some("Celle-là, je la range ! Hi hi hi ♪"),
            Etat::Betise { genre: Betise::Secouer, .. } => Some("Tremblement de teeeerre !"),
            Etat::Betise { genre: Betise::Surfer(_), .. } => Some("Et hop, je surfe ! ♪"),
            _ => None,
        }
    }
}

/// Où il peut se tenir sans avoir un pied dans le vide.
fn marges(a: &Appui, g: &Gabarit) -> (f64, f64) {
    let marge = (0.25 * g.taille).min((a.droite - a.gauche) / 2.0);
    (a.gauche + marge, a.droite - marge)
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: Gabarit = Gabarit { pieds: 350.0, siege: 260.0, prise: 170.0, taille: 180.0, allure: 90.0 };
    const DT: f64 = 1.0 / 60.0;

    fn cadre(gauche: f64, haut: f64, droite: f64, bas: f64) -> Cadre {
        Cadre { gauche, haut, droite, bas }
    }

    fn fenetre(id: isize, c: Cadre) -> Fenetre {
        Fenetre { id, cadre: c, reductible: true }
    }

    fn bureau(fenetres: Vec<Fenetre>) -> Monde {
        let ecran = Ecran { cadre: cadre(0.0, 0.0, 1920.0, 1080.0), travail: cadre(0.0, 0.0, 1920.0, 1032.0) };
        Monde { fenetres, ecrans: vec![ecran], plein_ecran: false }
    }

    fn promeneur(mode: Mode, x: f64, pieds: f64) -> Promeneur {
        let mut p = Promeneur::new(42);
        p.placer(x, pieds - G.pieds, &G);
        p.changer_mode(mode);
        p
    }

    fn passer(p: &mut Promeneur, monde: &Monde, secondes: f64) {
        for _ in 0..(secondes / DT) as usize {
            p.pas(DT, monde, &G, Moment::default());
        }
    }

    #[test]
    fn les_appuis_sont_les_bords_visibles() {
        let monde = bureau(vec![
            fenetre(1, cadre(500.0, 300.0, 900.0, 700.0)),
            fenetre(2, cadre(200.0, 400.0, 1400.0, 900.0)), // en partie cachée par la première
            fenetre(3, cadre(0.0, 0.0, 1920.0, 1032.0)),    // agrandie : pas de place au-dessus
        ]);
        let vus: Vec<_> = monde.appuis(180.0).iter().map(|a| (a.id, a.gauche, a.droite)).collect();
        assert_eq!(
            vus,
            [
                (Id::Sol(0), 0.0, 1920.0),
                (Id::Fenetre(1), 500.0, 900.0),
                (Id::Fenetre(2), 200.0, 500.0),
                (Id::Fenetre(2), 900.0, 1400.0)
            ]
        );
    }

    #[test]
    fn simple_ne_bouge_pas() {
        let mut p = promeneur(Mode::Simple, 700.0, 500.0);
        passer(&mut p, &bureau(vec![]), 60.0);
        assert!((p.x, p.y) == (700.0, 500.0) && !p.actif());
    }

    #[test]
    fn posee_sur_une_fenetre_elle_s_assoit_et_la_suit() {
        let mut monde = bureau(vec![fenetre(1, cadre(500.0, 400.0, 1100.0, 800.0))]);
        let mut p = promeneur(Mode::Fenetre, 700.0, 470.0);
        assert!(!p.actif()); // là où elle était, tant qu'on ne la pose pas
        p.saisir();
        let haut = p.haut(&G);
        p.lacher(&monde, &G);
        assert!(p.geste().assise && p.haut(&G) == haut); // sans sauter d'un coup jusqu'au rebord
        passer(&mut p, &monde, 2.0);
        assert!(p.geste().assise && (p.haut(&G) - (400.0 - G.siege)).abs() < 1.0);
        monde.fenetres[0].cadre = cadre(600.0, 450.0, 1200.0, 850.0);
        passer(&mut p, &monde, 0.1);
        assert_eq!((p.x, p.y), (800.0, 450.0));
        // Réduite ou fermée : elle tombe, et s'assoit sur la barre des tâches
        monde.fenetres.clear();
        passer(&mut p, &monde, 4.0);
        assert!(p.geste().assise && p.au_sol() && p.y == 1032.0);
        // Posée dans le vide, elle y reste, comme en mode simple
        p.saisir();
        p.placer(300.0, 0.0, &G);
        p.lacher(&monde, &G);
        passer(&mut p, &monde, 3.0);
        assert!(!p.actif() && !p.geste().assise);
    }

    #[test]
    fn elle_regarde_avant_de_s_asseoir() {
        let monde = bureau(vec![fenetre(1, cadre(500.0, 400.0, 1100.0, 800.0))]);
        let mut p = promeneur(Mode::Fenetre, 700.0, 420.0); // debout, juste sur le rebord
        p.lacher(&monde, &G);
        passer(&mut p, &monde, 0.5);
        assert_eq!(p.geste(), Geste { geste: Some("vise"), sens: 1, assise: false });
        passer(&mut p, &monde, 0.5);
        assert!(p.geste().assise && p.assise.x < 0.5); // elle descend, sans se laisser tomber
        passer(&mut p, &monde, 1.5);
        assert!(p.assise.x > 0.95);
    }

    #[test]
    fn elle_part_et_s_arrete_en_douceur() {
        let monde = bureau(vec![]);
        let mut p = promeneur(Mode::Aventure, 300.0, 1032.0);
        passer(&mut p, &monde, 0.1);
        p.etat = Etat::Marche { vers: 600.0, puis: Puis::Rien };
        let (mut avant, mut vitesses) = (p.x, vec![]);
        for _ in 0..300 {
            p.pas(DT, &monde, &G, Moment::default());
            vitesses.push((p.x - avant) / DT);
            avant = p.x;
        }
        let plus_vite = vitesses.iter().copied().fold(0.0, f64::max);
        assert!((plus_vite - G.allure).abs() < 1.0, "{plus_vite}");
        let brusque = vitesses.windows(2).map(|v| (v[1] - v[0]).abs()).fold(0.0, f64::max);
        assert!(brusque < 0.2 * G.allure && vitesses[299] < 1.0, "{brusque}");
    }

    #[test]
    fn elle_suit_la_souris() {
        let monde = bureau(vec![fenetre(1, cadre(500.0, 700.0, 1100.0, 900.0))]);
        let mut p = promeneur(Mode::Souris, 700.0, 690.0);
        let aller = |p: &mut Promeneur, souris: f64, secondes: f64| {
            let (mut avant, mut brusque) = (p.x, 0.0f64);
            for _ in 0..(secondes / DT) as usize {
                p.pas(DT, &monde, &G, Moment { souris, grave: true, ..Moment::default() });
                if p.geste().geste != Some("saut") {
                    brusque = brusque.max((p.x - avant).abs());
                }
                avant = p.x;
            }
            assert!(brusque < 1.2 * G.allure * DT, "{brusque}");
            (p.x - souris).abs()
        };
        aller(&mut p, 700.0, 1.0);
        assert_eq!(p.appui, Some(Id::Fenetre(1)));
        // À côté de la souris, puis de l'autre côté : demi-tour
        assert!(aller(&mut p, 1000.0, 6.0) < 0.6 * G.taille && p.x < 1000.0 && p.sens == 1);
        assert!(aller(&mut p, 600.0, 6.0) < 0.6 * G.taille && p.x > 600.0 && p.sens == -1);
        assert_eq!(p.geste().geste, None);
        // La souris sort de la fenêtre : elle saute en bas pour la rejoindre
        assert!(aller(&mut p, 1700.0, 20.0) < 0.6 * G.taille && p.au_sol());
        // Au bout de l'écran, elle ne sort pas
        aller(&mut p, 5000.0, 10.0);
        assert!(p.x <= 1920.0 && p.geste().geste.is_none());
    }

    #[test]
    fn en_aventure_elle_tombe_sur_ce_qui_est_dessous() {
        let monde = bureau(vec![fenetre(1, cadre(500.0, 600.0, 1100.0, 900.0))]);
        let mut p = promeneur(Mode::Aventure, 700.0, 200.0);
        assert_eq!(p.geste().geste, Some("chute"));
        passer(&mut p, &monde, 1.0);
        assert_eq!(p.appui, Some(Id::Fenetre(1)));
    }

    #[test]
    fn elle_escalade_une_fenetre_trop_haute_pour_sauter() {
        let monde = bureau(vec![fenetre(1, cadre(400.0, 300.0, 1500.0, 1000.0))]);
        let mut p = promeneur(Mode::Aventure, 900.0, 1000.0);
        let mut vus = vec![];
        for _ in 0..60 * 600 {
            p.pas(DT, &monde, &G, Moment::default());
            if let Some(geste) = p.geste().geste.filter(|g| vus.last() != Some(g)) {
                vus.push(geste);
            }
        }
        assert!(vus.windows(3).any(|v| v == ["grimpe", "suspendue", "hisse"]), "{vus:?}");
        assert!(vus.contains(&"saut")); // et elle redescend
    }

    #[test]
    fn grave_elle_reste_la_et_au_repos_elle_s_assoit() {
        let monde = bureau(vec![]);
        let mut p = promeneur(Mode::Aventure, 900.0, 1032.0);
        passer(&mut p, &monde, 1.0);
        let x = p.x;
        for _ in 0..60 * 120 {
            p.pas(DT, &monde, &G, Moment { grave: true, ..Moment::default() });
        }
        assert!((p.x - x).abs() < 0.2 * G.taille); // le temps de finir son pas
        for _ in 0..60 * 120 {
            p.pas(DT, &monde, &G, Moment { sieste: true, ..Moment::default() });
        }
        assert!(p.geste().assise);
    }

    /// Une heure de promenade pendant que les fenêtres bougent, s'ouvrent et se ferment : jamais hors de l'écran, jamais
    /// coincée, et jamais de téléportation.
    #[test]
    fn pour_une_action_elle_finit_de_grimper_puis_attend_debout() {
        let monde = bureau(vec![fenetre(1, cadre(600.0, 300.0, 1100.0, 900.0))]);
        let en_scene = Moment { en_scene: true, ..Moment::default() };
        let mut p = promeneur(Mode::Aventure, 700.0, 1040.0);
        passer(&mut p, &monde, 1.0);
        let (id, monte) = (Id::Fenetre(1), 5.0 * G.taille / 9.0);
        (p.etat, p.y) = (Etat::Grimpe { cible: Cible { id, dx: 100.0 } }, 300.0 + monte + G.pieds - G.prise);
        assert!(!p.pret());
        for _ in 0..60 * 12 {
            p.pas(DT, &monde, &G, en_scene);
            assert!(!matches!(p.etat, Etat::Chute { .. }), "elle est tombée");
        }
        assert!(p.pret() && p.appui == Some(id) && p.y == 300.0, "{:?}", p.etat);

        // Assise sur une fenêtre, elle se lève, puis se rassoit
        let mut p = promeneur(Mode::Fenetre, 700.0, 300.0);
        p.lacher(&monde, &G);
        passer(&mut p, &monde, 3.0);
        assert!(p.geste().assise && !p.pret());
        (0..60 * 2).for_each(|_| assert_eq!(p.pas(DT, &monde, &G, en_scene), None));
        assert!(p.pret() && !p.geste().assise);
        passer(&mut p, &monde, 3.0);
        assert!(p.geste().assise);
    }

    #[test]
    fn une_heure_de_promenade() {
        for graine in 1..=8 {
            let (mut p, mut sort) = (Promeneur::new(graine), Promeneur::new(graine + 100));
            p.placer(300.0, 100.0, &G);
            p.changer_mode(Mode::Aventure);
            let mut monde = bureau(vec![]);
            let (mut immobile, mut gestes) = (0.0, std::collections::BTreeSet::new());
            for tour in 0..60 * 3600 {
                if tour % 1200 == 0 {
                    let n = sort.hasard(0.0, 5.0) as isize;
                    monde = bureau(
                        (1..=n)
                            .map(|id| {
                                let (x, y) = (sort.hasard(-200.0, 1500.0), sort.hasard(0.0, 900.0));
                                let c = cadre(x, y, x + sort.hasard(200.0, 1200.0), y + sort.hasard(100.0, 900.0));
                                fenetre(id, c)
                            })
                            .collect(),
                    );
                }
                let avant = (p.x, p.y);
                let emporte = tour % 1200 == 0;
                assert_eq!(p.pas(DT, &monde, &G, Moment::default()), None); // pas de bêtises en mode aventure
                let ecart = (p.x - avant.0).hypot(p.y - avant.1);
                assert!((0.0..=1920.0).contains(&p.x) || emporte, "graine {graine}, tour {tour} : x = {}", p.x);
                assert!(p.y <= 1032.0 + G.pieds - G.prise, "graine {graine}, tour {tour} : y = {}", p.y);
                assert!(ecart < 60.0 || emporte, "graine {graine}, tour {tour} : saut de {ecart} pixels, {:?}", p.etat);
                immobile = if ecart > 0.0 { 0.0 } else { immobile + DT };
                assert!(immobile < 120.0, "graine {graine}, tour {tour} : coincée, {:?}", p.etat);
                gestes.insert(p.geste().geste);
            }
            assert_eq!(gestes.len(), 8, "{gestes:?}"); // tout ce qu'elle sait faire, et rien
        }
    }

    #[test]
    fn les_betises_attendent_que_personne_ne_touche_au_pc() {
        let monde = bureau(vec![fenetre(1, cadre(400.0, 600.0, 1500.0, 1000.0))]);
        let farces = |personne: bool| {
            let mut p = promeneur(Mode::Chipie, 900.0, 590.0);
            let moment = Moment { personne, ..Moment::default() };
            (0..60 * 3600).filter_map(|_| p.pas(DT, &monde, &G, moment)).collect::<Vec<_>>()
        };
        assert!(farces(false).is_empty());
        let faites = farces(true);
        assert!(faites.contains(&Farce::Reduire(1)));
        // La fenêtre poussée reste dans l'écran
        let glissees = faites.iter().filter_map(|f| if let Farce::Glisser(_, x) = f { Some(*x) } else { None });
        assert!(glissees.clone().count() > 0);
        assert!(glissees.clone().all(|x| (-14.0..=1920.0 - 1100.0 + 14.0).contains(&x)));
    }

    #[test]
    fn la_betise_s_arrete_quand_la_personne_revient() {
        let monde = bureau(vec![fenetre(1, cadre(400.0, 600.0, 1500.0, 1000.0))]);
        for genre in [Betise::Reduire, Betise::Secouer, Betise::Surfer(200.0)] {
            let mut p = promeneur(Mode::Chipie, 900.0, 590.0);
            passer(&mut p, &monde, 0.3);
            p.etat = Etat::Betise { genre, depart: 400.0, t: 0.5 };
            assert!(p.excuse().is_some());
            assert_eq!(p.pas(DT, &monde, &G, Moment::default()), None);
            assert!(p.excuse().is_none());
        }
    }

    /// Saisi puis lancé ; vérifie à chaque image qu'on le voit, jusqu'à ce qu'il soit posé.
    fn lancer(p: &mut Promeneur, monde: &Monde, vitesse: (f64, f64)) -> (f64, f64) {
        p.saisir();
        p.lancer(monde, &G, vitesse, 1.0);
        assert!(matches!(p.etat, Etat::Vol { .. }), "{:?}", p.etat);
        let (mut gauche, mut droite) = (p.x, p.x);
        for _ in 0..600 {
            p.pas(DT, monde, &G, Moment::default());
            assert!(monde.contient(p.x, p.y) && monde.contient(p.x, p.y - G.taille), "{}, {}", p.x, p.y);
            (gauche, droite) = (gauche.min(p.x), droite.max(p.x));
            if !matches!(p.etat, Etat::Vol { .. }) {
                assert!(p.appui.is_some() && matches!(p.etat, Etat::Debout { .. }), "{:?}", p.etat);
                return (gauche, droite);
            }
        }
        panic!("toujours en l'air : {}, {}", p.x, p.y);
    }

    #[test]
    fn lancee_fort_elle_rebondit_et_retombe_sur_l_ecran() {
        let monde = bureau(vec![]);
        for vx in [-9000.0, 9000.0] {
            let mut p = promeneur(Mode::Aventure, 960.0, 600.0);
            let (gauche, droite) = lancer(&mut p, &monde, (vx, -6000.0));
            // Elle est allée jusqu'au bord, et en est revenue
            let (bord, retour) = if vx < 0.0 { (gauche, p.x - gauche) } else { (1920.0 - droite, droite - p.x) };
            assert!(bord < 0.3 * G.taille && retour > 0.0, "{gauche} {droite} {}", p.x);
            assert!(p.au_sol() && p.y == 1032.0);
            // Elle proteste une fois, sans partir en promenade
            assert!(p.se_fache() && !p.se_fache());
            passer(&mut p, &monde, BOUDERIE - 0.5);
            assert!(matches!(p.etat, Etat::Debout { .. }), "{:?}", p.etat);
        }
        // Lancée sans rien toucher, elle ne dit rien
        let mut p = promeneur(Mode::Aventure, 960.0, 700.0);
        lancer(&mut p, &monde, (900.0, 0.0));
        assert!(!p.se_fache());
        // Lâchée à moitié dehors, elle rentre
        let mut p = promeneur(Mode::Souris, 1915.0, 100.0);
        lancer(&mut p, &monde, (3000.0, 0.0));
    }

    #[test]
    fn une_tete_reste_en_bas_ou_on_la_pose() {
        let monde = bureau(vec![fenetre(1, cadre(500.0, 400.0, 1100.0, 800.0))]);
        // Au-dessus d'une fenêtre, elle passe devant sans s'y poser
        let mut p = promeneur(Mode::Tete, 700.0, 200.0);
        passer(&mut p, &monde, 60.0);
        assert!(p.au_sol() && p.actif() && p.pret() && !p.bouge(), "{:?}", p.etat);
        assert_eq!((p.x, p.y), (700.0, 1032.0));
        // Elle marchait, ou s'était assise sur une fenêtre, quand on a changé de mode
        for etat in [Etat::Assis { reste: 9.0 }, Etat::Marche { vers: 900.0, puis: Puis::Rien }] {
            let mut p = promeneur(Mode::Aventure, 700.0, 399.0);
            passer(&mut p, &monde, 0.5);
            assert!(!p.au_sol());
            p.etat = etat;
            p.changer_mode(Mode::Tete);
            passer(&mut p, &monde, 10.0);
            assert!(p.au_sol() && matches!(p.etat, Etat::Debout { .. }), "{:?}", p.etat);
        }
        // On la déplace : elle glisse sans quitter la barre, ni sortir de l'écran
        for (x, attendu) in [(300.0, 300.0), (-500.0, 0.0), (5000.0, 1920.0)] {
            p.glisser(x, &monde, &G);
            passer(&mut p, &monde, 0.1);
            assert_eq!((p.x, p.y), (attendu, 1032.0));
            assert!(p.au_sol() && p.pret(), "{:?}", p.etat);
        }
        // Un deuxième écran à droite, plus bas : elle passe sur sa barre
        let mut monde = monde;
        monde
            .ecrans
            .push(Ecran { cadre: cadre(1920.0, 200.0, 3840.0, 1280.0), travail: cadre(1920.0, 200.0, 3840.0, 1232.0) });
        p.glisser(2500.0, &monde, &G);
        passer(&mut p, &monde, 0.1);
        assert_eq!((p.x, p.y), (2500.0, 1232.0));
    }

    #[test]
    fn lachee_doucement_rien_ne_change() {
        let monde = bureau(vec![]);
        let mut p = promeneur(Mode::Aventure, 900.0, 500.0);
        p.saisir();
        p.lancer(&monde, &G, (500.0, -300.0), 1.0);
        assert_eq!(p.etat, Etat::Chute { vitesse: 0.0 });
        // Le même geste, sur un écran à 200 % : la main va deux fois moins vite
        p.saisir();
        p.lancer(&monde, &G, (1200.0, 0.0), 2.0);
        assert_eq!(p.etat, Etat::Chute { vitesse: 0.0 });
    }

    #[test]
    fn on_ne_lance_pas_en_mode_simple_ni_sur_fenetre() {
        let monde = bureau(vec![fenetre(1, cadre(500.0, 400.0, 1100.0, 800.0))]);
        for mode in [Mode::Simple, Mode::Fenetre] {
            let mut p = promeneur(mode, 700.0, 200.0);
            p.saisir();
            p.lancer(&monde, &G, (5000.0, -5000.0), 1.0);
            passer(&mut p, &monde, 1.0);
            assert_eq!((p.etat, p.x, p.y), (Etat::Libre, 700.0, 200.0));
        }
    }

    #[test]
    fn d_un_ecran_a_l_autre_plus_petit() {
        let mut monde = bureau(vec![]);
        let petit = Ecran { cadre: cadre(1920.0, 0.0, 3200.0, 720.0), travail: cadre(1920.0, 0.0, 3200.0, 680.0) };
        monde.ecrans.push(petit);
        // Trop bas pour passer : le côté du petit écran la renvoie
        let mut p = promeneur(Mode::Aventure, 1500.0, 1000.0);
        assert!(lancer(&mut p, &monde, (2500.0, 0.0)).1 <= 1920.0 && p.y == 1032.0);
        // Assez haut : elle passe, et se pose sur la barre des tâches de l'autre
        let mut p = promeneur(Mode::Aventure, 1500.0, 500.0);
        lancer(&mut p, &monde, (1500.0, -900.0));
        assert!(p.x > 1920.0 && p.y == 680.0, "{}, {}", p.x, p.y);
        // Et retour vers le grand
        lancer(&mut p, &monde, (-2500.0, -600.0));
        assert!(p.x < 1920.0 && p.y == 1032.0, "{}, {}", p.x, p.y);
    }

    #[test]
    fn l_elan_est_celui_des_derniers_instants() {
        let mut trace = Trace::default();
        assert_eq!(trace.vitesse(), (0.0, 0.0));
        for i in 0..30 {
            trace.noter(0.016, f64::from(i) * 32.0, 0.0);
        }
        assert!((trace.vitesse().0 - 2000.0).abs() < 1.0);
        // La souris s'arrête avant de lâcher
        for _ in 0..6 {
            trace.noter(0.016, 928.0, 0.0);
        }
        assert_eq!(trace.vitesse(), (0.0, 0.0));
    }
}
