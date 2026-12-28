//! Prévenir qu'une nouvelle version est sortie. Rien ne s'installe tout seul.
use crate::annonces::{Quand, annoncer};
use crate::moniteur::Vue;
use serde_json::Value;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use tauri::menu::MenuItem;
use tauri::{AppHandle, Wry};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// Sa ligne dans le menu.
pub const LIGNE: &str = "maj";

const DERNIERE: &str = "https://api.github.com/repos/guyomen/my-3d-buddy-for-monitoring/releases/latest";
/// La seule page qu'on ouvre : jamais une adresse reçue.
const PAGE: &str = "https://github.com/guyomen/my-3d-buddy-for-monitoring/releases/latest";
const TOUR: Duration = Duration::from_secs(60);
const UN_JOUR: Duration = Duration::from_secs(24 * 3600);
const UNE_HEURE: Duration = Duration::from_secs(3600);
const REPONSE_MAX: u64 = 1 << 20;

type Version = [u64; 3];

struct Suivi {
    /// La version plus récente que la nôtre, une fois trouvée.
    nouvelle: Option<Version>,
    en_cours: bool,
    /// Un clic attend la réponse de la recherche en cours.
    demandee: bool,
}

static SUIVI: Mutex<Suivi> = Mutex::new(Suivi { nouvelle: None, en_cours: false, demandee: false });
static MENU: OnceLock<MenuItem<Wry>> = OnceLock::new();

fn ouvrir() -> MutexGuard<'static, Suivi> {
    SUIVI.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn demarrer(vue: Vue, ligne: MenuItem<Wry>) {
    let _ = MENU.set(ligne);
    std::thread::spawn(move || {
        // Instant avance aussi pendant la veille sous Windows : au réveil, un jour passé compte bien.
        let mut essai: Option<(Instant, bool)> = None;
        loop {
            std::thread::sleep(TOUR);
            let depuis = essai.map(|(quand, reussi)| (quand.elapsed(), reussi));
            if !faut_chercher(vue.cfg().annonces.nouvelle_version, depuis) {
                continue;
            }
            // Un clic a pu lancer une recherche : on repassera au tour suivant.
            if !std::mem::replace(&mut ouvrir().en_cours, true) {
                essai = Some((Instant::now(), chercher()));
            }
        }
    });
}

/// Un clic sur sa ligne.
pub fn choisir(_app: &AppHandle) {
    let mut suivi = ouvrir();
    if suivi.nouvelle.is_some() {
        let _ = std::process::Command::new("explorer.exe").arg(PAGE).spawn();
        return;
    }
    suivi.demandee = true;
    if !std::mem::replace(&mut suivi.en_cours, true) {
        std::thread::spawn(chercher);
    }
}

/// `essai` : le temps écoulé depuis le dernier, et s'il a réussi.
fn faut_chercher(active: bool, essai: Option<(Duration, bool)>) -> bool {
    active && essai.is_none_or(|(depuis, reussi)| depuis >= if reussi { UN_JOUR } else { UNE_HEURE })
}

/// À appeler après avoir mis `en_cours`. Rend vrai si GitHub a répondu.
fn chercher() -> bool {
    let actuelle = version(env!("CARGO_PKG_VERSION")).unwrap_or_default();
    let trouvee = telecharger().and_then(|json| lire_tag(&json)).map(|tag| plus_recente(&tag, actuelle));
    let mut suivi = ouvrir();
    suivi.en_cours = false;
    let demandee = std::mem::take(&mut suivi.demandee);
    let annonce = repondre(trouvee, suivi.nouvelle, demandee);
    let inedite = trouvee.flatten().filter(|v| suivi.nouvelle != Some(*v));
    suivi.nouvelle = inedite.or(suivi.nouvelle);
    // set_text attend le fil principal, qui peut lui-même attendre ce verrou dans `choisir`.
    drop(suivi);
    if let (Some(v), Some(ligne)) = (inedite, MENU.get()) {
        let _ = ligne.set_text(format!("Télécharger la version {}…", ecrire(v)));
    }
    if let Some((texte, quand)) = annonce {
        annoncer(&texte, quand);
    }
    trouvee.is_some()
}

/// Ce qu'on dit. `trouvee` : rien si GitHub n'a pas répondu, sinon la version plus récente s'il y en a une.
fn repondre(trouvee: Option<Option<Version>>, connue: Option<Version>, demandee: bool) -> Option<(String, Quand)> {
    let quand = if demandee { Quand::Aussitot } else { Quand::AuCalme };
    let texte = match trouvee {
        Some(Some(v)) if demandee || connue != Some(v) => {
            format!("La version {} est sortie ! Clic droit sur moi pour la télécharger.", ecrire(v))
        }
        Some(None) if demandee => "J'ai déjà la dernière version !".into(),
        None if demandee => "Je n'arrive pas à joindre GitHub.".into(),
        _ => return None,
    };
    Some((texte, quand))
}

/// Rien de plus que le nom « vigie » n'est envoyé : ni notre version, ni quoi que ce soit sur ce PC.
fn telecharger() -> Option<String> {
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .tls_config(tls)
        .user_agent("vigie")
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let mut reponse = agent.get(DERNIERE).call().ok()?;
    reponse.body_mut().with_config().limit(REPONSE_MAX).read_to_string().ok()
}

fn lire_tag(json: &str) -> Option<String> {
    let lu: Value = serde_json::from_str(json).ok()?;
    lu["tag_name"].as_str().map(String::from)
}

/// « v1.2.3 » ou « 1.2.3 », et rien d'autre : une préversion ou un texte quelconque est ignoré.
fn version(texte: &str) -> Option<Version> {
    let mut nombres = texte.strip_prefix('v').unwrap_or(texte).split('.').map(|n| {
        // `parse` accepterait aussi « +1 »
        n.bytes().all(|c| c.is_ascii_digit()).then(|| n.parse().ok()).flatten()
    });
    let lue = [nombres.next()??, nombres.next()??, nombres.next()??];
    nombres.next().is_none().then_some(lue)
}

fn plus_recente(tag: &str, actuelle: Version) -> Option<Version> {
    version(tag).filter(|v| *v > actuelle)
}

fn ecrire([a, b, c]: Version) -> String {
    format!("{a}.{b}.{c}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(version(env!("CARGO_PKG_VERSION")).map(ecrire).as_deref(), Some(env!("CARGO_PKG_VERSION")));
        assert_eq!(plus_recente("v1.10.0", [1, 9, 2]), Some([1, 10, 0]));
        for ancienne in ["v1.9.2", "v1.9.1", "v0.99.99"] {
            assert_eq!(plus_recente(ancienne, [1, 9, 2]), None);
        }
        for inattendue in ["", "v", "v2", "v2.0", "v2.0.0.1", "v2.0.0-beta", "v+2.0.0", "v2..0", "nightly", "vv2.0.0"] {
            assert_eq!(version(inattendue), None, "{inattendue}");
        }
    }

    #[test]
    fn lecture_du_json() {
        let json = r#"{"tag_name": "v1.2.3", "html_url": "https://exemple.fr"}"#;
        assert_eq!(lire_tag(json).as_deref(), Some("v1.2.3"));
        for faux in ["<html>", "{}", r#"{"tag_name": 3}"#, ""] {
            assert_eq!(lire_tag(faux), None);
        }
    }

    #[test]
    fn quand_chercher() {
        let seconde = Duration::from_secs(1);
        assert!(faut_chercher(true, None) && !faut_chercher(false, None));
        assert!(!faut_chercher(true, Some((UN_JOUR - seconde, true))) && faut_chercher(true, Some((UN_JOUR, true))));
        assert!(!faut_chercher(true, Some((UNE_HEURE - seconde, false))));
        assert!(faut_chercher(true, Some((UNE_HEURE, false))) && !faut_chercher(false, Some((UN_JOUR, false))));
    }

    #[test]
    fn ce_qu_on_dit() {
        let v = [1, 2, 3];
        let (texte, quand) = repondre(Some(Some(v)), None, false).unwrap();
        assert!(texte.starts_with("La version 1.2.3 est sortie !") && quand == Quand::AuCalme);
        // Toute seule, elle ne le dit qu'une fois, et se tait quand il n'y a rien.
        assert_eq!(repondre(Some(Some(v)), Some(v), false), None);
        assert_eq!(repondre(Some(None), None, false), None);
        assert_eq!(repondre(None, None, false), None);
        for (trouvee, debut) in [(Some(Some(v)), "La version"), (Some(None), "J'ai déjà"), (None, "Je n'arrive pas")]
        {
            let (texte, quand) = repondre(trouvee, Some(v), true).unwrap();
            assert!(texte.starts_with(debut) && quand == Quand::Aussitot, "{texte}");
        }
    }
}
