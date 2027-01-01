//! Fan control through LibreHardwareMonitor (LHM). Thermal safety code: when in doubt, hand the fans back to the BIOS.
//!
//! LHM traps: "null" only puts back the state found at its first command. Killed while driving, then restarted, that
//! state is "manual, at the old speed": until the PC reboots, "null" sets that speed again (maybe a low one) and the
//! command stays a number, so the vigie must keep driving the fan. Closed properly, LHM restores the command at its next
//! start. Sending the same value twice writes nothing: a command back to "-" needs "null" first.
use crate::annonces::{self, Quand};
use crate::capteurs::{self, Commande, Releve};
use crate::commun::ouvrir;
use crate::config::{Config, Ventilateur};
use crate::fenetres::Bureau;
use crate::moniteur::Vue;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

#[cfg(test)]
mod tests;

/// First argument of the guardian process.
pub const GUARD: &str = "--gardien-ventilateurs";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Quiet,
    Normal,
    Bios,
}

// Seconds
const HOLD: f64 = 8.0; // a temperature must last that long to speed the fans up
const STALE: f64 = 15.0; // an older reading is worth nothing
const GOOD: f64 = 10.0; // good readings needed before driving again
const STALL: f64 = 12.0; // a commanded fan at 0 RPM that long is broken
const KICK: f64 = 4.0;
const RETRY: f64 = 2.0; // between two "null": time for LHM to show the result
const MISSING: f64 = 20.0; // without sensors that long while a fan is still ours: LHM may have crashed

const HOT: f64 = 80.0; // from there, the raw temperature counts at once
const STOP_BELOW: f64 = 48.0;
const START_AT: f64 = 54.0;
const NORMAL_SHIFT: f64 = 8.0; // Normal is the quiet curve, that many degrees earlier
const KICK_PERCENT: u8 = 60;
const STEP_DOWN: u8 = 3;
const NULL_TRIES: u8 = 3;

const REBOOT: &str = "Le BIOS ne reprend pas la main sur les ventilateurs : je les règle en mode Normal. Redémarrez le \
                      PC pour la lui rendre.";
const RELAUNCH: &str = "LibreHardwareMonitor ne répond plus et les ventilateurs sont restés réglés : je le relance.";
const NO_GUARD: &str = "Le gardien des ventilateurs ne démarre pas : je laisse faire le BIOS.";

// ---------------------------------------------------------------- pure logic

fn curve(case: bool, mode: Mode, minimum: u8, temperature: f64) -> u8 {
    let points: &[(f64, u8)] = if case {
        &[(50.0, 0), (65.0, 35), (75.0, 60), (85.0, 100)]
    } else {
        &[(45.0, 0), (60.0, 35), (70.0, 55), (80.0, 85), (85.0, 100)]
    };
    let t = temperature + if mode == Mode::Normal { NORMAL_SHIFT } else { 0.0 };
    let at = |i: usize| (points[i].0, f64::from(points[i].1.max(minimum)));
    let next = points.iter().position(|p| t <= p.0).unwrap_or(points.len() - 1);
    let ((x0, y0), (x1, y1)) = (at(next.saturating_sub(1)), at(next));
    let part = if x1 > x0 { ((t - x0) / (x1 - x0)).clamp(0.0, 1.0) } else { 1.0 };
    (y0 + part * (y1 - y0)).round() as u8
}

/// What the controller asks of the outside world.
pub trait Link {
    /// `None` hands the fan back to the BIOS. `false` if LHM did not accept.
    fn send(&mut self, id: &str, value: Option<u8>) -> bool;
    /// Is the guardian process watching? Starts it if needed.
    fn guard(&mut self) -> bool;
    /// "null" no longer gives this fan back.
    fn stuck(&mut self, id: &str, stuck: bool);
    fn say(&mut self, text: &str);
    /// Starts LHM again.
    fn relaunch(&mut self);
}

#[derive(Default)]
struct Fan {
    /// What the curve wants.
    level: Option<u8>,
    /// Last value LHM accepted.
    sent: Option<u8>,
    sent_at: f64,
    /// A value of ours may still be applied.
    held: bool,
    tries: u8,
    tried_at: Option<f64>,
    stuck: bool,
    kick_until: f64,
    zero_since: Option<f64>,
}

impl Fan {
    fn write(&mut self, now: f64, id: &str, value: u8, link: &mut impl Link) {
        self.held = true;
        self.sent = link.send(id, Some(value)).then_some(value);
        self.sent_at = now;
    }

    /// Follows the curve and sends what is worth sending. `temperature` is (held, raw).
    fn drive(
        &mut self,
        now: f64,
        config: &Ventilateur,
        mode: Mode,
        (held, raw): (f64, f64),
        reading: Option<&Commande>,
        link: &mut impl Link,
    ) {
        let minimum = config.minimum.round() as u8;
        let case = config.genre == "boitier";
        let stops = config.arret && mode == Mode::Quiet;
        let (up, down) = (curve(case, mode, minimum, held), curve(case, mode, minimum, raw));
        let spinning = reading.is_none_or(|r| r.vitesse != Some(0.0));
        let mut level = match self.level {
            None => down,
            Some(0) if stops => {
                if held >= START_AT {
                    up
                } else {
                    0
                }
            }
            Some(level) if up > level => up,
            Some(level) if down < level => down.max(level.saturating_sub(STEP_DOWN)),
            Some(level) => level,
        };
        if level > 0 && (self.level == Some(0) || (self.level.is_none() && config.arret && !spinning)) {
            self.kick_until = now + KICK;
        }
        if now < self.kick_until {
            level = level.max(KICK_PERCENT);
        } else if stops && raw < STOP_BELOW && self.level == Some(minimum) && level == minimum {
            level = 0;
        }
        self.level = Some(level);

        let reverted = reading.is_some_and(|r| r.valeur.is_none()) && self.held && now - self.sent_at >= RETRY;
        let worth = self.sent.is_none_or(|sent| {
            sent.abs_diff(level) >= 2 || (sent != level && (level == minimum || level == 0 || level == 100))
        });
        if reverted && self.sent.is_some() {
            link.send(&config.commande, None);
        }
        if reverted || worth {
            self.write(now, &config.commande, level, link);
        }
    }
}

pub struct Controller {
    configs: Vec<Ventilateur>,
    fans: Vec<Fan>,
    /// (time, processor, case) of the last good readings.
    window: VecDeque<(f64, f64, f64)>,
    stamp: f64,
    stamp_at: f64,
    good_since: Option<f64>,
    told: Vec<String>,
    missing_since: Option<f64>,
    relaunched: bool,
}

impl Controller {
    pub fn new(configs: Vec<Ventilateur>) -> Self {
        let fans = configs.iter().map(|_| Fan::default()).collect();
        Controller {
            configs,
            fans,
            window: VecDeque::new(),
            stamp: f64::NAN,
            stamp_at: 0.0,
            good_since: None,
            told: vec![],
            missing_since: None,
            relaunched: false,
        }
    }

    fn say_once(&mut self, text: String, link: &mut impl Link) {
        if !self.told.contains(&text) {
            link.say(&text);
            self.told.push(text);
        }
    }

    /// (processor, case), or nothing as soon as anything is missing.
    fn temperatures(&mut self, releve: &Releve, link: &mut impl Link) -> Option<(f64, f64)> {
        let absent = self.configs.iter().find(|c| !releve.commandes.iter().any(|r| r.id == c.commande));
        if let Some(name) = absent.map(|c| c.nom.clone()) {
            let text = format!("Je ne trouve pas le ventilateur « {name} » : je laisse faire le BIOS.");
            self.say_once(text, link);
            return None;
        }
        let cpu = releve.cpu.as_ref()?.temperature?;
        // A graphics card that says nothing is a doubt; a PC without one is not
        let case = match &releve.gpu {
            Some(gpu) => cpu.max(gpu.temperature?),
            None => cpu,
        };
        Some((cpu, case))
    }

    /// (held, raw) for this kind of fan.
    fn temperature(&self, config: &Ventilateur) -> Option<(f64, f64)> {
        let pick = |p: &(f64, f64, f64)| if config.genre == "boitier" { p.2 } else { p.1 };
        let raw = pick(self.window.back()?);
        let held = self.window.iter().map(pick).fold(raw, f64::min);
        Some((if raw >= HOT { raw } else { held }, raw))
    }

    /// Called several times a second. `stamp` changes with each new reading. Returns `true` when a fan stalled: the mode
    /// must then go back to BIOS until the user chooses again.
    pub fn tick(
        &mut self,
        now: f64,
        stamp: f64,
        releve: Option<&Releve>,
        paused: bool,
        mode: Mode,
        link: &mut impl Link,
    ) -> bool {
        let fresh = stamp != self.stamp;
        if fresh {
            if now - self.stamp_at > STALE {
                (self.good_since, self.window) = (None, VecDeque::new());
            }
            (self.stamp, self.stamp_at) = (stamp, now);
        }
        let releve = releve.filter(|_| !paused && now - self.stamp_at <= STALE);
        let temperatures = releve.and_then(|r| self.temperatures(r, link));
        match temperatures {
            None => (self.good_since, self.window) = (None, VecDeque::new()),
            Some((cpu, case)) if fresh => {
                self.good_since.get_or_insert(now);
                self.window.push_back((now, cpu, case));
                while self.window.len() > 1 && self.window[1].0 <= now - HOLD {
                    self.window.pop_front();
                }
            }
            _ => {}
        }
        let ready = temperatures.is_some() && self.good_since.is_some_and(|since| self.stamp_at - since >= GOOD);
        let mut driving = mode != Mode::Bios && ready;
        if driving && !link.guard() {
            self.say_once(NO_GUARD.into(), link);
            driving = false;
        }
        if !driving {
            self.release(now, fresh, releve, mode, link);
            self.watch_for_a_crash(now, fresh, paused, releve.is_some(), link);
            return false;
        }
        self.watch_for_a_crash(now, fresh, paused, true, link);
        if !fresh {
            return false;
        }
        let releve = releve.expect("ready means there is a reading");
        for i in 0..self.configs.len() {
            let config = self.configs[i].clone();
            let reading = releve.commandes.iter().find(|r| r.id == config.commande);
            let temperature = self.temperature(&config).expect("ready means there is a temperature");
            let fan = &mut self.fans[i];
            fan.tries = 0;
            // A missing speed is treated like 0: we could not tell whether it turns
            let stalled = fan.sent.is_some_and(|sent| f64::from(sent) >= config.minimum.round())
                && reading.is_some_and(|r| r.vitesse.unwrap_or(0.0) == 0.0);
            fan.zero_since = stalled.then(|| fan.zero_since.unwrap_or(now));
            if fan.zero_since.is_some_and(|since| now - since >= STALL) {
                link.say(&format!(
                    "Le ventilateur « {} » ne tourne pas : je rends la main au BIOS. Choisissez un mode pour reprendre.",
                    config.nom
                ));
                self.fans.iter_mut().for_each(|f| (f.zero_since, f.tried_at) = (None, None));
                self.release(now, false, Some(releve), Mode::Bios, link);
                return true;
            }
            fan.drive(now, &config, mode, temperature, reading, link);
        }
        false
    }

    /// LHM gone while a fan is still ours ("null" did not get through): the fans are frozen, maybe stopped. Started
    /// again, once per outage.
    fn watch_for_a_crash(&mut self, now: f64, fresh: bool, paused: bool, sensors: bool, link: &mut impl Link) {
        if paused {
            self.missing_since = None;
        } else if sensors {
            if fresh {
                (self.missing_since, self.relaunched) = (None, false);
            }
        } else {
            let since = *self.missing_since.get_or_insert(now);
            if now - since >= MISSING && !self.relaunched && self.fans.iter().any(|f| f.held) {
                self.relaunched = true;
                link.say(RELAUNCH);
                link.relaunch();
            }
        }
    }

    /// Hands every fan back to the BIOS. One that will not go is driven on the Normal curve, or flat out without
    /// temperatures: never a fixed speed chosen for a cooler PC.
    fn release(&mut self, now: f64, fresh: bool, releve: Option<&Releve>, mode: Mode, link: &mut impl Link) {
        for i in 0..self.configs.len() {
            let config = self.configs[i].clone();
            let reading = releve.and_then(|r| r.commandes.iter().find(|r| r.id == config.commande));
            let temperature = self.temperature(&config);
            let fan = &mut self.fans[i];
            fan.zero_since = None;
            if fresh && reading.is_some_and(|r| r.valeur.is_none()) {
                if fan.stuck {
                    link.stuck(&config.commande, false);
                }
                *fan = Fan::default();
                continue;
            }
            if fan.stuck {
                // It cannot be given back: the guardian must be there to leave it flat out if the vigie dies
                let _ = link.guard();
                match temperature {
                    Some(temperature) if fresh => {
                        fan.drive(now, &config, Mode::Normal, temperature, reading, link);
                    }
                    None if fan.sent != Some(100) && now - fan.sent_at >= RETRY => {
                        fan.level = Some(100);
                        fan.write(now, &config.commande, 100, link);
                    }
                    _ => {}
                }
                continue;
            }
            let numeric = reading.is_some_and(|r| r.valeur.is_some());
            if !(fan.held || numeric) || fan.tried_at.is_some_and(|t| now - t < RETRY) {
                continue;
            }
            if numeric && fan.tries >= NULL_TRIES {
                if fresh {
                    (fan.stuck, fan.sent, fan.level) = (true, None, None);
                    link.stuck(&config.commande, true);
                    if mode == Mode::Bios {
                        self.say_once(REBOOT.into(), link);
                    }
                }
                continue;
            }
            fan.tried_at = Some(now);
            if link.send(&config.commande, None) {
                (fan.held, fan.sent, fan.level) = (false, None, None);
                fan.tries = fan.tries.saturating_add(1);
            }
        }
    }

    /// Nothing of ours is applied, and every "null" was seen to work: the guardian can leave.
    pub fn idle(&self) -> bool {
        self.fans.iter().all(|f| !f.held && !f.stuck && f.tries == 0)
    }
}

// ---------------------------------------------------------------- sending

/// "http://127.0.0.1:8085" from the data.json address, only if it is this PC.
pub fn local_base(url: &str) -> Option<String> {
    let authority = url.strip_prefix("http://")?.split(['/', '?', '#']).next()?;
    let (host, port) = authority.split_once(':').unwrap_or((authority, "80"));
    let local = host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost");
    (local && port.parse::<u16>().is_ok()).then(|| format!("http://{authority}"))
}

/// Whether the menu offers fan control.
pub fn available(cfg: &Config) -> bool {
    !cfg.ventilateurs.is_empty() && local_base(&cfg.capteurs.url).is_some()
}

fn post(base: &str, id: &str, value: Option<u8>) -> bool {
    let id: String = id
        .bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    let value = value.map_or("null".into(), |v| v.to_string());
    // No proxy and no redirect: nothing ever leaves this PC
    let client: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(1)))
        .build()
        .into();
    let answer = client.post(format!("{base}/Sensor?action=Set&id={id}&value={value}")).send_empty();
    let text = answer.and_then(|mut a| a.body_mut().read_to_string());
    text.ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .is_some_and(|json| json["result"] == "ok")
}

/// One send at a time: a value can never arrive after the final "null".
static SEND: Mutex<()> = Mutex::new(());
/// (base, id) of the fans that may hold a value of ours.
static HELD: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static STUCK: Mutex<Vec<String>> = Mutex::new(Vec::new());
static QUITTING: AtomicBool = AtomicBool::new(false);
static RESTARTING: AtomicBool = AtomicBool::new(false);

/// "null" everywhere, 3 seconds at most. A fan that "null" does not give back is set flat out rather than left at a low speed.
fn release_held() {
    let (done, wait) = mpsc::channel();
    std::thread::spawn(move || {
        let _turn = ouvrir(&SEND);
        let held = ouvrir(&HELD).clone();
        let stuck = ouvrir(&STUCK).clone();
        // In parallel: one slow answer must not use up the time of the others
        std::thread::scope(|scope| {
            for (base, id) in &held {
                let stuck = stuck.contains(id);
                scope.spawn(move || {
                    if post(base, id, None) && !stuck {
                        ouvrir(&HELD).retain(|(_, held)| held != id);
                    }
                    if stuck {
                        post(base, id, Some(100));
                    }
                });
            }
        });
        let _ = done.send(());
    });
    let _ = wait.recv_timeout(Duration::from_secs(3));
}

/// When the vigie quits.
pub fn quit() {
    QUITTING.store(true, SeqCst);
    release_held();
}

/// Around a restart of LHM: everything back to the BIOS first, and nothing sent until the sensors are back.
pub fn during_restart<T>(restart: impl FnOnce() -> T) -> T {
    RESTARTING.store(true, SeqCst);
    release_held();
    let result = restart();
    RESTARTING.store(false, SeqCst);
    result
}

struct Lhm {
    base: String,
    /// The data.json address, for the guardian.
    url: String,
    ids: Vec<String>,
    guardian: Option<Child>,
    /// The session was ending, or the guardian would not start: do not try again right away.
    blocked: Option<Instant>,
}

impl Lhm {
    fn dismiss(&mut self) {
        if let Some(mut guardian) = self.guardian.take() {
            let _ = guardian.kill();
            let _ = guardian.wait();
        }
    }

    fn start_guardian(&self) -> Option<Child> {
        let mut command = Command::new(std::env::current_exe().ok()?);
        command.arg(GUARD).arg(std::process::id().to_string()).arg(&self.url).args(&self.ids);
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000);
        let mut child = command.spawn().ok()?;
        // It says when it is watching
        let output = child.stdout.take()?;
        let (said, wait) = mpsc::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            let _ = BufReader::new(output).read_line(&mut line);
            let _ = said.send(line);
        });
        if wait.recv_timeout(Duration::from_secs(3)).is_ok_and(|line| line.trim() == READY) {
            return Some(child);
        }
        let _ = child.kill();
        let _ = child.wait();
        None
    }
}

impl Link for Lhm {
    fn send(&mut self, id: &str, value: Option<u8>) -> bool {
        let _turn = ouvrir(&SEND);
        if value.is_some() {
            if QUITTING.load(SeqCst) || RESTARTING.load(SeqCst) {
                return false;
            }
            let entry = (self.base.clone(), id.to_owned());
            let mut held = ouvrir(&HELD);
            if !held.contains(&entry) {
                held.push(entry);
            }
        }
        let done = post(&self.base, id, value);
        if value.is_none() && done {
            ouvrir(&HELD).retain(|(_, held)| held != id);
        }
        done
    }

    fn guard(&mut self) -> bool {
        if self.blocked.is_some_and(|until| Instant::now() < until) {
            return false;
        }
        if let Some(guardian) = &mut self.guardian {
            match guardian.try_wait() {
                Ok(None) => return true,
                Ok(Some(status)) if status.code() == Some(SESSION_END) => {
                    self.guardian = None;
                    self.blocked = Some(Instant::now() + Duration::from_secs(60));
                    return false;
                }
                _ => self.dismiss(),
            }
        }
        self.guardian = self.start_guardian();
        if self.guardian.is_none() {
            self.blocked = Some(Instant::now() + Duration::from_secs(60));
        }
        self.guardian.is_some()
    }

    fn stuck(&mut self, id: &str, stuck: bool) {
        let mut all = ouvrir(&STUCK);
        all.retain(|other| other != id);
        if stuck {
            all.push(id.into());
        }
    }

    fn say(&mut self, text: &str) {
        annonces::annoncer(text, Quand::Aussitot);
    }

    fn relaunch(&mut self) {
        capteurs::lancer();
    }
}

// ---------------------------------------------------------------- the thread

/// In its own thread: a slow LHM never delays the monitoring. It only reads what the monitor already has.
pub fn start(app: AppHandle, vue: Vue) {
    std::thread::spawn(move || {
        let start = Instant::now();
        let mut current: Option<(Vec<Ventilateur>, Controller, Lhm)> = None;
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let cfg = vue.cfg();
            let base = local_base(&cfg.capteurs.url).filter(|_| !cfg.ventilateurs.is_empty());
            let unchanged = current
                .as_ref()
                .is_some_and(|(fans, _, lhm)| *fans == cfg.ventilateurs && base.as_ref() == Some(&lhm.base));
            if !unchanged {
                if let Some((.., mut lhm)) = current.take() {
                    release_held();
                    ouvrir(&STUCK).clear();
                    lhm.dismiss();
                }
                current = base.map(|base| {
                    let ids = cfg.ventilateurs.iter().map(|f| f.commande.clone()).collect();
                    let lhm = Lhm { base, url: cfg.capteurs.url.clone(), ids, guardian: None, blocked: None };
                    (cfg.ventilateurs.clone(), Controller::new(cfg.ventilateurs.clone()), lhm)
                });
            }
            let Some((_, controller, lhm)) = &mut current else { continue };
            let bureau = app.state::<Bureau>();
            let mode = ouvrir(&bureau.choix).ventilation();
            let reading = vue.instantane();
            let now = start.elapsed().as_secs_f64();
            let paused = RESTARTING.load(SeqCst);
            if controller.tick(now, reading.horodatage(), reading.releve.as_ref(), paused, mode, lhm) {
                bureau.menu.rendre_les_ventilateurs(&bureau);
            }
            if mode == Mode::Bios && controller.idle() {
                lhm.dismiss();
            }
        }
    });
}

// ---------------------------------------------------------------- the guardian process

const READY: &str = "pret";
const SESSION_END: i32 = 2;

mod guardian {
    use super::{READY, SESSION_END, Write, capteurs, local_base, post};
    use std::cell::RefCell;
    use std::ptr::{null, null_mut};
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::{
        INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, SetProcessShutdownParameters,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW,
        QS_ALLINPUT, RegisterClassW, WM_QUERYENDSESSION, WNDCLASSW,
    };

    thread_local! {
        /// (base, data.json address, ids)
        static FANS: RefCell<(String, String, Vec<String>)> = RefCell::default();
        static ENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    fn release() {
        FANS.with_borrow(|(base, _, ids)| {
            let mut left: Vec<&String> = ids.iter().collect();
            for _ in 0..3 {
                left.retain(|id| !post(base, id, None));
                if left.is_empty() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        });
    }

    /// The vigie is gone. "null" may have set an old manual speed again (LHM killed, then restarted): any command still
    /// there two seconds later is set flat out, rather than left at a fixed low speed.
    fn release_and_check() {
        release();
        std::thread::sleep(Duration::from_secs(2));
        FANS.with_borrow(|(base, url, ids)| {
            for _ in 0..5 {
                if let Ok(tree) = capteurs::lire(url) {
                    let commands = capteurs::commandes(&tree);
                    let left = ids.iter().filter(|id| commands.iter().any(|c| c.id == **id && c.valeur.is_some()));
                    if left.filter(|id| !post(base, id, Some(100))).count() == 0 {
                        break;
                    }
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
    }

    unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        if message == WM_QUERYENDSESSION {
            release(); // before answering: LHM may be closed right after
            ENDING.set(true);
            return 1;
        }
        // SAFETY: the values Windows just gave us
        unsafe { DefWindowProcW(window, message, w, l) }
    }

    /// The window class, unique to this process.
    pub fn class(pid: u32) -> Vec<u16> {
        format!("VigieFanGuard-{pid}").encode_utf16().chain([0]).collect()
    }

    /// `<pid> <url> <ids…>`: waits for the vigie to die or the session to end, then releases those fans.
    pub fn run(arguments: &[String]) -> i32 {
        let [pid, url, ids @ ..] = arguments else { return 1 };
        let (Ok(pid), Some(base), false) = (pid.parse::<u32>(), local_base(url), ids.is_empty()) else { return 1 };
        FANS.set((base, url.clone(), ids.to_vec()));
        let class = class(std::process::id());
        // SAFETY: plain Win32 calls; `class` outlives the window, and the window is never shown
        unsafe {
            // Asked to close before the others, LHM included
            SetProcessShutdownParameters(0x3FF, 0);
            let vigie = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if vigie.is_null() {
                release_and_check(); // already gone
                return 0;
            }
            let instance = GetModuleHandleW(null());
            let definition = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&definition);
            // A real top-level window: a message-only one is not told about the end of the session
            let window = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if window.is_null() {
                return 1;
            }
            let _ = writeln!(std::io::stdout(), "{READY}");
            let _ = std::io::stdout().flush();
            loop {
                let woken = MsgWaitForMultipleObjects(1, &vigie, 0, INFINITE, QS_ALLINPUT);
                let mut message: MSG = std::mem::zeroed();
                while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&message);
                }
                if ENDING.get() {
                    return SESSION_END;
                }
                if woken != WAIT_OBJECT_0 + 1 {
                    release_and_check(); // the vigie died, or the wait failed
                    return 0;
                }
            }
        }
    }
}

pub use guardian::run as guard;
