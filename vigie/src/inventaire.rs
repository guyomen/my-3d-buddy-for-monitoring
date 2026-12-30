//! Ce que Windows dit du PC, pour l'audit : des lectures seules, sans droits d'administrateur.
//! Chacune est isolée : celle qui échoue laisse sa valeur « pas pu lire » et n'arrête pas les autres.
use crate::audit::{Barrette, Economie, Ecran, Inventaire, Pilote, Temporaire};
use std::collections::HashSet;
use std::io::ErrorKind;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows_sys::Win32::Graphics::Gdi::{
    DEVMODEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICEW, ENUM_CURRENT_SETTINGS, EnumDisplayDevicesW,
    EnumDisplaySettingsW,
};
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ENUMERATE_SUB_KEYS, KEY_QUERY_VALUE, REG_ROUTINE_FLAGS,
    RRF_RT_QWORD, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegEnumValueW,
    RegGetValueW, RegOpenKeyExW,
};
use windows_sys::Win32::System::SystemInformation::{GetSystemFirmwareTable, GetTickCount64};

const GO: f64 = 1024.0 * 1024.0 * 1024.0;
/// Au-delà, le dossier temporaire est annoncé « au moins ».
const LIMITE: Duration = Duration::from_secs(20);
const PLUS_GROS: usize = 3;

pub fn lire() -> Inventaire {
    let cartes = adaptateurs();
    Inventaire {
        demarrage: demarrage(),
        econome: econome(),
        portable: portable(),
        barrettes: table_smbios().map(|t| barrettes(&t)).unwrap_or_default(),
        ecrans: ecrans(&cartes),
        pilote: pilote(&cartes),
        allume_jours: allume_jours(),
        redemarrage_attendu: redemarrage_attendu(),
        temporaire: dossier_temporaire().and_then(|d| temporaire(&d, LIMITE)),
    }
}

// --- Le registre ---

fn large(texte: &str) -> Vec<u16> {
    texte.encode_utf16().chain([0]).collect()
}

/// Jusqu'au premier zéro.
fn texte(large: &[u16]) -> String {
    String::from_utf16_lossy(large.split(|c| *c == 0).next().unwrap_or_default())
}

/// Une clé ouverte en lecture, refermée toute seule. L'erreur est le code de Windows.
struct Cle(HKEY);

impl Cle {
    fn ouvrir(racine: HKEY, chemin: &str) -> Result<Cle, u32> {
        let chemin = large(chemin);
        let mut cle: HKEY = std::ptr::null_mut();
        // SAFETY : le chemin est fini par un zéro et vit pendant l'appel, qui n'écrit que dans `cle`
        match unsafe { RegOpenKeyExW(racine, chemin.as_ptr(), 0, KEY_QUERY_VALUE | KEY_ENUMERATE_SUB_KEYS, &mut cle) } {
            ERROR_SUCCESS => Ok(Cle(cle)),
            erreur => Err(erreur),
        }
    }

    fn noms_des_sous_cles(&self) -> Option<Vec<String>> {
        let mut noms = Vec::new();
        // 255 caractères au plus pour le nom d'une clé, plus le zéro
        let mut tampon = [0u16; 256];
        for i in 0.. {
            let mut longueur = tampon.len() as u32;
            // SAFETY : la clé est ouverte, la longueur est celle du tampon ; rien d'autre n'est demandé
            let retour = unsafe {
                RegEnumKeyExW(
                    self.0,
                    i,
                    tampon.as_mut_ptr(),
                    &mut longueur,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            match retour {
                ERROR_SUCCESS => noms.push(String::from_utf16_lossy(&tampon[..longueur as usize])),
                ERROR_NO_MORE_ITEMS => break,
                _ => return None,
            }
        }
        Some(noms)
    }

    fn noms_des_valeurs(&self) -> Option<Vec<String>> {
        let mut noms = Vec::new();
        // 16 383 caractères : le plus long nom de valeur permis, plus le zéro
        let mut tampon = vec![0u16; 16_384];
        for i in 0.. {
            let mut longueur = tampon.len() as u32;
            // SAFETY : la clé est ouverte, la longueur est celle du tampon ; le type et les données ne sont pas demandés
            let retour = unsafe {
                RegEnumValueW(
                    self.0,
                    i,
                    tampon.as_mut_ptr(),
                    &mut longueur,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            match retour {
                ERROR_SUCCESS => noms.push(String::from_utf16_lossy(&tampon[..longueur as usize])),
                ERROR_NO_MORE_ITEMS => break,
                _ => return None,
            }
        }
        Some(noms)
    }
}

impl Drop for Cle {
    fn drop(&mut self) {
        // SAFETY : la clé vient d'un RegOpenKeyExW réussi et n'est refermée qu'ici
        unsafe { RegCloseKey(self.0) };
    }
}

/// Les octets d'une valeur, si elle existe et qu'elle a le bon type.
fn valeur(racine: HKEY, chemin: &str, nom: &str, genres: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let (chemin, nom) = (large(chemin), large(nom));
    let lire = |donnees: *mut u8, taille: &mut u32| {
        // SAFETY : les noms sont finis par un zéro ; `donnees` est nul (on demande la taille) ou long de `taille` octets
        unsafe {
            RegGetValueW(racine, chemin.as_ptr(), nom.as_ptr(), genres, std::ptr::null_mut(), donnees.cast(), taille)
        }
    };
    let mut taille = 0;
    if lire(std::ptr::null_mut(), &mut taille) != ERROR_SUCCESS {
        return None;
    }
    let mut octets = vec![0u8; taille as usize];
    if lire(octets.as_mut_ptr(), &mut taille) != ERROR_SUCCESS {
        return None;
    }
    octets.truncate(taille as usize);
    Some(octets)
}

fn chaine(racine: HKEY, chemin: &str, nom: &str) -> Option<String> {
    let octets = valeur(racine, chemin, nom, RRF_RT_REG_SZ)?;
    let large: Vec<u16> = octets.as_chunks::<2>().0.iter().map(|o| u16::from_le_bytes(*o)).collect();
    Some(texte(&large))
}

// --- Le démarrage ---

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_32: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run";
const APPROUVES: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved";

/// Le choix fait dans les réglages de Windows : octet 0 impair, désactivé. Sans valeur, actif.
fn actif(choix: Option<&[u8]>) -> bool {
    choix.and_then(|c| c.first()).is_none_or(|o| o % 2 == 0)
}

fn approuve(racine: HKEY, liste: &str, nom: &str) -> bool {
    actif(valeur(racine, &format!("{APPROUVES}\\{liste}"), nom, RRF_RT_REG_BINARY).as_deref())
}

/// Les programmes actifs d'une clé Run. Une clé absente est une source vide.
fn cle_run(racine: HKEY, chemin: &str, liste: &str) -> Option<Vec<String>> {
    let noms = match Cle::ouvrir(racine, chemin) {
        Ok(cle) => cle.noms_des_valeurs()?,
        Err(ERROR_FILE_NOT_FOUND) => vec![],
        Err(_) => return None,
    };
    // Le nom vide est la valeur « par défaut » de la clé, pas un programme
    Some(noms.into_iter().filter(|n| !n.is_empty() && approuve(racine, liste, n)).collect())
}

/// Les fichiers actifs d'un dossier Démarrage, sans leur extension. `garder` reçoit le nom complet.
fn dossier_demarrage(dossier: &Path, garder: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let entrees = match std::fs::read_dir(dossier) {
        Ok(entrees) => entrees,
        Err(e) if e.kind() == ErrorKind::NotFound => return Some(vec![]),
        Err(_) => return None,
    };
    let mut noms = Vec::new();
    for entree in entrees {
        let entree = entree.ok()?;
        let complet = entree.file_name().to_string_lossy().into_owned();
        if entree.file_type().ok()?.is_dir() || complet.eq_ignore_ascii_case("desktop.ini") || !garder(&complet) {
            continue;
        }
        noms.extend(Path::new(&complet).file_stem().map(|n| n.to_string_lossy().into_owned()));
    }
    noms.sort_by_key(|n| n.to_lowercase());
    Some(noms)
}

const APPLIS: &str = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel";

/// Les sous-clés d'une clé. Une clé absente n'en a pas ; une clé refusée ne dit rien.
fn sous_cles(racine: HKEY, chemin: &str) -> Option<Vec<String>> {
    match Cle::ouvrir(racine, chemin) {
        Ok(cle) => cle.noms_des_sous_cles(),
        Err(ERROR_FILE_NOT_FOUND) => Some(vec![]),
        Err(_) => None,
    }
}

/// Le nom complet d'un paquet : « nom_version_architecture_ressource_éditeur ». Sa famille : « nom_éditeur ».
fn est_de_la_famille(paquet: &str, famille: &str) -> bool {
    famille.rsplit_once('_').is_some_and(|(nom, editeur)| {
        paquet.starts_with(&format!("{nom}_")) && paquet.ends_with(&format!("_{editeur}"))
    })
}

/// Le nom écrit en clair ; sinon (un renvoi vers les ressources du paquet) la fin du nom de la famille.
fn nom_affiche(famille: &str, noms: impl IntoIterator<Item = String>) -> String {
    let en_clair = |n: &String| !n.is_empty() && !n.starts_with("ms-resource") && !n.starts_with('@');
    noms.into_iter().find(en_clair).unwrap_or_else(|| {
        let nom = famille.rsplit_once('_').map_or(famille, |f| f.0);
        nom.rsplit('.').next().unwrap_or(nom).into()
    })
}

/// Une entrée par famille installée dont une tâche est active (état 2, ou 4 quand une règle l'impose).
fn applications(
    taches: &[(String, Vec<u32>)],
    paquets: &[String],
    nom_du_paquet: impl Fn(&str) -> Option<String>,
) -> Vec<String> {
    let actives = taches.iter().filter(|(_, etats)| etats.iter().any(|e| matches!(e, 2 | 4)));
    actives
        .filter_map(|(famille, _)| {
            let mut installes = paquets.iter().filter(|p| est_de_la_famille(p, famille)).peekable();
            // Windows garde les réglages d'applications désinstallées
            installes.peek()?;
            Some(nom_affiche(famille, installes.filter_map(|p| nom_du_paquet(p))))
        })
        .collect()
}

/// Les applications du Store lancées au démarrage.
fn applications_du_store() -> Option<Vec<String>> {
    let donnees = format!("{APPLIS}\\SystemAppData");
    let mut taches = Vec::new();
    for famille in sous_cles(HKEY_CURRENT_USER, &donnees)? {
        let cle = format!("{donnees}\\{famille}");
        let etat = |tache: String| {
            let octets = valeur(HKEY_CURRENT_USER, &format!("{cle}\\{tache}"), "State", RRF_RT_REG_DWORD)?;
            Some(u32::from_le_bytes(octets.try_into().ok()?))
        };
        let etats = sous_cles(HKEY_CURRENT_USER, &cle)?.into_iter().filter_map(etat).collect();
        taches.push((famille, etats));
    }
    let depot = format!("{APPLIS}\\Repository\\Packages");
    let paquets = sous_cles(HKEY_CURRENT_USER, &depot)?;
    Some(applications(&taches, &paquets, |p| chaine(HKEY_CURRENT_USER, &format!("{depot}\\{p}"), "DisplayName")))
}

/// Toutes les sources, sans doublon. Une seule qui manque, et le compte serait faux : rien.
fn reunir(sources: impl IntoIterator<Item = Option<Vec<String>>>) -> Option<Vec<String>> {
    let lues = sources.into_iter().collect::<Option<Vec<_>>>()?;
    let mut vus = HashSet::new();
    Some(lues.into_iter().flatten().filter(|n| vus.insert(n.to_lowercase())).collect())
}

fn demarrage() -> Option<Vec<String>> {
    let dossier = |variable: &str, racine: HKEY| {
        let base = PathBuf::from(std::env::var_os(variable)?);
        let chemin = base.join("Microsoft\\Windows\\Start Menu\\Programs\\Startup");
        dossier_demarrage(&chemin, |nom| approuve(racine, "StartupFolder", nom))
    };
    reunir([
        cle_run(HKEY_CURRENT_USER, RUN, "Run"),
        cle_run(HKEY_LOCAL_MACHINE, RUN, "Run"),
        cle_run(HKEY_LOCAL_MACHINE, RUN_32, "Run32"),
        dossier("APPDATA", HKEY_CURRENT_USER),
        dossier("ProgramData", HKEY_LOCAL_MACHINE),
        applications_du_store(),
    ])
}

// --- L'alimentation ---

const ECONOMIE: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
const ECONOMIE_EN_PLUS: &str = "961cc777-2547-4f9d-8174-7d86181b8a7a";
const NORMALE: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

/// `economiseur` : l'économiseur d'énergie est allumé.
fn economie(plan: &str, en_plus: Option<&str>, economiseur: bool) -> Economie {
    // Ce réglage n'existe qu'en « Utilisation normale » ; ailleurs, sa valeur peut rester d'avant
    let en_plus = en_plus.filter(|_| plan.eq_ignore_ascii_case(NORMALE));
    if plan.eq_ignore_ascii_case(ECONOMIE) {
        Economie::Plan
    } else if economiseur || en_plus.is_some_and(|m| m.eq_ignore_ascii_case(ECONOMIE_EN_PLUS)) {
        Economie::Mode
    } else {
        Economie::Non
    }
}

fn courant() -> Option<SYSTEM_POWER_STATUS> {
    let mut etat = SYSTEM_POWER_STATUS::default();
    // SAFETY : Windows ne fait que remplir la structure, qui vit pendant l'appel
    (unsafe { GetSystemPowerStatus(&mut etat) } != 0).then_some(etat)
}

fn econome() -> Option<Economie> {
    let lire = |nom| chaine(HKEY_LOCAL_MACHINE, "SYSTEM\\CurrentControlSet\\Control\\Power\\User\\PowerSchemes", nom);
    let plan = lire("ActivePowerScheme")?;
    let economiseur = courant().is_some_and(|c| c.SystemStatusFlag == 1);
    Some(economie(&plan, lire("ActiveOverlayAcPowerScheme").as_deref(), economiseur))
}

/// `BatteryFlag` : 128 veut dire « aucune batterie », 255 « inconnu ».
fn batterie(drapeau: u8) -> bool {
    !matches!(drapeau, 128 | 255)
}

fn portable() -> bool {
    courant().is_some_and(|c| batterie(c.BatteryFlag))
}

// --- La mémoire vive ---

/// La table SMBIOS du micrologiciel, telle que Windows la donne.
fn table_smbios() -> Option<Vec<u8>> {
    const RSMB: u32 = 0x52534D42;
    // SAFETY : sans tampon, l'appel ne rend que la taille nécessaire
    let taille = unsafe { GetSystemFirmwareTable(RSMB, 0, std::ptr::null_mut(), 0) };
    let mut table = vec![0u8; taille as usize];
    // SAFETY : le tampon fait bien `taille` octets
    let ecrits = unsafe { GetSystemFirmwareTable(RSMB, 0, table.as_mut_ptr(), taille) };
    (ecrits > 0 && ecrits <= taille).then(|| {
        table.truncate(ecrits as usize);
        table
    })
}

/// Les barrettes en place. La table peut être abîmée : on s'arrête à la première structure qui ne tient pas.
fn barrettes(table: &[u8]) -> Vec<Barrette> {
    let mut liste = Vec::new();
    // 8 octets d'en-tête ajoutés par Windows
    let mut reste = table.get(8..).unwrap_or_default();
    while let [genre, longueur, ..] = *reste {
        let longueur = usize::from(longueur);
        if genre == 127 || longueur < 4 {
            break;
        }
        let Some((structure, suite)) = reste.split_at_checked(longueur) else { break };
        // Après la structure viennent ses textes, finis par deux zéros
        let Some(fin) = suite.windows(2).position(|z| z == [0, 0]) else { break };
        if genre == 17 {
            liste.extend(barrette(structure, &suite[..fin]));
        }
        reste = &suite[fin + 2..];
    }
    liste
}

/// Une structure de genre 17. Rien si l'emplacement est vide ou la structure trop courte.
fn barrette(structure: &[u8], textes: &[u8]) -> Option<Barrette> {
    let mot = |i: usize| structure.get(i..i + 2).map(|o| u16::from_le_bytes([o[0], o[1]]));
    if mot(0x0C)? == 0 {
        return None;
    }
    let genre = *structure.get(0x12)?;
    // Les textes sont numérotés à partir de 1 ; 0 : pas de texte
    let numero = structure.get(0x1A).map_or(0, |n| usize::from(*n));
    let reference = numero.checked_sub(1).and_then(|n| textes.split(|o| *o == 0).nth(n)).unwrap_or_default();
    // Le champ 0x15 (vitesse maximale) est ignoré : il dit 2133 pour de la RAM qui tourne à 3200
    let reglee = if structure.len() > 0x21 { mot(0x20).unwrap_or(0) } else { 0 };
    Some(Barrette { genre, reglee, reference: String::from_utf8_lossy(reference).trim_end().into() })
}

// --- Les écrans ---

/// Le mode actuel (`ENUM_CURRENT_SETTINGS`) ou le mode numéro `i` d'un écran.
fn mode(appareil: &[u16; 32], i: u32) -> Option<DEVMODEW> {
    let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    // SAFETY : le nom vient de Windows, fini par un zéro ; `dmSize` dit la place disponible dans `mode`
    (unsafe { EnumDisplaySettingsW(appareil.as_ptr(), i, &mut mode) } != 0).then_some(mode)
}

/// Les sorties de toutes les cartes graphiques, avec ou sans écran.
fn adaptateurs() -> Vec<DISPLAY_DEVICEW> {
    let mut liste = Vec::new();
    for i in 0.. {
        let mut appareil = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        // SAFETY : `cb` dit la taille de la structure, qui vit pendant l'appel
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut appareil, 0) } == 0 {
            break;
        }
        liste.push(appareil);
    }
    liste
}

/// La fréquence la plus haute à la définition actuelle. Chaque mode : largeur, hauteur, fréquence.
fn frequence_max(actuel: (u32, u32, u32), modes: impl Iterator<Item = (u32, u32, u32)>) -> u32 {
    let (largeur, hauteur, hz) = actuel;
    modes.filter(|m| (m.0, m.1) == (largeur, hauteur)).map(|m| m.2).fold(hz, u32::max)
}

fn ecrans(adaptateurs: &[DISPLAY_DEVICEW]) -> Vec<Ecran> {
    let mut liste = Vec::new();
    for appareil in adaptateurs {
        if appareil.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 {
            continue;
        }
        let Some(actuel) = mode(&appareil.DeviceName, ENUM_CURRENT_SETTINGS) else { continue };
        // 0 et 1 veulent dire « la fréquence par défaut » : on ne la connaît pas
        if actuel.dmDisplayFrequency <= 1 {
            continue;
        }
        let resume = |m: DEVMODEW| (m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency);
        let (largeur, hauteur, hz) = resume(actuel);
        let modes = (0..).map_while(|n| mode(&appareil.DeviceName, n)).map(resume);
        let hz_max = frequence_max((largeur, hauteur, hz), modes);
        let nom = format!("Écran {}", liste.len() + 1);
        liste.push(Ecran { nom, largeur, hauteur, hz, hz_max });
    }
    liste
}

// --- Le pilote de la carte graphique ---

const CARTES: &str = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";

/// Le nombre de jours depuis le 1er janvier 1970 (calendrier grégorien, années comptées à partir de mars).
fn jour(annee: i64, mois: i64, quantieme: i64) -> i64 {
    let a = if mois <= 2 { annee - 1 } else { annee };
    let depuis_mars = (mois + 9) % 12;
    let du_cycle = a.rem_euclid(400);
    let dans_l_annee = (153 * depuis_mars + 2) / 5 + quantieme - 1;
    a.div_euclid(400) * 146_097 + du_cycle * 365 + du_cycle / 4 - du_cycle / 100 + dans_l_annee - 719_468
}

/// L'âge d'une date « mois-jour-année » ; rien si elle n'existe pas, 0 si elle est à venir.
fn age(date: &str, aujourd_hui: i64) -> Option<i64> {
    let morceaux: Vec<i64> = date.split('-').map(|m| m.parse().ok()).collect::<Option<_>>()?;
    let [mois, quantieme, annee] = morceaux[..] else { return None };
    let bissextile = annee % 4 == 0 && (annee % 100 != 0 || annee % 400 == 0);
    let longueur = match mois {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if bissextile => 29,
        2 => 28,
        _ => return None,
    };
    let possible = (1601..=9999).contains(&annee) && (1..=longueur).contains(&quantieme);
    possible.then(|| (aujourd_hui - jour(annee, mois, quantieme)).max(0))
}

/// Parmi les cartes présentes, celle qui a le plus de mémoire : la carte dédiée, s'il y en a une.
/// Chaque carte du registre : son nom, sa mémoire, sa clé.
fn choisir_carte(
    cartes: impl Iterator<Item = (String, u64, String)>,
    presentes: &[String],
) -> Option<(String, String)> {
    // Le registre garde les cartes qu'on a retirées
    let la = cartes.filter(|(nom, ..)| presentes.contains(nom));
    la.max_by_key(|(_, memoire, _)| *memoire).map(|(nom, _, cle)| (nom, cle))
}

/// Avec un processeur ARM, la carte graphique n'est pas en PCI mais en ACPI.
fn est_une_carte(materiel: &str) -> bool {
    let materiel = materiel.to_uppercase();
    ["PCI\\", "ACPI\\"].iter().any(|bus| materiel.starts_with(bus))
}

fn pilote(adaptateurs: &[DISPLAY_DEVICEW]) -> Option<Pilote> {
    let presentes: Vec<_> = adaptateurs.iter().map(|a| texte(&a.DeviceString)).collect();
    let cartes = (0..100).filter_map(|n| {
        let cle = format!("{CARTES}\\{n:04}");
        let nom = chaine(HKEY_LOCAL_MACHINE, &cle, "DriverDesc")?;
        // Un écran virtuel (partage d'écran, tablette…) a aussi un pilote, mais ce n'est pas une carte
        if !est_une_carte(&chaine(HKEY_LOCAL_MACHINE, &cle, "MatchingDeviceId")?) {
            return None;
        }
        let octets = valeur(HKEY_LOCAL_MACHINE, &cle, "HardwareInformation.qwMemorySize", RRF_RT_QWORD);
        let memoire = octets.and_then(|o| o.try_into().ok()).map_or(0, u64::from_le_bytes);
        Some((nom, memoire, cle))
    });
    let (nom, cle) = choisir_carte(cartes, &presentes)?;
    let date = chaine(HKEY_LOCAL_MACHINE, &cle, "DriverDate")?;
    let aujourd_hui = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() / 86_400;
    Some(Pilote { nom, jours: age(&date, aujourd_hui as i64)? })
}

// --- Le redémarrage ---

fn allume_jours() -> f64 {
    // SAFETY : sans paramètre
    unsafe { GetTickCount64() as f64 / 86_400_000.0 }
}

/// Windows Update crée cette clé tant qu'il attend un redémarrage.
fn redemarrage_attendu() -> bool {
    let cle = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\WindowsUpdate\\Auto Update\\RebootRequired";
    Cle::ouvrir(HKEY_LOCAL_MACHINE, cle).is_ok()
}

// --- Le dossier temporaire ---

fn est_temporaire(chemin: &Path) -> bool {
    chemin.components().any(|c| {
        let nom = c.as_os_str();
        nom.eq_ignore_ascii_case("temp") || nom.eq_ignore_ascii_case("tmp")
    })
}

/// Le dossier temporaire, seulement s'il en a l'air : la variable TEMP peut désigner des documents, et l'audit
/// propose d'y faire le ménage.
pub fn dossier_temporaire() -> Option<PathBuf> {
    Some(std::env::temp_dir()).filter(|d| est_temporaire(d))
}

/// La taille d'un dossier, sans rien y toucher et sans suivre les liens ni les jonctions.
fn temporaire(racine: &Path, limite: Duration) -> Option<Temporaire> {
    let debut = Instant::now();
    let mut incomplet = false;
    let mut total = 0u64;
    let mut isoles = 0u64;
    // Un nom et un total par dossier de premier niveau
    let mut groupes: Vec<(String, u64)> = Vec::new();
    // Les dossiers à lire, avec leur groupe : une pile plutôt qu'une récursion, ils peuvent être très profonds
    let mut a_lire: Vec<(PathBuf, Option<usize>)> = Vec::new();
    let mut suivant = Some((std::fs::read_dir(racine).ok()?, None));
    'parcours: while let Some((entrees, groupe)) = suivant {
        for entree in entrees {
            if debut.elapsed() >= limite {
                incomplet = true;
                break 'parcours;
            }
            // Sous Windows, ces informations viennent avec la liste du dossier et décrivent le lien, pas sa cible
            let Ok((entree, infos)) = entree.and_then(|e| e.metadata().map(|m| (e, m))) else {
                incomplet = true;
                continue;
            };
            if infos.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                continue;
            }
            if infos.is_dir() {
                let groupe = groupe.unwrap_or_else(|| {
                    groupes.push((entree.file_name().to_string_lossy().into_owned(), 0));
                    groupes.len() - 1
                });
                a_lire.push((entree.path(), Some(groupe)));
            } else {
                total += infos.len();
                match groupe {
                    Some(g) => groupes[g].1 += infos.len(),
                    None => isoles += infos.len(),
                }
            }
        }
        suivant = None;
        while let Some((dossier, groupe)) = a_lire.pop() {
            if debut.elapsed() >= limite {
                incomplet = true;
                break;
            }
            match std::fs::read_dir(dossier) {
                Ok(entrees) => {
                    suivant = Some((entrees, groupe));
                    break;
                }
                // Disparu entre-temps : il n'y a plus rien à compter
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(_) => incomplet = true,
            }
        }
    }
    groupes.sort_by_key(|g| std::cmp::Reverse(g.1));
    let plus_gros = groupes.into_iter().take(PLUS_GROS).map(|(nom, octets)| (nom, octets as f64 / GO)).collect();
    Some(Temporaire { go: total as f64 / GO, incomplet, plus_gros, isoles: isoles as f64 / GO })
}

#[cfg(test)]
mod tests;
