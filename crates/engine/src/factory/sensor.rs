//! The sensor block (`LOGIC-CTRL`, `LOGIC-WIRE`): one block, nine modes ([`LogicOp`]). It reads a game stat through two
//! dials ([`StatKind`]), is a hand switch or a clock, or works on signals: AND, OR, NOT, XOR, a toggle and a delay.
//!
//! Signals reach it by signal wires (`factory/signal.rs`) and by the 8 radio channels; its own goes out along its wires,
//! on `out_ch`, and into the machine or [`POWER_BREAKER`](crate::block::POWER_BREAKER) it faces. Every sensor reads what
//! the others said last tick (`sensor/step.rs`), so a ring of them is a memory and the order they were placed in never
//! matters. `sensor/logic.rs` has the modes and readings, `sensor/view.rs` the model.
//!
//! To add a mode: append it to `LogicOp`, give it its case in `sensor/step.rs` and its sign in `textures/logic.rs`.

use rustc_hash::FxHashSet;

use crate::block::{self, BlockId};
use crate::bytes::{ByteReader, ByteWriter};
use crate::inventory::Stack;
use crate::math::{IVec3, Vec3};

use super::links::Slot;
use super::pipes::Part;
use super::{Factory, Machine, DIRS};

pub mod logic;
mod step;
mod view;

pub use logic::{
    channel_colour, channel_layer, channel_name, LogicOp, LogicWorld, StatKind, CHANNEL_COUNT, OP_COUNT, STAT_COUNT,
};
pub(super) use step::{Nets, Src};

/// How a legacy sensor rule decides (`RULES`, preserved for save `< 108` migration and quick presets).
pub struct Rule {
    pub fixed: Option<bool>,
    pub on_at: u8,
    pub off_at: u8,
}

pub const RULES: [Rule; 6] = [
    Rule { fixed: Some(true), on_at: 0, off_at: 0 },
    Rule { fixed: Some(false), on_at: 0, off_at: 0 },
    Rule { fixed: None, on_at: 40, off_at: 60 },
    Rule { fixed: None, on_at: 75, off_at: 95 },
    Rule { fixed: None, on_at: 60, off_at: 40 },
    Rule { fixed: None, on_at: 1, off_at: 0 },
];

/// What a switched-off machine's readout says instead of "no power".
pub const SWITCHED_OFF: &str = "Switched off by a sensor";
/// The rule a new sensor starts with ("Run until nearly full": 75% on, 95% off).
pub const DEFAULT_RULE: u8 = 3;
/// A belt cell holds this many items bumper to bumper (`ITEM_SPACING` 0.35).
const BELT_CELL_ITEMS: usize = 3;

/// Complete configuration payload for `Action::ConfigureSensor`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SensorConfig {
    pub stat: StatKind,
    pub op: LogicOp,
    pub on_at: i16,
    pub off_at: i16,
    pub out_ch: u8,
    pub in_a: u8,
    pub in_b: u8,
}

impl SensorConfig {
    pub fn from_legacy_rule(rule: u8) -> SensorConfig {
        let r = &RULES[usize::from(rule).min(RULES.len() - 1)];
        let op = match r.fixed {
            Some(_) => LogicOp::Switch,
            None => LogicOp::Threshold,
        };
        SensorConfig {
            stat: StatKind::Auto,
            op,
            on_at: i16::from(r.on_at),
            off_at: i16::from(r.off_at),
            out_ch: 0,
            in_a: 0,
            in_b: 0,
        }
    }

    /// Whether this is how a sensor comes out of the box: nobody has set it to anything yet.
    pub fn is_fresh(&self) -> bool {
        *self == SensorConfig::from_legacy_rule(DEFAULT_RULE)
    }

    pub fn write(&self, w: &mut ByteWriter) {
        w.u8(self.stat as u8);
        w.u8(self.op as u8);
        w.u16(self.on_at as u16);
        w.u16(self.off_at as u16);
        [self.out_ch, self.in_a, self.in_b].iter().for_each(|&ch| w.u8(ch));
    }

    pub fn read(r: &mut ByteReader) -> Option<SensorConfig> {
        SensorConfig::read_as(r, LogicOp::from_u8)
    }

    fn read_as(r: &mut ByteReader, op: fn(u8) -> Option<LogicOp>) -> Option<SensorConfig> {
        let (stat, op) = (StatKind::from_u8(r.u8()?)?, op(r.u8()?)?);
        let (on_at, off_at) = (r.u16()? as i16, r.u16()? as i16);
        let mut ch = || r.u8().map(|c| c.min(CHANNEL_COUNT));
        Some(SensorConfig { stat, op, on_at, off_at, out_ch: ch()?, in_a: ch()?, in_b: ch()? })
    }

    /// Saves 108 to 114: other mode numbers, and a sensor always named two input channels, read or not. Keeps only those
    /// its mode listened to, and makes a switch of "always on" and "always off" one that stays where it is put.
    fn read_v114(r: &mut ByteReader) -> Option<SensorConfig> {
        let mut cfg = SensorConfig::read_as(r, LogicOp::from_v114)?;
        if !cfg.op.listens() {
            cfg.in_a = 0;
        }
        if !matches!(cfg.op, LogicOp::And | LogicOp::Or | LogicOp::Xor) {
            cfg.in_b = 0;
        }
        if cfg.op == LogicOp::Switch {
            (cfg.on_at, cfg.off_at) = (0, 0);
        }
        Some(cfg)
    }
}

/// The save version that brought signal wires, with the modes renumbered and the memory of toggles and delays.
pub const SIGNALS_SAVED: u32 = 115;

pub struct Sensor {
    pub pos: IVec3,
    pub dir: u8,
    /// Legacy preset index (kept for old-save migration and tests).
    pub rule: u8,
    pub on: bool,
    /// Universal stat, logic mode, hysteresis/timer dials, and signal channels (`SAVE_VERSION >= 108`).
    pub stat: StatKind,
    pub op: LogicOp,
    pub on_at: i16,
    pub off_at: i16,
    pub out_ch: u8,
    pub in_a: u8,
    pub in_b: u8,
    /// Whether an input was on last tick (a toggle flips when that comes true).
    pub heard: bool,
    /// Ticks a delay has been waiting to follow its input.
    pub held: u16,
    /// Last live reading (derived, never saved; shown in HUD and Logic Console).
    pub last_val: Option<i16>,
}

impl Sensor {
    pub fn new(pos: IVec3, dir: u8) -> Sensor {
        let cfg = SensorConfig::from_legacy_rule(DEFAULT_RULE);
        Sensor {
            pos,
            dir: dir % 4,
            rule: DEFAULT_RULE,
            on: true,
            stat: cfg.stat,
            op: cfg.op,
            on_at: cfg.on_at,
            off_at: cfg.off_at,
            out_ch: cfg.out_ch,
            in_a: cfg.in_a,
            in_b: cfg.in_b,
            heard: false,
            held: 0,
            last_val: None,
        }
    }

    pub fn config(&self) -> SensorConfig {
        SensorConfig {
            stat: self.stat,
            op: self.op,
            on_at: self.on_at,
            off_at: self.off_at,
            out_ch: self.out_ch,
            in_a: self.in_a,
            in_b: self.in_b,
        }
    }

    /// Applies `cfg`, clamping channel numbers cleanly to `0..=CHANNEL_COUNT`.
    pub fn apply_config(&mut self, cfg: SensorConfig) {
        self.held = 0;
        self.stat = cfg.stat;
        self.op = cfg.op;
        self.on_at = cfg.on_at;
        self.off_at = cfg.off_at;
        self.out_ch = cfg.out_ch.min(CHANNEL_COUNT);
        self.in_a = cfg.in_a.min(CHANNEL_COUNT);
        self.in_b = cfg.in_b.min(CHANNEL_COUNT);
    }

    /// The cell it switches.
    pub fn front(&self) -> IVec3 {
        self.pos + DIRS[self.dir as usize]
    }

    /// The cell it reads.
    pub fn behind(&self) -> IVec3 {
        self.pos - DIRS[self.dir as usize]
    }

    /// Legacy rule decision used by standalone `Factory::step_sensors` and existing tests.
    fn decide(&self, level: Option<u8>) -> bool {
        let rule = &RULES[self.rule as usize];
        if let Some(fixed) = rule.fixed {
            return fixed;
        }
        let Some(level) = level else { return true };
        logic::eval_threshold(StatKind::Auto, i16::from(level), i16::from(rule.on_at), i16::from(rule.off_at), self.on)
    }
}

impl Factory {
    /// The sensor at `pos`, if there is one.
    pub fn sensor(&self, pos: IVec3) -> Option<&Sensor> {
        match self.at.get(&pos) {
            Some(&Slot::Sensor(i)) => Some(&self.sensors[i as usize]),
            _ => None,
        }
    }

    /// Legacy preset selector (`Action::SetSensor`), synced to the upgraded fields.
    pub fn set_sensor(&mut self, pos: IVec3, rule: u8) {
        if let Some(&Slot::Sensor(i)) = self.at.get(&pos) {
            if (rule as usize) < RULES.len() {
                let s = &mut self.sensors[i as usize];
                s.rule = rule;
                s.apply_config(SensorConfig::from_legacy_rule(rule));
                s.on = RULES[rule as usize].fixed.unwrap_or(s.on);
                self.dirty = true;
            }
        }
    }

    /// Applies universal sensor/timer/logic-gate configuration (`Action::ConfigureSensor`).
    pub fn configure_sensor(&mut self, pos: IVec3, cfg: SensorConfig) {
        if let Some(&Slot::Sensor(i)) = self.at.get(&pos) {
            self.sensors[i as usize].apply_config(cfg);
            self.dirty = true;
        }
    }

    /// Flips a sensor that is a switch (`Action::FlipSwitch`).
    pub fn flip_switch(&mut self, pos: IVec3) {
        if let Some(&Slot::Sensor(i)) = self.at.get(&pos) {
            let s = &mut self.sensors[i as usize];
            if s.op == LogicOp::Switch {
                (s.on, s.held) = (!s.on, 0);
                self.dirty = true;
            }
        }
    }

    /// Configures a Power Breaker's signal channel (`0` = manual/adjacent sensor, `1..=8` = channel) and manual state.
    pub fn set_breaker(&mut self, pos: IVec3, channel: u8, closed: bool) {
        if let Some(&Slot::Pole(i)) = self.at.get(&pos) {
            let p = &mut self.poles[i as usize];
            if p.is_breaker() {
                let ch = channel.min(CHANNEL_COUNT);
                if p.breaker_ch != ch || (ch == 0 && p.breaker_closed != closed) {
                    p.breaker_ch = ch;
                    if ch == 0 {
                        p.breaker_closed = closed;
                    }
                    self.dirty = true;
                }
            }
        }
    }

    /// Lightweight fallback used only when standalone `Factory::update` runs without `Sim`.
    pub(super) fn step_sensors(&mut self) {
        for i in 0..self.sensors.len() {
            let s = &self.sensors[i];
            let on = s.decide(self.level_at(s.behind()));
            if on != s.on {
                self.sensors[i].on = on;
                self.dirty = true;
            }
        }
    }

    /// The anchor cells of the machines signals currently switch off: one a sensor that is off faces, and one that has
    /// signal wires, none of them on.
    pub(super) fn switched_off(&self) -> FxHashSet<IVec3> {
        let off = self.sensors.iter().filter(|s| !s.on);
        let mut out: FxHashSet<IVec3> = off.filter_map(|s| self.controlled(s.front())).collect();
        let wired = |s: &super::signal::Signal| self.controlled(s.to);
        out.extend(self.signals.iter().filter_map(wired).filter(|&m| !self.signal_into(m)));
        out
    }

    /// The anchor of the machine at `cell` if a sensor can switch it (powered machines, sprinklers, grow lights).
    pub(super) fn controlled(&self, cell: IVec3) -> Option<IVec3> {
        let slot = *self.at.get(&cell)?;
        if let Slot::Router(i) = slot {
            return Some(self.routers[i as usize].pos);
        }
        if let Slot::Process(i) = slot {
            let p = &self.processors[i as usize];
            if logic::switchable_process(p.spec.pick) || p.spec.block == block::STOVE {
                return Some(p.pos);
            }
        }
        self.powered_cells(slot).map(|c| c[0])
    }

    /// How full the thing at `cell` is, 0..=100: a box, a silo, a grain silo or a belt cell.
    pub(super) fn level_at(&self, cell: IVec3) -> Option<u8> {
        match *self.at.get(&cell)? {
            Slot::Storage(i) => Some(self.storages[i as usize].buf.fullness()),
            Slot::Process(i) => {
                let p = &self.processors[i as usize];
                if let Some(b) = p.bulk() {
                    Some(b.fullness())
                } else {
                    p.spec.pick.stores().then(|| p.out.fullness())
                }
            }
            Slot::Belt(i) => Some((self.belts[i as usize].items.len() * 100 / BELT_CELL_ITEMS).min(100) as u8),
            _ => None,
        }
    }

    /// The block standing in `slot`, for readouts.
    pub(super) fn block_in(&self, slot: Slot) -> BlockId {
        match slot {
            Slot::Belt(_) => block::BELT,
            Slot::Miner(i) => self.miners[i as usize].block(),
            Slot::Storage(_) => block::STORAGE,
            Slot::Process(i) => self.processors[i as usize].spec.block,
            Slot::Router(i) => self.routers[i as usize].kind.block(),
            Slot::Generator(_) => block::GENERATOR,
            Slot::Pole(i) if self.poles[i as usize].is_long() => block::LONG_POLE,
            Slot::Pole(i) if self.poles[i as usize].is_breaker() => block::POWER_BREAKER,
            Slot::Pole(_) => block::POLE,
            Slot::Lab(_) => block::LAB,
            Slot::Pipe(i) => match self.pipework[i as usize].part {
                Part::Pump => block::PUMP,
                _ => block::PIPE,
            },
            Slot::Quarry(_) => block::QUARRY,
            Slot::Sensor(_) => block::SENSOR,
            Slot::Rail(_) => block::RAIL,
            Slot::Node(_) => block::FIBRE_NODE,
        }
    }
}

impl Machine for Sensor {
    fn pos(&self) -> IVec3 {
        self.pos
    }

    /// Core state: position, facing, legacy rule, on state, (since v108) its configuration and (since v115) what a toggle
    /// and a delay remember.
    fn write_state(&self, w: &mut ByteWriter) {
        w.ivec3(self.pos);
        w.u8(self.dir);
        w.u8(self.rule);
        w.bool(self.on);
        self.config().write(w);
        w.bool(self.heard);
        w.u16(self.held);
    }

    fn read_state(r: &mut ByteReader) -> Option<Sensor> {
        let (pos, dir, rule, on) = (r.ivec3()?, r.u8()?, r.u8()?, r.bool()?);
        if dir >= 4 || (rule as usize) >= RULES.len() {
            return None;
        }
        let mut s = Sensor { rule, on, ..Sensor::new(pos, dir) };
        s.apply_config(match r.version {
            SIGNALS_SAVED.. => SensorConfig::read(r)?,
            108.. => SensorConfig::read_v114(r)?,
            _ => SensorConfig::from_legacy_rule(rule),
        });
        if r.version >= SIGNALS_SAVED {
            (s.heard, s.held) = (r.bool()?, r.u16()?);
        }
        Some(s)
    }

    fn contents(&self) -> Vec<Stack> {
        Vec::new()
    }

    fn describe(&self, f: &Factory) -> String {
        let tone = if self.on { "ok" } else { "err" };
        let state = if self.on { "ON" } else { "OFF" };
        let mode_line = match self.op {
            LogicOp::Timer => format!("Timer · {}s on, {}s off", self.on_at.max(1), self.off_at.max(1)),
            LogicOp::Switch if self.off_at > 0 => format!("Button · springs back after {}s", self.off_at),
            LogicOp::Delay => format!("Delay · on after {}s, off after {}s", self.on_at.max(0), self.off_at.max(0)),
            LogicOp::Threshold if self.stat == StatKind::BeltPulse => {
                if self.last_val.is_some() {
                    "Belt pulse".to_string()
                } else {
                    "No belt behind".to_string()
                }
            }
            LogicOp::Threshold => {
                let unit = self.stat.unit();
                let storage_like = matches!(self.stat, StatKind::Auto | StatKind::StorageFill);
                let live =
                    self.last_val.or_else(|| storage_like.then(|| f.level_at(self.behind()).map(i16::from)).flatten());
                let val_str = match live {
                    Some(v) if storage_like && f.level_at(self.behind()).is_some() => format!("{v}% full"),
                    Some(v) => format!("{v}{unit}"),
                    None => "—".to_string(),
                };
                format!("{}: {val_str} · ON {}{unit} / OFF {}{unit}", self.stat.label(), self.on_at, self.off_at)
            }
            op => op.label().to_string(),
        };
        let (ins, outs) = f.signals_at(self.pos);
        let mut lines = vec![format!("@status|{tone}|{state} · {mode_line}")];
        if self.op.listens() {
            let on = f.inputs_on(self.pos);
            lines.push(super::describe::hud_pips("Inputs", on, ins + self.channels_in().count()));
        }
        if let (Some(_), Some(name)) = (f.controlled(self.front()), f.name_at(self.front())) {
            lines.push(format!("Switches: {name}"));
        } else if outs == 0 && self.out_ch == 0 && self.op != LogicOp::Or {
            lines.push("Sends nowhere: nothing in front to switch".to_string());
        }
        if self.out_ch > 0 {
            lines.push(format!("Radio: {}", channel_name(self.out_ch)));
        }
        let flip: &[(&str, &str)] = &[("RMB", "Flip"), ("Ctrl+RMB", "Set up"), ("R", "Turn")];
        let keys = if self.op == LogicOp::Switch { flip } else { &[("RMB", "Set up"), ("R", "Turn")] };
        lines.push(super::describe::hud_keys(keys));
        lines.join("\n")
    }

    fn model(&self, out: &mut Vec<f32>, rel: Vec3, _: f64) {
        self.draw(out, rel);
    }
}

#[cfg(test)]
mod tests;
