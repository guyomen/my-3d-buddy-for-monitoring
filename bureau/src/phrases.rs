//! Ce que dit le personnage. Des phrases écrites d'avance : aucune IA, donc rien à charger sur la carte graphique.
use crate::{capteurs::Mesures, etat::Etat};
use std::time::{SystemTime, UNIX_EPOCH};

fn possibles(sujet: &str) -> &'static [&'static str] {
    match sujet {
        "tranquille" => &[
            "Tout va bien ! Le processeur est à {cpu_temperature}. ♪",
            "La la la… tout est calme ici ♪",
            "Rien à signaler, je garde un œil sur tout !",
            "Carte graphique à {gpu_temperature}, processeur à {cpu_temperature} : parfait !",
        ],
        "repos" => &[
            "Zzz… il ne se passe rien… zzz…",
            "Petite sieste. Je me réveille si ça chauffe !",
            "Zzz… {cpu_temperature}… il fait bon… zzz…",
        ],
        "occupe:cpu" => &[
            "Au travail ! Le processeur est à {cpu_charge} ♪",
            "Ça calcule, ça calcule ! {cpu_charge} de charge, {cpu_temperature}.",
        ],
        "occupe:gpu" => &[
            "La carte graphique donne tout : {gpu_charge} ! ♪",
            "Tu joues, ou c'est une IA ? Carte graphique à {gpu_charge}, {gpu_temperature}.",
        ],
        "occupe:cpu+gpu" => &[
            "Tout le monde travaille ! Processeur {cpu_charge}, carte graphique {gpu_charge} ♪",
            "À fond, à fond ! Je surveille les températures.",
        ],
        "deconnecte" => &["Je ne vois plus les capteurs… Clic droit sur moi pour relancer LibreHardwareMonitor."],
        "cpu_temperature:1" => &["Ouh, il fait chaud… Le processeur est à {cpu_temperature}."],
        "cpu_temperature:2" => {
            &["Ça brûle ! Processeur à {cpu_temperature} ! Ferme ce qui tourne à fond et vérifie les ventilateurs."]
        }
        "gpu_temperature:1" => &["La carte graphique chauffe : {gpu_temperature}. Un peu d'air ?"],
        "gpu_temperature:2" => &["Trop chaud ! Carte graphique à {gpu_temperature} ! Mets le jeu en pause."],
        "gpu_point_chaud:1" => &["Le point le plus chaud de la carte graphique est à {gpu_point_chaud}."],
        "gpu_point_chaud:2" => {
            &["Point chaud de la carte graphique à {gpu_point_chaud} ! Il faut la laisser refroidir."]
        }
        "disque_temperature:1" => &["Le disque a chaud : {disque_temperature}."],
        "disque_temperature:2" => &["Le disque surchauffe : {disque_temperature} ! Arrête les grosses copies."],
        "ram:1" => &["Ma tête est pleine… La mémoire est occupée à {ram}."],
        "ram:2" => &["Plus de place ! Mémoire à {ram} ! Ferme un programme."],
        "memoire_virtuelle:1" => &["La mémoire virtuelle est bien remplie : {memoire_virtuelle}."],
        "memoire_virtuelle:2" => {
            &["Mémoire virtuelle à {memoire_virtuelle} ! Enregistre ton travail, un programme pourrait se fermer."]
        }
        "gpu_memoire:1" => &["La mémoire de la carte graphique est pleine : {gpu_memoire}. Ça peut ramer."],
        "gpu_memoire:2" => &["La mémoire de la carte graphique déborde : {gpu_memoire} !"],
        "disque_espace:1" => &["Le disque est presque plein : {disque_espace}. Un peu de ménage ?"],
        "disque_espace:2" => &["Il n'y a plus de place sur le disque : {disque_espace} occupés !"],
        _ => &["…"],
    }
}

/// Ce dont il faut parler : tant qu'il ne change pas, on garde la même phrase un moment.
pub fn sujet(e: &Etat) -> String {
    match (e.problemes.first(), e.etat) {
        (Some(p), _) => format!("{}:{}", p.mesure, p.niveau),
        (None, "occupe") => format!("occupe:{}", e.occupes.join("+")),
        (None, etat) => etat.into(),
    }
}

/// Remplie à chaque relevé : la bulle donne toujours le même chiffre que les jauges.
/// `None` si la phrase parle d'un capteur absent.
pub fn dire(modele: &str, mesures: &Mesures) -> Option<String> {
    let mut texte = modele.to_string();
    for (nom, valeur) in mesures {
        if let Some(v) = valeur {
            let unite = if nom.ends_with("temperature") || nom.ends_with("point_chaud") { "°C" } else { "%" };
            texte = texte.replace(&format!("{{{nom}}}"), &format!("{v:.0} {unite}"));
        }
    }
    (!texte.contains('{')).then_some(texte)
}

/// Une phrase à trous qui n'utilise que des mesures disponibles, différente de la précédente si possible.
pub fn choisir(sujet: &str, mesures: &Mesures, precedente: &str) -> &'static str {
    let dicibles: Vec<_> = possibles(sujet).iter().copied().filter(|m| dire(m, mesures).is_some()).collect();
    let nouvelles: Vec<_> = dicibles.iter().copied().filter(|m| *m != precedente).collect();
    let choix = if nouvelles.is_empty() { &dicibles } else { &nouvelles };
    let hasard = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.subsec_micros() as usize);
    choix.get(hasard % choix.len().max(1)).copied().unwrap_or("…")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::SURVEILLEES;

    #[test]
    fn chaque_sujet_a_des_phrases_qui_se_disent() {
        let mut toutes: Mesures = SURVEILLEES.iter().map(|m| (*m, Some(50.0))).collect();
        toutes.extend([("cpu_charge", Some(50.0)), ("gpu_charge", Some(50.0))]);
        let mut sujets: Vec<String> =
            ["tranquille", "repos", "occupe:cpu", "occupe:gpu", "occupe:cpu+gpu", "deconnecte"]
                .map(String::from)
                .into();
        sujets.extend(SURVEILLEES.iter().flat_map(|m| [format!("{m}:1"), format!("{m}:2")]));
        for s in sujets {
            assert_ne!(possibles(&s), ["…"], "{s}");
            for modele in possibles(&s) {
                assert!(dire(modele, &toutes).is_some(), "{modele}");
            }
        }
    }

    #[test]
    fn pas_de_phrase_sur_un_capteur_absent() {
        let vides = Mesures::from([("cpu_temperature", None)]);
        assert_eq!(dire("Il fait {cpu_temperature}", &vides), None);
        assert!(dire(choisir("tranquille", &vides, ""), &vides).is_some());
    }

    #[test]
    fn chiffres_et_unites() {
        let m = Mesures::from([("cpu_temperature", Some(81.6)), ("ram", Some(90.2))]);
        assert_eq!(dire("{cpu_temperature}, {ram}", &m).unwrap(), "82 °C, 90 %");
    }
}
