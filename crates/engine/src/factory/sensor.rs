//! Universal logic sensor, timer & gate (`LOGIC-CTRL`, extending original `sensor.rs`):
//!
//! Reads any tracked game stat ([`StatKind`]: soil moisture, crop growth, sky light, clock hour, temperature, air
//! humidity, rain, storage/silo/belt fill, pipe water, battery charge, power grid satisfaction, town upkeep) through
//! hysteresis dials, cyclic timers, or `AND`/`OR`/`NOT`/`XOR` logic gates ([`LogicOp`]) over 8 colour-coded signal
//! channels (`1..=8`, `0` = local only).
//!
//! Switches any powered machine, sprinkler, grow light, or [`POWER_BREAKER`](crate::block::POWER_BREAKER) directly in
//! front of it, and broadcasts its boolean output onto `out_ch` so distant Power Breakers and logic gates react
//! cleanly in the same deterministic 60 Hz tick. Old saves (`< 108`) load seamlessly from legacy `rule` indices.

use rustc_hash::FxHashSet;

use crate::block::{self, tex, BlockId};
use crate::bytes::{ByteReader, ByteWriter};
use crate::inventory::Stack;
use crate::math::{IVec3, Vec3};

use super::links::Slot;
use super::pipes::Part;
use super::render::push_box;
use super::{Factory, Machine, DIRS};

pub mod logic;
pub use logic::{
    channel_colour, channel_layer, channel_name, LogicOp, LogicWorld, StatKind, CHANNEL_COUNT, OP_COUNT, STAT_COUNT,
};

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
            Some(true) => LogicOp::AlwaysOn,
            Some(false) => LogicOp::AlwaysOff,
            None => LogicOp::Threshold,
        };
        SensorConfig {
            stat: StatKind::Auto,
            op,
            on_at: i16::from(r.on_at),
            off_at: i16::from(r.off_at),
            out_ch: 0,
            in_a: 1,
            in_b: 2,
        }
    }
}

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
            last_val: None,
        }
    }

    /// Applies `cfg`, clamping channel numbers cleanly to `0..=CHANNEL_COUNT`.
    pub fn apply_config(&mut self, cfg: SensorConfig) {
        self.stat = cfg.stat;
        self.op = cfg.op;
        self.on_at = cfg.on_at;
        self.off_at = cfg.off_at;
        self.out_ch = cfg.out_ch.min(CHANNEL_COUNT);
        self.in_a = cfg.in_a.clamp(1, CHANNEL_COUNT);
        self.in_b = cfg.in_b.clamp(1, CHANNEL_COUNT);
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

    /// Evaluates this sensor against universal world stats, cyclic timer, or signal channels.
    fn evaluate(&self, f: &Factory, ctx: &LogicWorld<'_>, prev_ch: &[bool; 9]) -> (bool, Option<i16>) {
        match self.op {
            LogicOp::AlwaysOn => (true, None),
            LogicOp::AlwaysOff => (false, None),
            LogicOp::Timer => {
                let on_s = u64::from(self.on_at.max(1) as u16);
                let off_s = u64::from(self.off_at.max(1) as u16);
                let sec = (ctx.tick / u64::from(crate::TICK_RATE)) % (on_s + off_s);
                (logic::eval_timer(ctx.tick, self.on_at, self.off_at), Some(sec as i16))
            }
            LogicOp::And => (prev_ch[usize::from(self.in_a)] && prev_ch[usize::from(self.in_b)], None),
            LogicOp::Or => (prev_ch[usize::from(self.in_a)] || prev_ch[usize::from(self.in_b)], None),
            LogicOp::Not => (!prev_ch[usize::from(self.in_a)], None),
            LogicOp::Xor => (prev_ch[usize::from(self.in_a)] ^ prev_ch[usize::from(self.in_b)], None),
            LogicOp::Threshold => {
                let val = logic::read_stat(f, ctx, self.stat, self.pos, self.behind());
                let on = match val {
                    Some(v) => logic::eval_threshold(self.stat, v, self.on_at, self.off_at, self.on),
                    None => true,
                };
                (on, val)
            }
        }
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

    /// Evaluates all sensors, timers, logic gates, 8 signal channels, and Power Breakers (`Sim::step`).
    pub fn step_logic(&mut self, ctx: &LogicWorld<'_>) {
        self.logic_tick = Some(ctx.tick);
        // Build previous-tick channel states cleanly from existing sensor outputs (order-independent OR).
        let mut prev_ch = [false; 9];
        for s in &self.sensors {
            if s.on && s.out_ch > 0 && usize::from(s.out_ch) < prev_ch.len() {
                prev_ch[usize::from(s.out_ch)] = true;
            }
        }
        let mut next = Vec::with_capacity(self.sensors.len());
        for s in &self.sensors {
            next.push(s.evaluate(self, ctx, &prev_ch));
        }
        let mut next_ch = [false; 9];
        for (s, (on, val)) in self.sensors.iter_mut().zip(next) {
            s.last_val = val;
            if on != s.on {
                s.on = on;
                self.dirty = true;
            }
            if s.on && s.out_ch > 0 && usize::from(s.out_ch) < next_ch.len() {
                next_ch[usize::from(s.out_ch)] = true;
            }
        }
        self.channels = next_ch;

        // Update Power Breakers driven by either an adjacent facing sensor or a signal channel.
        for i in 0..self.poles.len() {
            if !self.poles[i].is_breaker() {
                continue;
            }
            let pos = self.poles[i].pos;
            let ch = self.poles[i].breaker_ch;
            let desired = if ch > 0 {
                next_ch[usize::from(ch)]
            } else if let Some(s) = self.sensors.iter().find(|s| s.front() == pos) {
                s.on
            } else {
                self.poles[i].breaker_closed
            };
            if self.poles[i].breaker_closed != desired {
                self.poles[i].breaker_closed = desired;
                self.dirty = true;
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

    /// The anchor cells of the machines a sensor currently switches off.
    pub(super) fn switched_off(&self) -> FxHashSet<IVec3> {
        let off = self.sensors.iter().filter(|s| !s.on);
        off.filter_map(|s| self.controlled(s.front())).collect()
    }

    /// The anchor of the machine at `cell` if a sensor can switch it (powered machines, sprinklers, grow lights).
    fn controlled(&self, cell: IVec3) -> Option<IVec3> {
        let slot = *self.at.get(&cell)?;
        if let Slot::Process(i) = slot {
            let p = &self.processors[i as usize];
            if logic::switchable_process(p.spec.pick) {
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

    /// Core state: position, facing, legacy rule, on state, and (since v108) universal stat/op/dials/channels.
    fn write_state(&self, w: &mut ByteWriter) {
        w.ivec3(self.pos);
        w.u8(self.dir);
        w.u8(self.rule);
        w.bool(self.on);
        w.u8(self.stat as u8);
        w.u8(self.op as u8);
        w.u16(self.on_at as u16);
        w.u16(self.off_at as u16);
        w.u8(self.out_ch);
        w.u8(self.in_a);
        w.u8(self.in_b);
    }

    fn read_state(r: &mut ByteReader) -> Option<Sensor> {
        let (pos, dir, rule, on) = (r.ivec3()?, r.u8()?, r.u8()?, r.bool()?);
        if dir >= 4 || (rule as usize) >= RULES.len() {
            return None;
        }
        let cfg = if r.version >= 108 {
            let stat = StatKind::from_u8(r.u8()?)?;
            let op = LogicOp::from_u8(r.u8()?)?;
            let on_at = r.u16()? as i16;
            let off_at = r.u16()? as i16;
            let out_ch = r.u8()?.min(CHANNEL_COUNT);
            let in_a = r.u8()?.clamp(1, CHANNEL_COUNT);
            let in_b = r.u8()?.clamp(1, CHANNEL_COUNT);
            SensorConfig { stat, op, on_at, off_at, out_ch, in_a, in_b }
        } else {
            SensorConfig::from_legacy_rule(rule)
        };
        Some(Sensor {
            pos,
            dir,
            rule,
            on,
            stat: cfg.stat,
            op: cfg.op,
            on_at: cfg.on_at,
            off_at: cfg.off_at,
            out_ch: cfg.out_ch,
            in_a: cfg.in_a,
            in_b: cfg.in_b,
            last_val: None,
        })
    }

    fn contents(&self) -> Vec<Stack> {
        Vec::new()
    }

    fn describe(&self, f: &Factory) -> String {
        let tone = if self.on { "ok" } else { "err" };
        let state = if self.on { "ON" } else { "OFF" };
        let mode_line = match self.op {
            LogicOp::AlwaysOn => "Always ON".to_string(),
            LogicOp::AlwaysOff => "Always OFF".to_string(),
            LogicOp::Timer => format!("Timer: {}s ON / {}s OFF", self.on_at.max(1), self.off_at.max(1)),
            LogicOp::Not => format!("NOT Ch {} ({})", self.in_a, channel_name(self.in_a)),
            LogicOp::And | LogicOp::Or | LogicOp::Xor => {
                format!("{} (Ch {} & Ch {})", self.op.label(), self.in_a, self.in_b)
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
        };
        let out_line = if self.out_ch > 0 {
            format!("Broadcast: Ch {} ({})", self.out_ch, channel_name(self.out_ch))
        } else if let (Some(_), Some(name)) = (f.controlled(self.front()), f.name_at(self.front())) {
            format!("Switches: {name}")
        } else {
            "Switches: nothing in front (RMB to choose channel)".to_string()
        };
        format!("@status|{tone}|{state} · {mode_line}\n{out_line}\n\tRMB=Configure\tR=Turn")
    }

    /// Detailed industrial Logic Controller housing: steel mounting base, beveled gunmetal cabinet, directional
    /// brass sensor/output nozzles, glowing ON/OFF status dome, and colour-coded channel transmitter beacon.
    fn model(&self, out: &mut Vec<f32>, rel: Vec3, _: f64) {
        let yaw = self.dir as f32 * std::f32::consts::FRAC_PI_2;
        let (s, c) = yaw.sin_cos();
        let at = |x: f32, y: f32, z: f32| rel + Vec3::new((c * x - s * z) as f64, y as f64, (s * x + c * z) as f64);
        let lamp = if self.on { tex::LAMP_GREEN } else { tex::LAMP_RED };
        push_box(out, at(0.0, -0.44, 0.0), yaw, [0.80, 0.12, 0.80], 0.0, [tex::MAT_GUNMETAL; 3], false);
        push_box(out, at(0.0, -0.22, 0.0), yaw, [0.68, 0.34, 0.68], 0.0, [tex::CIRCUIT, tex::STEEL, tex::FRAME], false);
        // Rear sensing intake nose (-z) and front switching actuator nose (+z).
        push_box(out, at(0.0, -0.24, -0.40), yaw, [0.28, 0.20, 0.16], 0.0, [tex::PORT_OUT; 3], false);
        push_box(out, at(0.0, -0.24, 0.40), yaw, [0.28, 0.20, 0.16], 0.0, [tex::PORT_IN; 3], false);
        // Glowing central ON/OFF status dome.
        push_box(out, at(0.0, 0.03, 0.0), yaw, [0.24, 0.16, 0.24], 0.0, [lamp; 3], true);
        // Colour-coded channel transmitter mast when broadcasting on a signal channel (`1..=8`).
        if self.out_ch > 0 {
            push_box(out, at(0.24, 0.08, -0.20), yaw, [0.06, 0.26, 0.06], 0.0, [tex::MAT_BRASS; 3], false);
            push_box(
                out,
                at(0.24, 0.24, -0.20),
                yaw,
                [0.14, 0.12, 0.14],
                0.0,
                [channel_layer(self.out_ch); 3],
                self.on,
            );
        }
    }
}

#[cfg(test)]
mod tests;
