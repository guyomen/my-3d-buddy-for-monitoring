//! La promenade d'un modèle 3D : où il va, et ce qu'il fait en chemin. Rien de Windows ici : le bureau lui est décrit par un
//! `Monde`, ce qui permet de l'essayer sur de faux bureaux.
//!
//! Le haut des fenêtres et le bas de l'écran sont des appuis. Le personnage passe devant les fenêtres : il peut donc grimper
//! n'importe où sur leur face. (x, y) est le point par lequel il tient à son appui : ses pieds, ou son siège quand il est assis.
use crate::monde::{Appui, Cible, Gabarit, Id, Monde};
use std::collections::VecDeque;
use std::f64::consts::TAU;

const ESCALADE: f64 = 0.45; // hauteurs de personnage par seconde
const CAP: f64 = 1.25; // en marchant, de combien il est tourné : le même que dans mouvements.js
const ARRET: f64 = 0.4; // à quelle distance de la souris il s'arrête, et repart, en hauteurs de personnage
const DEPART: f64 = 0.6;
const REGARD: f64 = 0.8; // avant de s'asseoir, il regarde où
const DUREE_HISSE: f64 = 1.1; // la même que dans mouvements.js
// Des ressorts, en hertz : les mêmes que dans corps.js et mouvements.js, pour que la fenêtre et la pose changent ensemble
const VIVACITE_ASSISE: f64 = 0.7;
const VIVACITE_CAP: f64 = 1.8;
const VIVACITE_MARCHE: f64 = 3.0;
const PESANTEUR: f64 = 9.0;
const CHUTE_MAX: f64 = 7.0;
const PORTEE: f64 = 2.2; // le plus long saut à plat
const HAUTEUR_SAUT: f64 = 0.9; // jusqu'où il saute sans s'aider des mains
const HAUTEUR_ACCROCHE: f64 = 1.7; // jusqu'où il attrape un rebord en sautant
// Le lancer. Les vitesses sont en pixels CSS par seconde : la main va aussi vite, quelle que soit la taille du personnage
const SEUIL_LANCER: f64 = 800.0; // en dessous, on l'a posé
const VITESSE_MAX: f64 = 3000.0;
const REBOND: f64 = 0.45; // ce qu'il reste de vitesse après un bord d'écran : un rebond mou
const PATIENCE: f64 = 40.0; // secondes pour trouver une fenêtre, quand on lui demande une bêtise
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

/// Ce qui l'entoure pendant un pas.
#[derive(Clone, Copy)]
struct Autour<'a> {
    monde: &'a Monde,
    appuis: &'a [Appui],
    g: &'a Gabarit,
    moment: Moment,
    dt: f64,
}

impl Autour<'_> {
    /// L'appui `id`, s'il passe encore sous ce point.
    fn appui(&self, id: Id, x: f64, marge: f64) -> Option<Appui> {
        self.appuis.iter().find(|a| a.id == id && a.couvre(x, marge)).copied()
    }

    /// Une cible, si l'on peut encore s'y tenir : sa fenêtre a pu se fermer ou se faire recouvrir.
    fn atteindre(&self, cible: Cible) -> Option<((f64, f64), Appui)> {
        let point = self.monde.point(cible)?;
        Some((point, self.appui(cible.id, point.0, 1.0)?))
    }

    /// Le premier appui rencontré en descendant de `haut` à `bas`.
    fn dessous(&self, x: f64, haut: f64, bas: f64) -> Option<Appui> {
        let croises = self.appuis.iter().filter(|a| a.couvre(x, 0.0) && haut <= a.y + 1.0 && a.y <= bas);
        croises.min_by(|a, b| a.y.total_cmp(&b.y)).copied()
    }
}

/// Ce saut est-il possible ? `trou` : ce qu'il franchit ; `monte` : négatif s'il descend. En hauteurs de personnage.
fn a_portee(trou: f64, monte: f64, marge: f64) -> bool {
    monte <= HAUTEUR_ACCROCHE + marge && trou <= PORTEE + marge + (-monte).max(0.0) * 0.4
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
    /// 0 debout, 1 assis.
    assise: Ressort,
    /// 0 arrêté, 1 à pleine allure.
    elan: Ressort,
    /// Vers où il est tourné. En se tournant, il avance moins vite à l'écran.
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
    /// On lui a demandé une bêtise : pendant combien de temps elle essaie encore.
    envie_de_betise: f64,
    /// Elle n'a pas trouvé où la faire.
    bredouille: bool,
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
            envie_de_betise: 0.0,
            bredouille: false,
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
            // En promenade, il tombe sur ce qui est sous lui ; une tête, tout en bas ; sinon, il reste là jusqu'à ce qu'on le pose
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
        let sols = monde.appuis(g.taille).into_iter().filter(Appui::est_un_sol);
        let Some(sol) = sols.min_by(|a, b| loin(a).partial_cmp(&loin(b)).unwrap_or(std::cmp::Ordering::Equal)) else {
            return;
        };
        self.x = x.clamp(sol.gauche, sol.droite);
        self.poser(sol, monde);
        self.etat = Etat::Debout { reste: 1.0 };
    }

    fn lacher(&mut self, monde: &Monde, g: &Gabarit) {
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
            .filter(|a| a.couvre(self.x, 0.0))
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
        self.assise.pas(if matches!(self.etat, Etat::Assis { .. }) { 1.0 } else { 0.0 }, VIVACITE_ASSISE, dt);
        self.ecart.pas(0.0, 1.2, dt);
        match self.etat {
            Etat::Marche { .. } => self.elan.pas(1.0, VIVACITE_MARCHE, dt),
            Etat::Debout { .. } => self.elan.pas(0.0, VIVACITE_MARCHE, dt),
            _ => self.elan = Ressort::default(),
        }
        let cap = if matches!(self.etat, Etat::Marche { .. }) { CAP * f64::from(self.sens) } else { 0.0 };
        self.cap.pas(cap, VIVACITE_CAP, dt);
        if self.mode == Mode::Simple || monde.ecrans.is_empty() || g.taille < 1.0 {
            return None;
        }
        self.prochaine_betise -= dt;
        if self.betise_demandee() {
            self.envie_de_betise -= dt;
            self.bredouille = !self.betise_demandee();
        }
        self.porte_par_l_appui -= dt;
        let mut appuis = monde.appuis(g.taille);
        if self.mode == Mode::Tete {
            appuis.retain(Appui::est_un_sol);
        }
        let autour = Autour { monde, appuis: &appuis, g, moment, dt };
        self.suivre_l_appui(&autour);
        if moment.en_scene && matches!(self.etat, Etat::Marche { .. } | Etat::Regarde { .. } | Etat::Assis { .. }) {
            self.etat = Etat::Debout { reste: 1.0 };
        }
        match self.etat {
            Etat::Libre | Etat::Porte => {}
            Etat::Debout { reste } => self.attendre(reste, &autour),
            Etat::Regarde { reste, puis } => {
                let etat = Etat::Regarde { reste: reste - dt, puis };
                self.etat = if reste > 0.0 { etat } else { Etat::Assis { reste: puis } };
            }
            Etat::Assis { reste } => {
                let attend = moment.sieste || moment.grave || moment.retenu;
                self.etat = Etat::Assis { reste: if attend { reste.max(3.0) } else { reste - dt } };
                if reste <= 0.0 || self.betise_demandee() {
                    self.etat = Etat::Debout { reste: self.hasard(1.0, 2.0) };
                }
            }
            Etat::Marche { vers, puis } => self.marcher(vers, puis, &autour),
            Etat::Saut { cible, .. }
            | Etat::Grimpe { cible }
            | Etat::Suspendu { cible, .. }
            | Etat::Hisse { cible, .. } => match autour.atteindre(cible) {
                Some((point, appui)) => self.rejoindre(cible, point, appui, &autour),
                None => self.etat = Etat::Chute { vitesse: 0.0 },
            },
            Etat::Chute { vitesse } => self.tomber(vitesse, &autour),
            Etat::Vol { vx, vy } => self.voler((vx, vy), &autour),
            Etat::Betise { genre, depart, t } => return self.faire_une_betise(genre, depart, t + dt, moment),
        }
        None
    }

    /// De combien il avance à ce pas, vers la droite si c'est positif : pendant un demi-tour, il finit d'abord son mouvement.
    fn avance(&self, a: &Autour) -> f64 {
        a.g.allure * self.elan.x.max(0.0) * self.cap.x.sin() / CAP.sin() * a.dt
    }

    /// Debout, il finit son dernier pas, puis choisit la suite.
    fn attendre(&mut self, reste: f64, a: &Autour) {
        let moment = a.moment;
        if let Some(ici) = self.appui.and_then(|id| a.appui(id, self.x, 2.0)) {
            self.x = (self.x + self.avance(a)).clamp(ici.gauche, ici.droite);
        }
        let presse = if moment.sieste { 4.0 } else { 1.0 };
        self.etat = Etat::Debout { reste: reste - a.dt * presse };
        if moment.en_scene {
            self.etat = Etat::Debout { reste: reste.max(1.0) };
            return;
        }
        match self.mode {
            Mode::Simple | Mode::Tete => {}
            Mode::Fenetre => self.etat = Etat::Regarde { reste: REGARD, puis: f64::INFINITY }, // l'action est finie : il se rassoit
            Mode::Souris if reste <= 0.0 => {
                if let Some((vers, puis)) = self.vers_la_souris(a, DEPART) {
                    self.etat = Etat::Marche { vers, puis };
                }
            }
            Mode::Aventure | Mode::Chipie if self.betise_demandee() && self.elan.x < 0.1 => self.decider(a),
            Mode::Aventure | Mode::Chipie if reste <= 0.0 && !moment.grave && !moment.retenu => self.decider(a),
            Mode::Souris | Mode::Aventure | Mode::Chipie => {}
        }
    }

    fn marcher(&mut self, vers: f64, puis: Puis, a: &Autour) {
        let (g, suit, avance) = (a.g, self.mode == Mode::Souris, self.avance(a));
        let (vers, puis) = match suit.then(|| self.vers_la_souris(a, ARRET)) {
            Some(None) => (self.x, Puis::Rien),
            Some(Some(voyage)) => voyage,
            None => (vers, puis),
        };
        self.etat = Etat::Marche { vers, puis };
        let reste = vers - self.x;
        if !suit && (a.moment.grave || a.moment.retenu) && !self.betise_demandee() {
            self.etat = Etat::Debout { reste: 1.5 };
            return;
        }
        if reste.abs() > (g.allure * a.dt).max(1.0) {
            self.sens = if reste > 0.0 { 1 } else { -1 };
            self.x = (self.x + avance).clamp(self.x.min(vers) - 0.2 * g.taille, self.x.max(vers));
            return;
        }
        // Arrivé
        match puis {
            Puis::Rien => {
                self.x += avance; // il ralentit en finissant son pas
                self.etat = Etat::Debout { reste: if suit { 0.2 } else { self.hasard(2.0, 8.0) } };
            }
            Puis::Sauter(cible) => {
                self.x = vers;
                self.sauter(cible, a);
            }
            // La fenêtre a pu bouger pendant qu'il marchait
            Puis::Grimper(cible) => {
                self.x = vers;
                let la = a.monde.point(cible).filter(|p| (p.0 - self.x).abs() < 0.1 * g.taille);
                self.etat = match la {
                    Some((_, y)) if y + g.bras() <= self.y => Etat::Grimpe { cible },
                    _ => Etat::Debout { reste: 1.0 },
                };
            }
        }
    }

    /// En l'air ou accroché, il continue vers sa cible, qui est en ce moment en (x, y), sur `appui`.
    fn rejoindre(&mut self, cible: Cible, (x, y): (f64, f64), appui: Appui, a: &Autour) {
        let (dt, suspendu) = (a.dt, y + a.g.bras());
        match self.etat {
            Etat::Saut { de, t, duree, fleche, accroche, .. } => {
                let t = t + dt;
                let (u, y) = ((t / duree).min(1.0), if accroche { suspendu } else { y });
                self.x = de.0 + (x - de.0) * u;
                self.y = de.1 + (y - de.1) * u - 4.0 * fleche * u * (1.0 - u);
                self.etat = Etat::Saut { de, cible, t, duree, fleche, accroche };
                if u >= 1.0 && accroche {
                    self.etat = Etat::Suspendu { cible, reste: self.hasard(0.5, 1.4) };
                } else if u >= 1.0 {
                    self.atterrir(appui, a.monde);
                }
            }
            Etat::Suspendu { reste, .. } => {
                (self.x, self.y) = (x, suspendu);
                let etat = Etat::Suspendu { cible, reste: reste - dt };
                self.etat = if reste > 0.0 { etat } else { Etat::Hisse { cible, t: 0.0 } };
            }
            Etat::Hisse { t, .. } => {
                (self.x, self.y) = (x, y + a.g.bras() * (1.0 - adoucir(t / DUREE_HISSE)));
                self.etat = Etat::Hisse { cible, t: t + dt };
                if t >= DUREE_HISSE {
                    self.atterrir(appui, a.monde);
                }
            }
            _ => {
                (self.x, self.y) = (x, (self.y - ESCALADE * a.g.taille * dt).max(suspendu));
                if self.y <= suspendu {
                    self.etat = Etat::Suspendu { cible, reste: self.hasard(0.3, 1.0) };
                }
            }
        }
    }

    /// Une fenêtre qui bouge emporte ce qui est dessus ; fermée, réduite ou recouverte, elle le laisse tomber.
    fn suivre_l_appui(&mut self, a: &Autour) {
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
        if let Some(origine) = a.monde.origine(id) {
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
        match a.appui(id, self.x, 2.0) {
            Some(ici) => {
                (self.x, self.y) = (self.x.clamp(ici.gauche, ici.droite), ici.y);
                if let Etat::Marche { vers, .. } = &mut self.etat {
                    *vers = vers.clamp(ici.gauche, ici.droite);
                }
            }
            None => {
                self.etat = Etat::Chute { vitesse: 0.0 };
                self.appui = None;
            }
        }
    }

    fn tomber(&mut self, vitesse: f64, a: &Autour) {
        let vitesse = (vitesse + PESANTEUR * a.dt).min(CHUTE_MAX);
        let y = self.y + vitesse * a.g.taille * a.dt;
        // Hors de tout écran, il revient au-dessus du sol le plus proche
        let ecart = |s: &Appui| (s.gauche - self.x).max(self.x - s.droite).max(0.0);
        let sols = a.appuis.iter().filter(|s| s.est_un_sol());
        let Some(sol) = sols.min_by(|a, b| ecart(a).total_cmp(&ecart(b))).copied() else { return };
        self.x = self.x.clamp(sol.gauche, sol.droite);
        match a.dessous(self.x, self.y, y) {
            Some(appui) => self.atterrir(appui, a.monde),
            None if y >= sol.y => self.atterrir(sol, a.monde),
            None => {
                self.y = y;
                self.etat = Etat::Chute { vitesse };
            }
        }
    }

    /// En cloche, en rebondissant sur les bords des écrans ; en redescendant, il se pose comme après une chute.
    fn voler(&mut self, (mut vx, mut vy): (f64, f64), a: &Autour) {
        let Autour { monde, g, dt, .. } = *a;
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
            if vy > 0.0
                && let Some(appui) = a.dessous(self.x, self.y, y)
            {
                return self.atterrir(appui, monde);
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

    fn decider(&mut self, a: &Autour) {
        let Autour { monde, g, moment, .. } = *a;
        let Some(ici) = self.appui.and_then(|id| a.appui(id, self.x, 2.0)) else { return };
        let demandee = self.betise_demandee();
        if demandee && self.tenter_une_betise(monde) {
            return;
        }
        if moment.sieste && !demandee {
            self.etat = Etat::Regarde { reste: REGARD, puis: 10.0 };
            return;
        }
        if self.mode == Mode::Chipie && self.prochaine_betise <= 0.0 && moment.personne && self.tenter_une_betise(monde)
        {
            return;
        }
        let envie = self.hasard(0.0, 1.0);
        // La barre des tâches est son banc préféré
        if !demandee && !std::mem::take(&mut self.repose) && envie < if self.au_sol() { 0.4 } else { 0.22 } {
            self.repose = true;
            self.etat = Etat::Regarde { reste: REGARD, puis: self.hasard(12.0, 45.0) };
        } else if let (true, Some((depart, puis))) = (envie < 0.85 || demandee, self.choisir_un_voyage(ici, a)) {
            self.etat = Etat::Marche { vers: depart, puis };
        } else {
            let (gauche, droite) = ici.marges(g);
            let vers = self.hasard(gauche.max(self.x - 4.0 * g.taille), droite.min(self.x + 4.0 * g.taille));
            self.etat = Etat::Marche { vers, puis: Puis::Rien };
        }
    }

    /// Où aller pour être à côté de la souris ; rien s'il y est déjà. Il quitte sa fenêtre, ou change d'écran, en sautant.
    fn vers_la_souris(&self, a: &Autour, distance: f64) -> Option<(f64, Puis)> {
        let (g, souris) = (a.g, a.moment.souris);
        let ici = a.appui(self.appui?, self.x, 2.0)?;
        let ((gauche, droite), cote) = (ici.marges(g), (souris - self.x).signum());
        if (souris - self.x).abs() <= distance * g.taille {
            return None;
        }
        let vers = souris - cote * ARRET * g.taille;
        let bord = vers.clamp(gauche, droite);
        let sol = a.appuis.iter().find(|s| s.est_un_sol() && s.couvre(souris, 0.0));
        if let (true, Some(sol)) = ((vers - bord).abs() > 0.2 * g.taille, sol.filter(|s| s.id != ici.id)) {
            let (gauche, droite) = sol.marges(g);
            let arrivee = (bord + cote * 0.6 * g.taille).clamp(gauche, droite);
            if a_portee((arrivee - bord).abs() / g.taille, (ici.y - sol.y) / g.taille, 0.0) {
                return Some((bord, Puis::Sauter(Cible { id: sol.id, dx: arrivee - a.monde.origine(sol.id)?.0 })));
            }
        }
        // Au bout de son appui, il attend
        ((bord - self.x).abs() > 0.1 * g.taille).then_some((bord, Puis::Rien))
    }

    /// D'où partir, et comment : un appui à portée de saut, ou une fenêtre à escalader.
    fn choisir_un_voyage(&mut self, ici: Appui, a: &Autour) -> Option<(f64, Puis)> {
        let (g, (gauche, droite)) = (a.g, ici.marges(a.g));
        let mut voyages = vec![];
        for la in a.appuis.iter().filter(|la| !(la.id == ici.id && la.gauche == ici.gauche)) {
            let (debut, fin) = la.marges(g);
            let au_hasard = self.x + self.hasard(-1.5, 1.5) * g.taille;
            let arrivee = au_hasard.clamp(debut, fin);
            let depart = arrivee.clamp(gauche, droite);
            let (trou, monte) = ((arrivee - depart).abs() / g.taille, (ici.y - la.y) / g.taille);
            let Some((x, _)) = a.monde.origine(la.id) else { continue };
            let cible = Cible { id: la.id, dx: arrivee - x };
            if a_portee(trou, monte, 0.0) {
                voyages.push((la.id, depart, Puis::Sauter(cible)));
            } else if trou < 0.05 && la.bas > ici.y - 1.1 * g.taille {
                voyages.push((la.id, depart, Puis::Grimper(cible)));
            }
        }
        // Une bêtise se fait sur une fenêtre
        let fenetre = |v: &(Id, f64, Puis)| matches!(v.0, Id::Fenetre(_));
        if self.betise_demandee() && voyages.iter().any(fenetre) {
            voyages.retain(fenetre);
        }
        // Pas d'aller-retour s'il y a mieux à faire
        if voyages.iter().any(|v| Some(v.0) != self.precedent) {
            voyages.retain(|v| Some(v.0) != self.precedent);
        }
        let n = self.hasard(0.0, voyages.len() as f64) as usize;
        voyages.get(n).map(|v| (v.1, v.2))
    }

    fn sauter(&mut self, cible: Cible, a: &Autour) {
        let g = a.g;
        let portee = |&(x, y): &(f64, f64)| a_portee((x - self.x).abs() / g.taille, (self.y - y) / g.taille, 0.1);
        let la = a.monde.point(cible).filter(portee);
        let Some((x, y)) = la else {
            self.etat = Etat::Debout { reste: 1.0 };
            return;
        };
        let accroche = self.y - y > HAUTEUR_SAUT * g.taille;
        let y = if accroche { y + g.bras() } else { y };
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

    // ------------------------------------------------------------ les bêtises

    /// `false` si son mode ne le laisse pas aller de fenêtre en fenêtre.
    pub fn demander_une_betise(&mut self) -> bool {
        let possible = matches!(self.mode, Mode::Aventure | Mode::Chipie);
        self.envie_de_betise = if possible { PATIENCE } else { 0.0 };
        possible
    }

    fn betise_demandee(&self) -> bool {
        self.envie_de_betise > 0.0
    }

    /// Une seule fois par demande : il n'a pas trouvé de fenêtre.
    pub fn revient_bredouille(&mut self) -> bool {
        std::mem::take(&mut self.bredouille)
    }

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
                if place >= 60.0 {
                    self.sens = if droite >= gauche { 1 } else { -1 };
                    Betise::Surfer(place * f64::from(self.sens))
                } else if self.betise_demandee() {
                    Betise::Secouer
                } else {
                    return false;
                }
            }
        };
        self.etat = Etat::Betise { genre, depart: f.cadre.gauche, t: 0.0 };
        if self.betise_demandee() {
            self.envie_de_betise = PATIENCE; // le temps de la finir
        }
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
            // La personne revient : elle n'ose plus, et ne lui dispute pas la fenêtre. Sauf si c'est elle qui l'a demandé
            _ if !moment.personne && !self.betise_demandee() => (true, None),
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
            self.envie_de_betise = 0.0;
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

#[cfg(test)]
mod tests;
