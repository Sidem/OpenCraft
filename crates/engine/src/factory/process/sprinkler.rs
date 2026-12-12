//! Piped rotary Sprinkler (`FARM-HARVEST`): a compact 1×1×1 processor taking piped water from any horizontal side
//! (`Role::Water`, fed automatically by `steam::draw_water`) and raising moisture on all fields within
//! [`SPRINKLER_RADIUS`] blocks (`13 × 13` coverage). Uses `Processor::progress` for its deterministic pulse timer
//! (zero extra saved state).

use std::f64::consts::TAU;

use crate::block::{tex, SPRINKLER};
use crate::farm::Farms;
use crate::math::{anim_angle, Vec3};

use super::super::footprint::{Footprint, Port, Role, Side, Which};
use super::super::render::{push_box, push_framed, Framed};
use super::model::{part, round, Look, Part};
use super::specs::{Energy, Pick, ProcessSpec, ProcessTier};
use super::{Processor, Status};

/// Horizontal coverage radius (blocks) around a Piped Sprinkler (`13 × 13` area).
pub const SPRINKLER_RADIUS: i32 = 6;
/// Moisture gain (thousandths) applied per irrigation pulse to fields below optimal capacity.
pub const SPRINKLER_GAIN: u16 = 80;
/// Ticks between irrigation pulses (300 ticks = 5 seconds = 4 pulses per game day).
pub const IRRIGATE_TICKS: u32 = 300;

const WATER_FRONT: Port = Port { side: Side::Front, role: Role::Water, cell: Which::Nth(0) };
const WATER_BACK: Port = Port { side: Side::Back, role: Role::Water, cell: Which::Nth(0) };
const WATER_LEFT: Port = Port { side: Side::Left, role: Role::Water, cell: Which::Nth(0) };
const WATER_RIGHT: Port = Port { side: Side::Right, role: Role::Water, cell: Which::Nth(0) };

/// 1×1×1 piped rotary Sprinkler (`block::SPRINKLER`).
pub(super) const SPRINKLER_SPEC: ProcessSpec = ProcessSpec {
    block: SPRINKLER,
    categories: &[],
    pick: Pick::Irrigate,
    buffers: [0, 0, 0],
    side: 0,
    tiers: &[ProcessTier { energy: Energy::Recipe, speed: 1000, fuel: 0, power: 0 }],
    footprint: Footprint { size: [1, 1, 1], ports: &[WATER_FRONT, WATER_BACK, WATER_LEFT, WATER_RIGHT] },
    verb: "Irrigating",
    products: "moisture",
    waiting: "Pipe water from a pump to any side",
    map_colour: 0x3da8e0,
    compute: 0,
    parts: &SPRINKLER_PARTS,
};

/// Static standpipe riser and brass swivel head (zero coplanar faces).
const SPRINKLER_PARTS: [Part; 5] = [
    part([0.0, -0.45, 0.0], [0.56, 0.10, 0.56], Look::Tex([tex::MAT_GUNMETAL; 3])),
    round([0.0, -0.26, 0.0], [0.34, 0.28, 0.34], Look::Tex([tex::PIPE_WATER; 3])),
    round([0.0, 0.08, 0.0], [0.16, 0.40, 0.16], Look::Tex([tex::STEEL; 3])),
    round([0.0, 0.33, 0.0], [0.22, 0.10, 0.22], Look::Tex([tex::MAT_BRASS; 3])),
    part([0.0, 0.40, 0.0], [0.1, 0.1, 0.1], Look::Sprinkler),
];

impl Processor {
    /// Steps a Piped Sprinkler by one deterministic tick (no-op for other processors).
    pub(crate) fn step_sprinkler(&mut self, farms: &mut Farms) {
        if self.spec.pick != Pick::Irrigate || self.status == Status::Off {
            return;
        }
        if self.steam.water == 0 {
            self.status = Status::NoWater;
            return;
        }
        self.status = Status::Working;
        self.progress = self.progress.saturating_add(1);
        if self.progress >= IRRIGATE_TICKS {
            self.progress = 0;
            if farms.irrigate_radius(self.pos, SPRINKLER_RADIUS, SPRINKLER_GAIN) > 0 {
                self.steam.water = self.steam.water.saturating_sub(1);
            }
        }
    }

    /// Status readout line for a Piped Sprinkler (`None` for other processors).
    pub(super) fn sprinkler_text(&self) -> Option<String> {
        if self.spec.pick != Pick::Irrigate {
            return None;
        }
        Some(if self.status == Status::NoWater || self.steam.water == 0 {
            "No water: pipe any side to a pump".to_string()
        } else {
            format!("Irrigating {SPRINKLER_RADIUS}-block radius · {} water held", self.steam.water)
        })
    }
}

/// Draws the rotating twin-arm brass rotary nozzle and arcing water-droplet spray when pressurized.
pub(super) fn draw_sprinkler(p: &Processor, out: &mut Vec<f32>, pivot: Vec3, time: f64) {
    let spraying = p.status == Status::Working && p.steam.water > 0;
    let angle = if spraying { f64::from(anim_angle(time * 4.2)) } else { 0.4 };
    let (s, c) = angle.sin_cos();
    let fwd = Vec3::new(s, 0.0, c);
    let right = Vec3::new(c, 0.0, -s);
    let up = Vec3::new(0.0, 1.0, 0.0);

    // Twin horizontal brass rotary spray arms + angled nozzle tips.
    let plain = Framed { taper: None, slide: None };
    push_framed(out, pivot, [right, up, fwd], [0.54, 0.06, 0.07], [tex::MAT_BRASS; 3], plain);
    for side in [-0.27, 0.27] {
        let tip = pivot + right * side + Vec3::new(0.0, 0.03, 0.0);
        push_framed(out, tip, [right, up, fwd], [0.08, 0.08, 0.08], [tex::MAT_GUNMETAL; 3], plain);
    }

    if !spraying {
        return;
    }
    // Animated arcing water droplets flying out along two opposing rotating jets (zero allocations).
    for arm in 0..2 {
        let base_a = angle + f64::from(arm) * (TAU * 0.5);
        for k in 0..7 {
            let phase = ((time * 2.1 + f64::from(k) / 7.0) % 1.0).clamp(0.0, 1.0);
            let a = base_a - phase * 0.40;
            let dist = 0.28 + phase * 3.6;
            let arc_y = 0.06 + phase * 0.72 - phase * phase * 1.10;
            let drop = pivot + Vec3::new(a.sin() * dist, arc_y, a.cos() * dist);
            let sz = (0.10 - phase as f32 * 0.035).max(0.05);
            push_box(out, drop, 0.0, [sz, sz, sz], 0.0, [tex::PIPE_WATER; 3], k % 2 == 0);
        }
    }
}
