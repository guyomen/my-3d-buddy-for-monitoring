//! `--help` et `--version` : répondre dans le terminal, sans ouvrir la vigie.
use crate::annonces;
use std::io::{IsTerminal, Write, stdout};
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

/// Seulement en premier : après « --action dire », ces mots sont du texte.
pub fn reponse(arguments: &[String]) -> Option<String> {
    match arguments.get(1)?.as_str() {
        "--help" | "-h" | "/?" => Some(aide()),
        "--version" | "-V" => Some(version()),
        _ => None,
    }
}

fn version() -> String {
    format!("Vigie {}", env!("CARGO_PKG_VERSION"))
}

fn aide() -> String {
    let actions: String = annonces::ACTIONS.iter().map(|(nom, _, effet)| format!("      {nom:<13}{effet}\n")).collect();
    format!(
        "{version}, un petit personnage flottant qui surveille le PC.

  vigie.exe                         ouvrir la vigie, ou la montrer si elle est cachée
  vigie.exe --help                  cette aide
  vigie.exe --version               la version

À une vigie déjà ouverte :
  vigie.exe --minuteur 20 \"texte\"   elle le rappelle dans 20 minutes ; le texte est facultatif
  vigie.exe --action nom \"texte\"    elle joue une action ; le texte, dans sa bulle, est facultatif
{actions}
Les mouvements sont pour les modèles 3D : un dessin dit seulement le texte.
Le reste se règle par un clic droit sur le personnage.
Mode d'emploi : https://github.com/guyomen/my-3d-buddy-for-monitoring#readme",
        version = version(),
    )
}

/// Un programme à fenêtres n'a pas de console : on écrit dans celle d'où il est lancé. Une sortie redirigée le reste.
pub fn ecrire(texte: &str) {
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    // Le terminal n'attend pas un programme à fenêtres : son invite est déjà affichée sur cette ligne
    let debut = if stdout().is_terminal() { "\n" } else { "" };
    let _ = writeln!(stdout(), "{debut}{texte}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aide_et_version() {
        let demander = |ligne: &[&str]| reponse(&ligne.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        assert_eq!(demander(&["vigie.exe", "--version"]).unwrap(), concat!("Vigie ", env!("CARGO_PKG_VERSION")));
        let aide = demander(&["vigie.exe", "--help"]).unwrap();
        for mot in annonces::ACTIONS.iter().map(|(nom, ..)| nom).chain(&annonces::COMMANDES) {
            assert!(aide.contains(mot), "{mot}");
        }
        assert!(aide.lines().all(|l| l.chars().count() <= 100));
        assert_eq!(demander(&["vigie.exe"]), None);
        assert_eq!(demander(&["vigie.exe", "--action", "dire", "Essaie", "--help"]), None);
    }
}
