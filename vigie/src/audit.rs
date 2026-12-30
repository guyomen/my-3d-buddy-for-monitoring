//! L'audit du PC : des règles constatent ce qui mérite d'être vu. Que du calcul, sans rien lire de Windows.
// Rien ne l'appelle encore hors des tests : la tâche 3 (la fenêtre) retire cette ligne.
#![allow(dead_code)]
use crate::capteurs::Mesures;
use crate::config::Seuils;
use crate::memoire;
use crate::moniteur::Instantane;
use serde::Serialize;

const TEMPORAIRE: [f64; 2] = [5.0, 10.0]; // Go : à vérifier, puis à faire
const DEMARRAGE: usize = 8; // programmes au démarrage avant d'en parler
const PILOTE: i64 = 365; // jours
const ALLUME: f64 = 14.0; // jours sans redémarrer
const BULLE: usize = 200; // caractères

pub struct Barrette {
    /// Code SMBIOS : 26 = DDR4, 34 = DDR5.
    pub genre: u8,
    pub reglee: u16,
    pub reference: String,
}

pub struct Ecran {
    pub nom: String,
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
}

/// Ce que Windows dit du PC. `None` ou une liste vide : pas pu lire.
#[derive(Default)]
pub struct Inventaire {
    pub demarrage: Option<Vec<String>>,
    pub econome: Option<bool>,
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
    let mesure = format!("Au plus {} °C{precision} {duree}.", nombre(v));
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
fn memoire_vive(r: &Releves, id: &'static str, nom: &str, c: Conseil) -> Constat {
    let Some(charge) = r.instantane.mesures.get(id).copied().flatten() else {
        return illisible(id, nom, &format!("la {}", nom.to_lowercase()));
    };
    let mut mesure = format!("Utilisée à {} %.", nombre(charge));
    let n = r.instantane.etat.problemes.iter().find(|p| p.mesure == id).map_or(0, |p| p.niveau);
    let Some(g) = gravite(n) else { return correct(id, nom, mesure) };
    if let Some(qui) = memoire::gourmands(&r.instantane.programmes, id) {
        mesure += &format!(" Les plus gourmands : {qui}.");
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
                pourquoi: "Sans place, Windows ralentit et les mises à jour échouent.",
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
        _ => return correct("temporaire", NOM, mesure),
    };
    let mut gros: Vec<_> = t.plus_gros.iter().collect();
    gros.sort_by(|a, b| b.1.total_cmp(&a.1));
    let noms: Vec<_> = gros.iter().take(3).map(|(n, go)| format!("{n} ({} Go)", nombre(*go))).collect();
    if !noms.is_empty() {
        mesure += &format!(" Les plus gros dossiers : {}.", noms.join(", "));
    }
    a_voir(
        "temporaire",
        g,
        mesure,
        Conseil {
            titre: "Les fichiers temporaires prennent de la place",
            pourquoi: "Des programmes les laissent derrière eux, et ils occupent le disque pour rien.",
            action: "Ouvrez le dossier temporaire et supprimez ce qu'il contient. Passez ce que Windows refuse.",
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

fn alimentation(econome: Option<bool>, portable: bool) -> Constat {
    const NOM: &str = "Mode d'alimentation";
    let Some(econome) = econome else { return illisible("alimentation", NOM, "le mode d'alimentation") };
    if !econome {
        return correct("alimentation", NOM, "Le PC n'est pas en mode économie d'énergie.".into());
    }
    let mesure = "Le PC est en mode économie d'énergie.".into();
    if portable {
        // Sur batterie, c'est un choix sensé
        return correct("alimentation", NOM, mesure);
    }
    a_voir(
        "alimentation",
        Gravite::AVerifier,
        mesure,
        Conseil {
            titre: "Le PC est bridé pour économiser l'énergie",
            pourquoi: "Ce mode le ralentit, alors qu'il n'a pas de batterie à ménager.",
            action: "Choisissez le mode « Utilisation normale » ou « Performances ».",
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

fn vitesse_ram(barrettes: &[Barrette]) -> Constat {
    const NOM: &str = "Vitesse de la mémoire vive";
    if let Some((b, promise)) = barrettes.iter().find_map(|b| Some((b, vitesse_perdue(b)?))) {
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

fn ecran(ecrans: &[Ecran]) -> Constat {
    const NOM: &str = "Fluidité de l'écran";
    if ecrans.is_empty() {
        return illisible("ecran", NOM, "les réglages de l'écran");
    }
    // Sous 80 % du maximum, et seulement pour un écran rapide : 60 sur 72 ne se voit pas
    let lent = |e: &&Ecran| e.hz_max >= 100 && u64::from(e.hz) * 5 < u64::from(e.hz_max) * 4;
    let decrire = |e: &Ecran| format!("{} : {} images par seconde sur {} possibles.", e.nom, e.hz, e.hz_max);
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
            risque: "Si l'écran devient noir, attendez : Windows revient tout seul au réglage d'avant.",
            ouvrir: true,
        },
    )
}

fn pilote_gpu(pilote: Option<&Pilote>) -> Constat {
    const NOM: &str = "Pilote de la carte graphique";
    let Some(p) = pilote else { return illisible("pilote_gpu", NOM, "la date du pilote de la carte graphique") };
    let mesure = format!("{} : pilote daté d'il y a {} jours.", p.nom, p.jours);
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
            action: "Téléchargez le dernier sur le site du fabricant de la carte. Évitez les « chercheurs de pilotes ».",
            risque: "L'écran peut clignoter pendant l'installation : ne coupez pas le PC.",
            ouvrir: false,
        },
    )
}

fn redemarrage(jours: f64, attendu: bool) -> Constat {
    const NOM: &str = "Redémarrage";
    let allume = (jours > 0.0).then(|| format!("Allumé depuis {} jours.", nombre(jours)));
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
    if r.instantane.releve.is_none() && r.pires.values().all(Option::is_none) {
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
        vitesse_ram(&i.barrettes),
        ecran(&i.ecrans),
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
        (None, _) if constats.iter().any(|c| c.id == "capteurs") => {
            "Audit fini : je n'ai rien vu, mais je n'ai pas pu lire les capteurs.".into()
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

#[cfg(test)]
mod tests {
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
    fn releves() -> Releves {
        let mut m = Moniteur::new(Config::default(), Box::new(Faux));
        for _ in 0..3 {
            m.noter(extraire(&arbre("58,0 °C", "63,2 %")));
        }
        Releves { instantane: m.vue.instantane(), pires: m.vue.pires(), minutes: 10.0, seuils: Seuils::default() }
    }

    fn pc() -> Inventaire {
        let barrette = || Barrette { genre: 26, reglee: 3200, reference: "CMK16GX4M2B3200C16".into() };
        Inventaire {
            demarrage: Some(
                ["Vigie", "SecurityHealth", "RtkAudUService", "AMDNoiseSuppression"].map(Into::into).into(),
            ),
            econome: Some(false),
            portable: false,
            barrettes: (0..4).map(|_| barrette()).collect(),
            ecrans: vec![Ecran { nom: "Écran 1".into(), hz: 60, hz_max: 72 }],
            pilote: Some(Pilote { nom: "Radeon RX 6600 XT".into(), jours: 20 }),
            allume_jours: 2.0,
            redemarrage_attendu: false,
            temporaire: Some(Temporaire { go: 1.0, incomplet: false, plus_gros: vec![] }),
        }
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
        i.temporaire = Some(Temporaire { go: 20.0, incomplet: false, plus_gros: gros });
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
        assert_eq!(c.mesure, "Au plus 96,0 °C à son point le plus chaud ces 10 dernières minutes.");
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
            i.temporaire = Some(Temporaire { go, incomplet: true, plus_gros: vec![] });
            assert_eq!(juger(&i, &r, "temporaire"), attendu, "{go}");
        }
        assert!(un(&examiner(&i, &r), "temporaire").mesure.starts_with("Au moins 10,0 Go"));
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
            i.ecrans = vec![Ecran { nom: "Écran".into(), hz, hz_max }];
            assert_eq!(juger(&i, &r, "ecran"), attendu, "{hz}/{hz_max}");
        }
    }

    #[test]
    fn economie_d_energie() {
        let (r, mut i) = (releves(), pc());
        i.econome = Some(true);
        assert_eq!(juger(&i, &r, "alimentation"), AVerifier);
        i.portable = true;
        assert_eq!(juger(&i, &r, "alimentation"), Correct);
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
        assert!(resume(&constats).contains("pas pu lire les capteurs"));
    }

    #[test]
    fn un_capteur_manquant() {
        let mut r = releves();
        r.pires.insert("cpu_temperature", None); // sans droits d'administrateur
        assert_eq!(juger(&pc(), &r, "temperature_cpu"), Illisible);
        assert_eq!(juger(&pc(), &r, "temperature_gpu"), Correct);
    }

    /// Tout ce qui peut mal aller, d'un coup.
    fn tout_va_mal() -> Vec<Constat> {
        let mut r = releves();
        for mesure in ["cpu_temperature", "gpu_temperature", "disque_temperature"] {
            r.pires.insert(mesure, Some(120.0));
        }
        r.instantane.etat.problemes = ["ram", "memoire_virtuelle"].map(|mesure| Probleme { mesure, niveau: 1 }).into();
        r.instantane.releve.as_mut().unwrap().disques[0].espace = Some(99.0);
        let i = Inventaire {
            demarrage: Some((0..20).map(|k| format!("p{k}")).collect()),
            econome: Some(true),
            barrettes: vec![Barrette { genre: 26, reglee: 2133, reference: "X-3200".into() }],
            ecrans: vec![Ecran { nom: "Écran".into(), hz: 60, hz_max: 144 }],
            pilote: Some(Pilote { nom: "carte".into(), jours: 900 }),
            allume_jours: 40.0,
            temporaire: Some(Temporaire { go: 30.0, incomplet: false, plus_gros: vec![] }),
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
}
