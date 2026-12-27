//! Le personnage flottant, la fenêtre des mesures, l'icône près de l'horloge.
use crate::capteurs;
use crate::moniteur::{Historique, Instantane, Vue};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, sync::Mutex, time::Duration};
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    App, AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Wry,
};
use tauri_plugin_autostart::ManagerExt;
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowRect, IsWindowVisible, MB_ICONINFORMATION, MessageBoxW,
};
use windows_sys::w;

const PERSONNAGE: &str = "personnage";
const MESURES: &str = "mesures";
/// Les mêmes clés que dans js/personnage.js. Le premier est celui d'origine.
const PERSONNAGES: [(&str, &str); 3] =
    [("gabie", "Gabie, la petite vigie"), ("aurelie", "Aurélie, la méduse"), ("miku", "Mini Miku")];
const LARGEUR_MIN: f64 = 270.0; // la bulle doit rester lisible avec un petit personnage
const HAUTEUR_BULLE: f64 = 165.0;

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

#[derive(Clone, Serialize)]
pub struct Reglages {
    taille: f64,
    erreur: Option<String>,
}

pub struct Bureau {
    dossier: PathBuf,
    reglages: Reglages,
    masque: Mutex<Masque>,
    menu: Menu<Wry>,
    demarrage: CheckMenuItem<Wry>,
    personnages: Vec<(&'static str, CheckMenuItem<Wry>)>,
    personnage: Mutex<&'static str>,
}

#[derive(Serialize)]
pub struct Affichage {
    #[serde(flatten)]
    instantane: Instantane,
    personnage: &'static str,
}

// ---------------------------------------------------------------- commandes appelées par les pages

#[tauri::command]
pub fn etat(vue: State<'_, Vue>, bureau: State<'_, Bureau>) -> Affichage {
    let personnage = *bureau.personnage.lock().unwrap_or_else(|e| e.into_inner());
    Affichage { instantane: vue.instantane(), personnage }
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
pub fn deplacer(window: WebviewWindow) -> tauri::Result<()> {
    window.start_dragging()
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
                    let texte =
                        w!("Je ne peux pas le relancer : sa tâche planifiée est introuvable, ou refusée par Windows. \
                        Dans LibreHardwareMonitor, cochez Options > Run On Windows Startup.");
                    // SAFETY : deux textes constants, et pas de fenêtre parente
                    unsafe { MessageBoxW(std::ptr::null_mut(), texte, w!("Vigie"), MB_ICONINFORMATION) };
                }
            });
        }
        "reglages" => {
            let fichier = app.state::<Bureau>().dossier.join("config.toml");
            let _ = std::process::Command::new("notepad.exe").arg(fichier).spawn();
        }
        "quitter" => app.exit(0),
        _ => changer_de_personnage(&app.state::<Bureau>(), id),
    }
}

/// Les pages le voient à leur prochaine lecture de l'état, dans la seconde.
fn changer_de_personnage(bureau: &Bureau, id: &str) {
    let Some((cle, _)) = PERSONNAGES.iter().find(|(cle, _)| *cle == id) else { return };
    *bureau.personnage.lock().unwrap_or_else(|e| e.into_inner()) = cle;
    for (autre, ligne) in &bureau.personnages {
        let _ = ligne.set_checked(autre == cle);
    }
    let _ = fs::write(bureau.dossier.join("personnage.txt"), cle);
}

pub fn installer(app: &mut App, dossier: PathBuf, taille: f64, erreur: Option<String>) -> tauri::Result<()> {
    let ligne = |id: &str, texte: &str| MenuItem::with_id(app, id, texte, true, None::<&str>);
    let actif = app.autolaunch().is_enabled().unwrap_or(false);
    let demarrage = CheckMenuItem::with_id(app, "demarrage", "Lancer avec Windows", true, actif, None::<&str>)?;
    let garde = fs::read_to_string(dossier.join("personnage.txt")).unwrap_or_default();
    let choisi = PERSONNAGES.iter().find(|(cle, _)| *cle == garde.trim()).unwrap_or(&PERSONNAGES[0]).0;
    let mut personnages = vec![];
    for (cle, nom) in PERSONNAGES {
        personnages.push((cle, CheckMenuItem::with_id(app, cle, nom, true, cle == choisi, None::<&str>)?));
    }
    let lignes: Vec<_> = personnages.iter().map(|(_, ligne)| ligne as &dyn IsMenuItem<Wry>).collect();
    let menu = Menu::with_items(
        app,
        &[
            &ligne("mesures", "Voir les mesures")?,
            &ligne("visible", "Montrer ou cacher le personnage")?,
            &Submenu::with_items(app, "Personnage", true, &lignes)?,
            &demarrage,
            &ligne("capteurs", "Relancer LibreHardwareMonitor")?,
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
        reglages: Reglages { taille, erreur },
        masque: Mutex::default(),
        menu,
        demarrage,
        personnages,
        personnage: Mutex::new(choisi),
    });

    let f = WebviewWindowBuilder::new(app, PERSONNAGE, WebviewUrl::App("compagnon.html".into()))
        .title("Personnage de la vigie")
        .inner_size((64.0 * taille).max(LARGEUR_MIN), 64.0 * taille + HAUTEUR_BULLE)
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
    suivre_souris(f, dossier.join("position.json"), position)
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

/// Windows ne sait pas laisser passer les clics au pixel près dans une page web : on regarde où est la souris, et la
/// fenêtre entière devient cliquable ou traversable selon qu'elle est sur le personnage ou à côté.
fn suivre_souris(f: WebviewWindow, fichier: PathBuf, mut ecrite: (i32, i32)) -> tauri::Result<()> {
    let fenetre = f.hwnd()?.0 as isize;
    std::thread::spawn(move || {
        let (mut dessus, mut precedente, mut stable) = (false, ecrite, 0);
        loop {
            std::thread::sleep(Duration::from_millis(40));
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
            // Bouton enfoncé : un déplacement est en cours (d'elle, ou de quelque chose qui passe au-dessus)
            if !lu || appuye || echelle <= 0.0 {
                continue;
            }
            let (x, y) = ((souris.x - cadre.left) as f64 / echelle, (souris.y - cadre.top) as f64 / echelle);
            let touche = f.state::<Bureau>().masque.lock().unwrap_or_else(|e| e.into_inner()).touche(x, y);
            if touche != dessus && f.set_ignore_cursor_events(!touche).is_ok() {
                dessus = touche;
                let _ = f.emit_to(PERSONNAGE, "survol", touche);
            }
            let position = (cadre.left, cadre.top);
            stable = if position == precedente { stable + 1 } else { 0 };
            precedente = position;
            if stable == 25
                && position != ecrite
                && fs::write(&fichier, format!("[{},{}]", position.0, position.1)).is_ok()
            {
                ecrite = position;
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_personnage_du_menu_est_dessine() {
        let pages = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/vigie/static/js");
        let liste = fs::read_to_string(format!("{pages}/personnage.js")).unwrap();
        for (cle, _) in PERSONNAGES {
            assert!(liste.contains(&format!("\"./personnages/{cle}.js\"")), "{cle}");
            assert!(fs::exists(format!("{pages}/personnages/{cle}.js")).unwrap(), "{cle}");
        }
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
