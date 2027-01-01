//! Le menu du clic droit et l'icône près de l'horloge.
use crate::choix::{BIOS, Choix, LUEUR, MODELE, MODES, PERSONNAGES, PIEDS, TAILLES, VENTILATEURS, cle_taille};
use crate::commun::{explorer, ouvrir};
use crate::fenetres::{Bureau, PERSONNAGE, ouvrir_mesures, redimensionner};
use crate::{audit, capteurs, danses, fan_window, fans, maj, minuteur, modeles, reglages, telephone};
use std::{fs, os::windows::ffi::OsStrExt, path::PathBuf};
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu as MenuTauri, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Manager, WebviewWindow, Wry};
use tauri_plugin_autostart::ManagerExt;
use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_YESNO, MessageBoxW};
use windows_sys::w;

const AIDE_MODELES: &str = "https://github.com/guyomen/my-3d-buddy-for-monitoring#personnages-en-3d";
const AIDE_DANSES: &str = "https://github.com/guyomen/my-3d-buddy-for-monitoring#les-danses";
/// « danse:Nom » : la jouer.
const DANSE: &str = "danse:";
/// « caler:10 » : la musique part une seconde plus tard ; « caler:0 » : comme au départ.
const CALER: &str = "caler:";
const CALAGES: [(i32, &str); 7] = [
    (-50, "Musique 5 secondes plus tôt"),
    (-10, "Musique 1 seconde plus tôt"),
    (-1, "Musique un peu plus tôt"),
    (1, "Musique un peu plus tard"),
    (10, "Musique 1 seconde plus tard"),
    (50, "Musique 5 secondes plus tard"),
    (0, "Comme au départ"),
];

pub struct Menu {
    tout: MenuTauri<Wry>,
    demarrage: CheckMenuItem<Wry>,
    personnages: Submenu<Wry>,
    /// Mode, lueur et écart des pieds : grisé pour un dessin.
    modele_3d: Submenu<Wry>,
    /// Grisé aussi : un dessin ne danse pas.
    danses: Submenu<Wry>,
    /// The fan modes: greyed as long as config.toml describes no fan to drive.
    modes: Vec<CheckMenuItem<Wry>>,
    /// Les lignes à cocher des sous-menus Taille, Modèle 3D et Ventilateurs.
    lignes: Vec<CheckMenuItem<Wry>>,
    pub version: MenuItem<Wry>,
}

impl Menu {
    /// Les sous-menus des personnages et des danses restent à remplir.
    pub fn new(app: &App, choix: &Choix, ventilation: bool) -> tauri::Result<Self> {
        let ligne = |id: &str, texte: &str| MenuItem::with_id(app, id, texte, true, None::<&str>);
        let actif = app.autolaunch().is_enabled().unwrap_or(false);
        let demarrage = CheckMenuItem::with_id(app, "demarrage", "Lancer avec Windows", true, actif, None::<&str>)?;
        let personnages = Submenu::new(app, "Personnage", true)?;
        let coche = |id: &str, nom: &str| CheckMenuItem::with_id(app, id, nom, true, choix.coche(id), None::<&str>);
        let tailles =
            TAILLES.iter().map(|t| coche(&cle_taille(*t), &format!("{} %", t * 25))).collect::<Result<Vec<_>, _>>()?;
        let ecarts = PIEDS.iter().map(|(cle, nom, _)| coche(cle, nom)).collect::<Result<Vec<_>, _>>()?;
        let modes = MODES.iter().map(|(cle, nom, _)| coche(cle, nom)).collect::<Result<Vec<_>, _>>()?;
        let lueur = coche(LUEUR, "Lueur selon la température")?;
        let sous_menu = |titre: &str, actif: bool, lignes: &[CheckMenuItem<Wry>]| {
            let lignes: Vec<_> = lignes.iter().map(|ligne| ligne as &dyn IsMenuItem<Wry>).collect();
            Submenu::with_items(app, titre, actif, &lignes)
        };
        let modele_3d = sous_menu("Modèle 3D", choix.en_3d(), &modes)?;
        modele_3d.append_items(&[
            &PredefinedMenuItem::separator(app)?,
            &lueur,
            &sous_menu("Écart des pieds", true, &ecarts)?,
        ])?;
        let danses = Submenu::new(app, "Danse", choix.en_3d())?;
        let ventilation_lignes =
            VENTILATEURS.iter().map(|(cle, nom, _)| coche(cle, nom)).collect::<Result<Vec<_>, _>>()?;
        // The window is always there: it is where the first fan gets described
        let ventilateurs = sous_menu("Ventilateurs", true, &ventilation_lignes)?;
        ventilateurs
            .prepend_items(&[&ligne("mes-ventilateurs", "Mes ventilateurs…")?, &PredefinedMenuItem::separator(app)?])?;
        let version = ligne(maj::LIGNE, "Chercher une nouvelle version")?;
        let tout = MenuTauri::with_items(
            app,
            &[
                &ligne("mesures", "Voir les mesures")?,
                &ligne("audit", "Faire un audit…")?,
                &ligne("visible", "Montrer ou cacher le personnage")?,
                &minuteur::menu(app)?,
                &PredefinedMenuItem::separator(app)?,
                &personnages,
                &sous_menu("Taille", true, &tailles)?,
                &modele_3d,
                &danses,
                &PredefinedMenuItem::separator(app)?,
                &ventilateurs,
                &demarrage,
                &ligne("capteurs", "Relancer LibreHardwareMonitor")?,
                &version,
                &ligne("telephone", "Téléphone…")?,
                &ligne("reglages", "Réglages…")?,
                &PredefinedMenuItem::separator(app)?,
                &ligne("quitter", "Quitter")?,
            ],
        )?;
        let menu = Menu {
            tout,
            demarrage,
            personnages,
            modele_3d,
            danses,
            lignes: [tailles, ecarts, modes, vec![lueur], ventilation_lignes.clone()].concat(),
            modes: ventilation_lignes,
            version,
        };
        menu.activer_ventilateurs(ventilation);
        Ok(menu)
    }

    pub fn montrer(&self, f: &WebviewWindow) -> tauri::Result<()> {
        f.popup_menu(&self.tout)
    }

    fn cocher(&self, choix: &Choix) {
        let personnages = self.personnages.items().unwrap_or_default();
        for ligne in personnages.iter().filter_map(|l| l.as_check_menuitem()).chain(&self.lignes) {
            let _ = ligne.set_checked(choix.coche(ligne.id().as_ref()));
        }
        let _ = self.modele_3d.set_enabled(choix.en_3d());
        let _ = self.danses.set_enabled(choix.en_3d());
    }

    pub fn activer_ventilateurs(&self, actif: bool) {
        for mode in &self.modes {
            let _ = mode.set_enabled(actif);
        }
    }

    /// Un ventilateur ne tourne plus : retour au BIOS, jusqu'à ce qu'on rechoisisse un mode.
    pub fn rendre_les_ventilateurs(&self, bureau: &Bureau) {
        let choix = {
            let mut choix = ouvrir(&bureau.choix);
            choix.appliquer(BIOS);
            choix.clone()
        };
        self.cocher(&choix);
        choix.garder(&bureau.dossier);
    }

    pub fn remplir(&self, app: &AppHandle, bureau: &Bureau) -> tauri::Result<()> {
        self.remplir_personnages(app, bureau)?;
        self.remplir_danses(app, bureau)
    }

    fn remplir_danses(&self, app: &AppHandle, bureau: &Bureau) -> tauri::Result<()> {
        let menu = &self.danses;
        while menu.remove_at(0)?.is_some() {}
        let ligne = |id: &str, texte: &str, actif| MenuItem::with_id(app, id, texte, actif, None::<&str>);
        let noms = danses::lister(&bureau.dossier_danses());
        for nom in &noms {
            menu.append(&ligne(&format!("{DANSE}{nom}"), &nom.replace('&', "&&"), true)?)?;
        }
        if !noms.is_empty() {
            let calages = Submenu::new(app, "Caler la musique", danses::derniere().is_some())?;
            for (de, texte) in CALAGES {
                calages.append(&ligne(&format!("{CALER}{de}"), texte, true)?)?;
            }
            menu.append_items(&[
                &PredefinedMenuItem::separator(app)?,
                &ligne("arreter-danse", "Arrêter la danse", danses::en_cours())?,
                &calages,
                &PredefinedMenuItem::separator(app)?,
            ])?;
        }
        menu.append_items(&[
            &ligne("ajouter-danse", "Ajouter une danse…", true)?,
            &ligne("dossier-danses", "Ouvrir le dossier des danses", true)?,
            &ligne("aide-danses", "Où trouver des danses ?", true)?,
        ])
    }

    /// Les dessins, les modèles 3D du dossier, puis de quoi en ajouter.
    fn remplir_personnages(&self, app: &AppHandle, bureau: &Bureau) -> tauri::Result<()> {
        let choix = ouvrir(&bureau.choix).clone();
        let menu = &self.personnages;
        while menu.remove_at(0)?.is_some() {}
        let coche = |id: &str, nom: &str| {
            menu.append(&CheckMenuItem::with_id(app, id, nom, true, choix.coche(id), None::<&str>)?)
        };
        for (cle, nom) in PERSONNAGES {
            coche(cle, nom)?;
        }
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        for nom in modeles::lister(&bureau.dossier_modeles()) {
            coche(&format!("{MODELE}{nom}"), &nom.replace('&', "&&"))?;
        }
        for (id, texte) in [
            ("ajouter", "Ajouter un modèle 3D…"),
            ("dossier", "Ouvrir le dossier des modèles"),
            ("aide-modeles", "Où trouver des modèles ?"),
        ] {
            menu.append(&MenuItem::with_id(app, id, texte, true, None::<&str>)?)?;
        }
        Ok(())
    }
}

pub fn installer_icone(app: &App, menu: &Menu) -> tauri::Result<()> {
    let mut icone = TrayIconBuilder::new().tooltip("Vigie").menu(&menu.tout).show_menu_on_left_click(false);
    if let Some(image) = app.default_window_icon() {
        icone = icone.icon(image.clone());
    }
    icone
        .on_tray_icon_event(|icone, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                ouvrir_mesures(icone.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Un clic sur une ligne.
pub fn clic(app: &AppHandle, id: &str) {
    match id {
        "mesures" => ouvrir_mesures(app),
        "audit" => audit::montrer(app),
        "visible" => {
            if let Some(f) = app.get_webview_window(PERSONNAGE) {
                let _ = if f.is_visible().unwrap_or(false) { f.hide() } else { f.show() };
            }
        }
        "demarrage" => {
            let lanceur = app.autolaunch();
            let _ = if lanceur.is_enabled().unwrap_or(false) { lanceur.disable() } else { lanceur.enable() };
            // La coche dit ce que Windows a vraiment enregistré
            let _ = app.state::<Bureau>().menu.demarrage.set_checked(lanceur.is_enabled().unwrap_or(false));
        }
        "capteurs" => {
            std::thread::spawn(|| {
                if !fans::during_restart(capteurs::relancer) {
                    prevenir(
                        "Je ne peux pas le relancer : sa tâche planifiée est introuvable, ou refusée par Windows. \
                        Dans LibreHardwareMonitor, cochez Options > Run On Windows Startup.",
                    );
                }
            });
        }
        "telephone" => telephone::montrer(app),
        "reglages" => reglages::ouvrir(app),
        "mes-ventilateurs" => fan_window::open(app),
        maj::LIGNE => maj::choisir(),
        "ajouter" => {
            let app = app.clone();
            std::thread::spawn(move || ajouter_modele(&app));
        }
        "dossier" => montrer_dossier(app.state::<Bureau>().dossier_modeles()),
        "aide-modeles" => explorer(AIDE_MODELES),
        "ajouter-danse" => {
            let app = app.clone();
            std::thread::spawn(move || ajouter_danse(&app));
        }
        "arreter-danse" => danses::arreter(),
        "dossier-danses" => montrer_dossier(app.state::<Bureau>().dossier_danses()),
        "aide-danses" => explorer(AIDE_DANSES),
        "quitter" => app.exit(0),
        _ if minuteur::choisir(id) => {}
        _ => match (id.strip_prefix(DANSE), id.strip_prefix(CALER)) {
            (Some(nom), _) => jouer_danse(app, nom),
            (_, Some(de)) => caler(app, de.parse().unwrap_or(0)),
            _ => choisir(app, id),
        },
    }
}

fn montrer_dossier(dossier: PathBuf) {
    let _ = fs::create_dir_all(&dossier);
    explorer(dossier);
}

/// Avec « Arrêter la danse » et « Caler la musique », qui n'étaient pas toujours actifs.
fn jouer_danse(app: &AppHandle, nom: &str) {
    let bureau = app.state::<Bureau>();
    danses::jouer(nom);
    let _ = bureau.menu.remplir_danses(app, &bureau);
}

fn caler(app: &AppHandle, de: i32) {
    let bureau = app.state::<Bureau>();
    let mut choix = ouvrir(&bureau.choix);
    if let Some(danse) = danses::derniere() {
        choix.caler(&danse, de);
        choix.garder(&bureau.dossier);
    }
}

fn boite(texte: &str, genre: u32) -> i32 {
    let texte: Vec<u16> = std::ffi::OsStr::new(texte).encode_wide().chain([0]).collect();
    // SAFETY : deux textes terminés par zéro, et pas de fenêtre parente
    unsafe { MessageBoxW(std::ptr::null_mut(), texte.as_ptr(), w!("Vigie"), genre) }
}

fn prevenir(texte: &str) {
    boite(texte, MB_ICONINFORMATION);
}

fn ajouter_modele(app: &AppHandle) {
    let Some(fichier) = modeles::choisir_fichier(modeles::PERSONNAGE) else { return };
    let bureau = app.state::<Bureau>();
    let accord = |question: &str| boite(question, MB_YESNO | MB_ICONQUESTION) == IDYES;
    match modeles::importer(&fichier, &bureau.dossier_modeles(), accord, modeles::telecharger) {
        Ok(None) => {}
        Ok(Some((nom, fiche))) => {
            choisir(app, &format!("{MODELE}{nom}"));
            let _ = bureau.menu.remplir(app, &bureau);
            prevenir(&fiche.resume(&nom));
        }
        Err(raison) => prevenir(&raison),
    }
}

/// Un pack de danse vient rarement avec sa musique : on la prend si elle est à côté, sinon on la demande.
fn ajouter_danse(app: &AppHandle) {
    let Some(fichier) = modeles::choisir_fichier(modeles::DANSE) else { return };
    if let Err(raison) = danses::controler(&fichier) {
        return prevenir(&raison);
    }
    let oui = |question: &str| boite(question, MB_YESNO | MB_ICONQUESTION) == IDYES;
    let voisine = danses::musique_voisine(&fichier).filter(|musique| {
        let nom = musique.file_name().unwrap_or_default().to_string_lossy();
        oui(&format!("Cette musique est à côté de la danse :\n\n{nom}\n\nEst-ce la bonne ?"))
    });
    let musique = voisine.or_else(|| {
        let question = "Avez-vous la musique de cette danse, en .mp3 ou en .wav par exemple ?\n\nSinon, elle dansera sans musique.";
        if oui(question) { modeles::choisir_fichier(modeles::MUSIQUE) } else { None }
    });
    let bureau = app.state::<Bureau>();
    match danses::importer(&fichier, musique.as_deref(), &bureau.dossier_danses()) {
        Ok(nom) => jouer_danse(app, &nom),
        Err(raison) => prevenir(&raison),
    }
}

pub fn choisir(app: &AppHandle, id: &str) {
    let bureau = app.state::<Bureau>();
    let choix = {
        let mut choix = ouvrir(&bureau.choix);
        if !choix.appliquer(id) {
            return;
        }
        choix.clone() // les pages voient le nouveau personnage en lisant l'état, dans la seconde
    };
    if id.starts_with(MODELE) || PERSONNAGES.iter().any(|(cle, _)| *cle == id) {
        danses::arreter(); // c'est un autre qui dansait
    }
    bureau.menu.cocher(&choix);
    choix.garder(&bureau.dossier);
    if let Some(f) = app.get_webview_window(PERSONNAGE) {
        let _ = redimensionner(&f, choix.taille());
    }
}
