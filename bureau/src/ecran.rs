//! Le bureau de Windows vu par la promenade : où sont les fenêtres et les écrans. Et le peu qu'une chipie a le droit d'y faire.
use crate::promenade::{Cadre, Ecran, Fenetre, Monde};
use std::mem::{size_of, zeroed};
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_HWNDPREV, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongW,
    GetWindowRect, GetWindowTextLengthW, HWND_TOPMOST, IsIconic, IsWindowVisible, SW_MINIMIZE, SWP_ASYNCWINDOWPOS,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindowAsync, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MINIMIZEBOX,
};

// SAFETY, pour tout ce fichier : une fenêtre peut se fermer à tout moment ; Windows fait alors échouer l'appel, sans autre effet.
// Les fonctions de rappel ne servent que pendant l'appel qui les reçoit, et `donnees` y pointe vers une valeur bien vivante.

fn en_cadre(r: RECT) -> Cadre {
    Cadre { gauche: r.left.into(), haut: r.top.into(), droite: r.right.into(), bas: r.bottom.into() }
}

/// Ce qu'on voit d'une fenêtre : GetWindowRect ajoute des bords invisibles.
fn cadre(hwnd: HWND) -> Option<Cadre> {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let taille = size_of::<RECT>() as u32;
    let lu = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut r).cast(), taille) };
    (lu == 0).then(|| en_cadre(r))
}

/// Une fenêtre d'un autre bureau virtuel est « voilée » : visible pour Windows, pas pour nous.
fn visible(hwnd: HWND) -> bool {
    let mut voile = 0u32;
    unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&raw mut voile).cast(), size_of::<u32>() as u32);
        voile == 0 && IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0
    }
}

fn classe(hwnd: HWND) -> String {
    let mut nom = [0u16; 32];
    let n = unsafe { GetClassNameW(hwnd, nom.as_mut_ptr(), nom.len() as i32) };
    String::from_utf16_lossy(&nom[..n.max(0) as usize])
}

/// Le bureau lui-même : au premier plan, il couvre l'écran sans être un jeu.
fn est_le_fond(hwnd: HWND) -> bool {
    matches!(classe(hwnd).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd")
}

/// Celle de l'écran principal, ou d'un autre.
fn est_une_barre(hwnd: HWND) -> bool {
    matches!(classe(hwnd).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

unsafe extern "system" fn noter_fenetre(hwnd: HWND, donnees: LPARAM) -> i32 {
    let fenetres = unsafe { &mut *(donnees as *mut Vec<Fenetre>) };
    let (style, etendu) = unsafe { (GetWindowLongW(hwnd, GWL_STYLE) as u32, GetWindowLongW(hwnd, GWL_EXSTYLE) as u32) };
    if visible(hwnd)
        // « Toujours devant », comme nos réglages : il passerait derrière, on ne le verrait pas y grimper
        && etendu & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST) == 0
        && unsafe { GetWindowTextLengthW(hwnd) } > 0
        && !est_le_fond(hwnd)
        && let Some(cadre) = cadre(hwnd)
    {
        fenetres.push(Fenetre { id: hwnd as isize, cadre, reductible: style & WS_MINIMIZEBOX != 0 });
    }
    1
}

unsafe extern "system" fn noter_ecran(ecran: HMONITOR, _: HDC, _: *mut RECT, donnees: LPARAM) -> i32 {
    let ecrans = unsafe { &mut *(donnees as *mut Vec<Ecran>) };
    let mut infos: MONITORINFO = unsafe { zeroed() };
    infos.cbSize = size_of::<MONITORINFO>() as u32;
    if unsafe { GetMonitorInfoW(ecran, &mut infos) } != 0 {
        ecrans.push(Ecran { cadre: en_cadre(infos.rcMonitor), travail: en_cadre(infos.rcWork) });
    }
    1
}

/// `soi` : la fenêtre du personnage, qui ne compte pas.
pub fn lire(soi: isize) -> Monde {
    let mut m = Monde { ecrans: ecrans(), ..Monde::default() };
    unsafe { EnumWindows(Some(noter_fenetre), &raw mut m.fenetres as LPARAM) };
    m.fenetres.retain(|f| f.id != soi);
    m.plein_ecran = couvre(&m.ecrans);
    m
}

fn ecrans() -> Vec<Ecran> {
    let mut ecrans: Vec<Ecran> = vec![];
    unsafe {
        EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(noter_ecran), &raw mut ecrans as LPARAM)
    };
    ecrans
}

/// La fenêtre au premier plan couvre-t-elle tout un écran ?
fn couvre(ecrans: &[Ecran]) -> bool {
    let devant = unsafe { GetForegroundWindow() };
    !devant.is_null() && !est_le_fond(devant) && cadre(devant).is_some_and(|c| ecrans.iter().any(|e| e.cadre == c))
}

/// Un jeu, une vidéo ou une présentation.
pub fn plein_ecran() -> bool {
    couvre(&ecrans())
}

/// Entre deux lectures complètes : seulement où sont les fenêtres déjà connues.
pub fn rafraichir(monde: &mut Monde) {
    monde.fenetres.retain_mut(|f| {
        let vu = visible(f.id as HWND).then(|| cadre(f.id as HWND)).flatten();
        f.cadre = vu.unwrap_or(f.cadre);
        vu.is_some()
    });
}

/// Déplace la fenêtre du personnage, sans lui donner le clavier.
pub fn placer(soi: isize, x: i32, y: i32) {
    let options = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    unsafe { SetWindowPos(soi as HWND, std::ptr::null_mut(), x, y, 0, 0, options) };
}

/// Si une barre des tâches cache le personnage, le remet juste devant elle ; pas devant tout : il cacherait son propre menu.
pub fn devant_la_barre(soi: isize) {
    let dessus = |f: HWND| Some(unsafe { GetWindow(f, GW_HWNDPREV) }).filter(|f| !f.is_null());
    // L'ordre peut changer pendant qu'on le lit : `take` évite de tourner en rond
    let au_dessus = std::iter::successors(dessus(soi as HWND), |&f| dessus(f)).take(500);
    let Some(barre) = au_dessus.filter(|&f| est_une_barre(f)).last() else { return };
    let options = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    unsafe { SetWindowPos(soi as HWND, dessus(barre).unwrap_or(HWND_TOPMOST), 0, 0, 0, 0, options) };
}

/// Depuis combien de secondes personne n'a touché au clavier ni à la souris.
pub fn inactivite() -> f64 {
    let mut derniere = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if GetLastInputInfo(&mut derniere) == 0 {
            return 0.0;
        }
        f64::from(GetTickCount().wrapping_sub(derniere.dwTime)) / 1000.0
    }
}

// ---------------------------------------------------------------- le mode chipie : rien qu'un clic ne puisse réparer

pub fn reduire(id: isize) {
    unsafe { ShowWindowAsync(id as HWND, SW_MINIMIZE) };
}

/// Pousse une fenêtre sur le côté. `gauche` : son bord visible.
pub fn glisser(id: isize, gauche: f64) {
    let (hwnd, mut r) = (id as HWND, RECT { left: 0, top: 0, right: 0, bottom: 0 });
    let Some(vu) = cadre(hwnd) else { return };
    if unsafe { GetWindowRect(hwnd, &mut r) } != 0 {
        placer(id, r.left + (gauche - vu.gauche) as i32, r.top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le vrai bureau de la machine : lecture seule, il peut y avoir n'importe quelles fenêtres.
    #[test]
    fn le_bureau_se_lit() {
        let mut monde = lire(0);
        assert!(!monde.ecrans.is_empty());
        for Ecran { cadre: c, travail: t } in &monde.ecrans {
            assert!(c.gauche <= t.gauche && c.haut <= t.haut && t.droite <= c.droite && t.bas <= c.bas);
            assert!(t.gauche < t.droite && t.haut < t.bas);
        }
        let n = monde.fenetres.len();
        rafraichir(&mut monde);
        assert!(monde.fenetres.len() <= n && inactivite() >= 0.0);
    }

    /// À lancer à la main (`cargo test -- --ignored`) : ouvre une petite fenêtre, la pousse, puis la réduit.
    #[test]
    #[ignore = "ouvre une fenêtre"]
    fn une_fenetre_se_pousse_et_se_reduit() {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let mot = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (classe, titre) = (mot("STATIC"), mot("essai de la vigie"));
        let rien = std::ptr::null_mut();
        // SAFETY : la fenêtre est à nous, et ne sert que dans ce fil
        let id = unsafe {
            let style = WS_OVERLAPPEDWINDOW;
            CreateWindowExW(
                0,
                classe.as_ptr(),
                titre.as_ptr(),
                style,
                200,
                300,
                400,
                200,
                rien,
                rien,
                rien,
                std::ptr::null(),
            )
        } as isize;
        let attendre = || unsafe {
            for _ in 0..20 {
                let mut message = zeroed();
                while PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&message);
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        };
        let trouver = |m: &Monde| m.fenetres.iter().find(|f| f.id == id).copied();
        unsafe { ShowWindow(id as HWND, SW_SHOWNOACTIVATE) };
        attendre();
        let mut monde = lire(0);
        let avant = trouver(&monde).expect("la fenêtre n'est pas vue");
        assert!(avant.reductible && trouver(&lire(id)).is_none()); // et elle ne se voit pas elle-même
        glisser(id, avant.cadre.gauche + 50.0);
        attendre();
        rafraichir(&mut monde);
        let apres = trouver(&monde).unwrap().cadre;
        assert_eq!((apres.gauche, apres.haut), (avant.cadre.gauche + 50.0, avant.cadre.haut));
        assert_eq!(apres.droite - apres.gauche, avant.cadre.droite - avant.cadre.gauche);
        reduire(id);
        attendre();
        rafraichir(&mut monde);
        assert!(trouver(&monde).is_none());
        unsafe { DestroyWindow(id as HWND) };
    }
}
