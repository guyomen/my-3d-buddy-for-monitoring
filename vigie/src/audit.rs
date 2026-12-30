//! L'audit du PC : des règles constatent ce qui mérite d'être vu. Les règles ne sont que du calcul ; la fenêtre, à la fin, leur
//! donne ce que Windows et la surveillance savent.
use crate::annonces::{self, Quand};
use crate::capteurs::Mesures;
use crate::commun::{self, explorer};
use crate::config::Seuils;
use crate::moniteur::{Instantane, Vue};
use crate::{ia, inventaire, memoire};
use serde::Serialize;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};

const TEMPORAIRE: [f64; 2] = [5.0, 10.0]; // Go : à vérifier, puis à faire
const DEMARRAGE: usize = 8; // programmes au démarrage avant d'en parler
const PILOTE: i64 = 365; // jours
const ALLUME: f64 = 14.0; // jours sans redémarrer
const BULLE: usize = 200; // caractères
const CITE: f64 = 0.1; // Go : en dessous, un dossier temporaire ne vaut pas la peine d'être nommé
const ISOLES: f64 = 1.0; // Go de fichiers hors de tout dossier avant de le dire
/// Ils sont dans la liste des programmes, mais on ne les ferme pas.
const DE_WINDOWS: [&str; 2] = ["Windows", "Antivirus de Windows"];

pub struct Barrette {
    /// Code SMBIOS : 26 = DDR4, 34 = DDR5.
    pub genre: u8,
    pub reglee: u16,
    pub reference: String,
}

pub struct Ecran {
    pub nom: String,
    pub largeur: u32,
    pub hauteur: u32,
    pub hz: u32,
    pub hz_max: u32,
}

pub struct Pilote {
    pub nom: String,
    pub jours: i64,
}

pub struct Temporaire {
    pub go: f64,
    /// Une partie n'a pas pu être comptée : `go` est un minimum.
    pub incomplet: bool,
    pub plus_gros: Vec<(String, f64)>,
    /// Les fichiers posés directement dans le dossier temporaire, en Go.
    pub isoles: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Economie {
    Non,
    /// Le mode de gestion « Économies d'énergie ».
    Plan,
    /// Le mode d'alimentation des Paramètres, ou l'économiseur d'énergie.
    Mode,
}

/// Ce que Windows dit du PC. `None` ou une liste vide : pas pu lire.
#[derive(Default)]
pub struct Inventaire {
    pub demarrage: Option<Vec<String>>,
    pub econome: Option<Economie>,
    pub portable: bool,
    pub barrettes: Vec<Barrette>,
    pub ecrans: Vec<Ecran>,
    pub pilote: Option<Pilote>,
    /// 0 : pas pu lire.
    pub allume_jours: f64,
    pub redemarrage_attendu: bool,
    pub temporaire: Option<Temporaire>,
}

/// Ce que la surveillance sait déjà.
pub struct Releves {
    pub instantane: Instantane,
    pub pires: Mesures,
    pub minutes: f64,
    pub seuils: Seuils,
}

/// L'ordre des variantes est l'ordre d'affichage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Gravite {
    AFaire,
    AVerifier,
    Correct,
    Illisible,
}

#[derive(Clone, Debug, Serialize)]
pub struct Constat {
    pub id: &'static str,
    pub gravite: Gravite,
    pub titre: String,
    pub mesure: String,
    pub pourquoi: &'static str,
    pub action: &'static str,
    pub risque: &'static str,
    /// La fenêtre peut proposer d'ouvrir le bon écran de Windows.
    pub ouvrir: bool,
}

impl Constat {
    fn a_voir(&self) -> bool {
        matches!(self.gravite, Gravite::AFaire | Gravite::AVerifier)
    }
}

/// Ce qu'on explique quand il y a quelque chose à voir.
struct Conseil {
    titre: &'static str,
    pourquoi: &'static str,
    action: &'static str,
    risque: &'static str,
    ouvrir: bool,
}

/// Correct : rien à expliquer.
fn correct(id: &'static str, titre: &str, mesure: String) -> Constat {
    Constat {
        id,
        gravite: Gravite::Correct,
        titre: titre.into(),
        mesure,
        pourquoi: "",
        action: "",
        risque: "",
        ouvrir: false,
    }
}

fn illisible(id: &'static str, titre: &str, quoi: &str) -> Constat {
    let mesure = format!("Je n'ai pas pu lire {quoi}.");
    Constat { gravite: Gravite::Illisible, ..correct(id, titre, mesure) }
}

fn a_voir(id: &'static str, gravite: Gravite, mesure: String, c: Conseil) -> Constat {
    let Conseil { titre, pourquoi, action, risque, ouvrir } = c;
    Constat { id, gravite, titre: titre.into(), mesure, pourquoi, action, risque, ouvrir }
}

/// Un chiffre après la virgule.
fn nombre(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

/// Combien de seuils sont atteints : 0, 1 (attention) ou 2 (alerte).
fn niveau(valeur: f64, seuils: &[f64]) -> usize {
    seuils.iter().filter(|s| valeur >= **s).count()
}

fn gravite(niveau: usize) -> Option<Gravite> {
    match niveau {
        0 => None,
        1 => Some(Gravite::AVerifier),
        _ => Some(Gravite::AFaire),
    }
}

const REFAIRE: &str = "Dépoussiérez le PC et vérifiez que ses ventilateurs tournent. Pour juger en jeu, refaites \
                       l'audit juste après une partie.";
const DEBRANCHER: &str = "Éteignez et débranchez le PC avant de l'ouvrir.";

/// La pire température gardée. `sondes` : les mesures d'une même pièce, avec la façon de les nommer.
fn temperature(r: &Releves, id: &'static str, piece: &str, sondes: &[(&str, &str)], c: Conseil) -> Constat {
    let lues = sondes.iter().filter_map(|(mesure, precision)| {
        let v = r.pires.get(mesure).copied().flatten()?;
        Some((niveau(v, r.seuils.de(mesure)), v, *precision))
    });
    // À niveau égal, la première sonde : c'est la température que tout le monde connaît
    let Some((n, v, precision)) = lues.reduce(|a, b| if b.0 > a.0 { b } else { a }) else {
        return illisible(id, &format!("Température {piece}"), &format!("la température {piece}"));
    };
    let minutes = r.minutes.round().max(1.0);
    let duree =
        if minutes < 2.0 { "cette dernière minute".into() } else { format!("ces {minutes} dernières minutes") };
    let mesure = format!("Jusqu'à {} °C{precision} {duree}, sans compter les pointes de quelques secondes.", nombre(v));
    match gravite(n) {
        Some(g) => a_voir(id, g, mesure, c),
        None => correct(id, &format!("Température {piece}"), mesure),
    }
}

fn temperatures(r: &Releves) -> [Constat; 3] {
    let conseil = |titre, pourquoi| Conseil { titre, pourquoi, action: REFAIRE, risque: DEBRANCHER, ouvrir: false };
    [
        temperature(
            r,
            "temperature_cpu",
            "du processeur",
            &[("cpu_temperature", "")],
            conseil("Le processeur chauffe", "Trop chaud, il ralentit pour se protéger et s'use plus vite."),
        ),
        temperature(
            r,
            "temperature_gpu",
            "de la carte graphique",
            &[("gpu_temperature", ""), ("gpu_point_chaud", " à son point le plus chaud")],
            conseil("La carte graphique chauffe", "Trop chaude, elle ralentit et les jeux deviennent saccadés."),
        ),
        temperature(
            r,
            "temperature_disque",
            "du disque",
            &[("disque_temperature", "")],
            conseil("Un disque chauffe", "La chaleur abîme un disque, et vos fichiers sont dessus."),
        ),
    ]
}

/// La surveillance a déjà jugé : elle sait si Windows peut encore agrandir son fichier d'échange.
fn memoire_vive(r: &Releves, id: &'static str, nom: &str, mut c: Conseil) -> Constat {
    let Some(charge) = r.instantane.mesures.get(id).copied().flatten() else {
        return illisible(id, nom, &format!("la {}", nom.to_lowercase()));
    };
    let mut mesure = format!("Utilisée à {} %.", nombre(charge));
    let n = r.instantane.etat.problemes.iter().find(|p| p.mesure == id).map_or(0, |p| p.niveau);
    let Some(g) = gravite(n) else { return correct(id, nom, mesure) };
    let tous = r.instantane.programmes.iter();
    let fermables: Vec<_> = tous.filter(|p| !DE_WINDOWS.contains(&p.nom.as_str())).cloned().collect();
    match memoire::gourmands(&fermables, id) {
        Some(qui) => mesure += &format!(" Les plus gourmands : {qui}."),
        None => {
            c.action = "Fermez les programmes et les onglets dont vous ne vous servez pas.";
            c.risque = "Enregistrez votre travail avant.";
        }
    }
    // Au premier niveau, rien ne se ferme encore
    if id == "memoire_virtuelle" && n == 1 {
        c.pourquoi = "Windows compense avec le disque, qui est bien plus lent.";
    }
    a_voir(id, g, mesure, c)
}

fn memoires(r: &Releves) -> [Constat; 2] {
    let conseil = |titre, pourquoi| Conseil {
        titre,
        pourquoi,
        action: "Fermez le programme qui en prend le plus, si vous ne vous en servez pas.",
        risque: "Enregistrez votre travail avant de le fermer.",
        ouvrir: false,
    };
    [
        memoire_vive(
            r,
            "ram",
            "Mémoire vive",
            conseil("La mémoire vive est presque pleine", "Quand elle manque, tout le PC devient lent."),
        ),
        memoire_vive(
            r,
            "memoire_virtuelle",
            "Mémoire virtuelle",
            conseil("La mémoire virtuelle est presque pleine", "Pleine, des programmes peuvent se fermer tout seuls."),
        ),
    ]
}

/// Le disque le plus rempli. `espace` est la part occupée.
fn disque(r: &Releves) -> Constat {
    const NOM: &str = "Place sur le disque";
    let disques = r.instantane.releve.iter().flat_map(|x| &x.disques);
    let Some((d, occupe)) = disques.filter_map(|d| Some((d, d.espace?))).max_by(|a, b| a.1.total_cmp(&b.1)) else {
        return illisible("disque", NOM, "la place sur le disque");
    };
    let libre = d.libre.map(|go| format!(", {} Go libres", nombre(go))).unwrap_or_default();
    let mesure = format!("{} : {} % occupés{libre}.", d.nom, nombre(occupe));
    match gravite(niveau(occupe, &r.seuils.disque_espace)) {
        None => correct("disque", NOM, mesure),
        Some(g) => a_voir(
            "disque",
            g,
            mesure,
            Conseil {
                titre: "Un disque est presque plein",
                pourquoi: "Sans place, le PC ralentit et les enregistrements échouent.",
                action: "Supprimez ou déplacez ce qui ne vous sert plus. Windows peut aussi faire le ménage.",
                risque: "Vérifiez ce que vous supprimez : on ne le récupère pas toujours.",
                ouvrir: true,
            },
        ),
    }
}

fn temporaire(t: Option<&Temporaire>) -> Constat {
    const NOM: &str = "Fichiers temporaires";
    let Some(t) = t else { return illisible("temporaire", NOM, "le dossier temporaire") };
    let au_moins = if t.incomplet { "Au moins " } else { "" };
    let mut mesure = format!("{au_moins}{} Go de fichiers temporaires.", nombre(t.go));
    let g = match t.go {
        go if go >= TEMPORAIRE[1] => Gravite::AFaire,
        go if go >= TEMPORAIRE[0] => Gravite::AVerifier,
        // Ce qui manque au compte peut dépasser le seuil : on ne peut pas dire que tout va bien
        go if t.incomplet => {
            let mesure = format!("Au moins {} Go, mais je n'ai pas pu tout compter.", nombre(go));
            return Constat { gravite: Gravite::Illisible, ..correct("temporaire", NOM, mesure) };
        }
        _ => return correct("temporaire", NOM, mesure),
    };
    let mut gros: Vec<_> = t.plus_gros.iter().filter(|g| g.1 >= CITE).collect();
    gros.sort_by(|a, b| b.1.total_cmp(&a.1));
    let noms: Vec<_> = gros.iter().take(3).map(|(n, go)| format!("{n} ({} Go)", nombre(*go))).collect();
    if !noms.is_empty() {
        mesure += &format!(" Les plus gros dossiers : {}.", noms.join(", "));
    }
    if t.isoles >= ISOLES {
        mesure += &format!(" Il y a aussi des fichiers isolés ({} Go).", nombre(t.isoles));
    }
    a_voir(
        "temporaire",
        g,
        mesure,
        Conseil {
            titre: "Les fichiers temporaires prennent de la place",
            pourquoi: "Des programmes les laissent derrière eux, et ils occupent le disque pour rien.",
            action: "Ouvrez le dossier temporaire et supprimez ce qu'il contient. Si Windows refuse un fichier, laissez-le.",
            risque: "Fermez d'abord vos programmes : certains s'en servent.",
            ouvrir: true,
        },
    )
}

fn demarrage(programmes: Option<&[String]>) -> Constat {
    const NOM: &str = "Programmes au démarrage";
    let Some(p) = programmes else { return illisible("demarrage", NOM, "les programmes lancés au démarrage") };
    let combien = match p.len() {
        0 => "Aucun programme ne se lance au démarrage.".into(),
        1 => "1 programme se lance au démarrage".into(),
        n => format!("{n} programmes se lancent au démarrage"),
    };
    if p.is_empty() {
        return correct("demarrage", NOM, combien);
    }
    let mesure = format!("{combien} : {}.", p.join(", "));
    if p.len() <= DEMARRAGE {
        return correct("demarrage", NOM, mesure);
    }
    a_voir(
        "demarrage",
        Gravite::AVerifier,
        mesure,
        Conseil {
            titre: "Beaucoup de programmes se lancent au démarrage",
            pourquoi: "Ils rallongent le démarrage et restent ouverts sans que vous les voyiez.",
            action: "Désactivez ceux dont vous n'avez pas besoin dès l'allumage. Ils restent installés.",
            risque: "Gardez l'antivirus et le son.",
            ouvrir: true,
        },
    )
}

fn alimentation(econome: Option<Economie>, portable: bool) -> Constat {
    const NOM: &str = "Mode d'alimentation";
    let Some(econome) = econome else { return illisible("alimentation", NOM, "le mode d'alimentation") };
    // Deux réglages différents de Windows, donc deux endroits à ouvrir
    let (id, action) = match econome {
        Economie::Non => {
            return correct("alimentation", NOM, "Le PC n'est pas en mode économie d'énergie.".into());
        }
        Economie::Plan => ("alimentation", "Choisissez « Utilisation normale » dans les Options d'alimentation."),
        Economie::Mode => ("mode_alimentation", "Choisissez le mode « Équilibré » et coupez l'économiseur d'énergie."),
    };
    let mesure = "Le PC est en mode économie d'énergie.".into();
    if portable {
        // Sur batterie, c'est un choix sensé
        return correct("alimentation", NOM, mesure);
    }
    a_voir(
        id,
        Gravite::AVerifier,
        mesure,
        Conseil {
            titre: "Le PC est bridé pour économiser l'énergie",
            pourquoi: "Ce mode le ralentit, alors qu'il n'a pas de batterie à ménager.",
            action,
            risque: "Aucun.",
            ouvrir: true,
        },
    )
}

/// La vitesse annoncée par la référence, si la barrette tourne à la vitesse de base au lieu de celle-là.
fn vitesse_perdue(b: &Barrette) -> Option<u16> {
    let (bases, promises): (&[u16], &[u16]) = match b.genre {
        26 => (&[2133, 2400], &[2666, 3000, 3200, 3600, 4000]),
        34 => (&[4800], &[5200, 5600, 6000, 6400]),
        _ => return None,
    };
    let promise = promises.iter().copied().find(|v| *v > b.reglee && b.reference.contains(&v.to_string()));
    promise.filter(|_| bases.contains(&b.reglee))
}

fn vitesse_ram(barrettes: &[Barrette], portable: bool) -> Constat {
    const NOM: &str = "Vitesse de la mémoire vive";
    // Un portable n'a pas de profil à activer dans le BIOS
    let perdue = barrettes.iter().find_map(|b| Some((b, vitesse_perdue(b)?))).filter(|_| !portable);
    if let Some((b, promise)) = perdue {
        return a_voir(
            "vitesse_ram",
            Gravite::AVerifier,
            format!("Réglée à {} MHz, alors qu'elle est prévue pour {promise} MHz.", b.reglee),
            Conseil {
                titre: "La mémoire vive ne va pas à sa vitesse",
                pourquoi: "Vous avez payé une mémoire plus rapide que celle dont vous profitez.",
                action: "Activez le profil XMP ou EXPO dans le BIOS, le menu accessible à l'allumage du PC.",
                risque: "Si le PC ne démarre plus, remettez le BIOS d'origine.",
                ouvrir: false,
            },
        );
    }
    match barrettes.iter().map(|b| b.reglee).filter(|v| *v > 0).min() {
        Some(v) => correct("vitesse_ram", NOM, format!("Réglée à {v} MHz.")),
        None => illisible("vitesse_ram", NOM, "la vitesse de la mémoire vive"),
    }
}

fn ecran(ecrans: &[Ecran], portable: bool) -> Constat {
    const NOM: &str = "Fluidité de l'écran";
    if ecrans.is_empty() {
        return illisible("ecran", NOM, "les réglages de l'écran");
    }
    // Sous 80 % du maximum, et seulement pour un écran rapide : 60 sur 72 ne se voit pas
    let lent = |e: &&Ecran| e.hz_max >= 100 && u64::from(e.hz) * 5 < u64::from(e.hz_max) * 4;
    let decrire = |e: &Ecran| {
        let Ecran { nom, largeur, hauteur, hz, hz_max } = e;
        format!("{nom}, {largeur} × {hauteur} : {hz} images par seconde sur {hz_max} possibles.")
    };
    let lents: Vec<_> = ecrans.iter().filter(lent).map(decrire).collect();
    if lents.is_empty() {
        return correct("ecran", NOM, ecrans.iter().map(decrire).collect::<Vec<_>>().join(" "));
    }
    a_voir(
        "ecran",
        Gravite::AVerifier,
        lents.join(" "),
        Conseil {
            titre: "L'écran n'est pas réglé au plus fluide",
            pourquoi: "Il peut afficher une image bien plus fluide que maintenant.",
            action: "Choisissez la fréquence la plus haute dans les réglages d'affichage.",
            risque: if portable {
                "La batterie se vide un peu plus vite."
            } else {
                "Si l'écran devient noir, attendez : Windows revient tout seul au réglage d'avant."
            },
            ouvrir: true,
        },
    )
}

fn pilote_gpu(pilote: Option<&Pilote>) -> Constat {
    const NOM: &str = "Pilote de la carte graphique";
    let Some(p) = pilote else { return illisible("pilote_gpu", NOM, "la date du pilote de la carte graphique") };
    let age = match (p.jours / 365, p.jours * 12 / 365) {
        (0, 0) => "moins d'un mois".into(),
        (0, mois) => format!("{mois} mois"),
        (1, _) => "1 an".into(),
        (ans, _) => format!("{ans} ans"),
    };
    let mesure = format!("{} : pilote daté d'il y a {age}.", p.nom);
    if p.jours <= PILOTE {
        return correct("pilote_gpu", NOM, mesure);
    }
    a_voir(
        "pilote_gpu",
        Gravite::AVerifier,
        mesure,
        Conseil {
            titre: "Le pilote de la carte graphique a plus d'un an",
            pourquoi: "Les versions récentes corrigent des bugs et améliorent les jeux.",
            action: "Regardez sur le site du fabricant de la carte s'il en existe un plus récent. Évitez les \
                     « chercheurs de pilotes ».",
            risque: "L'écran peut clignoter pendant l'installation : ne coupez pas le PC.",
            ouvrir: false,
        },
    )
}

fn redemarrage(jours: f64, attendu: bool) -> Constat {
    const NOM: &str = "Redémarrage";
    let allume = (jours > 0.0).then(|| {
        let duree = match jours.floor() as u64 {
            0 => "moins d'un jour".into(),
            1 => "1 jour".into(),
            n => format!("{n} jours"),
        };
        format!("Pas redémarré depuis {duree}.")
    });
    let mesure = match (attendu, allume) {
        (true, a) => format!("Une mise à jour attend un redémarrage. {}", a.unwrap_or_default()).trim_end().into(),
        (false, Some(a)) if jours < ALLUME => return correct("redemarrage", NOM, a),
        (false, Some(a)) => a,
        (false, None) => return illisible("redemarrage", NOM, "depuis quand le PC est allumé"),
    };
    a_voir(
        "redemarrage",
        Gravite::AVerifier,
        mesure,
        Conseil {
            titre: "Un redémarrage ferait du bien",
            pourquoi: "Il termine les mises à jour et remet de l'ordre dans la mémoire.",
            action: "Choisissez « Redémarrer », pas « Arrêter », qui ne remet pas tout à zéro.",
            risque: "Enregistrez votre travail avant.",
            ouvrir: true,
        },
    )
}

/// Trié par gravité ; à gravité égale, l'ordre des règles.
pub fn examiner(i: &Inventaire, r: &Releves) -> Vec<Constat> {
    let mut constats = vec![];
    // Sans relevé en ce moment, les vieux points ne disent plus rien du PC
    if r.instantane.releve.is_none() {
        constats.push(illisible("capteurs", "Capteurs du PC", "les capteurs (températures, mémoire, disques)"));
    } else {
        constats.extend(temperatures(r));
        constats.extend(memoires(r));
        constats.push(disque(r));
    }
    constats.extend([
        temporaire(i.temporaire.as_ref()),
        demarrage(i.demarrage.as_deref()),
        alimentation(i.econome, i.portable),
        vitesse_ram(&i.barrettes, i.portable),
        ecran(&i.ecrans, i.portable),
        pilote_gpu(i.pilote.as_ref()),
        redemarrage(i.allume_jours, i.redemarrage_attendu),
    ]);
    constats.sort_by_key(|c| c.gravite);
    constats
}

/// Ce que le personnage dit une fois l'audit fini.
pub fn resume(constats: &[Constat]) -> String {
    let mut voir = constats.iter().filter(|c| c.a_voir());
    let texte = match (voir.next(), voir.count()) {
        (None, _) if constats.iter().any(|c| c.gravite == Gravite::Illisible) => {
            "Audit fini : rien à signaler, mais je n'ai pas pu tout lire.".into()
        }
        (None, _) => "Audit fini : rien à signaler !".into(),
        (Some(c), 0) => format!("Audit fini, une chose à voir : {}.", c.titre),
        (Some(c), autres) => format!("Audit fini : {} choses à voir. La première : {}.", autres + 1, c.titre),
    };
    if texte.chars().count() <= BULLE {
        return texte;
    }
    texte.chars().take(BULLE - 1).chain(['…']).collect()
}

// ---------------------------------------------------------------- la fenêtre

const FENETRE: &str = "audit";
static EN_COURS: AtomicBool = AtomicBool::new(false);
static EXPLICATION: AtomicBool = AtomicBool::new(false);
/// Les constats du dernier audit fini : ce que l'IA explique vient d'ici, jamais de la page.
static DERNIER: Mutex<Option<Vec<Constat>>> = Mutex::new(None);

/// Tenu tant qu'un audit ou une explication tourne, et rendu même sur une panne.
struct Tour<'a>(&'a AtomicBool);

impl<'a> Tour<'a> {
    fn prendre(occupe: &'a AtomicBool) -> Option<Self> {
        (!occupe.swap(true, SeqCst)).then(|| Tour(occupe))
    }
}

impl Drop for Tour<'_> {
    fn drop(&mut self) {
        self.0.store(false, SeqCst);
    }
}

pub fn montrer(app: &AppHandle) {
    let app = app.clone();
    // Comme pour les mesures : sous Windows, créer une fenêtre depuis un code synchrone bloque l'application
    tauri::async_runtime::spawn(async move {
        if let Some(f) = app.get_webview_window(FENETRE) {
            let _ = f.unminimize().and_then(|()| f.set_focus());
            // Sinon, on relirait l'audit d'hier sans le savoir. Sans effet si un audit est en cours
            let _ = f.eval("document.getElementById('refaire').click()");
            return;
        }
        let fenetre = WebviewWindowBuilder::new(&app, FENETRE, WebviewUrl::App("audit.html".into()))
            .title("L'audit du PC")
            .inner_size(640.0, 760.0)
            .min_inner_size(380.0, 400.0)
            .center()
            .always_on_top(true) // comme le personnage, sinon il la cacherait
            .build();
        if let Err(e) = fenetre {
            eprintln!("fenêtre de l'audit : {e}");
        }
    });
}

#[tauri::command]
pub async fn faire_audit(vue: State<'_, Vue>) -> Result<Vec<Constat>, String> {
    let Some(tour) = Tour::prendre(&EN_COURS) else {
        return Err("Un audit est déjà en cours. Attendez quelques secondes, puis cliquez sur « Refaire ».".into());
    };
    let vue = vue.inner().clone();
    // La lecture du disque prend des secondes : ni l'interface ni la surveillance n'attendent
    let audit = tauri::async_runtime::spawn_blocking(move || {
        let _tour = tour;
        let inventaire = inventaire::lire();
        // Après la lecture : ce sont les relevés du moment
        let (pires, minutes) = vue.pires();
        let releves = Releves { instantane: vue.instantane(), pires, minutes, seuils: vue.cfg().seuils };
        let constats = examiner(&inventaire, &releves);
        annonces::annoncer(&resume(&constats), Quand::Aussitot);
        *commun::ouvrir(&DERNIER) = Some(constats.clone());
        constats
    });
    audit.await.map_err(|_| "L'audit s'est arrêté en route. Cliquez sur « Refaire ».".into())
}

/// La page le redemande à chaque audit : le réglage a pu changer.
#[tauri::command]
pub fn ia_choisie(vue: State<'_, Vue>) -> bool {
    !vue.cfg().ia.modele.trim().is_empty()
}

#[tauri::command]
pub async fn expliquer_audit(vue: State<'_, Vue>) -> Result<ia::Avis, String> {
    // Éteinte depuis l'audit : inutile de lancer Ollama
    if !ia_choisie(vue.clone()) {
        return Err("Choisissez d'abord un modèle dans les réglages, à « IA ».".into());
    }
    let Some(tour) = Tour::prendre(&EXPLICATION) else {
        return Err("L'IA écrit déjà une explication. Attendez qu'elle ait fini, puis réessayez.".into());
    };
    let vue = vue.inner().clone();
    let explication = tauri::async_runtime::spawn_blocking(move || {
        let _tour = tour;
        let dernier = commun::ouvrir(&DERNIER).clone(); // le verrou est rendu avant d'attendre l'IA
        expliquer(dernier, |constats| {
            let gpu = vue.instantane().releve.and_then(|r| r.gpu);
            ia::expliquer(&vue.cfg().ia.modele, constats, gpu.as_ref())
        })
    });
    explication.await.map_err(|_| "L'explication s'est arrêtée en route. Réessayez.".to_string())?
}

fn expliquer(
    dernier: Option<Vec<Constat>>,
    ia: impl FnOnce(&[Constat]) -> Result<ia::Avis, String>,
) -> Result<ia::Avis, String> {
    ia(&dernier.ok_or("Faites d'abord un audit : cliquez sur « Refaire ».")?)
}

/// La liste fixe de ce que les boutons ouvrent : la page ne donne que le nom d'un constat, jamais une adresse.
fn adresse(id: &str, temporaire: impl FnOnce() -> Option<PathBuf>) -> Option<OsString> {
    let adresse = match id {
        "disque" => "ms-settings:storagesense",
        // Sans la barre oblique de la fin : entre guillemets, l'Explorateur la lirait de travers
        "temporaire" => return Some(temporaire()?.components().collect::<PathBuf>().into()),
        "demarrage" => "ms-settings:startupapps",
        "alimentation" => "shell:::{025A5937-A6BE-4686-A844-36FE4BEC8B6D}",
        "mode_alimentation" => "ms-settings:powersleep",
        "ecran" => "ms-settings:display-advanced",
        "redemarrage" => "ms-settings:windowsupdate",
        _ => return None,
    };
    Some(adresse.into())
}

#[tauri::command]
pub fn ouvrir_audit(id: String) -> Result<(), String> {
    let adresse = adresse(&id, inventaire::dossier_temporaire).ok_or("Je n'ai rien à ouvrir pour ça.")?;
    explorer(adresse);
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::capteurs::{extraire, tests::arbre};
    use crate::config::Config;
    use crate::etat::Probleme;
    use crate::memoire::{Programme, Systeme};
    use crate::moniteur::Moniteur;

    struct Faux;

    impl Systeme for Faux {
        fn programmes(&mut self) -> Vec<Programme> {
            vec![Programme { nom: "jeu".into(), virtuelle: 12.0, ram: 9.0, detail: vec![] }]
        }
        fn fichier_extensible(&self, _: f64, _: f64) -> bool {
            true
        }
    }

    /// Les relevés d'un PC en bonne santé, passés par la vraie boucle de surveillance.
    pub(crate) fn releves() -> Releves {
        let mut m = Moniteur::new(Config::default(), Box::new(Faux));
        for _ in 0..3 {
            m.noter(extraire(&arbre("58,0 °C", "63,2 %")));
        }
        Releves { instantane: m.vue.instantane(), pires: m.vue.pires().0, minutes: 10.0, seuils: Seuils::default() }
    }

    fn pc() -> Inventaire {
        let barrette = || Barrette { genre: 26, reglee: 3200, reference: "CMK16GX4M2B3200C16".into() };
        Inventaire {
            demarrage: Some(
                ["Vigie", "SecurityHealth", "RtkAudUService", "AMDNoiseSuppression"].map(Into::into).into(),
            ),
            econome: Some(Economie::Non),
            portable: false,
            barrettes: (0..4).map(|_| barrette()).collect(),
            ecrans: vec![ecran_a(60, 72)],
            pilote: Some(Pilote { nom: "Radeon RX 6600 XT".into(), jours: 20 }),
            allume_jours: 2.0,
            redemarrage_attendu: false,
            temporaire: Some(temp(1.0, false)),
        }
    }

    fn ecran_a(hz: u32, hz_max: u32) -> Ecran {
        Ecran { nom: "Écran 1".into(), largeur: 1920, hauteur: 1080, hz, hz_max }
    }

    fn temp(go: f64, incomplet: bool) -> Temporaire {
        Temporaire { go, incomplet, plus_gros: vec![], isoles: 0.0 }
    }

    fn un(constats: &[Constat], id: &str) -> Constat {
        constats.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("{id} absent")).clone()
    }

    fn juger(i: &Inventaire, r: &Releves, id: &str) -> Gravite {
        un(&examiner(i, r), id).gravite
    }

    use Gravite::{AFaire, AVerifier, Correct, Illisible};

    #[test]
    fn un_vrai_pc() {
        let mut r = releves();
        r.instantane.releve.as_mut().unwrap().disques[0].espace = Some(82.0);
        let mut i = pc();
        let gros = vec![("claude".into(), 18.0), ("autre".into(), 1.0)];
        i.temporaire = Some(Temporaire { plus_gros: gros, ..temp(20.0, false) });
        let constats = examiner(&i, &r);
        assert_eq!(constats.len(), 13);
        assert_eq!((constats[0].id, constats[0].gravite), ("temporaire", AFaire));
        assert!(constats[1..].iter().all(|c| c.gravite == Correct), "{constats:?}");
        assert!(constats[0].mesure.contains("20,0 Go") && constats[0].mesure.contains("claude (18,0 Go)"));
        assert_eq!(resume(&constats), "Audit fini, une chose à voir : Les fichiers temporaires prennent de la place.");
    }

    #[test]
    fn temperatures_aux_seuils() {
        for (mesure, id, attention, alerte) in [
            ("cpu_temperature", "temperature_cpu", 80.0, 92.0),
            ("gpu_temperature", "temperature_gpu", 80.0, 90.0),
            ("gpu_point_chaud", "temperature_gpu", 95.0, 105.0),
            ("disque_temperature", "temperature_disque", 70.0, 80.0),
        ] {
            let mut r = releves();
            for (v, attendu) in
                [(attention - 0.1, Correct), (attention, AVerifier), (alerte - 0.1, AVerifier), (alerte, AFaire)]
            {
                r.pires.insert(mesure, Some(v));
                assert_eq!(juger(&pc(), &r, id), attendu, "{mesure} {v}");
            }
        }
        let mut r = releves();
        r.pires.insert("gpu_point_chaud", Some(96.0));
        let c = un(&examiner(&pc(), &r), "temperature_gpu");
        assert_eq!(
            c.mesure,
            "Jusqu'à 96,0 °C à son point le plus chaud ces 10 dernières minutes, sans compter les pointes de quelques \
             secondes."
        );
    }

    #[test]
    fn la_pire_des_deux_sondes_de_la_carte() {
        let mut r = releves();
        r.pires.insert("gpu_temperature", Some(81.0));
        r.pires.insert("gpu_point_chaud", Some(105.0));
        let c = un(&examiner(&pc(), &r), "temperature_gpu");
        assert_eq!(c.gravite, AFaire);
        assert!(c.mesure.starts_with("Jusqu'à 105,0 °C à son point le plus chaud"), "{}", c.mesure);
        // Le pire niveau, pas le plus grand nombre : 90 °C est normal pour un point chaud, 81 °C ne l'est pas pour la carte
        r.pires.insert("gpu_point_chaud", Some(90.0));
        let c = un(&examiner(&pc(), &r), "temperature_gpu");
        assert_eq!(c.gravite, AVerifier);
        assert!(c.mesure.starts_with("Jusqu'à 81,0 °C ces"), "{}", c.mesure);
    }

    #[test]
    fn seuils_personnels() {
        for (mesure, id) in [
            ("cpu_temperature", "temperature_cpu"),
            ("gpu_temperature", "temperature_gpu"),
            ("gpu_point_chaud", "temperature_gpu"),
            ("disque_temperature", "temperature_disque"),
            ("disque_espace", "disque"),
        ] {
            for (seuils, valeurs) in [
                (vec![], [(99.0, Correct), (200.0, Correct)]),
                (vec![40.0], [(39.9, Correct), (99.0, AVerifier)]),
                (vec![30.0, 50.0], [(49.9, AVerifier), (50.0, AFaire)]),
            ] {
                let mut r = releves();
                let s = &mut r.seuils;
                *match mesure {
                    "cpu_temperature" => &mut s.cpu_temperature,
                    "gpu_temperature" => &mut s.gpu_temperature,
                    "gpu_point_chaud" => &mut s.gpu_point_chaud,
                    "disque_temperature" => &mut s.disque_temperature,
                    _ => &mut s.disque_espace,
                } = seuils.clone();
                for (v, attendu) in valeurs {
                    r.pires = Mesures::from([(mesure, Some(v))]);
                    r.instantane.releve.as_mut().unwrap().disques[0].espace = Some(v);
                    assert_eq!(juger(&pc(), &r, id), attendu, "{mesure} {seuils:?} {v}");
                }
            }
        }
    }

    #[test]
    fn des_capteurs_perdus_font_oublier_les_vieux_points() {
        let mut r = releves();
        r.instantane.releve = None;
        assert!(r.pires.values().any(Option::is_some));
        let constats = examiner(&pc(), &r);
        assert_eq!(constats.len(), 8);
        assert_eq!(un(&constats, "capteurs").gravite, Illisible);
        assert_eq!(resume(&constats), "Audit fini : rien à signaler, mais je n'ai pas pu tout lire.");
    }

    #[test]
    fn un_seul_illisible_le_resume_le_dit() {
        let mut i = pc();
        i.pilote = None;
        assert_eq!(resume(&examiner(&i, &releves())), "Audit fini : rien à signaler, mais je n'ai pas pu tout lire.");
    }

    #[test]
    fn memoire_selon_la_surveillance() {
        for (id, niveau, attendu) in [("ram", 1, AVerifier), ("ram", 2, AFaire), ("memoire_virtuelle", 1, AVerifier)] {
            let mut r = releves();
            assert_eq!(juger(&pc(), &r, id), Correct);
            r.instantane.etat.problemes = vec![Probleme { mesure: id, niveau }];
            let c = un(&examiner(&pc(), &r), id);
            assert_eq!(c.gravite, attendu);
            assert!(c.mesure.contains("jeu ("), "{}", c.mesure);
            assert!(c.action.starts_with("Fermez le programme"));
        }
    }

    #[test]
    fn on_ne_propose_pas_de_fermer_windows() {
        let mut r = releves();
        r.instantane.etat.problemes = vec![Probleme { mesure: "ram", niveau: 2 }];
        let de = |nom: &str, ram| Programme { nom: nom.into(), virtuelle: ram, ram, detail: vec![] };
        r.instantane.programmes = vec![de("Windows", 9.0), de("Antivirus de Windows", 8.0), de("jeu", 3.0)];
        let c = un(&examiner(&pc(), &r), "ram");
        assert!(c.mesure.ends_with("Les plus gourmands : jeu (3,0 Go)."), "{}", c.mesure);
        r.instantane.programmes.pop();
        let c = un(&examiner(&pc(), &r), "ram");
        assert!(!c.mesure.contains("gourmands"), "{}", c.mesure);
        assert_eq!(c.action, "Fermez les programmes et les onglets dont vous ne vous servez pas.");
    }

    #[test]
    fn memoire_virtuelle_compensee_par_le_disque() {
        let mut r = releves();
        for (niveau, attendu) in [(1, "compense avec le disque"), (2, "peuvent se fermer")] {
            r.instantane.etat.problemes = vec![Probleme { mesure: "memoire_virtuelle", niveau }];
            let c = un(&examiner(&pc(), &r), "memoire_virtuelle");
            assert!(c.pourquoi.contains(attendu), "{niveau} {}", c.pourquoi);
        }
    }

    #[test]
    fn disque_le_plus_rempli() {
        let mut r = releves();
        let disques = &mut r.instantane.releve.as_mut().unwrap().disques;
        disques.push(disques[0].clone());
        for (v, attendu) in [(89.9, Correct), (90.0, AVerifier), (95.9, AVerifier), (96.0, AFaire)] {
            let disques = &mut r.instantane.releve.as_mut().unwrap().disques;
            (disques[1].espace, disques[1].libre) = (Some(v), Some(12.34));
            assert_eq!(juger(&pc(), &r, "disque"), attendu, "{v}");
        }
        assert!(un(&examiner(&pc(), &r), "disque").mesure.contains("96,0 % occupés, 12,3 Go libres"));
    }

    #[test]
    fn inventaire_aux_seuils() {
        let r = releves();
        let mut i = pc();
        for (go, attendu) in [(4.9, Correct), (5.0, AVerifier), (9.9, AVerifier), (10.0, AFaire)] {
            i.temporaire = Some(temp(go, false));
            assert_eq!(juger(&i, &r, "temporaire"), attendu, "{go}");
        }
        for (go, attendu) in [(4.9, Illisible), (5.0, AVerifier), (10.0, AFaire)] {
            i.temporaire = Some(temp(go, true));
            let c = un(&examiner(&i, &r), "temporaire");
            assert_eq!(c.gravite, attendu, "{go}");
            assert!(c.mesure.starts_with("Au moins "), "{}", c.mesure);
        }
        i.temporaire = Some(temp(4.9, true));
        assert_eq!(un(&examiner(&i, &r), "temporaire").mesure, "Au moins 4,9 Go, mais je n'ai pas pu tout compter.");
        for (n, attendu) in [(0, Correct), (8, Correct), (9, AVerifier)] {
            i.demarrage = Some((0..n).map(|k| format!("p{k}")).collect());
            assert_eq!(juger(&i, &r, "demarrage"), attendu, "{n}");
        }
        for (jours, attendu) in [(365, Correct), (366, AVerifier)] {
            i.pilote = Some(Pilote { nom: "carte".into(), jours });
            assert_eq!(juger(&i, &r, "pilote_gpu"), attendu, "{jours}");
        }
        for (jours, attente, attendu) in [(13.9, false, Correct), (14.0, false, AVerifier), (0.1, true, AVerifier)] {
            (i.allume_jours, i.redemarrage_attendu) = (jours, attente);
            assert_eq!(juger(&i, &r, "redemarrage"), attendu, "{jours} {attente}");
        }
        for (hz, hz_max, attendu) in
            [(60, 72, Correct), (60, 99, Correct), (79, 100, AVerifier), (80, 100, Correct), (60, 144, AVerifier)]
        {
            i.ecrans = vec![ecran_a(hz, hz_max)];
            assert_eq!(juger(&i, &r, "ecran"), attendu, "{hz}/{hz_max}");
        }
    }

    #[test]
    fn ce_qui_est_cite_des_fichiers_temporaires() {
        let (r, mut i) = (releves(), pc());
        let gros = vec![("gros".into(), 9.0), ("petit".into(), 0.1), ("miette".into(), 0.09)];
        for (isoles, cites) in [(0.9, false), (1.0, true)] {
            i.temporaire = Some(Temporaire { plus_gros: gros.clone(), isoles, ..temp(11.0, false) });
            let mesure = un(&examiner(&i, &r), "temporaire").mesure;
            assert!(mesure.contains("petit (0,1 Go)") && !mesure.contains("miette"), "{mesure}");
            assert_eq!(mesure.contains("fichiers isolés (1,0 Go)"), cites, "{mesure}");
        }
    }

    #[test]
    fn economie_d_energie() {
        let (r, mut i) = (releves(), pc());
        for (economie, id, action) in [
            (Economie::Plan, "alimentation", "Utilisation normale"),
            (Economie::Mode, "mode_alimentation", "Équilibré"),
        ] {
            (i.econome, i.portable) = (Some(economie), false);
            let constats = examiner(&i, &r);
            let c = un(&constats, id);
            assert_eq!(c.gravite, AVerifier);
            assert!(c.action.contains(action), "{}", c.action);
            assert_eq!(constats.iter().filter(|c| c.id.ends_with("alimentation")).count(), 1);
            i.portable = true;
            assert_eq!(juger(&i, &r, "alimentation"), Correct);
        }
    }

    #[test]
    fn des_textes_clairs() {
        let (r, mut i) = (releves(), pc());
        for (jours, attendu) in [(0.2, "moins d'un jour"), (1.9, "1 jour"), (13.9, "13 jours")] {
            i.allume_jours = jours;
            assert_eq!(un(&examiner(&i, &r), "redemarrage").mesure, format!("Pas redémarré depuis {attendu}."));
        }
        for (jours, attendu) in
            [(20, "moins d'un mois"), (31, "1 mois"), (364, "11 mois"), (365, "1 an"), (900, "2 ans")]
        {
            i.pilote = Some(Pilote { nom: "carte".into(), jours });
            let mesure = un(&examiner(&i, &r), "pilote_gpu").mesure;
            assert_eq!(mesure, format!("carte : pilote daté d'il y a {attendu}."));
        }
        assert!(un(&examiner(&i, &r), "pilote_gpu").action.contains("s'il en existe un plus récent"));
        i.ecrans = vec![ecran_a(60, 144)];
        let c = un(&examiner(&i, &r), "ecran");
        assert!(c.mesure.starts_with("Écran 1, 1920 × 1080 : 60 images"), "{}", c.mesure);
        assert!(c.risque.contains("devient noir"));
        i.portable = true;
        assert_eq!(un(&examiner(&i, &r), "ecran").risque, "La batterie se vide un peu plus vite.");
    }

    #[test]
    fn vitesse_de_la_memoire() {
        let r = releves();
        let mut i = pc();
        for (genre, reglee, reference, attendu) in [
            (26, 2133, "CMK16GX4M2B3200C16", AVerifier),
            (26, 2400, "X-2666", AVerifier),
            (26, 2666, "CMK16GX4M2B3200C16", Correct), // réglée exprès autrement
            (26, 2133, "KVR21N15", Correct),           // rien de plus rapide promis
            (34, 4800, "F5-6000J3038", AVerifier),
            (34, 5200, "F5-6000J3038", Correct),
            (24, 2133, "X-3200", Correct), // ni DDR4 ni DDR5
            (26, 0, "X-3200", Illisible),
        ] {
            i.barrettes = vec![Barrette { genre, reglee, reference: reference.into() }];
            assert_eq!(juger(&i, &r, "vitesse_ram"), attendu, "{genre} {reglee} {reference}");
        }
        i.barrettes = vec![Barrette { genre: 26, reglee: 2133, reference: "X-3200".into() }];
        i.portable = true;
        assert_eq!(juger(&i, &r, "vitesse_ram"), Correct);
    }

    #[test]
    fn pc_vide_tout_illisible() {
        let mut r = releves();
        (r.instantane.releve, r.pires) = (None, Mesures::new());
        r.instantane.mesures.clear();
        let constats = examiner(&Inventaire::default(), &r);
        assert_eq!(constats.len(), 8);
        assert_eq!(constats[0].id, "capteurs");
        assert!(constats.iter().all(|c| c.gravite == Illisible && c.mesure.starts_with("Je n'ai pas pu lire")));
        assert_eq!(resume(&constats), "Audit fini : rien à signaler, mais je n'ai pas pu tout lire.");
    }

    #[test]
    fn un_capteur_manquant() {
        let mut r = releves();
        r.pires.insert("cpu_temperature", None); // sans droits d'administrateur
        assert_eq!(juger(&pc(), &r, "temperature_cpu"), Illisible);
        assert_eq!(juger(&pc(), &r, "temperature_gpu"), Correct);
    }

    /// Tout ce qui peut mal aller, d'un coup.
    pub(crate) fn tout_va_mal() -> Vec<Constat> {
        let mut r = releves();
        for mesure in ["cpu_temperature", "gpu_temperature", "disque_temperature"] {
            r.pires.insert(mesure, Some(120.0));
        }
        r.instantane.etat.problemes = ["ram", "memoire_virtuelle"].map(|mesure| Probleme { mesure, niveau: 1 }).into();
        r.instantane.releve.as_mut().unwrap().disques[0].espace = Some(99.0);
        let i = Inventaire {
            demarrage: Some((0..20).map(|k| format!("p{k}")).collect()),
            econome: Some(Economie::Plan),
            barrettes: vec![Barrette { genre: 26, reglee: 2133, reference: "X-3200".into() }],
            ecrans: vec![ecran_a(60, 144)],
            pilote: Some(Pilote { nom: "carte".into(), jours: 900 }),
            allume_jours: 40.0,
            temporaire: Some(temp(30.0, false)),
            ..Default::default()
        };
        examiner(&i, &r)
    }

    #[test]
    fn chaque_constat_a_voir_est_explique_et_le_tri_est_stable() {
        let constats = tout_va_mal();
        assert!(constats.iter().all(|c| c.a_voir()), "{constats:?}");
        assert!(constats.iter().all(|c| !c.pourquoi.is_empty() && !c.action.is_empty() && !c.risque.is_empty()));
        assert!(constats.is_sorted_by_key(|c| c.gravite));
        let a_faire: Vec<_> = constats.iter().filter(|c| c.gravite == AFaire).map(|c| c.id).collect();
        assert_eq!(a_faire, ["temperature_cpu", "temperature_gpu", "temperature_disque", "disque", "temporaire"]);
        let correct = examiner(&pc(), &releves());
        assert!(correct.iter().all(|c| c.pourquoi.is_empty() && c.action.is_empty() && c.risque.is_empty()));
    }

    #[test]
    fn resume_jamais_trop_long() {
        assert_eq!(resume(&[]), "Audit fini : rien à signaler !");
        let mut constats = tout_va_mal();
        assert_eq!(resume(&constats), "Audit fini : 13 choses à voir. La première : Le processeur chauffe.");
        for c in &constats {
            assert!(resume(std::slice::from_ref(c)).chars().count() <= BULLE);
        }
        constats[0].titre = "é".repeat(500);
        assert_eq!(resume(&constats).chars().count(), BULLE);
    }

    #[test]
    fn la_gravite_s_ecrit_comme_la_page_l_attend() {
        let json = serde_json::to_value([AFaire, AVerifier, Correct, Illisible]).unwrap();
        assert_eq!(json, serde_json::json!(["a_faire", "a_verifier", "correct", "illisible"]));
    }

    #[test]
    fn les_adresses_des_boutons() {
        let temp = || Some(PathBuf::from("C:\\Users\\Jean Dupont\\AppData\\Local\\Temp\\"));
        for (id, attendue) in [
            ("disque", "ms-settings:storagesense"),
            ("temporaire", "C:\\Users\\Jean Dupont\\AppData\\Local\\Temp"),
            ("demarrage", "ms-settings:startupapps"),
            ("alimentation", "shell:::{025A5937-A6BE-4686-A844-36FE4BEC8B6D}"),
            ("mode_alimentation", "ms-settings:powersleep"),
            ("ecran", "ms-settings:display-advanced"),
            ("redemarrage", "ms-settings:windowsupdate"),
        ] {
            assert_eq!(adresse(id, temp), Some(attendue.into()), "{id}");
        }
        for id in ["", "ram", "vitesse_ram", "pilote_gpu", "ms-settings:display", "C:\\Windows"] {
            assert_eq!(adresse(id, temp), None, "{id}");
        }
        assert_eq!(adresse("temporaire", || None), None);
        // Aucun bouton « Ouvrir » qui n'ouvrirait rien
        let boutons: Vec<_> = tout_va_mal().iter().filter(|c| c.ouvrir).map(|c| c.id).collect();
        assert!(!boutons.is_empty());
        for id in boutons {
            assert!(adresse(id, temp).is_some(), "{id}");
        }
    }

    #[test]
    fn un_seul_audit_a_la_fois_meme_apres_un_plantage() {
        let occupe = AtomicBool::new(false);
        let premier = Tour::prendre(&occupe);
        assert!(premier.is_some() && Tour::prendre(&occupe).is_none());
        // Le refus n'a pas rendu le tour du premier
        assert!(Tour::prendre(&occupe).is_none());
        drop(premier);
        let plantage = std::panic::catch_unwind(|| {
            let _tour = Tour::prendre(&occupe);
            panic!("l'audit plante");
        });
        assert!(plantage.is_err() && Tour::prendre(&occupe).is_some());
    }

    #[test]
    fn sans_audit_l_ia_n_est_pas_appelee() {
        let erreur = expliquer(None, |_| panic!("aucun appel attendu")).unwrap_err();
        assert!(erreur.contains("d'abord un audit"), "{erreur}");
        let recus = expliquer(Some(tout_va_mal()), |constats| {
            assert_eq!(constats.len(), tout_va_mal().len());
            Ok(ia::Avis::default())
        });
        assert_eq!(recus, Ok(ia::Avis::default()));
    }
}
