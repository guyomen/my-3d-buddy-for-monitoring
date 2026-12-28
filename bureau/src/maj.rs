//! Prévenir qu'une nouvelle version est sortie. Rien ne s'installe tout seul.
use crate::moniteur::Vue;
use tauri::menu::MenuItem;
use tauri::{AppHandle, Wry};

/// Sa ligne dans le menu.
pub const LIGNE: &str = "maj";

pub fn demarrer(_vue: Vue, _ligne: MenuItem<Wry>) {}

/// Un clic sur sa ligne.
pub fn choisir(_app: &AppHandle) {}
