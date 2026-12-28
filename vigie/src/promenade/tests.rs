use super::*;
use crate::monde::Ecran;
use crate::monde::tests::{bureau, cadre, fenetre};

const G: Gabarit = Gabarit { pieds: 350.0, siege: 260.0, prise: 170.0, taille: 180.0, allure: 90.0 };
const DT: f64 = 1.0 / 60.0;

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
fn la_page_joue_au_meme_rythme() {
    let mouvements = include_str!("../../../pages/js/modele/mouvements.js").replace("\r\n", "\n");
    assert!(mouvements.contains(&format!("const DUREE_HISSE = {DUREE_HISSE};")));
    assert!(mouvements.contains(&format!("  marche: {{\n    f: {VIVACITE_MARCHE}, cap: {CAP},")));
    let corps = include_str!("../../../pages/js/modele/corps.js");
    assert!(corps.contains(&format!("this.assise = new Ressort(0, {VIVACITE_ASSISE}, 1);")));
    assert!(corps.contains(&format!("this.cap = new Ressort(0, {VIVACITE_CAP}, 1);")));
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

#[test]
fn une_betise_demandee_n_attend_pas() {
    // Au pire moment : quelqu'un tape, la souris est sur elle, et le PC a un problème
    let moment = Moment { grave: true, retenu: true, ..Moment::default() };
    let essai = |p: &mut Promeneur, monde: &Monde| -> Vec<Farce> {
        (0..(50.0 / DT) as usize).filter_map(|_| p.pas(DT, monde, &G, moment)).collect()
    };
    let petite = bureau(vec![fenetre(1, cadre(700.0, 700.0, 1100.0, 1000.0))]);
    let large = bureau(vec![fenetre(1, cadre(5.0, 700.0, 1915.0, 1000.0))]); // pas la place de surfer
    for mode in [Mode::Aventure, Mode::Chipie] {
        for (monde, graine) in [&petite, &large].into_iter().flat_map(|m| (1..=20).map(move |g| (m, g))) {
            // Du sol, il lui faut d'abord monter sur la fenêtre
            let mut p = Promeneur::new(graine);
            p.placer(500.0, 1032.0 - G.pieds, &G);
            p.changer_mode(mode);
            assert!(p.demander_une_betise());
            assert!(!essai(&mut p, monde).is_empty() && !p.revient_bredouille(), "graine {graine}");
            assert!(essai(&mut p, monde).is_empty()); // une seule
        }
    }
    // Aucune fenêtre : elle le dit, une fois
    let mut p = promeneur(Mode::Chipie, 500.0, 1032.0);
    assert!(p.demander_une_betise() && essai(&mut p, &bureau(vec![])).is_empty());
    assert!(p.revient_bredouille() && !p.revient_bredouille());
    for mode in [Mode::Simple, Mode::Tete, Mode::Fenetre, Mode::Souris] {
        assert!(!promeneur(mode, 500.0, 1032.0).demander_une_betise());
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
