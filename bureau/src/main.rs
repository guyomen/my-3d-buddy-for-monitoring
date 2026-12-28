#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! La vigie de bureau : un personnage flottant qui surveille le PC.
mod capteurs;
mod config;
mod ecran;
mod etat;
mod fenetres;
mod led;
mod memoire;
mod modeles;
mod moniteur;
mod phrases;
mod promenade;

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        // Relancée alors qu'elle tourne déjà (peut-être cachée) : elle se montre
        .plugin(tauri_plugin_single_instance::init(|app, _, _| fenetres::montrer(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .invoke_handler(tauri::generate_handler![
            fenetres::etat,
            fenetres::historique,
            fenetres::reglages,
            fenetres::silhouette,
            fenetres::reperes,
            fenetres::deplacer,
            fenetres::mesures,
            fenetres::modele,
            fenetres::menu
        ])
        .on_menu_event(|app, e| fenetres::choix(app, e.id().as_ref()))
        .setup(|app| {
            let dossier = app.path().config_dir()?.join("Vigie");
            let (cfg, erreur) = config::charger(&dossier);
            let moniteur = moniteur::Moniteur::new(cfg.clone(), Box::new(memoire::Windows::new()));
            app.manage(moniteur.vue.clone());
            if cfg.led.active {
                led::demarrer(cfg.clone(), moniteur.vue.clone());
            }
            moniteur.demarrer();
            fenetres::installer(app, dossier, erreur)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("la vigie n'a pas pu démarrer");
}
