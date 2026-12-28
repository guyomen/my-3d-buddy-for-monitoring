//! La fenêtre des réglages.
use crate::fenetres::Bureau;
use tauri::{AppHandle, Manager};

pub fn ouvrir(app: &AppHandle) {
    let fichier = app.state::<Bureau>().dossier.join("config.toml");
    let _ = std::process::Command::new("notepad.exe").arg(fichier).spawn();
}
