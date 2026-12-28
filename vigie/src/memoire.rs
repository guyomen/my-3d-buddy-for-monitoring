//! Qui utilise la mémoire ? Les processus de Windows, regroupés par programme ou par projet.
//!
//! « llama-server : 7 Go » ne dit pas quoi fermer. On remonte donc jusqu'au programme qui l'a lancé, et un projet Python
//! porte le nom de son dossier.
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_MULTI_SZ, RegGetValueW};
use windows_sys::w;

const GO: f64 = 1024.0 * 1024.0 * 1024.0;
const AFFICHES: usize = 8;

/// On ne remonte pas au-delà : ils lancent des programmes sans en faire partie.
const LANCEURS_DE_TOUT: [&str; 16] = [
    "explorer",
    "cmd",
    "powershell",
    "pwsh",
    "bash",
    "sh",
    "windowsterminal",
    "openconsole",
    "conhost",
    "svchost",
    "services",
    "wininit",
    "winlogon",
    "userinit",
    "sihost",
    "system",
];
/// Leur nom ne dit rien : on cherche celui du projet.
const INTERPRETES: [&str; 9] = ["python", "pythonw", "py", "uv", "uvx", "node", "java", "javaw", "ruby"];
const WINDOWS: [&str; 18] = [
    "svchost",
    "services",
    "lsass",
    "csrss",
    "smss",
    "wininit",
    "winlogon",
    "dwm",
    "explorer",
    "sihost",
    "system",
    "registry",
    "memory compression",
    "taskhostw",
    "runtimebroker",
    "searchhost",
    "startmenuexperiencehost",
    "shellexperiencehost",
];

/// En Go. « virtuelle » : ce que le programme a réservé ; « ram » : ce qu'il occupe vraiment en ce moment.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Programme {
    pub nom: String,
    pub virtuelle: f64,
    pub ram: f64,
    pub detail: Vec<(String, f64)>,
}

struct Processus {
    pid: u32,
    parent: Option<u32>,
    debut: u64,
    nom: String,
    /// Le programme, puis ses arguments.
    commande: Vec<String>,
    virtuelle: f64,
    ram: f64,
}

fn est_dans(liste: &[&str], nom: &str) -> bool {
    liste.contains(&nom.to_lowercase().as_str())
}

/// « python3.13 » → « python »
fn sans_version(nom: &str) -> &str {
    nom.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.')
}

/// Le dossier qui contient l'environnement Python : …\pnj-parlant\.venv\Scripts\python.exe → pnj-parlant
fn projet(p: &Processus) -> Option<String> {
    p.commande.iter().find_map(|c| {
        let morceaux: Vec<_> = c.split(['\\', '/']).collect();
        let i = morceaux.iter().position(|m| *m == ".venv" || *m == "venv")?;
        i.checked_sub(1).map(|i| morceaux[i].to_string())
    })
}

/// « python -m http.server » → http.server ; « node C:\outils\bot.js » → bot
fn script(p: &Processus) -> Option<String> {
    let arguments = p.commande.get(1..)?;
    if let Some(i) = arguments.iter().position(|a| a == "-m") {
        return arguments.get(i + 1).cloned();
    }
    let premier = arguments.iter().find(|a| !a.starts_with('-'))?;
    Path::new(premier).file_stem().map(|n| n.to_string_lossy().into())
}

fn nommer(racine: &Processus, membres: &[&Processus]) -> String {
    if est_dans(&WINDOWS, &racine.nom) {
        "Windows".into()
    } else if racine.nom.eq_ignore_ascii_case("MsMpEng") {
        "Antivirus de Windows".into()
    } else if est_dans(&INTERPRETES, sans_version(&racine.nom)) || projet(racine).is_some() {
        let du_projet = projet(racine).or_else(|| membres.iter().find_map(|m| projet(m)));
        du_projet.or_else(|| script(racine)).unwrap_or_else(|| racine.nom.clone())
    } else {
        racine.nom.clone()
    }
}

fn regrouper(tous: &[Processus]) -> Vec<Programme> {
    let par_pid: HashMap<u32, &Processus> = tous.iter().map(|p| (p.pid, p)).collect();
    let racine = |p: &Processus| {
        let mut actuel = par_pid[&p.pid];
        for _ in 0..32 {
            // Un numéro de processus est réutilisé : un vrai parent a démarré avant son enfant
            match actuel.parent.and_then(|id| par_pid.get(&id)) {
                Some(parent) if parent.debut <= actuel.debut && !est_dans(&LANCEURS_DE_TOUT, &parent.nom) => {
                    actuel = parent
                }
                _ => break,
            }
        }
        actuel.pid
    };
    let mut familles: HashMap<u32, Vec<&Processus>> = HashMap::new();
    for p in tous {
        familles.entry(racine(p)).or_default().push(p);
    }
    let mut programmes: HashMap<String, (f64, f64, HashMap<&str, f64>)> = HashMap::new();
    for (pid, membres) in &familles {
        let total = programmes.entry(nommer(par_pid[pid], membres)).or_default();
        for m in membres {
            total.0 += m.virtuelle;
            total.1 += m.ram;
            *total.2.entry(&m.nom).or_default() += m.virtuelle;
        }
    }
    let mut liste: Vec<_> = programmes
        .into_iter()
        .map(|(nom, (virtuelle, ram, executables))| {
            let mut detail: Vec<_> = executables.into_iter().map(|(n, v)| (n.to_string(), v)).collect();
            detail.sort_by(|a, b| b.1.total_cmp(&a.1));
            // Seulement s'il apprend quelque chose : un projet qui lance une IA, pas « firefox : firefox »
            detail.retain(|(n, v)| *n != nom && *v > 0.1 * virtuelle);
            if nom == "Windows" {
                detail.clear();
            }
            Programme { nom, virtuelle, ram, detail }
        })
        .collect();
    liste.sort_by(|a, b| b.virtuelle.total_cmp(&a.virtuelle));
    liste.truncate(AFFICHES);
    liste
}

/// « my-3d-friend-for-school (11,8 Go) et pnj-parlant (10,4 Go) » ; rien si personne n'en prend beaucoup.
pub fn gourmands(programmes: &[Programme], mesure: &str) -> Option<String> {
    let taille = |p: &Programme| if mesure == "ram" { p.ram } else { p.virtuelle };
    let mut tries: Vec<_> = programmes.iter().filter(|p| taille(p) >= 1.0).collect();
    tries.sort_by(|a, b| taille(b).total_cmp(&taille(a)));
    let noms: Vec<_> =
        tries.iter().take(2).map(|p| format!("{} ({:.1} Go)", p.nom, taille(p)).replace(".", ",")).collect();
    (matches!(mesure, "ram" | "memoire_virtuelle") && !noms.is_empty()).then(|| noms.join(" et "))
}

/// Géré par Windows, le fichier d'échange grandit tout seul dès 90 %, jusqu'à 3 fois la RAM ou un huitième du disque.
fn peut_grandir(automatique: bool, libre: f64, disque: f64, ram: f64, virtuelle: f64) -> bool {
    let (fichier, maximum) = (virtuelle - ram, (3.0 * ram).max(4.0).min(disque / 8.0));
    automatique && libre > 5.0 && fichier < 0.95 * maximum
}

/// Ce que la vigie demande à Windows ; remplacé dans les tests.
pub trait Systeme: Send {
    fn programmes(&mut self) -> Vec<Programme>;
    fn fichier_extensible(&self, ram: f64, virtuelle: f64) -> bool;
}

/// Sans accès aux processus, la vigie se passe de la liste des programmes.
pub struct Windows(Option<System>);

impl Windows {
    pub fn new() -> Self {
        Windows(System::new().ok())
    }
}

impl Systeme for Windows {
    fn programmes(&mut self) -> Vec<Programme> {
        let quoi = ProcessRefreshKind::nothing()
            .with_memory()
            .with_cmd(UpdateKind::OnlyIfNotSet)
            .with_exe(UpdateKind::OnlyIfNotSet);
        let Some(systeme) = &mut self.0 else { return vec![] };
        systeme.refresh_processes_specifics(ProcessesToUpdate::All, true, quoi);
        let tous: Vec<_> = systeme
            .processes()
            .values()
            .map(|p| {
                let nom = p.name().to_string_lossy();
                let exe = p.exe().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
                let mut commande: Vec<String> = p.cmd().iter().map(|c| c.to_string_lossy().into_owned()).collect();
                // Windows cache parfois la ligne de commande : il reste le chemin du programme
                if commande.is_empty() {
                    commande.push(exe)
                }
                Processus {
                    pid: p.pid().as_u32(),
                    parent: p.parent().map(|x| x.as_u32()),
                    debut: p.start_time(),
                    nom: nom.strip_suffix(".exe").or(nom.strip_suffix(".EXE")).unwrap_or(&nom).into(),
                    commande,
                    virtuelle: p.virtual_memory() as f64 / GO,
                    ram: p.memory() as f64 / GO,
                }
            })
            .collect();
        regrouper(&tous)
    }

    fn fichier_extensible(&self, ram: f64, virtuelle: f64) -> bool {
        let (mut libre, mut total) = (0u64, 0u64);
        let mut texte = [0u16; 512];
        let mut taille = size_of_val(&texte) as u32;
        // SAFETY : les tampons vivent pendant les appels et leur taille est transmise ; un échec laisse des zéros
        unsafe {
            GetDiskFreeSpaceExW(w!("C:\\"), &mut libre, &mut total, std::ptr::null_mut());
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management"),
                w!("PagingFiles"),
                RRF_RT_REG_MULTI_SZ,
                std::ptr::null_mut(),
                texte.as_mut_ptr().cast(),
                &mut taille,
            );
        }
        // « ?:\pagefile.sys » ou « C:\pagefile.sys 0 0 » : taille gérée par Windows ; sinon, « … minimum maximum »
        let reglage = String::from_utf16_lossy(&texte);
        let premier = reglage.split('\0').next().unwrap_or_default();
        let automatique = premier.starts_with("?:") || premier.ends_with(" 0 0");
        peut_grandir(automatique, libre as f64 / GO, total as f64 / GO, ram, virtuelle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, parent: u32, nom: &str, commande: &[&str], virtuelle: f64) -> Processus {
        let commande = commande.iter().map(|c| c.to_string()).collect();
        Processus {
            pid,
            parent: Some(parent),
            debut: pid as u64,
            nom: nom.into(),
            commande,
            virtuelle,
            ram: virtuelle / 2.0,
        }
    }

    #[test]
    fn une_ia_est_comptee_avec_le_projet_qui_l_a_lancee() {
        // Relevé sur ce PC : deux projets, chacun avec son llama-server
        let liste = regrouper(&[
            p(1, 0, "explorer", &[], 0.4),
            p(2, 1, "WindowsTerminal", &[], 0.3),
            p(3, 2, "powershell", &[], 0.1),
            p(4, 3, "cmd", &[], 0.0),
            p(5, 4, "uv", &["uv", "run", "copain"], 0.0),
            p(6, 5, "copain", &[r"C:\w\ecole\.venv\Scripts\copain.exe"], 0.0),
            p(7, 6, "python", &[r"C:\w\ecole\.venv\Scripts\python.exe"], 0.0),
            p(8, 7, "python3.13", &[r"C:\w\ecole\.venv\Scripts\python.exe"], 4.0),
            p(9, 8, "llama-server", &["llama-server.EXE"], 8.0),
            p(10, 4, "python", &[r"C:\w\pnj\.venv\Scripts\python.exe", "-m", "pnj_parlant"], 0.0),
            p(11, 10, "python3.13", &[r"C:\w\pnj\.venv\Scripts\python.exe", "-m", "pnj_parlant"], 4.0),
            p(12, 11, "llama-server", &["llama-server.exe"], 6.0),
        ]);
        let noms: Vec<_> = liste.iter().map(|x| (x.nom.as_str(), x.virtuelle)).collect();
        assert_eq!(noms[..3], [("ecole", 12.0), ("pnj", 10.0), ("Windows", 0.4)]);
        assert_eq!(liste[0].detail, [("llama-server".to_string(), 8.0), ("python3.13".to_string(), 4.0)]);
        assert_eq!(gourmands(&liste, "memoire_virtuelle").unwrap(), "ecole (12,0 Go) et pnj (10,0 Go)");
        assert_eq!(gourmands(&liste, "ram").unwrap(), "ecole (6,0 Go) et pnj (5,0 Go)");
        assert_eq!(gourmands(&liste, "cpu_temperature"), None);
        assert_eq!(gourmands(&liste[2..], "ram"), None);
    }

    #[test]
    fn noms_des_autres_programmes() {
        let mut reutilise = p(20, 30, "firefox", &["firefox.exe"], 2.0);
        reutilise.debut = 1; // le n° 30 est plus récent : ce n'est pas son vrai parent
        let liste = regrouper(&[
            reutilise,
            p(30, 0, "WhatsApp.Root", &[], 0.1),
            p(31, 30, "msedgewebview2", &["msedgewebview2.exe"], 1.5),
            p(40, 0, "claude", &["claude.exe"], 0.5),
            p(41, 40, "python", &[r"C:\outils\.venv\Scripts\python.exe"], 0.5),
            p(50, 0, "node", &["node", r"C:\bots\bot.js"], 0.8),
            p(51, 0, "python3.14", &["python", "-m", "http.server"], 0.7),
        ]);
        let noms: Vec<_> = liste.iter().map(|x| x.nom.as_str()).collect();
        assert_eq!(noms, ["firefox", "WhatsApp.Root", "claude", "bot", "http.server"]);
    }

    #[test]
    fn le_fichier_d_echange_peut_grandir() {
        assert!(peut_grandir(true, 212.0, 930.0, 31.8, 40.7)); // ce PC
        assert!(!peut_grandir(false, 212.0, 930.0, 31.8, 40.7)); // taille fixée à la main
        assert!(!peut_grandir(true, 2.0, 930.0, 31.8, 40.7)); // disque plein
        assert!(!peut_grandir(true, 212.0, 930.0, 31.8, 126.0)); // déjà au maximum
    }

    #[test]
    fn les_vrais_processus() {
        let liste = Windows::new().programmes();
        assert!(liste.len() > 1 && liste[0].virtuelle > 0.0, "{liste:?}");
        assert!(liste.is_sorted_by(|a, b| a.virtuelle >= b.virtuelle));
    }
}
