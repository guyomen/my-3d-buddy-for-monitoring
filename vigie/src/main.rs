#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! La vigie de bureau : un personnage flottant qui surveille le PC.
mod annonces;
mod audit;
mod bilan;
mod capteurs;
mod choix;
mod commun;
mod config;
mod console;
mod danses;
mod ecran;
mod etat;
mod fan_window;
mod fans;
mod fenetres;
mod ia;
mod inventaire;
mod led;
mod maj;
mod memoire;
mod menu;
mod minuteur;
mod modeles;
mod monde;
mod moniteur;
mod phrases;
mod promenade;
mod reglages;
mod serveur;
mod suivi;
mod telephone;

use tauri::Manager;

/// `--essai dossier` : une seconde vigie, avec ses propres réglages, à côté de la vraie. Absent de la version publiée.
fn dossier_d_essai(arguments: &[String]) -> Option<std::path::PathBuf> {
    let place = arguments.iter().position(|a| a == "--essai").filter(|_| cfg!(debug_assertions))?;
    arguments.get(place + 1).map(Into::into)
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    // Avant tout le reste : ce second processus ne doit ni ouvrir de vigie, ni parler à celle qui tourne
    if arguments.get(1).is_some_and(|a| a == fans::GUARD) {
        std::process::exit(fans::guard(&arguments[2..]));
    }
    if let Some(texte) = console::reponse(&arguments) {
        return console::ecrire(&texte);
    }
    let essai = dossier_d_essai(&arguments);
    let mut vigie = tauri::Builder::default();
    if essai.is_none() {
        // Relancée alors qu'elle tourne déjà : elle transmet ce qu'on lui demande, ou se montre si on l'avait cachée
        vigie = vigie.plugin(tauri_plugin_single_instance::init(|app, arguments, _| {
            if annonces::est_commande(&arguments) {
                annonces::executer(&arguments);
            } else {
                fenetres::montrer(app);
            }
        }));
    }
    vigie
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .invoke_handler(tauri::generate_handler![
            fenetres::etat,
            fenetres::historique,
            fenetres::silhouette,
            fenetres::reperes,
            fenetres::deplacer,
            fenetres::lacher,
            fenetres::mesures,
            fenetres::modele,
            fenetres::danse,
            fenetres::musique,
            fenetres::danse_finie,
            fenetres::menu,
            audit::faire_audit,
            audit::ouvrir_audit,
            audit::ia_choisie,
            audit::expliquer_audit,
            reglages::lire_reglages,
            reglages::enregistrer_reglages,
            reglages::ouvrir_config,
            reglages::tester_led,
            reglages::modeles_ia,
            fan_window::open_fans,
            fan_window::read_fans,
            fan_window::fan_state,
            fan_window::choose_fan_mode,
            fan_window::save_fans,
            telephone::lire_telephone,
            telephone::activer_telephone,
            telephone::changer_code,
            telephone::repondre
        ])
        .on_menu_event(|app, e| menu::clic(app, e.id().as_ref()))
        .setup(move |app| {
            if essai.is_none() && annonces::est_commande(&arguments) {
                std::process::exit(0); // aucune vigie ouverte : on l'a peut-être quittée exprès
            }
            let dossier = match essai {
                Some(dossier) => dossier,
                None => app.path().config_dir()?.join("Vigie"),
            };
            let (cfg, erreur) = config::charger(&dossier);
            let moniteur = moniteur::Moniteur::new(cfg, Box::new(memoire::Windows::new()));
            app.manage(moniteur.vue.clone());
            led::demarrer(moniteur.vue.clone());
            let vue = moniteur.vue.clone();
            moniteur.demarrer();
            fenetres::installer(app, dossier.clone(), erreur)?;
            fans::start(app.handle().clone(), vue.clone());
            telephone::demarrer(app.handle(), &dossier);
            annonces::demarrer(app.handle());
            annonces::executer(&arguments);
            bilan::demarrer(vue.clone());
            minuteur::demarrer(vue);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("la vigie n'a pas pu démarrer")
        .run(|_, evenement| {
            if let tauri::RunEvent::Exit = evenement {
                fans::quit();
                ia::quitter();
            }
        });
}
