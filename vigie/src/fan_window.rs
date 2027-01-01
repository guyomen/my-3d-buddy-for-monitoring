//! The "Mes ventilateurs" window: where the fans sit and which ones the vigie drives. It sends nothing to the hardware:
//! it writes config.toml, and fans.rs does the rest.
use crate::capteurs::Commande;
use crate::choix::{BIOS, VENTILATEURS};
use crate::commun::ouvrir;
use crate::config::{self, Config, PLACES, Place, Ventilateur};
use crate::fans;
use crate::fenetres::Bureau;
use crate::menu;
use crate::moniteur::Vue;
use crate::reglages::{self, ecrire, keep_line_ends, nombre, texte_actuel};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, Value};

const WINDOW: &str = "ventilateurs";

/// What config.toml says now.
#[derive(Deserialize, Serialize)]
pub struct Setup {
    places: Vec<Place>,
    driven: Vec<Ventilateur>,
    /// Why config.toml cannot be read: what is shown is then what the vigie is using.
    error: Option<String>,
}

/// A fan the window asks the vigie to drive. Its name and kind follow from the places that use it.
#[derive(Deserialize)]
pub struct Driven {
    commande: String,
    minimum: f64,
    arret: bool,
}

/// What the window shows live.
#[derive(Serialize)]
pub struct Live {
    mode: &'static str,
    available: bool,
    /// `false`: no reading, or an old one, and then no figure at all.
    readings: bool,
    cpu: Option<f64>,
    gpu: Option<f64>,
    gpu_rpm: Option<f64>,
    commands: Vec<Command>,
    /// For the page of readings, which only shows them.
    places: Vec<Place>,
}

#[derive(Serialize)]
struct Command {
    id: String,
    name: String,
    rpm: Option<f64>,
    /// In %; none when the BIOS decides.
    value: Option<f64>,
}

// ---------------------------------------------------------------- the window and its commands

pub fn open(app: &AppHandle) {
    let app = app.clone();
    // Like the other windows: on Windows, creating one from synchronous code freezes the application
    tauri::async_runtime::spawn(async move {
        if let Err(e) = show(&app) {
            eprintln!("fan window: {e}");
        }
    });
}

fn show(app: &AppHandle) -> tauri::Result<()> {
    if let Some(f) = app.get_webview_window(WINDOW) {
        f.unminimize()?;
        return f.set_focus();
    }
    WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("fans.html".into()))
        .title("Mes ventilateurs")
        .inner_size(600.0, 820.0)
        .min_inner_size(380.0, 400.0)
        .center()
        .always_on_top(true) // like the character, which would hide it otherwise
        .build()?;
    Ok(())
}

#[tauri::command]
pub fn open_fans(app: AppHandle) {
    open(&app);
}

#[tauri::command]
pub fn read_fans(vue: State<'_, Vue>, bureau: State<'_, Bureau>) -> Setup {
    let (cfg, error) = match texte_actuel(&bureau.dossier).and_then(|text| config::lire(&text)) {
        Ok(cfg) => (cfg, None),
        Err(e) => (vue.cfg(), Some(e)),
    };
    Setup { places: cfg.emplacements, driven: cfg.ventilateurs, error }
}

#[tauri::command]
pub fn fan_state(vue: State<'_, Vue>, bureau: State<'_, Bureau>) -> Live {
    let mode = ouvrir(&bureau.choix).ventilation();
    let mode = VENTILATEURS.iter().find(|v| v.2 == mode).map_or(BIOS, |v| v.0);
    let (cfg, snapshot) = (vue.cfg(), vue.instantane());
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    // The monitor keeps the last reading through a few failures: past that age, it is no longer shown
    let recent = now - snapshot.horodatage() <= (3.0 * cfg.capteurs.intervalle).max(8.0);
    let reading = snapshot.releve.filter(|_| recent);
    let gpu = reading.as_ref().and_then(|r| r.gpu.as_ref());
    Live {
        mode,
        available: fans::available(&cfg),
        readings: reading.is_some(),
        cpu: reading.as_ref().and_then(|r| r.cpu.as_ref()).and_then(|c| c.temperature),
        gpu: gpu.and_then(|g| g.temperature),
        gpu_rpm: gpu.and_then(|g| g.ventilateur),
        commands: reading.as_ref().map_or_else(Vec::new, |r| commands(&r.commandes)),
        places: cfg.emplacements,
    }
}

/// Same path as the menu, so that its tick follows.
#[tauri::command]
pub fn choose_fan_mode(key: String, app: AppHandle) -> Result<(), String> {
    if !VENTILATEURS.iter().any(|v| v.0 == key) {
        return Err(format!("Je ne connais pas ce mode : {key}"));
    }
    menu::choisir(&app, &key);
    Ok(())
}

/// `before`: what the setup started from.
#[tauri::command]
pub fn save_fans(
    before: Setup,
    places: Vec<Place>,
    driven: Vec<Driven>,
    vue: State<'_, Vue>,
    bureau: State<'_, Bureau>,
) -> Result<(), String> {
    let cfg = save(&bureau.dossier, &before, &places, &driven)?;
    reglages::apply(cfg, &vue, &bureau);
    Ok(())
}

/// The commands the window may offer: a graphics card looks after its own fans.
fn commands(all: &[Commande]) -> Vec<Command> {
    let mine: Vec<&Commande> = all.iter().filter(|c| !is_graphics(&c.id)).collect();
    let alike = |c: &Commande| mine.iter().filter(|o| o.name == c.name).count() > 1;
    mine.iter()
        .map(|c| {
            // Two with the same name: their chip tells them apart, and for twin chips their number too
            let twins = mine.iter().any(|o| o.name == c.name && o.chip == c.chip && o.id != c.id);
            let name = match (alike(c), twins) {
                (false, _) => c.name.clone(),
                (true, false) => format!("{} ({})", c.name, c.chip),
                (true, true) => {
                    let number = c.id.split("/control/").next().and_then(|chip| chip.rsplit('/').next());
                    format!("{} ({} {})", c.name, c.chip, number.unwrap_or_default())
                }
            };
            Command { id: c.id.clone(), name, rpm: c.vitesse, value: c.valeur }
        })
        .collect()
}

fn is_graphics(command: &str) -> bool {
    command.starts_with("/gpu")
}

// ---------------------------------------------------------------- the file

/// Nothing is written if the result is not valid.
fn save(folder: &Path, before: &Setup, places: &[Place], driven: &[Driven]) -> Result<Config, String> {
    let unreadable = |e| format!("Je n'écrase pas config.toml, qu'il faut d'abord corriger :\n{e}");
    let old = texte_actuel(folder).map_err(unreadable)?;
    let current = config::lire(&old).map_err(unreadable)?;
    // Corrected in Notepad meanwhile: saving would undo that without a word
    if (&current.emplacements, &current.ventilateurs) != (&before.places, &before.driven) {
        return Err("Les ventilateurs ont changé dans config.toml entre-temps, je n'ai rien écrit. Cliquez sur \
                    « Annuler », puis sur « Configurer », pour repartir du fichier."
            .into());
    }
    let new = edit(&old, places, driven, &current)?;
    let cfg = config::lire(&new)?;
    if new != old || !folder.join("config.toml").exists() {
        ecrire(folder, &new)?;
    }
    Ok(cfg)
}

/// What changes in one table: `None` removes the key.
type Changes = Vec<(&'static str, Option<Value>)>;

/// Only what differs changes: comments, order and other sections stay as the user left them.
fn edit(text: &str, places: &[Place], driven: &[Driven], old: &Config) -> Result<String, String> {
    let uses = |p: &Place, command: &str| p.commande.as_deref() == Some(command);
    let mut asked =
        places.iter().filter_map(|p| p.commande.as_deref()).chain(driven.iter().map(|d| d.commande.as_str()));
    if asked.any(is_graphics) {
        return Err("La carte graphique règle ses ventilateurs toute seule : la vigie n'y touche pas.".into());
    }
    let mut wanted = vec![];
    for d in driven {
        let before = old.ventilateurs.iter().find(|v| v.commande == d.commande);
        let here: Vec<&Place> = places.iter().filter(|p| uses(p, &d.commande)).collect();
        if here.is_empty() && before.is_none() {
            return Err("Un ventilateur à régler n'est placé nulle part : placez-le d'abord sur le schéma.".into());
        }
        let genre = if here.iter().any(|p| p.place == "processeur") {
            "processeur".into()
        } else if here.iter().any(|p| PLACES.iter().any(|(key, _, case)| *case && *key == p.place)) {
            "boitier".into()
        } else {
            before.map_or_else(String::new, |v| v.genre.clone())
        };
        let nom = before.map_or_else(|| name_from(&here), |v| v.nom.clone());
        wanted.push(Ventilateur { commande: d.commande.clone(), nom, genre, minimum: d.minimum, arret: d.arret });
    }

    let mut doc: DocumentMut = text.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    let fans = old.ventilateurs.iter().map(|before| {
        let v = wanted.iter().find(|v| v.commande == before.commande)?;
        let mut changes = Changes::new();
        if v.genre != before.genre {
            changes.push(("genre", Some(v.genre.as_str().into())));
        }
        if v.minimum != before.minimum {
            changes.push(("minimum", Some(nombre(v.minimum))));
        }
        if v.arret != before.arret {
            changes.push(("arret", Some(v.arret.into())));
        }
        Some(changes)
    });
    let new_fans = wanted.iter().filter(|v| old.ventilateurs.iter().all(|o| o.commande != v.commande)).map(|v| {
        let mut table = Table::new();
        table.insert("commande", toml_edit::value(v.commande.as_str()));
        table.insert("nom", toml_edit::value(v.nom.as_str()));
        table.insert("genre", toml_edit::value(v.genre.as_str()));
        table.insert("minimum", Item::Value(nombre(v.minimum)));
        if v.arret {
            table.insert("arret", toml_edit::value(true));
        }
        table
    });
    let mut changed = update(&mut doc, "ventilateurs", fans.collect(), new_fans.collect())?;

    let seats = old.emplacements.iter().map(|before| {
        let p = places.iter().find(|p| p.place == before.place)?;
        let mut changes = Changes::new();
        if p.nombre != before.nombre {
            changes.push(("nombre", Some(p.nombre.into())));
        }
        if p.sens != before.sens {
            changes.push(("sens", p.sens.as_deref().map(Value::from)));
        }
        if p.commande != before.commande {
            changes.push(("commande", p.commande.as_deref().map(Value::from)));
        }
        Some(changes)
    });
    let new_seats = places.iter().filter(|p| old.emplacements.iter().all(|o| o.place != p.place)).map(|p| {
        let mut table = Table::new();
        table.insert("place", toml_edit::value(p.place.as_str()));
        table.insert("nombre", toml_edit::value(p.nombre));
        if let Some(sens) = &p.sens {
            table.insert("sens", toml_edit::value(sens.as_str()));
        }
        if let Some(command) = &p.commande {
            table.insert("commande", toml_edit::value(command.as_str()));
        }
        table
    });
    changed |= update(&mut doc, "emplacements", seats.collect(), new_seats.collect())?;
    Ok(if changed { keep_line_ends(text, doc.to_string()) } else { text.into() })
}

/// "haut et bas", "haut, bas et avant": the name of a new fan.
fn name_from(places: &[&Place]) -> String {
    let names: Vec<&str> =
        PLACES.iter().filter(|(key, ..)| places.iter().any(|p| p.place == *key)).map(|p| p.1).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} et {last}", rest.join(", ")),
        Some((last, _)) => (*last).into(),
        None => String::new(),
    }
}

/// Makes the `[[name]]` tables follow: `kept` has one entry per table, in the file's order (`None`: it goes away), and
/// `added` go after them. `false` if there was nothing to do.
fn update(doc: &mut DocumentMut, name: &str, kept: Vec<Option<Changes>>, added: Vec<Table>) -> Result<bool, String> {
    if added.is_empty() && kept.iter().all(|k| k.as_ref().is_some_and(Vec::is_empty)) {
        return Ok(false);
    }
    let item = doc.entry(name).or_insert_with(|| Item::ArrayOfTables(ArrayOfTables::new()));
    if item.as_array().is_some_and(|a| a.is_empty()) {
        *item = Item::ArrayOfTables(ArrayOfTables::new());
    }
    let Some(tables) = item.as_array_of_tables_mut() else {
        return Err(format!("Je ne sais modifier {name} qu'écrit en tables [[{name}]], une par ventilateur."));
    };
    for (i, changes) in kept.iter().enumerate() {
        let (Some(changes), Some(table)) = (changes, tables.get_mut(i)) else { continue };
        for (key, value) in changes {
            match value {
                Some(value) => set(table, key, value.clone()),
                None => {
                    table.remove(key);
                }
            }
        }
    }
    // From the last one, so that the numbers of the others stay true
    let mut removed = vec![];
    for i in (0..kept.len()).rev().filter(|i| kept[*i].is_none()) {
        removed.push(tables.remove(i));
    }
    for table in removed {
        keep_comment(doc, &table);
    }
    if added.is_empty() {
        return Ok(true);
    }
    // Right after those already there; else at the very end, after the comments that close the file
    let beside = doc[name].as_array_of_tables().and_then(|t| t.iter().last()).and_then(Table::position);
    let position = beside.or_else(|| Some(positions(doc).max().map_or(0, |p| p + 1)));
    let mut closing = String::new();
    if beside.is_none() {
        closing = doc.trailing().as_str().unwrap_or_default().trim_end().to_owned();
        doc.set_trailing("");
    }
    let empty = doc.as_table().iter().all(|(_, item)| item.as_array_of_tables().is_some_and(ArrayOfTables::is_empty));
    let tables = doc[name].as_array_of_tables_mut().expect("made just above");
    for (i, mut table) in added.into_iter().enumerate() {
        let prefix = match i {
            0 if !closing.is_empty() => format!("{closing}\n\n"),
            0 if empty => String::new(),
            _ => "\n".into(),
        };
        table.decor_mut().set_prefix(prefix);
        table.set_position(position);
        tables.push(table);
    }
    Ok(true)
}

/// Like reglages: the comment at the end of the line stays.
fn set(table: &mut Table, key: &str, mut value: Value) {
    match table.get_mut(key).and_then(Item::as_value_mut) {
        Some(old) => {
            *value.decor_mut() = old.decor().clone();
            *old = value;
        }
        None => {
            table.insert(key, Item::Value(value));
        }
    }
}

/// Where each table of the file stands.
fn positions(doc: &DocumentMut) -> impl Iterator<Item = isize> {
    doc.as_table().iter().flat_map(|(_, item)| {
        let one = item.as_table().and_then(Table::position);
        let many = item.as_array_of_tables().into_iter().flat_map(|t| t.iter().filter_map(Table::position));
        one.into_iter().chain(many)
    })
}

/// The comment above a removed table may speak of more than that table: it moves to what follows.
fn keep_comment(doc: &mut DocumentMut, removed: &Table) {
    let comment = removed.decor().prefix().and_then(|p| p.as_str()).unwrap_or_default();
    if !comment.contains('#') {
        return;
    }
    let after = removed.position().and_then(|gone| positions(doc).filter(|p| *p > gone).min());
    let joined = |next: Option<&str>| format!("{comment}{}", next.unwrap_or_default());
    for (_, item) in doc.as_table_mut().iter_mut() {
        let tables: Vec<&mut Table> = match item {
            Item::Table(table) => vec![table],
            Item::ArrayOfTables(tables) => tables.iter_mut().collect(),
            _ => vec![],
        };
        if let Some(table) = tables.into_iter().find(|t| after.is_some() && t.position() == after) {
            let prefix = joined(table.decor().prefix().and_then(|p| p.as_str()));
            table.decor_mut().set_prefix(prefix);
            return;
        }
    }
    let trailing = joined(doc.trailing().as_str());
    doc.set_trailing(trailing);
}

#[cfg(test)]
mod tests;
