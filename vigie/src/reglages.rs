//! La fenêtre des réglages. Elle écrit config.toml sans toucher à ce que l'utilisateur y a mis d'autre, puis applique
//! le tout à la vigie en marche.
use crate::commun;
use crate::config::{self, Annonces, Capteurs, Config, Ia, Led, SURVEILLEES, Sons};
use crate::fans;
use crate::fenetres::Bureau;
use crate::ia::{self, Modele};
use crate::led;
use crate::moniteur::Vue;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::{fs, io::Write};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use toml_edit::{DocumentMut, Item, Table, Value};

const FENETRE: &str = "reglages";

/// Les champs de la fenêtre.
#[derive(Deserialize, Serialize)]
pub struct Saisie {
    capteurs: Capteurs,
    seuils: Vec<Seuil>,
    led: Led,
    annonces: Annonces,
    sons: Sons,
    ia: Ia,
}

/// Un champ vide : pas de seuil.
#[derive(Deserialize, Serialize)]
struct Seuil {
    mesure: String,
    attention: Option<f64>,
    alerte: Option<f64>,
}

impl From<Config> for Saisie {
    fn from(cfg: Config) -> Self {
        let seuil = |mesure: &str| {
            let s = cfg.seuils.de(mesure);
            Seuil { mesure: mesure.into(), attention: s.first().copied(), alerte: s.get(1).copied() }
        };
        let seuils = SURVEILLEES.into_iter().map(seuil).collect();
        Saisie { seuils, capteurs: cfg.capteurs, led: cfg.led, annonces: cfg.annonces, sons: cfg.sons, ia: cfg.ia }
    }
}

#[derive(Serialize)]
pub struct Fiche {
    valeurs: Saisie,
    origine: Saisie,
    /// Ce qui empêche de lire config.toml : les valeurs montrées sont alors celles en cours.
    erreur: Option<String>,
}

// ---------------------------------------------------------------- la fenêtre et ses commandes

pub fn ouvrir(app: &AppHandle) {
    let app = app.clone();
    // Comme pour les mesures : sous Windows, créer une fenêtre depuis un code synchrone bloque l'application
    tauri::async_runtime::spawn(async move {
        if let Err(e) = afficher(&app) {
            eprintln!("fenêtre des réglages : {e}");
        }
    });
}

fn afficher(app: &AppHandle) -> tauri::Result<()> {
    if let Some(f) = app.get_webview_window(FENETRE) {
        f.unminimize()?;
        return f.set_focus();
    }
    WebviewWindowBuilder::new(app, FENETRE, WebviewUrl::App("reglages.html".into()))
        .title("Réglages de la vigie")
        .inner_size(640.0, 720.0)
        .min_inner_size(380.0, 400.0)
        .center()
        .always_on_top(true) // comme le personnage, sinon il les cacherait
        .build()?;
    Ok(())
}

#[tauri::command]
pub fn lire_reglages(vue: State<'_, Vue>, bureau: State<'_, Bureau>) -> Fiche {
    let (cfg, erreur) = match texte_actuel(&bureau.dossier).and_then(|texte| config::lire(&texte)) {
        Ok(cfg) => (cfg, None),
        Err(e) => (vue.cfg(), Some(e)),
    };
    Fiche { valeurs: cfg.into(), origine: Config::default().into(), erreur }
}

#[tauri::command]
pub fn enregistrer_reglages(saisie: Saisie, vue: State<'_, Vue>, bureau: State<'_, Bureau>) -> Result<(), String> {
    let cfg = enregistrer(&bureau.dossier, &saisie)?;
    apply(cfg, &vue, &bureau);
    Ok(())
}

/// A config.toml that has just been written, given to the running vigie.
pub fn apply(cfg: Config, vue: &Vue, bureau: &Bureau) {
    bureau.menu.activer_ventilateurs(fans::available(&cfg));
    vue.changer(cfg);
    *commun::ouvrir(&bureau.erreur) = None; // il fallait que le fichier soit corrigé pour en arriver là
}

#[tauri::command]
pub fn ouvrir_config(bureau: State<'_, Bureau>) -> Result<(), String> {
    let fichier = bureau.dossier.join("config.toml");
    if !fichier.exists() {
        ecrire(&bureau.dossier, config::EXEMPLE)?;
    }
    std::process::Command::new("notepad.exe").arg(fichier).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// La liste peut tarder : elle n'empêche pas la fenêtre de s'ouvrir.
#[tauri::command]
pub async fn modeles_ia() -> Result<Vec<Modele>, String> {
    tauri::async_runtime::spawn_blocking(ia::modeles).await.map_err(|e| e.to_string())?
}

/// Avec les valeurs saisies, même pas encore enregistrées.
#[tauri::command]
pub async fn tester_led(adresse: String, intensite: f64) -> Result<(), String> {
    let mut essai = Config::default();
    (essai.led.adresse, essai.led.intensite) = (adresse, intensite);
    verifier(&essai.led)?;
    tauri::async_runtime::spawn_blocking(move || led::tester(&essai.led.adresse, essai.led.intensite))
        .await
        .map_err(|e| e.to_string())?
}

/// Les mêmes règles que pour le fichier.
fn verifier(led: &Led) -> Result<(), String> {
    let mut doc = DocumentMut::new();
    poser(&mut doc, "led", "adresse", led.adresse.as_str().into())?;
    poser(&mut doc, "led", "intensite", nombre(led.intensite))?;
    config::lire(&doc.to_string()).map(drop)
}

// ---------------------------------------------------------------- le fichier

/// Un fichier effacé repart de l'exemple, commentaires compris.
pub fn texte_actuel(dossier: &Path) -> Result<String, String> {
    match fs::read_to_string(dossier.join("config.toml")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(config::EXEMPLE.into()),
        lu => lu.map_err(|e| e.to_string()),
    }
}

/// Rien n'est écrit si le résultat n'est pas valable.
fn enregistrer(dossier: &Path, saisie: &Saisie) -> Result<Config, String> {
    let illisible = |e| format!("Je n'écrase pas config.toml, qu'il faut d'abord corriger :\n{e}");
    let ancien = texte_actuel(dossier).map_err(illisible)?;
    let nouveau = modifier(&ancien, saisie, &config::lire(&ancien).map_err(illisible)?)?;
    let cfg = config::lire(&nouveau)?;
    if nouveau != ancien || !dossier.join("config.toml").exists() {
        ecrire(dossier, &nouveau)?;
    }
    Ok(cfg)
}

/// Ne change que les valeurs différentes : commentaires, ordre et sections restent ceux de l'utilisateur.
fn modifier(texte: &str, saisie: &Saisie, ancien: &Config) -> Result<String, String> {
    let mut doc: DocumentMut = texte.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    let Saisie { capteurs: c, seuils, led: l, annonces: a, sons: s, ia: i } = saisie;
    let (vc, vl, va, vs) = (&ancien.capteurs, &ancien.led, &ancien.annonces, &ancien.sons);
    let mut changes: Vec<(&str, &str, Value)> = vec![];
    let mut noter = |change: bool, section, cle, valeur: Value| {
        if change {
            changes.push((section, cle, valeur));
        }
    };
    noter(c.url != vc.url, "capteurs", "url", c.url.as_str().into());
    noter(c.intervalle != vc.intervalle, "capteurs", "intervalle", nombre(c.intervalle));
    noter(c.historique != vc.historique, "capteurs", "historique", nombre(c.historique));
    for s in seuils {
        let valeurs: Vec<f64> = match (s.attention, s.alerte) {
            (None, Some(_)) => {
                return Err(format!("[seuils] {} : une alerte demande aussi un seuil d'attention.", s.mesure));
            }
            (attention, alerte) => attention.into_iter().chain(alerte).collect(),
        };
        let tableau = valeurs.iter().map(|v| nombre(*v)).collect();
        noter(valeurs != ancien.seuils.de(&s.mesure), "seuils", &s.mesure, Value::Array(tableau));
    }
    noter(a.bilan != va.bilan, "annonces", "bilan", a.bilan.into());
    noter(a.nouvelle_version != va.nouvelle_version, "annonces", "nouvelle_version", a.nouvelle_version.into());
    noter(a.pause != va.pause, "annonces", "pause", nombre(a.pause));
    noter(s.signaux != vs.signaux, "sons", "signaux", s.signaux.into());
    noter(s.voix != vs.voix, "sons", "voix", s.voix.into());
    noter(s.volume != vs.volume, "sons", "volume", nombre(s.volume));
    noter(i.modele != ancien.ia.modele, "ia", "modele", i.modele.as_str().into());
    noter(l.active != vl.active, "led", "active", l.active.into());
    noter(l.adresse != vl.adresse, "led", "adresse", l.adresse.as_str().into());
    noter(l.intensite != vl.intensite, "led", "intensite", nombre(l.intensite));
    if changes.is_empty() {
        return Ok(texte.into());
    }
    for (section, cle, valeur) in changes {
        poser(&mut doc, section, cle, valeur)?;
    }
    let nouveau = doc.to_string();
    Ok(keep_line_ends(texte, nouveau))
}

/// Notepad writes Windows line ends: `new` keeps those of `old`.
pub fn keep_line_ends(old: &str, new: String) -> String {
    if old.contains("\r\n") { new.replace("\r\n", "\n").replace('\n', "\r\n") } else { new }
}

/// « 80 » et non « 80.0 ».
pub fn nombre(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e15 { (v as i64).into() } else { v.into() }
}

fn poser(doc: &mut DocumentMut, section: &str, cle: &str, mut valeur: Value) -> Result<(), String> {
    let table = doc.entry(section).or_insert_with(|| {
        let mut table = Table::new();
        table.decor_mut().set_prefix("\n");
        Item::Table(table)
    });
    let table = table.as_table_like_mut().ok_or_else(|| format!("[{section}] : une section est attendue."))?;
    match table.get_mut(cle).and_then(Item::as_value_mut) {
        Some(ancienne) => {
            *valeur.decor_mut() = ancienne.decor().clone(); // le commentaire en bout de ligne
            *ancienne = valeur;
        }
        None => {
            table.insert(cle, Item::Value(valeur));
        }
    }
    Ok(())
}

/// Par un fichier à côté, puis renommé : une coupure ne laisse jamais un fichier à moitié écrit.
pub fn ecrire(dossier: &Path, texte: &str) -> Result<(), String> {
    let provisoire = dossier.join("config.toml.nouveau");
    let essai = || {
        fs::create_dir_all(dossier)?;
        let mut fichier = fs::File::create(&provisoire)?;
        fichier.write_all(texte.as_bytes())?;
        fichier.sync_all()?;
        drop(fichier);
        fs::rename(&provisoire, dossier.join("config.toml"))
    };
    essai().map_err(|e: std::io::Error| format!("Impossible d'écrire config.toml : {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Un dossier neuf, avec ce config.toml. Jamais celui de la vraie vigie.
    fn dossier(nom: &str, texte: &str) -> PathBuf {
        let dossier = std::env::temp_dir().join(format!("vigie-essai-{}-{nom}", std::process::id()));
        let _ = fs::remove_dir_all(&dossier);
        fs::create_dir_all(&dossier).unwrap();
        fs::write(dossier.join("config.toml"), texte).unwrap();
        dossier
    }

    fn lu(dossier: &Path) -> String {
        fs::read_to_string(dossier.join("config.toml")).unwrap()
    }

    fn saisie(texte: &str) -> Saisie {
        config::lire(texte).unwrap().into()
    }

    #[test]
    fn garde_les_commentaires_et_ne_change_que_le_necessaire() {
        let d = dossier("commentaires", config::EXEMPLE);
        let mut s = saisie(config::EXEMPLE);
        enregistrer(&d, &s).unwrap();
        assert_eq!(lu(&d), config::EXEMPLE);
        (s.seuils[0].attention, s.led.intensite, s.annonces.pause) = (Some(75.0), 40.0, 2.5);
        (s.seuils[6].attention, s.led.active) = (None, true);
        (s.sons.voix, s.sons.volume) = (false, 30.0);
        s.ia.modele = "qwen3.5:9b".into();
        let cfg = enregistrer(&d, &s).unwrap();
        assert_eq!((cfg.seuils.cpu_temperature, cfg.led.intensite), (vec![75.0, 92.0], 40.0));
        let attendu = [
            ("cpu_temperature = [80, 92]", "cpu_temperature = [75, 92]"),
            ("gpu_memoire = [97]", "gpu_memoire = []"),
            ("intensite = 100", "intensite = 40"),
            ("pause = 0", "pause = 2.5"),
            ("voix = true ", "voix = false "),
            ("volume = 50", "volume = 30"),
            ("modele = \"\"", "modele = \"qwen3.5:9b\""),
            ("active = false", "active = true"),
        ]
        .into_iter()
        .fold(config::EXEMPLE.to_string(), |texte, (avant, apres)| texte.replace(avant, apres));
        assert_eq!(lu(&d), attendu);
        assert!(!d.join("config.toml.nouveau").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn ajoute_ce_qui_manque() {
        let ancien = "# mon PC\r\n[capteurs]\r\nintervalle = 5 # lent\r\n";
        let d = dossier("manque", ancien);
        let mut s = saisie(ancien);
        (s.capteurs.historique, s.led.active, s.annonces.pause) = (20.0, true, 50.0);
        enregistrer(&d, &s).unwrap();
        let texte = lu(&d);
        assert!(texte.starts_with("# mon PC\r\n[capteurs]\r\nintervalle = 5 # lent\r\nhistorique = 20\r\n"), "{texte}");
        assert!(texte.contains("\r\n[led]\r\nactive = true\r\n") && texte.contains("[annonces]\r\npause = 50\r\n"));
        assert!(!texte.contains("[seuils]") && !texte.replace("\r\n", "").contains('\n'), "{texte}");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn les_ventilateurs_sont_preserves() {
        let tables = "# mes ventilos\n[[ventilateurs]]\ncommande = \"/a/control/0\"\nnom = \"cpu\"\n\
                      genre = \"processeur\"\nminimum = 20 # mesuré\n";
        let d = dossier("ventilateurs", tables);
        let mut s = saisie(tables);
        s.led.active = true;
        let cfg = enregistrer(&d, &s).unwrap();
        assert_eq!(cfg.ventilateurs.len(), 1);
        assert!(lu(&d).contains(tables) && lu(&d).contains("[led]"), "{}", lu(&d));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn une_valeur_refusee_n_ecrit_rien() {
        let d = dossier("refus", config::EXEMPLE);
        for (fausser, message) in [
            ((|s| s.seuils[4].attention = Some(99.0)) as fn(&mut Saisie), "du plus petit au plus grand"),
            (|s| s.seuils[4].attention = None, "aussi un seuil d'attention"),
            (|s| s.led.adresse = "http://x".into(), "sans « http:// »"),
            (|s| s.capteurs.intervalle = 0.0, "nombre positif"),
        ] {
            let mut s = saisie(config::EXEMPLE);
            s.led.intensite = 50.0; // une bonne valeur à côté n'est pas écrite non plus
            fausser(&mut s);
            let erreur = enregistrer(&d, &s).unwrap_err();
            assert!(erreur.contains(message), "{erreur}");
            assert_eq!(lu(&d), config::EXEMPLE);
        }
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn un_fichier_casse_n_est_jamais_ecrase() {
        for casse in ["[seuils\nram = 1", "[seuils]\nrame = [80]"] {
            let d = dossier("casse", casse);
            let erreur = enregistrer(&d, &Config::default().into()).unwrap_err();
            assert!(erreur.starts_with("Je n'écrase pas"), "{erreur}");
            assert_eq!(lu(&d), casse);
            fs::remove_dir_all(d).unwrap();
        }
    }

    #[test]
    fn un_essai_verifie_ce_qui_est_saisi() {
        let led = |adresse: &str, intensite| Led { active: false, adresse: adresse.into(), intensite };
        assert!(verifier(&led("jdr-station.local", 50.0)).is_ok());
        assert!(verifier(&led("", 50.0)).is_err() && verifier(&led("x", 0.0)).is_err());
    }
}
