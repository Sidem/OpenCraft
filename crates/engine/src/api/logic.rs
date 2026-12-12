//! Host API for `LOGIC-CTRL` universal sensors, timers, logic gates, signal channels, and Power Breakers
//! (`web/src/ui/sensor-panel.ts`). Pure queries and action dispatch; all simulation runs in `factory/sensor.rs`.

use wasm_bindgen::prelude::*;

use crate::action::Action;
use crate::block::tex;
use crate::factory::{
    logic_channel_colour, logic_channel_name, LogicOp, SensorConfig, StatKind, LOGIC_CHANNELS, LOGIC_OPS, LOGIC_STATS,
};
use crate::math::IVec3;
use crate::Game;

#[wasm_bindgen]
impl Game {
    /// Live state of the Logic Sensor at `(x, y, z)` as
    /// `[on, stat, op, on_at, off_at, out_ch, in_a, in_b, has_val, last_val, inputs on, inputs]`; empty when none is there.
    pub fn sensor_state(&self, x: i32, y: i32, z: i32) -> Vec<i32> {
        let pos = IVec3::new(x, y, z);
        let Some(s) = self.sim.factory.sensor(pos) else { return Vec::new() };
        let inputs = self.sim.factory.signals_at(pos).0 + [s.in_a, s.in_b].iter().filter(|&&c| c > 0).count();
        vec![
            i32::from(s.on),
            i32::from(s.stat as u8),
            i32::from(s.op as u8),
            i32::from(s.on_at),
            i32::from(s.off_at),
            i32::from(s.out_ch),
            i32::from(s.in_a),
            i32::from(s.in_b),
            i32::from(s.last_val.is_some()),
            i32::from(s.last_val.unwrap_or(0)),
            self.sim.factory.inputs_on(pos) as i32,
            inputs as i32,
        ]
    }

    /// Queues a full configuration update for the Logic Sensor at `(x, y, z)`.
    #[allow(clippy::too_many_arguments)]
    pub fn configure_sensor(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        stat: u8,
        op: u8,
        on_at: i16,
        off_at: i16,
        out_ch: u8,
        in_a: u8,
        in_b: u8,
    ) {
        let (Some(stat), Some(op)) = (StatKind::from_u8(stat), LogicOp::from_u8(op)) else { return };
        self.act(Action::ConfigureSensor {
            pos: IVec3::new(x, y, z),
            config: SensorConfig { stat, op, on_at, off_at, out_ch, in_a, in_b },
        });
    }

    /// Live state of the Power Breaker at `(x, y, z)` as `[closed, channel, signal wires]`; empty when none is there.
    pub fn breaker_state(&self, x: i32, y: i32, z: i32) -> Vec<i32> {
        let pos = IVec3::new(x, y, z);
        let Some((closed, ch)) = self.sim.factory.breaker_state(pos) else { return Vec::new() };
        vec![i32::from(closed), i32::from(ch), self.sim.factory.signals_at(pos).0 as i32]
    }

    /// Configures the Power Breaker at `(x, y, z)` (`channel`: 0 manual/adjacent sensor, 1..=8 signal channel).
    pub fn set_breaker(&mut self, x: i32, y: i32, z: i32, channel: u8, closed: bool) {
        self.act(Action::SetBreaker { pos: IVec3::new(x, y, z), channel, closed });
    }

    /// Bitmask of currently active logic signal channels (`bit k` = channel `k`, for `k` in `1..=8`).
    pub fn logic_channel_mask(&self) -> u32 {
        let mut mask = 0u32;
        for ch in 1..=LOGIC_CHANNELS {
            if self.sim.factory.channels[usize::from(ch)] {
                mask |= 1 << ch;
            }
        }
        mask
    }

    pub fn logic_stat_count(&self) -> u32 {
        LOGIC_STATS as u32
    }

    pub fn logic_stat_name(&self, i: u8) -> String {
        StatKind::from_u8(i).map_or_else(String::new, |s| s.label().to_string())
    }

    pub fn logic_stat_unit(&self, i: u8) -> String {
        StatKind::from_u8(i).map_or_else(String::new, |s| s.unit().to_string())
    }

    pub fn logic_stat_bounds(&self, i: u8) -> Vec<i32> {
        let (lo, hi) = StatKind::from_u8(i).map_or((0, 100), StatKind::bounds);
        vec![i32::from(lo), i32::from(hi)]
    }

    pub fn logic_op_count(&self) -> u32 {
        LOGIC_OPS as u32
    }

    pub fn logic_op_name(&self, i: u8) -> String {
        LogicOp::from_u8(i).map_or_else(String::new, |o| o.label().to_string())
    }

    /// When mode `i` is on, in a few words.
    pub fn logic_op_rule(&self, i: u8) -> String {
        LogicOp::from_u8(i).map_or_else(String::new, |o| o.rule().to_string())
    }

    /// The face mode `i` shows on the sensor, as a texture layer (`item_model`'s tiles).
    pub fn logic_op_layer(&self, i: u8) -> u32 {
        u32::from(tex::LOGIC_FIRST) + u32::from(i)
    }

    /// Mode `i` as `[hears signals, first on dial, first off dial]`, then the lowest and highest seconds of each dial
    /// (0, 0 for one that does nothing) unless it is a reading, whose dials are `logic_stat_bounds`.
    pub fn logic_op_dials(&self, i: u8) -> Vec<i32> {
        let Some(op) = LogicOp::from_u8(i) else { return Vec::new() };
        let (on, off) = op.first_dials();
        let mut out = vec![i32::from(op.listens()), i32::from(on), i32::from(off)];
        out.extend(op.seconds().into_iter().flatten().flat_map(|(lo, hi)| [i32::from(lo), i32::from(hi)]));
        out
    }

    /// What the two dials of mode `i` are called, a line each.
    pub fn logic_op_dial_names(&self, i: u8) -> String {
        LogicOp::from_u8(i).map_or_else(String::new, |o| o.dial_names().join("\n"))
    }

    /// Flips the switch at `(x, y, z)`.
    pub fn flip_switch(&mut self, x: i32, y: i32, z: i32) {
        self.act(Action::FlipSwitch { pos: IVec3::new(x, y, z) });
    }

    /// The dials reading `i` starts with when picked; empty to keep those in use.
    pub fn logic_stat_dials(&self, i: u8) -> Vec<i32> {
        let dials = StatKind::from_u8(i).and_then(StatKind::first_dials);
        dials.map_or_else(Vec::new, |(on, off)| vec![i32::from(on), i32::from(off)])
    }

    pub fn logic_channel_count(&self) -> u32 {
        u32::from(LOGIC_CHANNELS)
    }

    pub fn logic_channel_name(&self, ch: u8) -> String {
        logic_channel_name(ch).to_string()
    }

    pub fn logic_channel_colour(&self, ch: u8) -> u32 {
        logic_channel_colour(ch)
    }
}
