use super::*;
use std::fs;
use std::path::PathBuf;

/// A new folder holding this config.toml. Never the real vigie's.
fn folder(name: &str, text: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("vigie-essai-fans-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("config.toml"), text).unwrap();
    folder
}

fn read(folder: &Path) -> String {
    fs::read_to_string(folder.join("config.toml")).unwrap()
}

fn place(key: &str, nombre: i64, sens: Option<&str>, command: Option<&str>) -> Place {
    Place { place: key.into(), nombre, sens: sens.map(Into::into), commande: command.map(Into::into) }
}

fn driven(command: &str, minimum: f64, arret: bool) -> Driven {
    Driven { commande: command.into(), minimum, arret }
}

fn setup(text: &str) -> Setup {
    let cfg = config::lire(text).unwrap_or_default();
    Setup { places: cfg.emplacements, driven: cfg.ventilateurs, error: None }
}

/// The setup starts from the file as it is.
fn save(folder: &Path, places: &[Place], driven: &[Driven]) -> Result<Config, String> {
    super::save(folder, &setup(&read(folder)), places, driven)
}

const C0: &str = "/lpc/a/0/control/0";
const C2: &str = "/lpc/a/0/control/2";
const C3: &str = "/lpc/a/0/control/3";

const MINE: &str = "# my PC\r\n[capteurs]\r\nintervalle = 2 # often\r\n\r\n# measured by hand\r\n[[ventilateurs]]\r\n\
                    commande = \"/lpc/a/0/control/0\"\r\nnom = \"ventirad\"\r\ngenre = \"processeur\"\r\n\
                    minimum = 20 # sure\r\n\r\n# the front one\r\n[[ventilateurs]]\r\n\
                    commande = \"/lpc/a/0/control/3\"\r\nnom = \"façade\"\r\ngenre = \"boitier\"\r\nminimum = 50\r\n\
                    arret = true\r\n\r\n[led]\r\nactive = false\r\n";

#[test]
fn adds_places_and_a_shared_fan_keeping_the_rest() {
    let d = folder("shared", MINE);
    let places = [
        place("haut", 2, Some("sort"), Some(C2)),
        place("bas", 2, Some("entre"), Some(C2)),
        place("processeur", 2, None, Some(C0)),
        place("gpu", 2, None, None),
    ];
    let asked = [driven(C0, 20.0, false), driven(C3, 50.0, true), driven(C2, 25.0, false)];
    let cfg = save(&d, &places, &asked).unwrap();
    assert_eq!(cfg.emplacements, places);
    assert_eq!((cfg.ventilateurs[2].nom.as_str(), cfg.ventilateurs[2].genre.as_str()), ("haut et bas", "boitier"));
    let text = read(&d);
    // Nothing that was there moved; the new tables follow their own
    let (before, after) = MINE.split_at(MINE.find("\r\n[led]").unwrap());
    assert!(text.starts_with(before) && text.contains(after), "{text}");
    assert!(text.find("haut et bas").unwrap() < text.find("[led]").unwrap(), "{text}");
    assert!(!text.replace("\r\n", "").contains('\n'), "{text}");
    // Saving the same again writes the same
    save(&d, &places, &asked).unwrap();
    assert_eq!(read(&d), text);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn changes_only_what_differs() {
    let d = folder("differs", MINE);
    save(&d, &[], &[driven(C0, 20.0, false), driven(C3, 50.0, true)]).unwrap();
    assert_eq!(read(&d), MINE);
    save(&d, &[], &[driven(C0, 30.0, false), driven(C3, 50.0, false)]).unwrap();
    assert_eq!(read(&d), MINE.replace("20 # sure", "30 # sure").replace("arret = true", "arret = false"));
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn unticking_removes_the_table_but_not_the_comments() {
    let d = folder("untick", MINE);
    let cfg = save(&d, &[], &[driven(C3, 50.0, true)]).unwrap();
    assert_eq!(cfg.ventilateurs.len(), 1);
    let text = read(&d);
    assert!(!text.contains("ventirad") && text.contains("# measured by hand") && text.contains("# the front one"));
    // The last one too: its comments stay in the file
    assert!(save(&d, &[], &[]).unwrap().ventilateurs.is_empty());
    let text = read(&d);
    assert!(!text.contains("[[") && text.contains("# measured by hand") && text.contains("# the front one"), "{text}");
    assert!(text.contains("[led]\r\nactive = false") && text.contains("intervalle = 2 # often"), "{text}");
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn places_are_updated_and_removed_in_place() {
    let d = folder("places", config::EXEMPLE);
    let first = [place("haut", 2, Some("sort"), Some(C2)), place("avant", 1, Some("entre"), None)];
    save(&d, &first, &[]).unwrap();
    // A fresh file: the new tables come last, after the commented examples
    let text = read(&d);
    let end = text.strip_prefix(config::EXEMPLE.trim_end()).expect("the example stays as it was");
    assert!(end.trim_start().starts_with("[[emplacements]]"), "{end}");
    let cfg = save(&d, &[place("avant", 3, Some("sort"), Some(C3))], &[]).unwrap();
    assert_eq!(cfg.emplacements, [place("avant", 3, Some("sort"), Some(C3))]);
    let cfg = save(&d, &[place("avant", 3, Some("sort"), None)], &[]).unwrap();
    assert!(cfg.emplacements[0].commande.is_none() && !read(&d).contains("control/3\"\n[["));
    assert!(save(&d, &[], &[]).unwrap().emplacements.is_empty());
    assert_eq!(read(&d).trim_end(), config::EXEMPLE.trim_end());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn the_kind_follows_the_places() {
    let d = folder("kind", MINE);
    let asked = || [driven(C0, 20.0, false), driven(C3, 50.0, false)];
    // The processor wins over a case place; a fan placed nowhere keeps its kind
    let places = [place("processeur", 1, None, Some(C3)), place("arriere", 1, Some("sort"), Some(C3))];
    let cfg = save(&d, &places, &asked()).unwrap();
    assert_eq!((cfg.ventilateurs[0].genre.as_str(), cfg.ventilateurs[1].genre.as_str()), ("processeur", "processeur"));
    let cfg = save(&d, &[place("haut", 1, Some("sort"), Some(C0))], &asked()).unwrap();
    assert_eq!((cfg.ventilateurs[0].genre.as_str(), cfg.ventilateurs[1].genre.as_str()), ("boitier", "processeur"));
    assert_eq!(cfg.ventilateurs[0].nom, "ventirad");
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_refused_value_writes_nothing() {
    let d = folder("refused", MINE);
    let processor = || place("processeur", 1, None, Some(C0));
    let gpu = "/gpu-amd/0/control/0";
    for (places, asked, message) in [
        (vec![processor()], vec![driven(C0, 0.0, false)], "de 1 à 100"),
        (vec![processor()], vec![driven(C0, 20.0, true)], "ne s'arrête jamais"),
        (vec![processor()], vec![driven(C2, 20.0, false)], "placé nulle part"),
        (vec![place("haut", 1, Some("sort"), Some(gpu))], vec![], "toute seule"),
        (vec![], vec![driven(gpu, 30.0, false)], "toute seule"),
        (vec![place("haut", 7, Some("sort"), None)], vec![], "de 1 à 6"),
        (vec![processor(), processor()], vec![], "déjà décrite"),
    ] {
        let error = save(&d, &places, &asked).unwrap_err();
        assert!(error.contains(message), "{error}");
        assert_eq!(read(&d), MINE);
    }
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_file_changed_meanwhile_is_not_overwritten() {
    let started = setup(MINE);
    let asked = || [driven(C0, 25.0, false), driven(C3, 50.0, true)];
    let other = MINE.replace("20 # sure", "45 # sure");
    let removed = &MINE[..MINE.find("# the front one").unwrap()];
    let placed = format!("{MINE}[[emplacements]]\r\nplace = \"gpu\"\r\nnombre = 2\r\n");
    for changed in [other.as_str(), removed, &placed] {
        let d = folder("meanwhile", changed);
        let error = super::save(&d, &started, &[], &asked()).unwrap_err();
        assert!(error.contains("entre-temps"), "{error}");
        assert_eq!(read(&d), changed);
        fs::remove_dir_all(d).unwrap();
    }
    // Another section does not matter, and is kept
    let d = folder("elsewhere", &MINE.replace("intervalle = 2", "intervalle = 3"));
    super::save(&d, &started, &[], &asked()).unwrap();
    assert!(read(&d).contains("intervalle = 3") && read(&d).contains("25 # sure"));
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_broken_file_is_never_overwritten() {
    for broken in ["[seuils\nram = 1", "[[emplacements]]\nplace = \"gauche\"\nnombre = 1"] {
        let d = folder("broken", broken);
        let error = save(&d, &[], &[]).unwrap_err();
        assert!(error.starts_with("Je n'écrase pas"), "{error}");
        assert_eq!(read(&d), broken);
        fs::remove_dir_all(d).unwrap();
    }
}

#[test]
fn a_one_line_list_is_left_alone() {
    let text = "ventilateurs = [{ commande = \"/a/control/0\", nom = \"x\", genre = \"boitier\", minimum = 30 }]\n";
    let d = folder("inline", text);
    save(&d, &[], &[driven("/a/control/0", 30.0, false)]).unwrap();
    assert_eq!(read(&d), text);
    let error = save(&d, &[], &[]).unwrap_err();
    assert!(error.contains("[[ventilateurs]]"), "{error}");
    assert_eq!(read(&d), text);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn command_names_tell_twins_apart() {
    let command = |id: &str, name: &str, chip: &str| Commande {
        id: id.into(),
        name: name.into(),
        chip: chip.into(),
        ..Commande::default()
    };
    let names = |all: &[Commande]| commands(all).into_iter().map(|c| c.name).collect::<Vec<_>>();
    let all = [
        command("/lpc/ite/0/control/0", "Fan #1", "ITE"),
        command("/lpc/ite/0/control/1", "Fan #2", "ITE"),
        command("/gpu-amd/0/control/0", "GPU Fan", "RX"),
    ];
    assert_eq!(names(&all), ["Fan #1", "Fan #2"]); // the graphics card is left out
    let two = [command("/lpc/ite/0/control/0", "Fan #1", "ITE"), command("/lpc/nct/0/control/0", "Fan #1", "NCT")];
    assert_eq!(names(&two), ["Fan #1 (ITE)", "Fan #1 (NCT)"]);
    let twins = [command("/lpc/ite/0/control/0", "Fan #1", "ITE"), command("/lpc/ite/1/control/0", "Fan #1", "ITE")];
    assert_eq!(names(&twins), ["Fan #1 (ITE 0)", "Fan #1 (ITE 1)"]);
}

#[test]
fn the_page_offers_the_modes_of_the_menu() {
    let page = include_str!("../../../pages/fans.html");
    for (key, name, _) in VENTILATEURS {
        assert!(page.contains(&format!("data-mode=\"{key}\">{name}<")), "{key}");
    }
}
