//! Le personnage flottant et la fenêtre des mesures : leur création, leur taille, et ce que les pages demandent.
use crate::choix::{Choix, TAILLES};
use crate::commun::ouvrir;
use crate::config::Sons;
use crate::menu::{self, Menu};
use crate::moniteur::{Historique, Instantane, Vue};
use crate::promenade::Mode;
use crate::suivi::{self, Masque, Reperes};
use crate::{danses, ecran, fans, maj, modeles};
use serde::Serialize;
use std::{path::PathBuf, sync::Mutex};
use tauri::ipc::Response;
use tauri::{
    App, AppHandle, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

pub const PERSONNAGE: &str = "personnage";
const MESURES: &str = "mesures";
const LARGEUR_3D: f64 = 1.4; // pour une hauteur de 1 ; la même que dans compagnon.css
const LARGEUR_MIN: f64 = 270.0; // la bulle doit rester lisible avec un petit personnage
const HAUTEUR_BULLE: f64 = 165.0; // la même que dans compagnon.css

pub struct Bureau {
    /// Où sont config.toml et le reste : %APPDATA%\Vigie.
    pub dossier: PathBuf,
    /// Ce qui a empêché de lire config.toml au démarrage, tant que personne ne l'a corrigé.
    pub erreur: Mutex<Option<String>>,
    pub masque: Mutex<Masque>,
    pub reperes: Mutex<Reperes>,
    /// On la tient à la souris : où, à partir du coin de sa fenêtre.
    pub tenue: Mutex<Option<(i32, i32)>>,
    pub menu: Menu,
    pub choix: Mutex<Choix>,
}

impl Bureau {
    pub fn dossier_modeles(&self) -> PathBuf {
        self.dossier.join("personnages")
    }

    pub fn dossier_danses(&self) -> PathBuf {
        self.dossier.join("danses")
    }

    /// Pour danser, une tête accoudée se lève : elle se tient sur la barre des tâches, comme une promeneuse arrêtée.
    pub fn mode(&self) -> Mode {
        let mode = ouvrir(&self.choix).mode();
        if mode == Mode::Tete && danses::en_cours() { Mode::Souris } else { mode }
    }
}

#[derive(Serialize)]
struct Danse {
    #[serde(flatten)]
    danse: danses::Danse,
    /// De combien la musique part après la danse, en secondes.
    calage: f64,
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
    danse: Option<Danse>,
    /// Un programme est en plein écran.
    jeu: bool,
    cachee: bool,
    erreur: Option<String>,
    /// En secondes : quand ils changent, les courbes sont à relire.
    intervalle: f64,
    duree: f64,
}

// ---------------------------------------------------------------- commandes appelées par les pages

#[tauri::command]
pub fn etat(app: AppHandle, vue: State<'_, Vue>, bureau: State<'_, Bureau>) -> Affichage {
    let visible = app.get_webview_window(PERSONNAGE).and_then(|f| f.is_visible().ok());
    let tete = bureau.mode() == Mode::Tete;
    let (choix, cfg) = (ouvrir(&bureau.choix), vue.cfg());
    let danse = danses::actuelle().map(|danse| Danse { calage: f64::from(choix.calage(&danse.nom)) / 10.0, danse });
    Affichage {
        instantane: vue.instantane(),
        personnage: choix.personnage.clone(),
        pieds: choix.pieds(),
        lueur: choix.lueur,
        tete,
        sons: cfg.sons,
        danse,
        jeu: ecran::plein_ecran(),
        cachee: visible == Some(false),
        erreur: ouvrir(&bureau.erreur).clone(),
        intervalle: cfg.capteurs.intervalle,
        duree: cfg.capteurs.duree(),
    }
}

/// Le fichier .vrm, en octets.
#[tauri::command]
pub async fn modele(nom: String, bureau: State<'_, Bureau>) -> Result<Response, String> {
    modeles::lire(&bureau.dossier_modeles(), &nom).map(Response::new)
}

/// Le fichier .vmd, en octets.
#[tauri::command]
pub async fn danse(nom: String, bureau: State<'_, Bureau>) -> Result<Response, String> {
    danses::lire(&bureau.dossier_danses(), &nom).map(Response::new)
}

/// Sa musique, en octets ; rien si elle n'en a pas.
#[tauri::command]
pub async fn musique(nom: String, bureau: State<'_, Bureau>) -> Result<Response, String> {
    danses::lire_musique(&bureau.dossier_danses(), &nom).map(Response::new)
}

#[tauri::command]
pub fn danse_finie(numero: u32) {
    danses::finie(numero);
}

#[tauri::command]
pub fn historique(vue: State<'_, Vue>) -> Historique {
    vue.historique()
}

#[tauri::command]
pub fn silhouette(masque: Masque, bureau: State<'_, Bureau>) {
    *ouvrir(&bureau.masque) = masque;
}

#[tauri::command]
pub fn reperes(reperes: Reperes, bureau: State<'_, Bureau>) {
    *ouvrir(&bureau.reperes) = reperes;
}

#[tauri::command]
pub fn deplacer(window: WebviewWindow, bureau: State<'_, Bureau>) -> tauri::Result<()> {
    // C'est `suivre` qui la déplace. Pas start_dragging() : lâchée trop vite, la fenêtre se croit encore en déplacement, et
    // refuse tous les suivants (tao 0.38)
    let (souris, coin) = (window.cursor_position()?.cast::<i32>(), window.outer_position()?);
    *ouvrir(&bureau.tenue) = Some((souris.x - coin.x, souris.y - coin.y));
    Ok(())
}

/// La page le sait mieux que nous : l'état du bouton est caché quand un programme administrateur est devant.
#[tauri::command]
pub fn lacher(bureau: State<'_, Bureau>) {
    *ouvrir(&bureau.tenue) = None;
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
    bureau.menu.remplir(window.app_handle(), &bureau)?; // un modèle ou une danse a pu être retiré de son dossier
    bureau.menu.montrer(&window)
}

// ---------------------------------------------------------------- les fenêtres et leur taille

pub fn montrer(app: &AppHandle) {
    if let Some(f) = app.get_webview_window(PERSONNAGE) {
        let _ = f.show();
    }
}

pub fn ouvrir_mesures(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { mesures(app).await });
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
pub fn redimensionner(f: &WebviewWindow, taille: u32) -> tauri::Result<()> {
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
    let choix = Choix::lire(&dossier);
    let menu = Menu::new(app, &choix, fans::available(&app.state::<Vue>().cfg()))?;
    menu::installer_icone(app, &menu)?;
    let (taille, version) = (dimensions(choix.taille(), app.primary_monitor()?.as_ref()), menu.version.clone());
    app.manage(Bureau {
        dossier: dossier.clone(),
        erreur: Mutex::new(erreur),
        masque: Mutex::default(),
        reperes: Mutex::default(),
        tenue: Mutex::new(None),
        menu,
        choix: Mutex::new(choix),
    });
    let bureau = app.state::<Bureau>();
    bureau.menu.remplir(app.handle(), &bureau)?;
    maj::demarrer(app.state::<Vue>().inner().clone(), version);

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
    let position = suivi::placer(&f, &dossier)?;
    f.set_ignore_cursor_events(true)?;
    f.show()?;
    suivi::suivre(f, &dossier, position)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
