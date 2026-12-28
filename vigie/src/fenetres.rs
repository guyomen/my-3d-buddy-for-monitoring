//! Le personnage flottant, la fenêtre des mesures, l'icône près de l'horloge.
use crate::config::Sons;
use crate::ecran;
use crate::moniteur::{Historique, Instantane, Vue};
use crate::promenade::{Farce, Gabarit, Geste, Mode, Moment, Monde, Promeneur, Trace};
use crate::{annonces, capteurs, maj, minuteur, modeles, reglages};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{fs, os::windows::ffi::OsStrExt, path::PathBuf, sync::Mutex};
use tauri::ipc::Response;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    App, AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize, State, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, Wry,
};
use tauri_plugin_autostart::ManagerExt;
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowRect, IDYES, IsWindowVisible, MB_ICONINFORMATION, MB_ICONQUESTION, MB_YESNO, MessageBoxW,
};
use windows_sys::w;

pub const PERSONNAGE: &str = "personnage";
const MESURES: &str = "mesures";
/// Clé et nom dans le menu. Les mêmes clés que dans js/personnage.js.
const PERSONNAGES: [(&str, &str); 3] =
    [("gabie", "Gabie, la petite vigie"), ("aurelie", "Aurélie, la méduse"), ("miku", "Mini Miku")];
/// « modele:Nom » : un modèle 3D ajouté par l'utilisateur, voir modeles.rs. Le même préfixe que dans js/personnage.js.
const MODELE: &str = "modele:";
const AIDE_MODELES: &str = "https://github.com/guyomen/my-3d-buddy-for-monitoring#personnages-en-3d";
/// En pixels d'écran pour un pixel du dessin (64×64) : entiers, pour que les dessins restent nets. 4 pixels font 100 %.
const TAILLES: [u32; 9] = [2, 3, 4, 5, 6, 7, 8, 10, 12];
const TAILLE: &str = "taille-";
/// Clé, nom dans le menu, et de combien on écarte chaque pied d'un modèle 3D, en centièmes de sa hauteur.
const PIEDS: [(&str, &str, i32); 5] = [
    ("pieds-serres", "Serrés", -2),
    ("pieds-normal", "Normal", 0),
    ("pieds-ecartes", "Un peu écartés", 2),
    ("pieds-ecartes-2", "Écartés", 4),
    ("pieds-ecartes-3", "Très écartés", 7),
];
/// Clé, nom dans le menu, et ce que fait un modèle 3D. Les dessins restent où on les met.
const MODES: [(&str, &str, Mode); 6] = [
    ("mode-simple", "Simple : reste où on le met", Mode::Simple),
    ("mode-tete", "Tête : s'accoude à la barre des tâches", Mode::Tete),
    ("mode-fenetre", "Sur fenêtre : s'assoit où on le pose", Mode::Fenetre),
    ("mode-souris", "Suis-moi : marche vers la souris", Mode::Souris),
    ("mode-aventure", "Aventure : saute et grimpe partout", Mode::Aventure),
    ("mode-chipie", "Chipie : l'aventure, et des bêtises", Mode::Chipie),
];
/// La lueur qui dit la température autour d'un modèle 3D : inutile à qui a déjà la LED.
const LUEUR: &str = "lueur";
const LARGEUR_3D: f64 = 1.4; // pour une hauteur de 1 ; la même que dans compagnon.css
const LARGEUR_MIN: f64 = 270.0; // la bulle doit rester lisible avec un petit personnage
const HAUTEUR_BULLE: f64 = 165.0; // la même que dans compagnon.css

/// Où sont les pixels du personnage dans sa fenêtre, en pixels CSS. Une ligne = « 0011100… ».
#[derive(Default, Deserialize)]
pub struct Masque {
    x: f64,
    y: f64,
    cellule: f64,
    lignes: Vec<String>,
}

impl Masque {
    fn touche(&self, x: f64, y: f64) -> bool {
        let (colonne, ligne) = ((x - self.x) / self.cellule, (y - self.y) / self.cellule);
        colonne >= 0.0
            && ligne >= 0.0
            && self.lignes.get(ligne as usize).and_then(|l| l.as_bytes().get(colonne as usize)) == Some(&b'1')
    }
}

/// Le modèle 3D dans sa fenêtre, en pixels CSS depuis le haut : par où la promenade le pose.
#[derive(Clone, Copy, Default, Deserialize)]
pub struct Reperes {
    pieds: f64,
    siege: f64,
    prise: f64,
    tete: f64,
    /// Sa vitesse en marchant, par seconde : elle dépend de ses jambes.
    allure: f64,
}

#[derive(Clone, Serialize)]
pub struct Reglages {
    erreur: Option<String>,
}

/// Ce que le menu retient, dans choix.json.
#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
struct Choix {
    personnage: String,
    /// Pour qui n'a pas la sienne dans `tailles`.
    taille: u32,
    /// Chaque personnage a la sienne : à taille égale, certains modèles 3D paraissent bien plus petits.
    tailles: BTreeMap<String, u32>,
    /// L'écart des pieds de chaque modèle 3D, s'il n'est pas normal.
    pieds: BTreeMap<String, i32>,
    mode: String,
    lueur: bool,
}

impl Default for Choix {
    fn default() -> Self {
        Choix {
            personnage: "gabie".into(),
            taille: 4,
            tailles: BTreeMap::new(),
            pieds: BTreeMap::new(),
            mode: MODES[0].0.into(),
            lueur: true,
        }
    }
}

fn cle_taille(taille: u32) -> String {
    format!("{TAILLE}{taille}")
}

impl Choix {
    fn en_3d(&self) -> bool {
        self.personnage.starts_with(MODELE)
    }

    fn taille(&self) -> u32 {
        self.tailles.get(&self.personnage).copied().unwrap_or(self.taille)
    }

    fn pieds(&self) -> i32 {
        self.pieds.get(&self.personnage).copied().unwrap_or(0)
    }

    fn mode(&self) -> Mode {
        MODES.iter().find(|(cle, ..)| self.en_3d() && *cle == self.mode).map_or(Mode::Simple, |m| m.2)
    }

    /// `false` si ce n'est ni un personnage, ni une taille, ni un écart des pieds, ni un mode, ni la lueur.
    fn appliquer(&mut self, id: &str) -> bool {
        if id.starts_with(MODELE) || PERSONNAGES.iter().any(|(cle, _)| *cle == id) {
            self.personnage = id.into();
        } else if let Some(taille) = TAILLES.into_iter().find(|t| id == cle_taille(*t)) {
            self.tailles.insert(self.personnage.clone(), taille);
        } else if let Some((.., ecart)) = PIEDS.iter().find(|(cle, ..)| *cle == id) {
            self.pieds.insert(self.personnage.clone(), *ecart);
        } else if MODES.iter().any(|(cle, ..)| *cle == id) {
            self.mode = id.into();
        } else if id == LUEUR {
            self.lueur = !self.lueur;
        } else {
            return false;
        }
        true
    }

    fn coche(&self, id: &str) -> bool {
        self.personnage == id
            || self.mode == id
            || (id == LUEUR && self.lueur)
            || id == cle_taille(self.taille())
            || PIEDS.iter().any(|(cle, _, ecart)| *cle == id && *ecart == self.pieds())
    }
}

pub struct Bureau {
    /// Où sont config.toml et le reste : %APPDATA%\Vigie.
    pub dossier: PathBuf,
    reglages: Reglages,
    masque: Mutex<Masque>,
    reperes: Mutex<Reperes>,
    /// On la tient à la souris : où, à partir du coin de sa fenêtre.
    tenue: Mutex<Option<(i32, i32)>>,
    menu: Menu<Wry>,
    demarrage: CheckMenuItem<Wry>,
    choix: Mutex<Choix>,
    personnages: Submenu<Wry>,
    /// Mode, lueur et écart des pieds : grisé pour un dessin.
    modele_3d: Submenu<Wry>,
    /// Les lignes à cocher des sous-menus Taille et Modèle 3D.
    lignes: Vec<CheckMenuItem<Wry>>,
}

impl Bureau {
    fn dossier_modeles(&self) -> PathBuf {
        self.dossier.join("personnages")
    }
}

#[derive(Serialize)]
pub struct Affichage {
    #[serde(flatten)]
    instantane: Instantane,
    personnage: String,
    pieds: i32,
    lueur: bool,
    /// Ne montrer que la tête du modèle 3D.
    tete: bool,
    sons: Sons,
    /// Un programme est en plein écran.
    jeu: bool,
    cachee: bool,
}

// ---------------------------------------------------------------- commandes appelées par les pages

#[tauri::command]
pub fn etat(app: AppHandle, vue: State<'_, Vue>, bureau: State<'_, Bureau>) -> Affichage {
    let visible = app.get_webview_window(PERSONNAGE).and_then(|f| f.is_visible().ok());
    let choix = bureau.choix.lock().unwrap_or_else(|e| e.into_inner());
    Affichage {
        instantane: vue.instantane(),
        personnage: choix.personnage.clone(),
        pieds: choix.pieds(),
        lueur: choix.lueur,
        tete: choix.mode() == Mode::Tete,
        sons: vue.cfg().sons,
        jeu: ecran::plein_ecran(),
        cachee: visible == Some(false),
    }
}

/// Le fichier .vrm, en octets.
#[tauri::command]
pub async fn modele(nom: String, bureau: State<'_, Bureau>) -> Result<Response, String> {
    modeles::lire(&bureau.dossier_modeles(), &nom).map(Response::new)
}

#[tauri::command]
pub fn historique(vue: State<'_, Vue>) -> Historique {
    vue.historique()
}

#[tauri::command]
pub fn reglages(bureau: State<'_, Bureau>) -> Reglages {
    bureau.reglages.clone()
}

#[tauri::command]
pub fn silhouette(masque: Masque, bureau: State<'_, Bureau>) {
    *bureau.masque.lock().unwrap_or_else(|e| e.into_inner()) = masque;
}

#[tauri::command]
pub fn reperes(reperes: Reperes, bureau: State<'_, Bureau>) {
    *bureau.reperes.lock().unwrap_or_else(|e| e.into_inner()) = reperes;
}

#[tauri::command]
pub fn deplacer(window: WebviewWindow, bureau: State<'_, Bureau>) -> tauri::Result<()> {
    // C'est `suivre` qui la déplace. Pas start_dragging() : lâchée trop vite, la fenêtre se croit encore en déplacement, et
    // refuse tous les suivants (tao 0.38)
    let (souris, coin) = (window.cursor_position()?.cast::<i32>(), window.outer_position()?);
    *bureau.tenue.lock().unwrap_or_else(|e| e.into_inner()) = Some((souris.x - coin.x, souris.y - coin.y));
    Ok(())
}

/// La page le sait mieux que nous : l'état du bouton est caché quand un programme administrateur est devant.
#[tauri::command]
pub fn lacher(bureau: State<'_, Bureau>) {
    *bureau.tenue.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

// async : sous Windows, créer une fenêtre depuis une commande synchrone bloque l'application
#[tauri::command]
pub async fn mesures(app: AppHandle) -> tauri::Result<()> {
    if let Some(f) = app.get_webview_window(MESURES) {
        f.unminimize()?;
        return f.set_focus();
    }
    WebviewWindowBuilder::new(&app, MESURES, WebviewUrl::App("index.html".into()))
        .title("Vigie")
        .inner_size(1200.0, 860.0)
        .min_inner_size(380.0, 400.0)
        .center()
        .build()?;
    Ok(())
}

#[tauri::command]
pub async fn menu(window: WebviewWindow, bureau: State<'_, Bureau>) -> tauri::Result<()> {
    remplir_personnages(window.app_handle(), &bureau)?; // un modèle a pu être retiré de son dossier
    window.popup_menu(&bureau.menu)
}

// ---------------------------------------------------------------- menu et icône

pub fn montrer(app: &AppHandle) {
    if let Some(f) = app.get_webview_window(PERSONNAGE) {
        let _ = f.show();
    }
}

fn ouvrir_mesures(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { mesures(app).await });
}

pub fn choix(app: &AppHandle, id: &str) {
    match id {
        "mesures" => ouvrir_mesures(app),
        "visible" => {
            if let Some(f) = app.get_webview_window(PERSONNAGE) {
                let _ = if f.is_visible().unwrap_or(false) { f.hide() } else { f.show() };
            }
        }
        "demarrage" => {
            let lanceur = app.autolaunch();
            let _ = if lanceur.is_enabled().unwrap_or(false) { lanceur.disable() } else { lanceur.enable() };
            // La coche dit ce que Windows a vraiment enregistré
            let _ = app.state::<Bureau>().demarrage.set_checked(lanceur.is_enabled().unwrap_or(false));
        }
        "capteurs" => {
            std::thread::spawn(|| {
                if !capteurs::relancer() {
                    prevenir(
                        "Je ne peux pas le relancer : sa tâche planifiée est introuvable, ou refusée par Windows. \
                        Dans LibreHardwareMonitor, cochez Options > Run On Windows Startup.",
                    );
                }
            });
        }
        "reglages" => reglages::ouvrir(app),
        maj::LIGNE => maj::choisir(app),
        "ajouter" => {
            let app = app.clone();
            std::thread::spawn(move || ajouter_modele(&app));
        }
        "dossier" => {
            let dossier = app.state::<Bureau>().dossier_modeles();
            let _ = fs::create_dir_all(&dossier);
            let _ = std::process::Command::new("explorer.exe").arg(dossier).spawn();
        }
        "aide-modeles" => {
            let _ = std::process::Command::new("explorer.exe").arg(AIDE_MODELES).spawn();
        }
        "quitter" => app.exit(0),
        _ if minuteur::choisir(app, id) => {}
        _ => choisir(app, id),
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
    let Some(fichier) = modeles::choisir_fichier() else { return };
    let bureau = app.state::<Bureau>();
    let accord = |question: &str| boite(question, MB_YESNO | MB_ICONQUESTION) == IDYES;
    match modeles::importer(&fichier, &bureau.dossier_modeles(), accord, modeles::telecharger) {
        Ok(None) => {}
        Ok(Some((nom, fiche))) => {
            choisir(app, &format!("{MODELE}{nom}"));
            let _ = remplir_personnages(app, &bureau);
            prevenir(&fiche.resume(&nom));
        }
        Err(raison) => prevenir(&raison),
    }
}

/// Les dessins, les modèles 3D du dossier, puis de quoi en ajouter.
fn remplir_personnages(app: &AppHandle, bureau: &Bureau) -> tauri::Result<()> {
    let choix = bureau.choix.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let menu = &bureau.personnages;
    while menu.remove_at(0)?.is_some() {}
    let coche =
        |id: &str, nom: &str| menu.append(&CheckMenuItem::with_id(app, id, nom, true, choix.coche(id), None::<&str>)?);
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

fn choisir(app: &AppHandle, id: &str) {
    let bureau = app.state::<Bureau>();
    let choix = {
        let mut choix = bureau.choix.lock().unwrap_or_else(|e| e.into_inner());
        if !choix.appliquer(id) {
            return;
        }
        choix.clone() // les pages voient le nouveau personnage en lisant l'état, dans la seconde
    };
    for ligne in bureau.personnages.items().unwrap_or_default().iter().filter_map(|l| l.as_check_menuitem()) {
        let _ = ligne.set_checked(choix.coche(ligne.id().as_ref()));
    }
    let _ = bureau.modele_3d.set_enabled(choix.en_3d());
    for ligne in &bureau.lignes {
        let _ = ligne.set_checked(choix.coche(ligne.id().as_ref()));
    }
    if let Ok(texte) = serde_json::to_string(&choix) {
        let _ = fs::write(bureau.dossier.join("choix.json"), texte);
    }
    if let Some(f) = app.get_webview_window(PERSONNAGE) {
        let _ = redimensionner(&f, choix.taille());
    }
}

/// `ecran` : sur un petit écran, un personnage trop grand s'arrête à la plus grande taille où sa bulle se voit encore.
fn dimensions(taille: u32, ecran: Option<&Monitor>) -> LogicalSize<f64> {
    let place = ecran.map_or(f64::MAX, |e| f64::from(e.work_area().size.height) / e.scale_factor());
    let cote = f64::from(64 * taille.min(taille_max(place)));
    LogicalSize::new((cote * LARGEUR_3D).max(LARGEUR_MIN), cote + HAUTEUR_BULLE)
}

fn taille_max(place: f64) -> u32 {
    (((place - HAUTEUR_BULLE) / 64.0) as u32).max(TAILLES[0])
}

/// Les pieds restent où ils sont, sauf si le personnage sortait de l'écran. La page suit la taille de sa fenêtre.
fn redimensionner(f: &WebviewWindow, taille: u32) -> tauri::Result<()> {
    let (avant, coin) = (f.outer_size()?.cast::<i32>(), f.outer_position()?);
    let ecran = f.current_monitor()?;
    let apres: PhysicalSize<i32> = dimensions(taille, ecran.as_ref()).to_physical(f.scale_factor()?);
    if apres == avant {
        return Ok(());
    }
    let (mut x, mut y) = (coin.x + (avant.width - apres.width) / 2, coin.y + avant.height - apres.height);
    if let Some(ecran) = ecran {
        let (p, t) = (ecran.position(), ecran.size().cast::<i32>());
        x = x.max(p.x).min(p.x + t.width - apres.width);
        y = y.max(p.y).min(p.y + t.height - apres.height);
    }
    f.set_size(apres)?;
    f.set_position(PhysicalPosition::new(x, y))
}

pub fn installer(app: &mut App, dossier: PathBuf, erreur: Option<String>) -> tauri::Result<()> {
    let ligne = |id: &str, texte: &str| MenuItem::with_id(app, id, texte, true, None::<&str>);
    let actif = app.autolaunch().is_enabled().unwrap_or(false);
    let demarrage = CheckMenuItem::with_id(app, "demarrage", "Lancer avec Windows", true, actif, None::<&str>)?;
    let choix: Choix = fs::read_to_string(dossier.join("choix.json"))
        .ok()
        .and_then(|texte| serde_json::from_str(&texte).ok())
        .unwrap_or_default();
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
    let version = ligne(maj::LIGNE, "Chercher une nouvelle version")?;
    let menu = Menu::with_items(
        app,
        &[
            &ligne("mesures", "Voir les mesures")?,
            &ligne("visible", "Montrer ou cacher le personnage")?,
            &minuteur::menu(app)?,
            &PredefinedMenuItem::separator(app)?,
            &personnages,
            &sous_menu("Taille", true, &tailles)?,
            &modele_3d,
            &PredefinedMenuItem::separator(app)?,
            &demarrage,
            &ligne("capteurs", "Relancer LibreHardwareMonitor")?,
            &version,
            &ligne("reglages", "Réglages…")?,
            &PredefinedMenuItem::separator(app)?,
            &ligne("quitter", "Quitter")?,
        ],
    )?;
    let mut icone = TrayIconBuilder::new().tooltip("Vigie").menu(&menu).show_menu_on_left_click(false);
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
    app.manage(Bureau {
        dossier: dossier.clone(),
        reglages: Reglages { erreur },
        masque: Mutex::default(),
        reperes: Mutex::default(),
        tenue: Mutex::new(None),
        menu,
        demarrage,
        personnages,
        modele_3d,
        lignes: [tailles, ecarts, modes, vec![lueur]].concat(),
        choix: Mutex::new(choix.clone()),
    });
    remplir_personnages(app.handle(), &app.state::<Bureau>())?;
    maj::demarrer(app.state::<Vue>().inner().clone(), version);

    let taille = dimensions(choix.taille(), app.primary_monitor()?.as_ref());
    let f = WebviewWindowBuilder::new(app, PERSONNAGE, WebviewUrl::App("compagnon.html".into()))
        .title("Personnage de la vigie")
        .inner_size(taille.width, taille.height)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false) // un clic sur elle ne vole pas le clavier au jeu ou au texte en cours
        .visible(false)
        .build()?;
    let position = placer(&f, &dossier)?;
    f.set_ignore_cursor_events(true)?;
    f.show()?;
    suivre(f, dossier.join("position.json"), position)
}

// ---------------------------------------------------------------- position et souris

fn placer(f: &WebviewWindow, dossier: &std::path::Path) -> tauri::Result<(i32, i32)> {
    let taille = f.outer_size()?;
    let (l, h) = (taille.width as i32, taille.height as i32);
    let ecrans = f.available_monitors()?;
    let visible = |&(x, y): &(i32, i32)| {
        let (cx, cy) = (x + l / 2, y + h * 3 / 4); // le personnage est en bas de sa fenêtre
        ecrans.iter().any(|e| {
            let (p, t) = (e.position(), e.size());
            (p.x..p.x + t.width as i32).contains(&cx) && (p.y..p.y + t.height as i32).contains(&cy)
        })
    };
    let gardee = fs::read_to_string(dossier.join("position.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
    let position = match (gardee.filter(visible), f.primary_monitor()?) {
        (Some(p), _) => p,
        (None, Some(ecran)) => {
            let z = ecran.work_area(); // sans la barre des tâches
            (z.position.x + z.size.width as i32 - l - 16, z.position.y + z.size.height as i32 - h)
        }
        (None, None) => (100, 100),
    };
    f.set_position(PhysicalPosition::new(position.0, position.1))?;
    Ok(position)
}

/// Suit la souris, et promène le personnage selon son mode.
///
/// Windows ne sait pas laisser passer les clics au pixel près dans une page web : on regarde où est la souris, et la
/// fenêtre entière devient cliquable ou traversable selon qu'elle est sur le personnage ou à côté.
fn suivre(f: WebviewWindow, fichier: PathBuf, mut ecrite: (i32, i32)) -> tauri::Result<()> {
    let fenetre = f.hwnd()?.0 as isize;
    std::thread::spawn(move || {
        let (mut dessus, mut precedente, mut stable) = (false, ecrite, 0.0);
        let (mut vue, mut regard) = (None, 0.0);
        let mut promenade = Promenade::new(fenetre);
        let mut avant = Instant::now();
        loop {
            // Tenu à la souris, on la suit de près : son élan se mesure sur quelques images
            let vif = promenade.porte || promenade.promeneur.bouge();
            std::thread::sleep(Duration::from_millis(if vif { 16 } else { 40 }));
            let dt = avant.elapsed().as_secs_f64().min(0.1);
            avant = Instant::now();
            let hwnd = fenetre as _;
            let (mut souris, mut cadre) = (POINT { x: 0, y: 0 }, RECT { left: 0, top: 0, right: 0, bottom: 0 });
            // SAFETY : simples lectures ; une fenêtre fermée fait échouer l'appel, sans autre effet
            let (lu, appuye, echelle) = unsafe {
                let lu = IsWindowVisible(hwnd) != 0
                    && GetCursorPos(&mut souris) != 0
                    && GetWindowRect(hwnd, &mut cadre) != 0;
                let appuye = GetAsyncKeyState(VK_LBUTTON as i32) < 0 || GetAsyncKeyState(VK_RBUTTON as i32) < 0;
                (lu, appuye, GetDpiForWindow(hwnd) as f64 / 96.0)
            };
            if !lu || echelle <= 0.0 {
                continue;
            }
            let tenue = *f.state::<Bureau>().tenue.lock().unwrap_or_else(|e| e.into_inner());
            let appuye = appuye || tenue.is_some();
            promenade.avancer(&f, dt, cadre, echelle, tenue, appuye, dessus && regard < 3.0, souris);
            // Accoudé, il s'est déjà placé lui-même, le long de la barre des tâches
            if let Some((dx, dy)) = tenue.filter(|_| !promenade.promeneur.actif()) {
                ecran::placer(fenetre, souris.x - dx, souris.y - dy);
            }
            // Bouton enfoncé : un déplacement est en cours (d'elle, ou de quelque chose qui passe au-dessus)
            if appuye {
                vue = None;
                continue;
            }
            let (x, y) = ((souris.x - cadre.left) as f64 / echelle, (souris.y - cadre.top) as f64 / echelle);
            let touche = f.state::<Bureau>().masque.lock().unwrap_or_else(|e| e.into_inner()).touche(x, y);
            if touche != dessus && f.set_ignore_cursor_events(!touche).is_ok() {
                dessus = touche;
                let _ = f.emit_to(PERSONNAGE, "survol", touche);
            }
            // Un modèle 3D suit la souris des yeux : 8 fois par seconde suffisent
            regard += dt;
            if regard > 0.12 && vue != Some((souris.x, souris.y)) {
                (vue, regard) = (Some((souris.x, souris.y)), 0.0);
                let bureau = f.state::<Bureau>();
                let en_3d = bureau.choix.lock().unwrap_or_else(|e| e.into_inner()).en_3d();
                if en_3d {
                    let _ = f.emit_to(PERSONNAGE, "souris", (x, y));
                }
            }
            let position = (cadre.left, cadre.top);
            stable = if position == precedente { stable + dt } else { 0.0 };
            precedente = position;
            if stable > 1.0
                && position != ecrite
                && !promenade.promeneur.actif() // sinon, le disque écrirait à chaque pas
                && fs::write(&fichier, format!("[{},{}]", position.0, position.1)).is_ok()
            {
                ecrite = position;
            }
        }
    });
    Ok(())
}

/// Le lien entre la promenade, la vraie fenêtre et la page.
struct Promenade {
    fenetre: isize,
    promeneur: Promeneur,
    monde: Monde,
    age_monde: f64,
    porte: bool,
    trace: Trace,
    geste: Option<Geste>,
    excuse: Option<&'static str>,
    plafond: i32,
}

impl Promenade {
    fn new(fenetre: isize) -> Self {
        let graine = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        Promenade {
            fenetre,
            promeneur: Promeneur::new(graine),
            monde: Monde::default(),
            age_monde: f64::INFINITY,
            porte: false,
            trace: Trace::default(),
            geste: None,
            excuse: None,
            plafond: 0,
        }
    }

    #[expect(clippy::too_many_arguments)]
    fn avancer(
        &mut self,
        f: &WebviewWindow,
        dt: f64,
        cadre: RECT,
        echelle: f64,
        prise: Option<(i32, i32)>,
        appuye: bool,
        retenu: bool,
        souris: POINT,
    ) {
        let tenue = prise.is_some();
        self.trace.noter(dt, souris.x.into(), souris.y.into());
        let bureau = f.state::<Bureau>();
        let mode = bureau.choix.lock().unwrap_or_else(|e| e.into_inner()).mode();
        let r = *bureau.reperes.lock().unwrap_or_else(|e| e.into_inner());
        let g = Gabarit {
            pieds: r.pieds * echelle,
            siege: r.siege * echelle,
            prise: r.prise * echelle,
            taille: (r.pieds - r.tete) * echelle,
            allure: r.allure * echelle,
        };
        if g.taille < 1.0 {
            // Un dessin, ou un modèle 3D qui se prépare : pas de promenade
            self.promeneur.changer_mode(Mode::Simple);
            self.porte = tenue;
            annonces::est_prete(true);
            return;
        }
        let p = &mut self.promeneur;
        let milieu = f64::from(cadre.left + cadre.right) / 2.0;
        if !p.actif() {
            p.placer(milieu, f64::from(cadre.top), &g);
        }
        p.changer_mode(mode);
        if mode != Mode::Simple {
            self.age_monde += dt;
            if self.age_monde > 0.15 {
                (self.monde, self.age_monde) = (ecran::lire(self.fenetre), 0.0);
                // La barre des tâches est « toujours devant », elle aussi : un clic dessus lui cacherait les jambes
                if p.actif() && p.au_sol() && !self.monde.plein_ecran {
                    ecran::devant_la_barre(self.fenetre);
                }
            } else {
                ecran::rafraichir(&mut self.monde);
            }
        }
        // On la prend à la souris, puis on la lâche
        if mode == Mode::Tete {
            self.porte = tenue;
            if let Some((dx, _)) = prise {
                p.glisser(f64::from(souris.x - dx) + f64::from(cadre.right - cadre.left) / 2.0, &self.monde, &g);
            }
        } else if tenue != self.porte {
            self.porte = tenue;
            if tenue {
                p.saisir();
            } else {
                p.lancer(&self.monde, &g, self.trace.vitesse(), echelle);
            }
        }
        if !self.monde.plein_ecran {
            let instantane = f.state::<Vue>().instantane();
            let moment = Moment {
                grave: matches!(instantane.etat.etat, "attention" | "alerte" | "deconnecte"),
                sieste: instantane.etat.etat == "repos",
                retenu,
                en_scene: annonces::en_scene(),
                personne: !appuye && ecran::inactivite() > 4.0,
                souris: souris.x.into(),
            };
            match p.pas(dt, &self.monde, &g, moment) {
                Some(Farce::Reduire(id)) => ecran::reduire(id),
                Some(Farce::Glisser(id, x)) => ecran::glisser(id, x),
                None => {}
            }
        }
        if p.actif() {
            let x = (p.x - f64::from(cadre.right - cadre.left) / 2.0).round() as i32;
            let y = p.haut(&g).round() as i32;
            if (x, y) != (cadre.left, cadre.top) {
                ecran::placer(self.fenetre, x, y);
            }
        }
        // La page ne reçoit que ce qui change
        let geste = p.geste();
        if self.geste != Some(geste) && f.emit_to(PERSONNAGE, "geste", geste).is_ok() {
            self.geste = Some(geste);
        }
        annonces::est_prete(p.pret()); // après son geste : la page doit savoir qu'elle s'est arrêtée
        if p.se_fache() {
            let _ = f.emit_to(PERSONNAGE, "fachee", ());
        }
        let excuse = p.excuse();
        if excuse != self.excuse {
            self.excuse = excuse;
            if let Some(excuse) = excuse {
                let _ = f.emit_to(PERSONNAGE, "excuse", excuse);
            }
        }
        // Tout en haut de l'écran, la bulle descend pour rester lisible
        let haut = self.monde.ecrans.iter().map(|e| e.cadre).find(|c| c.gauche <= milieu && milieu < c.droite);
        let cache = haut.map_or(0.0, |c| (c.haut - f64::from(cadre.top)).max(0.0) / echelle);
        let plafond = if p.actif() { cache.round() as i32 } else { 0 };
        if plafond != self.plafond && f.emit_to(PERSONNAGE, "plafond", plafond).is_ok() {
            self.plafond = plafond;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_personnage_du_menu_est_dessine() {
        let pages = concat!(env!("CARGO_MANIFEST_DIR"), "/../pages/js");
        let liste = fs::read_to_string(format!("{pages}/personnage.js")).unwrap();
        for (cle, _) in PERSONNAGES {
            assert!(liste.contains(&format!("\"./personnages/{cle}.js\"")), "{cle}");
            assert!(fs::exists(format!("{pages}/personnages/{cle}.js")).unwrap(), "{cle}");
        }
    }

    #[test]
    fn choix_du_menu() {
        let mut choix: Choix = serde_json::from_str(r#"{"personnage":"aurelie","taille":3}"#).unwrap();
        assert!(choix.coche("taille-3") && Choix::default().coche("taille-4"));
        assert!(choix.appliquer("miku") && choix.appliquer("taille-12") && !choix.appliquer("quitter"));
        assert!(!choix.appliquer("taille-9") && !choix.appliquer("taille-"));
        let coches = |choix: &Choix| {
            let ids = PERSONNAGES.iter().map(|p| p.0.to_owned()).chain(TAILLES.map(cle_taille));
            ids.chain(PIEDS.iter().map(|p| p.0.to_owned())).filter(|id| choix.coche(id)).collect::<Vec<_>>()
        };
        assert_eq!(coches(&choix), ["miku", "taille-12", "pieds-normal"]);
        // La taille et l'écart des pieds sont propres à chacun
        assert!(!choix.en_3d() && choix.appliquer("modele:A") && choix.appliquer("pieds-ecartes") && choix.en_3d());
        assert_eq!(coches(&choix), ["taille-3", "pieds-ecartes"]);
        assert!(choix.appliquer("modele:B"));
        assert_eq!((choix.pieds(), choix.pieds.get("modele:A")), (0, Some(&2)));
        // Les modes ne servent qu'aux modèles 3D
        assert_eq!(choix.mode(), Mode::Simple);
        assert!(choix.appliquer("mode-aventure") && choix.coche("mode-aventure") && !choix.coche("mode-simple"));
        assert_eq!(choix.mode(), Mode::Aventure);
        assert!(choix.appliquer("gabie"));
        assert_eq!(choix.mode(), Mode::Simple);
        assert!(choix.appliquer("miku") && choix.taille() == 12);
        // La lueur : allumée pour qui a un choix.json d'avant, puis retenue
        assert!(choix.coche(LUEUR) && choix.appliquer(LUEUR) && !choix.coche(LUEUR));
        let mut relu: Choix = serde_json::from_str(&serde_json::to_string(&choix).unwrap()).unwrap();
        assert!(!relu.lueur && relu.appliquer(LUEUR) && relu.lueur);
    }

    #[test]
    fn la_plus_grande_taille_tient_dans_l_ecran() {
        for (place, attendue) in [(1032.0, 13), (680.0, 8), (100.0, 2), (f64::MAX, u32::MAX)] {
            assert_eq!(taille_max(place), attendue, "{place}");
        }
    }

    #[test]
    fn la_page_laisse_la_meme_place_a_la_bulle() {
        let css = include_str!("../../pages/compagnon.css");
        assert!(css.contains(&format!("height: calc(100vh - {HAUTEUR_BULLE}px)")));
        assert!(css.contains(&format!("width: calc((100vh - {HAUTEUR_BULLE}px) * {LARGEUR_3D})")));
    }

    #[test]
    fn le_masque_suit_les_pixels() {
        let m = Masque { x: 10.0, y: 20.0, cellule: 3.0, lignes: vec!["010".into(), "111".into()] };
        for (x, y, attendu) in [
            (14.0, 21.0, true),
            (11.0, 21.0, false),
            (11.0, 24.0, true),
            (9.0, 24.0, false),
            (14.0, 19.0, false),
            (20.0, 24.0, false),
            (14.0, 27.0, false),
        ] {
            assert_eq!(m.touche(x, y), attendu, "{x},{y}");
        }
        assert!(!Masque::default().touche(0.0, 0.0)); // avant la première image, rien n'est cliquable
    }
}
