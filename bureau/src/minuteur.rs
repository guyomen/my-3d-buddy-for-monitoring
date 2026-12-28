//! Les minuteurs et le rappel de pause.
use crate::moniteur::Vue;
use tauri::menu::Submenu;
use tauri::{AppHandle, Manager, Wry};

pub fn demarrer(_vue: Vue) {}

/// Son sous-menu.
pub fn menu<M: Manager<Wry>>(app: &M) -> tauri::Result<Submenu<Wry>> {
    Submenu::new(app, "Minuteur", true)
}

/// `false` si cette ligne du menu n'est pas à lui.
pub fn choisir(_app: &AppHandle, _id: &str) -> bool {
    false
}

/// Aussi par la ligne de commande : `Vigie.exe --minuteur 20 "les pâtes"`. `texte` peut être vide.
pub fn lancer(_app: &AppHandle, _minutes: f64, _texte: &str) {}
