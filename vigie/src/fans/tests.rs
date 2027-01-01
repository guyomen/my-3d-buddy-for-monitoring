use super::*;
use crate::capteurs::{Cpu, Gpu};
use std::net::TcpListener;
use std::sync::Arc;

const CPU: &str = "/lpc/x/0/control/0";
const CASE: &str = "/lpc/x/0/control/2";
const FRONT: &str = "/lpc/x/0/control/3";

fn configs() -> Vec<Ventilateur> {
    let fan = |commande: &str, nom: &str, genre: &str, minimum, arret| Ventilateur {
        commande: commande.into(),
        nom: nom.into(),
        genre: genre.into(),
        minimum,
        arret,
    };
    vec![
        fan(CPU, "ventirad", "processeur", 20.0, false),
        fan(CASE, "boîtier", "boitier", 20.0, false),
        fan(FRONT, "façade", "boitier", 50.0, true),
    ]
}

/// A fan control as LHM 0.9.6 and its IT87 chip do it (Control.cs, IT87XX.cs).
#[derive(Clone, Copy, Default)]
struct Chip {
    /// LHM's mode: none yet, default, or software.
    software: Option<bool>,
    value: u8,
    /// The registers: a manual speed, or `None` when the BIOS commands.
    register: Option<u8>,
    /// What the registers held before the first write: "null" puts that back.
    saved: Option<Option<u8>>,
    /// Writes silently lost: the bus was busy.
    lose: u32,
}

impl Chip {
    fn write(&mut self, value: Option<u8>) {
        if self.lose > 0 {
            self.lose -= 1;
            return;
        }
        match value {
            Some(_) => {
                self.saved.get_or_insert(self.register);
                self.register = value;
            }
            None => self.register = self.saved.take().unwrap_or(self.register),
        }
    }

    /// Only a change of mode or of value reaches the chip.
    fn set(&mut self, value: Option<u8>) {
        let Some(value) = value else {
            if self.software.replace(false) != Some(false) {
                self.write(None);
            }
            return;
        };
        if self.software.replace(true) != Some(true) {
            self.write(Some(self.value));
        }
        if self.value != value {
            self.value = value;
            self.write(Some(value));
        }
    }

    /// LHM killed and restarted while this manual speed was set: it forgets, the chip does not.
    fn killed_at(&mut self, speed: u8) {
        (self.software, self.saved, self.register) = (None, None, Some(speed));
    }
}

/// What the fake PC does with what it is sent.
#[derive(Default)]
struct Pc {
    chips: [Chip; 3],
    log: Vec<(&'static str, Option<u8>)>,
    said: Vec<String>,
    stuck: Vec<String>,
    no_guard: bool,
    /// LHM does not answer.
    down: bool,
    guards: usize,
    relaunches: usize,
    /// The scheduled task is missing.
    no_task: bool,
    failed: bool,
}

impl Pc {
    fn chip(&mut self, id: &str) -> &mut Chip {
        &mut self.chips[[CPU, CASE, FRONT].iter().position(|known| *known == id).unwrap()]
    }
}

impl Link for Pc {
    fn send(&mut self, id: &str, value: Option<u8>) -> bool {
        let name = [CPU, CASE, FRONT].into_iter().find(|known| *known == id).unwrap();
        self.log.push((name, value));
        if !self.down {
            self.chip(id).set(value);
        }
        !self.down
    }

    fn guard(&mut self) -> bool {
        self.guards += 1;
        !self.no_guard
    }

    fn stuck(&mut self, id: &str, stuck: bool) {
        self.stuck.retain(|other| other != id);
        if stuck {
            self.stuck.push(id.into());
        }
    }

    fn say(&mut self, text: &str) {
        self.said.push(text.into());
    }

    fn relaunch(&mut self) {
        self.relaunches += 1;
        self.failed = self.no_task;
    }

    fn relaunch_failed(&mut self) -> bool {
        std::mem::take(&mut self.failed)
    }
}

struct Bench {
    controller: Controller,
    pc: Pc,
    mode: Mode,
    now: f64,
    stamp: f64,
    cpu: Option<f64>,
    gpu: Option<f64>,
    front_rpm: f64,
    /// How often LHM refreshes what it shows, and what it shows.
    refresh: f64,
    refreshed_at: f64,
    shown: [Option<f64>; 3],
    lost: bool,
    paused: bool,
    stalled: bool,
}

impl Bench {
    fn new(mode: Mode, temperature: f64) -> Self {
        Bench {
            controller: Controller::new(configs()),
            pc: Pc::default(),
            mode,
            now: 0.0,
            stamp: 0.0,
            cpu: Some(temperature),
            gpu: Some(30.0),
            front_rpm: 1000.0,
            refresh: 0.0,
            refreshed_at: 0.0,
            shown: [None; 3],
            lost: false,
            paused: false,
            stalled: false,
        }
    }

    /// Driving, ten seconds after the first reading.
    fn driving(mode: Mode, temperature: f64) -> Self {
        let mut bench = Bench::new(mode, temperature);
        bench.turns(6);
        bench
    }

    fn releve(&self) -> Releve {
        let cpu = Cpu { nom: "c".into(), charge: None, temperature: self.cpu, puissance: None, frequence: None };
        let gpu = Gpu {
            nom: "g".into(),
            charge: None,
            temperature: self.gpu,
            point_chaud: None,
            memoire: None,
            memoire_utilisee: None,
            memoire_totale: None,
            puissance: None,
            ventilateur: None,
        };
        let command = |i: usize, id: &str, speed| Commande {
            id: id.into(),
            valeur: self.shown[i],
            vitesse: Some(speed),
            ..Commande::default()
        };
        let commandes = vec![command(0, CPU, 800.0), command(1, CASE, 600.0), command(2, FRONT, self.front_rpm)];
        Releve { cpu: Some(cpu), gpu: Some(gpu), commandes, ..Releve::default() }
    }

    fn tick(&mut self, seconds: f64, fresh: bool) {
        self.now += seconds;
        if fresh {
            self.stamp += 1.0;
        }
        if fresh && self.now - self.refreshed_at >= self.refresh {
            self.refreshed_at = self.now;
            self.shown = self.pc.chips.map(|c| c.register.map(f64::from));
        }
        let releve = (!self.lost).then(|| self.releve());
        self.pc.log.clear();
        self.stalled |=
            self.controller.tick(self.now, self.stamp, releve.as_ref(), self.paused, self.mode, &mut self.pc);
    }

    /// A new reading every two seconds. Returns all that was sent.
    fn turns(&mut self, n: usize) -> Vec<(&'static str, Option<u8>)> {
        let mut all = vec![];
        for _ in 0..n {
            self.tick(2.0, true);
            all.append(&mut self.pc.log.clone());
        }
        all
    }

    /// What the chip really does.
    fn command(&self, id: &str) -> Option<f64> {
        self.commands()[[CPU, CASE, FRONT].iter().position(|known| *known == id).unwrap()]
    }

    fn commands(&self) -> [Option<f64>; 3] {
        self.pc.chips.map(|c| c.register.map(f64::from))
    }
}

fn of(log: &[(&'static str, Option<u8>)], id: &str) -> Vec<Option<u8>> {
    log.iter().filter(|(fan, _)| *fan == id).map(|(_, value)| *value).collect()
}

const NULLS: [(&str, Option<u8>); 3] = [(CPU, None), (CASE, None), (FRONT, None)];

#[test]
fn curves() {
    let quiet = |case, minimum, t| curve(case, Mode::Quiet, minimum, t);
    for (t, cpu, case, front) in [
        (30.0, 20, 20, 50),
        (45.0, 20, 20, 50),
        (50.0, 25, 20, 50),
        (60.0, 35, 30, 50),
        (65.0, 45, 35, 50),
        (70.0, 55, 48, 55),
        (75.0, 70, 60, 60),
        (80.0, 85, 80, 80),
        (85.0, 100, 100, 100),
        (99.0, 100, 100, 100),
    ] {
        assert_eq!((quiet(false, 20, t), quiet(true, 20, t), quiet(true, 50, t)), (cpu, case, front), "{t}");
        // Normal: the same, 8 °C earlier
        assert_eq!(curve(false, Mode::Normal, 20, t - 8.0), cpu, "{t}");
        assert_eq!(curve(true, Mode::Normal, 50, t - 8.0), front, "{t}");
    }
}

#[test]
fn drives_after_ten_seconds_of_good_readings() {
    let mut b = Bench::new(Mode::Quiet, 70.0);
    b.gpu = Some(50.0);
    assert!(b.turns(5).is_empty());
    b.turns(1);
    // Case fans follow the hotter of processor and graphics card
    assert_eq!(b.commands(), [Some(55.0), Some(48.0), Some(55.0)]);
    b.gpu = Some(75.0);
    b.turns(5);
    assert_eq!(b.commands(), [Some(55.0), Some(60.0), Some(60.0)]);
}

#[test]
fn a_rise_must_last_eight_seconds() {
    let mut b = Bench::driving(Mode::Quiet, 50.0);
    b.cpu = Some(70.0);
    assert!(of(&b.turns(4), CPU).is_empty());
    b.turns(1);
    assert_eq!(b.command(CPU), Some(55.0));
    // A spike of one reading is ignored
    b.cpu = Some(79.0);
    b.turns(1);
    b.cpu = Some(70.0);
    b.turns(6);
    assert_eq!(b.command(CPU), Some(55.0));
}

#[test]
fn from_eighty_degrees_the_raw_value_counts_at_once() {
    let mut b = Bench::driving(Mode::Quiet, 50.0);
    b.cpu = Some(80.0);
    b.turns(1);
    assert_eq!(b.commands(), [Some(85.0), Some(80.0), Some(80.0)]);
}

#[test]
fn goes_down_three_points_a_turn() {
    let mut b = Bench::driving(Mode::Quiet, 90.0);
    b.cpu = Some(50.0);
    let sent = of(&b.turns(3), CPU);
    assert_eq!(sent, [Some(97), Some(94), Some(91)]);
    // A dip of one reading costs one step only
    b.cpu = Some(90.0);
    b.turns(5);
    b.cpu = Some(50.0);
    b.turns(1);
    b.cpu = Some(90.0);
    b.turns(1);
    assert_eq!(b.command(CPU), Some(100.0));
}

#[test]
fn sends_two_points_or_the_arrival_at_a_bound() {
    let mut b = Bench::driving(Mode::Quiet, 50.0);
    assert_eq!(b.command(CPU), Some(25.0));
    b.cpu = Some(51.0);
    assert!(of(&b.turns(8), CPU).is_empty()); // 26 %
    b.cpu = Some(52.0);
    assert_eq!(of(&b.turns(8), CPU), [Some(27)]);
    b.cpu = Some(46.0);
    assert_eq!(of(&b.turns(1), CPU), [Some(24)]);
    assert_eq!(of(&b.turns(1), CPU), [Some(21)]);
    b.cpu = Some(45.0);
    assert_eq!(of(&b.turns(1), CPU), [Some(20)]); // one point, but it is the minimum
}

#[test]
fn a_case_fan_stops_when_cool_and_restarts_with_a_kick() {
    let mut b = Bench::driving(Mode::Quiet, 40.0);
    assert_eq!(b.command(FRONT), Some(50.0));
    // 90 seconds cool first
    b.turns(44);
    assert_eq!(b.command(FRONT), Some(50.0));
    b.turns(1);
    // Only the one allowed to: the others never stop
    assert_eq!(b.commands(), [Some(20.0), Some(20.0), Some(0.0)]);
    b.front_rpm = 0.0;
    b.cpu = Some(53.0);
    assert!(of(&b.turns(20), FRONT).is_empty() && !b.stalled); // stopped is not stalled
    b.cpu = Some(54.0);
    assert!(of(&b.turns(4), FRONT).is_empty());
    assert_eq!(of(&b.turns(1), FRONT), [Some(60)]);
    b.front_rpm = 1000.0;
    assert!(of(&b.turns(1), FRONT).is_empty()); // 4 seconds at 60 % at least
    assert_eq!(of(&b.turns(4), FRONT), [Some(57), Some(54), Some(51), Some(50)]);
    // Between 48 and 54 it keeps turning
    b.cpu = Some(48.0);
    b.turns(10);
    assert_eq!(b.command(FRONT), Some(50.0));
    b.cpu = Some(47.0);
    b.turns(45);
    assert_eq!(b.command(FRONT), Some(50.0));
    b.turns(1);
    assert_eq!(b.command(FRONT), Some(0.0));
    // Normal mode never stops it, and starts it again with a kick
    b.mode = Mode::Normal;
    b.turns(1);
    assert_eq!(b.command(FRONT), Some(60.0));
    b.turns(20);
    assert_eq!(b.command(FRONT), Some(50.0));
}

#[test]
fn two_second_bursts_do_not_keep_a_case_fan_running() {
    for every in [8, 15, 30, 45] {
        let mut b = Bench::driving(Mode::Quiet, 35.0);
        let stops = (1..300).filter(|turn| {
            b.cpu = Some(if turn % every == 0 { 55.0 } else { 35.0 });
            of(&b.turns(1), FRONT).contains(&Some(0))
        });
        assert_eq!(stops.count(), 1, "a burst every {every} readings"); // once, for good
    }
}

#[test]
fn short_bursts_of_load_do_not_make_a_fan_stop_and_go() {
    let mut b = Bench::driving(Mode::Quiet, 45.0);
    let stops = (0..300).filter(|turn| {
        b.cpu = Some(if turn % 10 < 5 { 58.0 } else { 45.0 }); // 10 seconds each, for 10 minutes
        of(&b.turns(1), FRONT).contains(&Some(0))
    });
    assert_eq!(stops.count(), 0);
}

#[test]
fn in_doubt_everything_goes_back_to_the_bios() {
    let doubts: [fn(&mut Bench); 4] = [|b| b.cpu = None, |b| b.gpu = None, |b| b.lost = true, |b| b.paused = true];
    for (i, doubt) in doubts.into_iter().enumerate() {
        let mut b = Bench::driving(Mode::Quiet, 70.0);
        doubt(&mut b);
        assert_eq!(b.turns(1), NULLS, "{i}");
        assert!(b.turns(3).is_empty() && b.controller.fans.iter().all(|f| !f.held), "{i}");
        (b.cpu, b.gpu, b.lost, b.paused) = (Some(70.0), Some(30.0), false, false);
        assert!(b.turns(5).is_empty(), "{i}"); // ten good seconds first
        b.turns(1);
        assert_eq!(b.command(CPU), Some(55.0), "{i}");
    }
}

#[test]
fn a_reading_older_than_fifteen_seconds_is_worth_nothing() {
    let mut b = Bench::driving(Mode::Quiet, 70.0);
    b.tick(15.0, false);
    assert!(b.pc.log.is_empty());
    b.tick(0.5, false);
    assert_eq!(b.pc.log, NULLS);
    // Coming back from sleep: the old history is forgotten
    assert!(b.turns(5).is_empty());
    assert!(!b.turns(1).is_empty());
}

#[test]
fn after_a_restart_the_old_reading_does_not_count() {
    let mut b = Bench::driving(Mode::Quiet, 70.0);
    b.paused = true;
    b.tick(0.5, false);
    assert_eq!(b.pc.log, NULLS);
    b.paused = false;
    (0..40).for_each(|_| {
        b.tick(0.5, false);
        assert!(b.pc.log.is_empty());
    });
}

#[test]
fn a_fan_that_does_not_turn_gives_everything_back() {
    let mut b = Bench::driving(Mode::Quiet, 70.0);
    b.front_rpm = 0.0;
    b.turns(6);
    assert!(!b.stalled);
    assert_eq!(b.turns(1), NULLS);
    assert!(b.stalled && b.pc.said.len() == 1 && b.pc.said[0].contains("façade"), "{:?}", b.pc.said);
    // The caller puts the mode back to BIOS: nothing more until the user chooses again
    b.mode = Mode::Bios;
    assert!(b.turns(20).is_empty() && b.controller.idle() && b.pc.said.len() == 1);
    (b.mode, b.front_rpm) = (Mode::Quiet, 1000.0);
    b.turns(1);
    assert_eq!(b.command(CPU), Some(55.0));
}

#[test]
fn bios_mode_only_sends_null_over_a_number() {
    let mut b = Bench::new(Mode::Bios, 70.0);
    assert!(b.turns(20).is_empty());
    // Restored by LHM after a clean restart
    b.pc.chips[1].set(Some(30));
    assert_eq!(b.turns(1), [(CASE, None)]);
    assert!(b.turns(10).is_empty() && b.controller.idle() && b.pc.said.is_empty());
}

#[test]
fn a_command_that_survives_null_is_driven_on_the_normal_curve() {
    let mut b = Bench::driving(Mode::Quiet, 70.0);
    b.pc.chips.iter_mut().for_each(|c| c.killed_at(25));
    b.mode = Mode::Bios;
    b.tick(0.5, false);
    assert_eq!(b.pc.log, NULLS);
    assert_eq!(b.commands(), [Some(25.0); 3]); // "null" does not give them back
    assert!(!b.controller.idle());
    b.turns(5);
    assert!(b.pc.said.is_empty() && b.pc.stuck.is_empty()); // not before 12 seconds
    let guards = b.pc.guards;
    b.turns(3);
    assert_eq!(b.commands(), [Some(79.0), Some(72.0), Some(72.0)]);
    assert!(b.pc.guards > guards); // watched, even in BIOS mode
    assert!(!b.controller.idle() && b.pc.stuck.len() == 3);
    b.cpu = Some(85.0);
    assert!(b.turns(30).iter().all(|(_, value)| value.is_some())); // no more null
    assert_eq!(b.command(CPU), Some(100.0));
    assert!(b.pc.said.len() == 1 && b.pc.said[0].contains("Redémarrez"), "{:?}", b.pc.said);
    // Without temperatures, no fixed low speed: flat out
    b.cpu = Some(50.0);
    b.turns(40);
    b.cpu = None;
    b.turns(2);
    assert_eq!(b.commands(), [Some(100.0); 3]);
    // The PC restarted: the BIOS commands again
    (b.pc.chips, b.cpu) = (Default::default(), Some(50.0));
    assert!(b.turns(10).is_empty() && b.controller.idle() && b.pc.stuck.is_empty());
}

#[test]
fn a_write_lost_or_changed_elsewhere_is_sent_again() {
    // The bus was busy: LHM answered "ok" and wrote nothing
    let mut b = Bench::driving(Mode::Quiet, 50.0);
    b.pc.chips.iter_mut().for_each(|c| c.lose = 1);
    b.cpu = Some(90.0);
    b.turns(1);
    assert_eq!(b.command(CPU), Some(25.0));
    b.turns(3);
    assert_eq!(b.command(CPU), Some(25.0)); // 6 seconds to show it
    assert_eq!(of(&b.turns(1), CPU), [None, Some(100)]);
    assert_eq!(b.commands(), [Some(100.0); 3]);
    // A slider moved in LHM
    b.pc.chips[0].set(Some(50));
    b.turns(5);
    assert_eq!(b.command(CPU), Some(100.0));
    // LHM restarted with an old value while the sensors were gone
    (b.lost, b.pc.down) = (true, true);
    b.turns(5);
    b.pc.chips[0].killed_at(30);
    (b.lost, b.pc.down) = (false, false);
    b.turns(12);
    assert_eq!(b.command(CPU), Some(100.0));
}

#[test]
fn a_stuck_fan_is_checked_too() {
    let mut b = Bench::new(Mode::Bios, 90.0);
    b.pc.chips.iter_mut().for_each(|c| c.killed_at(30));
    b.turns(12);
    assert_eq!(b.commands(), [Some(100.0); 3]);
    (b.lost, b.pc.down) = (true, true);
    b.turns(15);
    // LHM back with its saved 30
    b.pc.chips.iter_mut().for_each(|c| {
        c.killed_at(30);
        c.set(Some(30));
    });
    (b.lost, b.pc.down) = (false, false);
    b.turns(12);
    assert_eq!(b.commands(), [Some(100.0); 3]);
}

#[test]
fn choosing_the_bios_with_a_stuck_fan_says_to_reboot() {
    let mut b = Bench::driving(Mode::Quiet, 70.0);
    b.pc.chips.iter_mut().for_each(|c| c.killed_at(25));
    // Found stuck while the temperatures were missing
    b.cpu = None;
    b.turns(12);
    assert!(b.pc.stuck.len() == 3 && !b.pc.said.iter().any(|s| s.contains("Redémarrez")), "{:?}", b.pc.said);
    b.mode = Mode::Bios;
    b.turns(3);
    assert_eq!(b.pc.said.iter().filter(|s| s.contains("Redémarrez")).count(), 1);
}

#[test]
fn one_lost_null_is_not_a_stuck_fan() {
    let mut b = Bench::driving(Mode::Quiet, 50.0);
    b.pc.chips[0].lose = 1;
    b.mode = Mode::Bios;
    b.turns(30);
    assert_eq!(b.commands(), [None; 3]);
    assert!(b.pc.stuck.is_empty() && b.pc.said.is_empty() && b.controller.idle());
}

#[test]
fn a_fan_is_forgotten_only_once_the_bios_has_it_back() {
    let mut b = Bench::driving(Mode::Quiet, 40.0);
    let kept = &configs()[1..]; // the processor's fan is no longer described
    assert!(!b.controller.replaceable(kept, 0.0));
    b.mode = Mode::Bios;
    b.pc.chip(CPU).lose = 1;
    b.turns(1);
    assert!(b.command(CPU).is_some() && !b.controller.replaceable(kept, 2.0)); // accepted, but lost
    b.turns(4);
    assert!(b.commands() == [None; 3] && b.controller.replaceable(kept, 10.0));
    // LHM no longer there: not for ever
    let mut b = Bench::driving(Mode::Quiet, 40.0);
    (b.mode, b.pc.down) = (Mode::Bios, true);
    b.turns(3);
    assert!(!b.controller.replaceable(kept, 6.0) && b.controller.replaceable(kept, HANDOVER));
    // A stuck one is kept, unless the next description has it too
    let mut b = Bench::driving(Mode::Quiet, 40.0);
    b.pc.chip(CPU).killed_at(20);
    b.mode = Mode::Bios;
    b.turns(15);
    assert!(b.command(CPU).is_some());
    assert!(!b.controller.replaceable(kept, HANDOVER) && b.controller.replaceable(&configs(), 0.0));
}

#[test]
fn a_slow_lhm_is_not_a_stuck_one() {
    let mut b = Bench::new(Mode::Quiet, 60.0);
    b.refresh = 10.0;
    b.turns(40);
    b.mode = Mode::Bios;
    b.turns(40);
    assert_eq!(b.commands(), [None; 3]);
    assert!(b.pc.stuck.is_empty() && b.pc.said.is_empty() && b.controller.idle(), "{:?}", b.pc.said);
}

#[test]
fn a_stuck_fan_that_does_not_turn_is_set_flat_out() {
    let mut b = Bench::new(Mode::Bios, 70.0);
    b.pc.chips[2].killed_at(30);
    b.turns(12);
    assert_eq!(b.command(FRONT), Some(72.0));
    b.front_rpm = 0.0;
    b.turns(6);
    assert_eq!(b.command(FRONT), Some(72.0));
    b.turns(2);
    assert_eq!(b.command(FRONT), Some(100.0));
    b.front_rpm = 900.0;
    b.turns(20);
    assert_eq!(b.command(FRONT), Some(100.0));
    assert_eq!(b.pc.said.iter().filter(|s| s.contains("façade")).count(), 1, "{:?}", b.pc.said);
}

#[test]
fn a_mode_that_can_do_nothing_says_why_once() {
    for (doubt, word) in [((|b| b.cpu = None) as fn(&mut Bench), "processeur"), (|b| b.gpu = None, "carte graphique")] {
        let mut b = Bench::new(Mode::Quiet, 70.0);
        doubt(&mut b);
        b.turns(20);
        assert!(b.pc.said.len() == 1 && b.pc.said[0].contains(word), "{:?}", b.pc.said);
        let mut b = Bench::new(Mode::Bios, 70.0);
        doubt(&mut b);
        b.turns(20);
        assert!(b.pc.said.is_empty());
    }
    // Sensors read every 20 seconds are not stale in between
    let mut b = Bench::new(Mode::Quiet, 70.0);
    b.controller.interval(20.0);
    for _ in 0..3 {
        b.tick(20.0, true);
        b.tick(19.0, false);
        b.now -= 19.0;
    }
    assert_eq!(b.command(CPU), Some(55.0));
}

#[test]
fn a_command_back_to_bios_is_sent_again_after_null() {
    let mut b = Bench::driving(Mode::Quiet, 70.0);
    b.turns(2);
    b.pc.chips.iter_mut().for_each(|c| c.register = None); // waking up from sleep, or another program
    let sent = b.turns(1);
    assert_eq!(of(&sent, CPU), [None, Some(55)]);
    assert_eq!(b.command(CPU), Some(55.0));
}

#[test]
fn lhm_crashing_while_we_drive_is_restarted_less_and_less_often() {
    let mut b = Bench::driving(Mode::Quiet, 70.0);
    (b.lost, b.pc.down) = (true, true);
    b.turns(10);
    assert_eq!(b.pc.relaunches, 0); // 18 seconds
    b.turns(1);
    assert_eq!(b.pc.relaunches, 1);
    b.turns(29);
    assert_eq!(b.pc.relaunches, 1);
    b.turns(1);
    assert_eq!(b.pc.relaunches, 2);
    b.turns(59);
    assert_eq!(b.pc.relaunches, 2); // the second wait is twice as long
    b.turns(1);
    assert_eq!(b.pc.relaunches, 3);
    b.turns(240);
    assert!(b.pc.relaunches == 5 && b.pc.said.len() == 1 && b.pc.said[0].contains("relance"), "{:?}", b.pc.said);
    // Back, then gone again: a new outage
    (b.lost, b.pc.down) = (false, false);
    b.turns(10);
    (b.lost, b.pc.down, b.pc.no_task) = (true, true, true);
    b.turns(100);
    assert!(b.pc.said.len() == 3 && b.pc.said[2].contains("redémarrez le PC"), "{:?}", b.pc.said);

    // Sensors lost but LHM answers: "null" gets through, nothing to restart
    let mut b = Bench::driving(Mode::Quiet, 70.0);
    b.lost = true;
    b.turns(60);
    assert!(b.pc.relaunches == 0 && b.controller.fans.iter().all(|f| !f.held));

    // Nothing of ours, or a restart under way: nothing to restart either
    let mut b = Bench::new(Mode::Bios, 70.0);
    (b.lost, b.pc.down) = (true, true);
    b.turns(60);
    assert_eq!(b.pc.relaunches, 0);
    let mut b = Bench::driving(Mode::Quiet, 70.0);
    (b.lost, b.paused, b.pc.down) = (true, true, true);
    b.turns(60);
    assert_eq!(b.pc.relaunches, 0);
}

#[test]
fn without_a_guardian_nothing_is_driven() {
    let mut b = Bench::new(Mode::Quiet, 70.0);
    b.pc.no_guard = true;
    assert!(b.turns(20).is_empty());
    assert!(b.pc.said.len() == 1 && b.pc.said[0].contains("gardien"), "{:?}", b.pc.said);
    b.pc.no_guard = false;
    b.turns(1);
    assert_eq!(b.command(CPU), Some(55.0));
    b.pc.no_guard = true; // it died and cannot be started again
    assert_eq!(b.turns(1), NULLS);
}

#[test]
fn a_fan_missing_from_the_sensors_stops_everything() {
    let mut configs = configs();
    configs[2].commande = "/lpc/x/0/control/9".into();
    let mut b = Bench::new(Mode::Quiet, 70.0);
    b.controller = Controller::new(configs);
    assert!(b.turns(20).is_empty());
    assert!(b.pc.said.len() == 1 && b.pc.said[0].contains("façade"), "{:?}", b.pc.said);
}

#[test]
fn nothing_described_or_not_this_pc_means_nothing_sent() {
    let mut cfg = Config::default();
    assert!(!available(&cfg));
    cfg.ventilateurs = configs();
    assert!(available(&cfg));
    for url in ["http://127.0.0.1:8085/data.json", "http://localhost:8085/data.json", "http://LocalHost/data.json"] {
        assert!(local_base(url).is_some(), "{url}");
    }
    for url in [
        "http://192.168.1.10:8085/data.json",
        "https://127.0.0.1:8085/data.json",
        "http://127.0.0.1@example.com/data.json",
        "http://localhost.example.com/data.json",
        "http://127.0.0.1:80@example.com",
        "127.0.0.1:8085",
    ] {
        assert!(local_base(url).is_none(), "{url}");
        cfg.capteurs.url = url.into();
        assert!(!available(&cfg), "{url}");
    }
}

// ---------------------------------------------------------------- the real sends, against a fake LHM

#[derive(Default)]
struct Fake {
    requests: Vec<String>,
    refuses: bool,
    mute: bool,
    chips: [Chip; 3],
    /// What data.json still shows until then: LHM refreshes slowly.
    stale: Option<(Instant, [Chip; 3])>,
}

impl Fake {
    fn data(&self) -> String {
        let sensors: Vec<_> = [0, 2, 3]
            .iter()
            .zip(self.stale.as_ref().filter(|s| Instant::now() < s.0).map_or(&self.chips, |s| &s.1))
            .map(|(n, chip)| {
                let value = chip.register.map_or("-".into(), |v| format!("{v},0 %"));
                serde_json::json!({"SensorId": format!("/lpc/x/0/control/{n}"), "Type": "Control", "Value": value})
            })
            .collect();
        serde_json::json!({ "Children": sensors }).to_string()
    }

    fn set(&mut self, request: &str) {
        let Some((n, value)) = request.split_once("control%2F").and_then(|(_, end)| end.split_once("&value=")) else {
            return;
        };
        if let Some(i) = ["0", "2", "3"].iter().position(|known| *known == n) {
            self.chips[i].set(value.parse().ok());
        }
    }
}

fn fake_lhm() -> (String, Arc<Mutex<Fake>>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    let fake = Arc::new(Mutex::new(Fake::default()));
    let shared = fake.clone();
    std::thread::spawn(move || {
        let mut unanswered = vec![];
        for connection in server.incoming() {
            let mut connection = connection.unwrap();
            let lines = BufReader::new(connection.try_clone().unwrap()).lines();
            let head: Vec<String> = lines.map_while(Result::ok).take_while(|l| !l.is_empty()).collect();
            let mut fake = shared.lock().unwrap();
            fake.requests.push(head[0].trim_end_matches(" HTTP/1.1").into());
            if fake.mute {
                unanswered.push(connection);
                continue;
            }
            let body = if head[0].starts_with("GET") {
                fake.data()
            } else if fake.refuses {
                r#"{"result":"fail"}"#.into()
            } else {
                fake.set(head[0].trim_end_matches(" HTTP/1.1"));
                r#"{"result":"ok"}"#.into()
            };
            let _ = write!(
                connection,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (base, fake)
}

fn requests(fake: &Mutex<Fake>) -> Vec<String> {
    std::mem::take(&mut ouvrir(fake).requests)
}

fn request(id: u8, value: &str) -> String {
    format!("POST /Sensor?action=Set&id=%2Flpc%2Fx%2F0%2Fcontrol%2F{id}&value={value}")
}

/// One test for all that goes through the shared lists: quitting is for good.
#[test]
fn sends_restart_and_quit() {
    let (base, fake) = fake_lhm();
    let lhm =
        || Lhm { base: base.clone(), url: base.clone(), ids: vec![], guardian: None, blocked: None, relaunching: None };
    let new = lhm;
    let mut lhm = new();
    assert!(lhm.send(CPU, Some(40)) && lhm.send(CPU, None));
    assert_eq!(requests(&fake), [request(0, "40"), request(0, "null")]);
    ouvrir(&fake).refuses = true;
    assert!(!lhm.send(CPU, Some(40)));
    ouvrir(&fake).refuses = false;
    // The tables of config.toml change: the guardian stays while something is held
    let guardian = || {
        let mut command = Command::new("ping.exe");
        command.args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).creation_flags(0x0800_0000);
        command.spawn().unwrap()
    };
    for (refuses, kept) in [(true, true), (false, false)] {
        ouvrir(&fake).refuses = false;
        assert!(lhm.send(CPU, Some(40)));
        let child = guardian();
        let pid = child.id();
        let mut old = new();
        old.guardian = Some(child);
        ouvrir(&fake).refuses = refuses;
        retire(old);
        let list = Command::new("tasklist.exe").args(["/FI", &format!("PID eq {pid}"), "/NH"]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&list.stdout).contains("PING"), kept);
        if kept {
            let _ = Command::new("taskkill.exe").args(["/PID", &pid.to_string(), "/F"]).output();
        }
    }
    ouvrir(&fake).refuses = false;
    // A bug in the thread: everything back to the BIOS, and it says so
    assert!(lhm.send(CPU, Some(40)));
    requests(&fake);
    let mut said = String::new();
    protected(|| panic!("essai"), |text| said = text.into());
    assert_eq!(requests(&fake), [request(0, "null")]);
    assert!(said.contains("erreur"));
    // Before restarting LHM: null first, and no value during the restart
    assert!(lhm.send(CPU, Some(40)));
    requests(&fake);
    during_restart(|| {
        assert_eq!(requests(&fake), [request(0, "null")]);
        assert!(!lhm.send(CPU, Some(50)));
    });
    assert!(requests(&fake).is_empty() && lhm.send(CASE, Some(30)) && lhm.send(FRONT, Some(60)));
    lhm.stuck(FRONT, true);
    requests(&fake);
    quit();
    let mut sent = requests(&fake);
    sent.sort();
    // The one that ignores "null" is left flat out
    assert_eq!(sent, [request(2, "null"), request(3, "100"), request(3, "null")]);
    assert!(!lhm.send(CPU, Some(40)) && requests(&fake).is_empty());
    // A silent LHM never holds the vigie back more than three seconds
    ouvrir(&fake).mute = true;
    ouvrir(&HELD).extend((0..8).map(|i| (base.clone(), format!("/a/control/{i}"))));
    let before = Instant::now();
    quit();
    assert!(before.elapsed() < Duration::from_millis(3500), "{:?}", before.elapsed());
    ouvrir(&HELD).clear();
}

#[test]
fn the_guardian_releases_when_the_vigie_dies_or_windows_closes() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SendMessageW, WM_QUERYENDSESSION};
    let (base, fake) = fake_lhm();
    let dummy = || {
        let mut command = Command::new("ping.exe");
        command.args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).creation_flags(0x0800_0000);
        command.spawn().unwrap()
    };
    let watch = |pid: u32| {
        let arguments = [pid.to_string(), format!("{base}/data.json"), CPU.into(), CASE.into()];
        std::thread::spawn(move || guard(&arguments))
    };
    let nulls = [request(0, "null"), request(2, "null")];

    let mut vigie = dummy();
    let guardian = watch(vigie.id());
    std::thread::sleep(Duration::from_millis(500));
    assert!(requests(&fake).is_empty() && !guardian.is_finished());
    vigie.kill().unwrap();
    vigie.wait().unwrap();
    assert_eq!(guardian.join().unwrap(), 0);
    let read = "GET /data.json".to_owned();
    assert_eq!(requests(&fake), [nulls[0].clone(), nulls[1].clone(), read.clone()]);

    // LHM killed and restarted: "null" gives nothing back, so flat out once the vigie is gone
    let run = || {
        let mut vigie = dummy();
        let guardian = watch(vigie.id());
        vigie.kill().unwrap();
        vigie.wait().unwrap();
        assert_eq!(guardian.join().unwrap(), 0);
        requests(&fake)
    };
    let full = [request(0, "100"), request(2, "100")];
    let trap = |fake: &mut Fake| {
        fake.chips.iter_mut().for_each(|c| {
            c.killed_at(25);
            c.set(Some(40));
        })
    };
    trap(&mut ouvrir(&fake));
    let before = Instant::now();
    let sent = run();
    assert!(before.elapsed() >= Duration::from_secs(12), "{:?}", before.elapsed());
    assert_eq!(&sent[sent.len() - 2..], &full);
    assert!(ouvrir(&fake).chips[..2].iter().all(|c| c.register == Some(100)));

    // LHM that refreshes only 8 seconds later: "null" worked, no 100
    ouvrir(&fake).chips = Default::default();
    ouvrir(&fake).chips.iter_mut().for_each(|c| c.set(Some(40)));
    let shown = ouvrir(&fake).chips;
    ouvrir(&fake).stale = Some((Instant::now() + Duration::from_secs(8), shown));
    let sent = run();
    assert!(!sent.contains(&request(0, "100")), "{sent:?}");
    assert!(ouvrir(&fake).chips.iter().take(2).all(|c| c.register.is_none()));
    ouvrir(&fake).stale = None;

    // A lost "null": a value then "null" again, and no need for 100
    ouvrir(&fake).chips = Default::default();
    ouvrir(&fake).chips.iter_mut().for_each(|c| c.set(Some(40)));
    ouvrir(&fake).chips.iter_mut().for_each(|c| c.lose = 1);
    let sent = run();
    assert!(sent.contains(&request(0, "40")) && !sent.contains(&request(0, "100")), "{sent:?}");
    assert!(ouvrir(&fake).chips.iter().take(2).all(|c| c.register.is_none()));

    let mut vigie = dummy();
    let guardian = watch(vigie.id());
    std::thread::sleep(Duration::from_millis(500));
    let class = super::guardian::class(std::process::id());
    // SAFETY: a zero-terminated name, and a message without pointers
    let answer = unsafe {
        let window = FindWindowW(class.as_ptr(), std::ptr::null());
        assert!(!window.is_null());
        SendMessageW(window, WM_QUERYENDSESSION, 0, 0)
    };
    assert_eq!((answer, guardian.join().unwrap()), (1, SESSION_END));
    assert_eq!(requests(&fake), nulls);
    vigie.kill().unwrap();
    vigie.wait().unwrap();

    // Three tries, then it gives up
    ouvrir(&fake).refuses = true;
    ouvrir(&fake).chips = Default::default();
    let mut vigie = dummy();
    let guardian = watch(vigie.id());
    vigie.kill().unwrap();
    vigie.wait().unwrap();
    assert_eq!(guardian.join().unwrap(), 0);
    assert_eq!(requests(&fake).len(), 7); // and one look at the result

    // Never anywhere but this PC
    assert_eq!(guard(&["1".into(), "http://192.168.1.10:8085/data.json".into(), CPU.into()]), 1);
    assert_eq!(guard(&["1".into(), base.clone()]), 1);
}
