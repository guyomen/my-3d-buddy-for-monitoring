//! Le bureau tel que le voit un modèle 3D en promenade : les écrans, les fenêtres, et les appuis où se tenir.
//!
//! ecran.rs le remplit avec les vraies fenêtres ; les tests, avec de fausses.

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

impl Gabarit {
    /// Des pieds aux mains, quand il est suspendu.
    pub fn bras(&self) -> f64 {
        self.pieds - self.prise
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Id {
    Fenetre(isize),
    /// Le bas d'un écran, au-dessus de la barre des tâches.
    Sol(usize),
}

/// Un endroit où se tenir : la partie visible du haut d'une fenêtre.
#[derive(Clone, Copy, Debug)]
pub struct Appui {
    pub id: Id,
    pub y: f64,
    pub gauche: f64,
    pub droite: f64,
    pub bas: f64,
}

impl Appui {
    pub fn est_un_sol(&self) -> bool {
        matches!(self.id, Id::Sol(_))
    }

    /// Ce point est au-dessus ou en dessous, à `marge` près.
    pub fn couvre(&self, x: f64, marge: f64) -> bool {
        self.gauche - marge <= x && x <= self.droite + marge
    }

    /// Où il peut se tenir sans avoir un pied dans le vide.
    pub fn marges(&self, g: &Gabarit) -> (f64, f64) {
        let marge = (0.25 * g.taille).min((self.droite - self.gauche) / 2.0);
        (self.gauche + marge, self.droite - marge)
    }
}

impl Monde {
    pub fn appuis(&self, taille: f64) -> Vec<Appui> {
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

    pub fn fenetre(&self, id: isize) -> Option<&Fenetre> {
        self.fenetres.iter().find(|f| f.id == id)
    }

    /// Ce point est sur un écran, hors de la barre des tâches.
    pub fn contient(&self, x: f64, y: f64) -> bool {
        let dans = |c: Cadre| c.gauche <= x && x <= c.droite && c.haut <= y && y <= c.bas;
        self.ecrans.iter().any(|e| dans(e.travail))
    }

    /// Des pieds à la tête et d'un flanc à l'autre, on le voit en entier, quitte à être à cheval sur deux écrans.
    pub fn tient(&self, x: f64, y: f64, taille: f64) -> bool {
        let (flanc, milieu) = (0.25 * taille, y - 0.5 * taille);
        self.contient(x, y)
            && self.contient(x, y - taille)
            && self.contient(x - flanc, milieu)
            && self.contient(x + flanc, milieu)
    }

    /// La place la plus proche où on le voit en entier.
    pub fn ramener(&self, x: f64, y: f64, taille: f64) -> (f64, f64) {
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
    pub fn origine(&self, id: Id) -> Option<(f64, f64)> {
        match id {
            Id::Fenetre(id) => self.fenetre(id).map(|f| (f.cadre.gauche, f.cadre.haut)),
            Id::Sol(n) => self.ecrans.get(n).map(|e| (e.travail.gauche, e.travail.bas)),
        }
    }

    /// Où est cette cible en ce moment, si sa fenêtre est encore là.
    pub fn point(&self, cible: Cible) -> Option<(f64, f64)> {
        self.origine(cible.id).map(|(x, y)| (x + cible.dx, y))
    }
}

/// Un point sur un appui, qui suit sa fenêtre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cible {
    pub id: Id,
    pub dx: f64,
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn cadre(gauche: f64, haut: f64, droite: f64, bas: f64) -> Cadre {
        Cadre { gauche, haut, droite, bas }
    }

    pub fn fenetre(id: isize, c: Cadre) -> Fenetre {
        Fenetre { id, cadre: c, reductible: true }
    }

    /// Un écran de 1920 × 1080, avec une barre des tâches de 48 pixels.
    pub fn bureau(fenetres: Vec<Fenetre>) -> Monde {
        let ecran = Ecran { cadre: cadre(0.0, 0.0, 1920.0, 1080.0), travail: cadre(0.0, 0.0, 1920.0, 1032.0) };
        Monde { fenetres, ecrans: vec![ecran], plein_ecran: false }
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
}
