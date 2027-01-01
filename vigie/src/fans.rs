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
const STALE: f64 = 15.0; // an older reading is worth nothing, unless the sensors are read less often than that
const GOOD: f64 = 10.0; // good readings needed before driving again
const STALL: f64 = 12.0; // a commanded fan at 0 RPM that long is broken
const KICK: f64 = 4.0;
const RETRY: f64 = 2.0; // before sending again
const CHECK: f64 = 6.0; // after a send, LHM should show it: else the write was lost, or something else changed it
const NULL_RETRY: f64 = 4.0; // between two "null"
const STUCK_AFTER: f64 = 12.0; // LHM may refresh only every 10 s: still a number that long after "null" is no delay
const STOP_AFTER: f64 = 90.0; // cool that long before a fan stops: no stop and go
const MISSING: f64 = 20.0; // without sensors that long while a fan is still ours: LHM may have crashed
const HANDOVER: f64 = 60.0; // after a change of config.toml, longest wait for the BIOS to be seen back in charge
const RELAUNCH_EVERY: f64 = 60.0; // then twice and four times that: a slow start must not be killed again and again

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
const BLOCKED: &str = "Les ventilateurs sont bloqués et je ne peux pas relancer LibreHardwareMonitor : relancez-le \
                       vous-même, ou redémarrez le PC.";
const NO_CPU: &str = "Le processeur ne donne pas sa température : je laisse les ventilateurs au BIOS. \
                      LibreHardwareMonitor est-il lancé en administrateur ?";
const NO_GPU: &str = "La carte graphique ne donne pas sa température : je laisse les ventilateurs au BIOS.";
const CRASHED: &str = "Le réglage des ventilateurs s'est arrêté sur une erreur : je laisse faire le BIOS.";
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
    /// Restarts LHM, without waiting for it.
    fn relaunch(&mut self);
    /// `true`, once, when that could not be done.
    fn relaunch_failed(&mut self) -> bool;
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
    first_null_at: Option<f64>,
    stuck: bool,
    /// Stuck and not turning: flat out until the BIOS has it back.
    broken: bool,
    cool_since: Option<f64>,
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
        // Held: a short burst of load does not start the count again
        self.cool_since = (stops && held < STOP_BELOW).then(|| self.cool_since.unwrap_or(now));
        let cooled = self.cool_since.is_some_and(|since| now - since >= STOP_AFTER);
        if now < self.kick_until {
            level = level.max(KICK_PERCENT);
        } else if cooled && raw < STOP_BELOW && self.level == Some(minimum) && level == minimum {
            level = 0;
        }
        self.apply(now, config, level, reading, link);
    }

    /// Sends `level` if it is worth it, or again if LHM does not show what it was sent.
    fn apply(&mut self, now: f64, config: &Ventilateur, level: u8, reading: Option<&Commande>, link: &mut impl Link) {
        let minimum = config.minimum.round() as u8;
        self.level = Some(level);
        let lost = match (reading.map(|r| r.valeur), self.sent) {
            (Some(None), _) => self.held && now - self.sent_at >= RETRY,
            (Some(Some(shown)), Some(sent)) => (shown - f64::from(sent)).abs() >= 2.0 && now - self.sent_at > CHECK,
            _ => false,
        };
        let worth = self.sent.is_none_or(|sent| {
            sent.abs_diff(level) >= 2 || (sent != level && (level == minimum || level == 0 || level == 100))
        });
        // "null" first: the same value twice writes nothing
        if lost && self.sent.is_some() {
            link.send(&config.commande, None);
        }
        if lost || worth {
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
    relaunched_at: Option<f64>,
    relaunches: i32,
    told_blocked: bool,
    /// Seconds after which a reading is worth nothing.
    stale: f64,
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
            relaunched_at: None,
            relaunches: 0,
            told_blocked: false,
            stale: STALE,
        }
    }

    /// How often the sensors are read, in seconds.
    pub fn interval(&mut self, seconds: f64) {
        self.stale = STALE.max(2.5 * seconds);
    }

    fn say_once(&mut self, text: String, link: &mut impl Link) {
        if !self.told.contains(&text) {
            link.say(&text);
            self.told.push(text);
        }
    }

    /// (processor, case), or nothing as soon as anything is missing.
    fn temperatures(&mut self, releve: &Releve, mode: Mode, link: &mut impl Link) -> Option<(f64, f64)> {
        let absent = self.configs.iter().find(|c| !releve.commandes.iter().any(|r| r.id == c.commande));
        if let Some(name) = absent.map(|c| c.nom.clone()) {
            let text = format!("Je ne trouve pas le ventilateur « {name} » : je laisse faire le BIOS.");
            self.say_once(text, link);
            return None;
        }
        let cpu = releve.cpu.as_ref().and_then(|c| c.temperature);
        // A graphics card that says nothing is a doubt; a PC without one is not
        let gpu = releve.gpu.as_ref().map(|g| g.temperature);
        let silent = match (cpu, gpu) {
            (None, _) => NO_CPU,
            (_, Some(None)) => NO_GPU,
            (Some(cpu), gpu) => return Some((cpu, gpu.flatten().map_or(cpu, |gpu| cpu.max(gpu)))),
        };
        if mode != Mode::Bios {
            self.say_once(silent.into(), link);
        }
        None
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
            if now - self.stamp_at > self.stale {
                (self.good_since, self.window) = (None, VecDeque::new());
            }
            (self.stamp, self.stamp_at) = (stamp, now);
        }
        let releve = releve.filter(|_| !paused && now - self.stamp_at <= self.stale);
        if releve.is_none() {
            // What LHM holds is unknown from now on
            self.fans.iter_mut().for_each(|f| (f.sent, f.first_null_at, f.cool_since) = (None, None, None));
        }
        let temperatures = releve.and_then(|r| self.temperatures(r, mode, link));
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
            (fan.tries, fan.first_null_at) = (0, None);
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

    /// LHM gone while a fan is still ours ("null" did not get through): the fans are frozen, maybe stopped. It is
    /// restarted, and again after one, two, then every four minutes as long as that lasts.
    fn watch_for_a_crash(&mut self, now: f64, fresh: bool, paused: bool, sensors: bool, link: &mut impl Link) {
        if link.relaunch_failed() && !self.told_blocked {
            self.told_blocked = true;
            link.say(BLOCKED);
        }
        if paused {
            self.missing_since = None;
        } else if sensors {
            if fresh {
                (self.missing_since, self.relaunched_at, self.told_blocked) = (None, None, false);
                self.relaunches = 0;
            }
        } else {
            let since = *self.missing_since.get_or_insert(now);
            let wait = RELAUNCH_EVERY * f64::from(1 << (self.relaunches - 1).clamp(0, 2));
            let due = self.relaunched_at.is_none_or(|at| now - at >= wait);
            if now - since >= MISSING && due && self.fans.iter().any(|f| f.held) {
                if self.relaunched_at.is_none() {
                    link.say(RELAUNCH);
                }
                self.relaunched_at = Some(now);
                self.relaunches += 1;
                link.relaunch();
            }
        }
    }

    /// Hands every fan back to the BIOS. One that will not go is driven on the Normal curve, or flat out without
    /// temperatures or when it does not turn: never a fixed speed chosen for a cooler PC.
    fn release(&mut self, now: f64, fresh: bool, releve: Option<&Releve>, mode: Mode, link: &mut impl Link) {
        for i in 0..self.configs.len() {
            let config = self.configs[i].clone();
            let reading = releve.and_then(|r| r.commandes.iter().find(|r| r.id == config.commande));
            let temperature = self.temperature(&config);
            let fan = &mut self.fans[i];
            fan.cool_since = None;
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
                let stopped =
                    fan.sent.is_some_and(|sent| sent > 0) && reading.is_some_and(|r| r.vitesse.unwrap_or(0.0) == 0.0);
                if fresh {
                    fan.zero_since = stopped.then(|| fan.zero_since.unwrap_or(now));
                }
                let stalled = !fan.broken && fan.zero_since.is_some_and(|since| now - since >= STALL);
                fan.broken |= stalled;
                match temperature {
                    Some(temperature) if !fan.broken => {
                        if fresh {
                            fan.drive(now, &config, Mode::Normal, temperature, reading, link);
                        }
                    }
                    _ if now - fan.sent_at >= RETRY => fan.apply(now, &config, 100, reading, link),
                    _ => {}
                }
                if stalled {
                    self.say_once(
                        format!("Le ventilateur « {} » ne tourne pas : je le mets à fond.", config.nom),
                        link,
                    );
                }
                if mode == Mode::Bios {
                    self.say_once(REBOOT.into(), link);
                }
                continue;
            }
            fan.zero_since = None;
            let shown = reading.and_then(|r| r.valeur);
            if !(fan.held || shown.is_some()) || fan.tried_at.is_some_and(|t| now - t < NULL_RETRY) {
                continue;
            }
            let long_enough = fan.first_null_at.is_some_and(|t| now - t >= STUCK_AFTER);
            if shown.is_some() && fan.tries >= NULL_TRIES && long_enough {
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
            // A lost "null" leaves LHM believing it is done: only a value, then "null", writes again
            if let (true, Some(shown)) = (fan.tries > 0, shown) {
                fan.held = true;
                link.send(&config.commande, Some(shown.round() as u8));
            }
            if link.send(&config.commande, None) {
                (fan.held, fan.sent, fan.level) = (false, None, None);
                fan.tries = fan.tries.saturating_add(1);
                fan.first_null_at.get_or_insert(now);
            }
        }
    }

    /// Nothing of ours is applied, and every "null" was seen to work: the guardian can leave.
    pub fn idle(&self) -> bool {
        self.fans.iter().all(|f| !f.held && !f.stuck && f.tries == 0)
    }

    /// May these fans be replaced by `next`? Each was seen back with the BIOS, or that took too long. One that is stuck
    /// must stay described, or it would be left at a fixed speed with nobody to drive it.
    fn replaceable(&self, next: &[Ventilateur], waited: f64) -> bool {
        self.fans.iter().zip(&self.configs).all(|(fan, config)| {
            if fan.stuck {
                next.iter().any(|v| v.commande == config.commande)
            } else {
                waited >= HANDOVER || (!fan.held && fan.tries == 0)
            }
        })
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
    /// The restart of LHM under way, and whether it worked.
    relaunching: Option<mpsc::Receiver<bool>>,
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
        // It kills first: a hung LHM ignores "run". In its own thread, as that takes seconds
        let (done, result) = mpsc::channel();
        std::thread::spawn(move || done.send(capteurs::relancer()));
        self.relaunching = Some(result);
    }

    fn relaunch_failed(&mut self) -> bool {
        let Some(Ok(worked)) = self.relaunching.as_ref().map(|r| r.try_recv()) else { return false };
        self.relaunching = None;
        !worked
    }
}

/// When the fans described in config.toml change.
fn retire(mut lhm: Lhm) {
    release_held();
    ouvrir(&STUCK).clear();
    // While something is still held, its guardian stays: it will act when the vigie dies
    if ouvrir(&HELD).is_empty() {
        lhm.dismiss();
    }
}

/// A bug must not leave the fans at a fixed speed.
fn protected(run: impl FnOnce(), say: impl FnOnce(&str)) {
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).is_err() {
        release_held();
        say(CRASHED);
    }
}

// ---------------------------------------------------------------- the thread

/// In its own thread: a slow LHM never delays the monitoring. It only reads what the monitor already has.
pub fn start(app: AppHandle, vue: Vue) {
    std::thread::spawn(move || protected(|| run(&app, &vue), |text| annonces::annoncer(text, Quand::Aussitot)));
}

fn run(app: &AppHandle, vue: &Vue) {
    let start = Instant::now();
    let mut current: Option<(Vec<Ventilateur>, Controller, Lhm)> = None;
    let mut leaving_since: Option<f64> = None;
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let cfg = vue.cfg();
        let base = local_base(&cfg.capteurs.url).filter(|_| !cfg.ventilateurs.is_empty());
        let unchanged = current
            .as_ref()
            .is_some_and(|(fans, _, lhm)| *fans == cfg.ventilateurs && base.as_ref() == Some(&lhm.base));
        let now = start.elapsed().as_secs_f64();
        // Same LHM, other fans: these are first given back, and seen to be, before they are forgotten
        let leaving = !unchanged
            && current.as_ref().is_some_and(|(_, controller, lhm)| {
                let waited = now - *leaving_since.get_or_insert(now);
                local_base(&cfg.capteurs.url).as_ref() == Some(&lhm.base)
                    && !controller.replaceable(&cfg.ventilateurs, waited)
            });
        if !leaving {
            leaving_since = None;
        }
        if !unchanged && !leaving {
            if let Some((.., lhm)) = current.take() {
                retire(lhm);
            }
            current = base.map(|base| {
                let ids = cfg.ventilateurs.iter().map(|f| f.commande.clone()).collect();
                let url = cfg.capteurs.url.clone();
                let lhm = Lhm { base, url, ids, guardian: None, blocked: None, relaunching: None };
                (cfg.ventilateurs.clone(), Controller::new(cfg.ventilateurs.clone()), lhm)
            });
        }
        let Some((_, controller, lhm)) = &mut current else { continue };
        controller.interval(cfg.capteurs.intervalle);
        let bureau = app.state::<Bureau>();
        let mode = if leaving { Mode::Bios } else { ouvrir(&bureau.choix).ventilation() };
        let reading = vue.instantane();
        if leaving && reading.releve.is_none() {
            leaving_since = Some(now); // LHM gone: the wait starts when it is back, and this controller restarts it
        }
        let paused = RESTARTING.load(SeqCst);
        if controller.tick(now, reading.horodatage(), reading.releve.as_ref(), paused, mode, lhm) {
            bureau.menu.rendre_les_ventilateurs(&bureau);
        }
        if mode == Mode::Bios && controller.idle() {
            lhm.dismiss();
        }
    }
}

// ---------------------------------------------------------------- the guardian process

const READY: &str = "pret";
const SESSION_END: i32 = 2;

mod guardian {
    use super::{READY, SESSION_END, Write, capteurs, local_base, post};
    use std::cell::RefCell;
    use std::ptr::{null, null_mut};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::{
        INFINITE, OpenProcess, PROCESS_SYNCHRONIZE, SetProcessShutdownParameters,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW,
        QS_ALLINPUT, RegisterClassW, WM_QUERYENDSESSION, WNDCLASSW,
    };

    const WATCH: Duration = Duration::from_secs(12);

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

    /// The vigie is gone. "null" may have been lost, or may set an old manual speed again (LHM killed, then
    /// restarted). The sensors are watched for 12 seconds, as LHM may refresh only every 10; what is still commanded
    /// then is set flat out, rather than left at a fixed low speed.
    fn release_and_check() {
        release();
        FANS.with_borrow(|(base, url, ids)| {
            let start = Instant::now();
            let mut retry = Duration::from_secs(4);
            let mut left: Vec<(&String, u8)> = vec![];
            while start.elapsed() < WATCH {
                std::thread::sleep(Duration::from_secs(1));
                if let Ok(tree) = capteurs::lire(url) {
                    let shown = capteurs::commandes(&tree);
                    let of = |id: &String| shown.iter().find(|c| c.id == *id);
                    if ids.iter().all(|id| of(id).is_some_and(|c| c.valeur.is_none())) {
                        return;
                    }
                    let value = |id| Some((id, of(id)?.valeur?.round() as u8));
                    left = ids.iter().filter_map(value).collect();
                }
                if start.elapsed() >= retry && retry < WATCH {
                    retry += Duration::from_secs(4);
                    // A lost "null": a value, then "null", writes again
                    for (id, value) in &left {
                        post(base, id, Some(*value));
                        post(base, id, None);
                    }
                }
            }
            for _ in 0..3 {
                left.retain(|(id, _)| !post(base, id, Some(100)));
                if left.is_empty() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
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
