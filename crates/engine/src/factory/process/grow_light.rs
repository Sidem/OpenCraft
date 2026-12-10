//! Full-spectrum horticultural LED Grow Light (`LOGIC-CTRL`): a 1×1×1 electric processor (`10 kW`) that illuminates
//! shaded, indoor, or greenhouse farmland within [`GROW_LIGHT_RADIUS`] blocks horizontally (up to
//! [`GROW_LIGHT_DROP`] blocks below) to full daylight (`1000` effective light).
//!
//! Designed to pair with `LOGIC-CTRL` clock + sky-light logic gates or a Power Breaker so players only draw 10 kW
//! when natural sunlight is missing.

use crate::block::{tex, GROW_LIGHT};
use crate::farm::Farms;
use crate::math::Vec3;
use crate::world::World;

use super::super::footprint::SINGLE;
use super::super::power::NOT_WIRED;
use super::super::render::push_box;
use super::model::{part, Look, Part};
use super::specs::{Energy, Pick, ProcessSpec, ProcessTier};
use super::{Processor, Status};

/// Electric draw (kW) of one active Grow Light.
pub const GROW_LIGHT_KW: u32 = 10;
/// Horizontal radius (blocks) illuminated by a Grow Light (`13 × 13` area).
pub const GROW_LIGHT_RADIUS: i32 = 6;
/// Maximum vertical drop (blocks below the lamp) that receives full grow light.
pub const GROW_LIGHT_DROP: i32 = 8;

/// 1×1×1 electric Grow Light (`block::GROW_LIGHT`).
pub(super) const GROW_LIGHT_SPEC: ProcessSpec = ProcessSpec {
    block: GROW_LIGHT,
    categories: &[],
    pick: Pick::GrowLight,
    buffers: [0, 0, 0],
    side: 0,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: GROW_LIGHT_KW }],
    footprint: SINGLE,
    verb: "Lighting",
    products: "grow light",
    waiting: "Wire to power pole or logic breaker",
    map_colour: 0xe87ee0,
    compute: 0,
    parts: &GROW_LIGHT_PARTS,
};

/// Sleek aluminum suspended LED fixture (zero coplanar faces): mounting canopy, twin suspension rods, ribbed aluminum
/// heat-sink housing, status lamp, and dynamic glowing diode lens strip.
const GROW_LIGHT_PARTS: [Part; 6] = [
    part([0.0, 0.44, 0.0], [0.42, 0.10, 0.24], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([-0.24, 0.28, 0.0], [0.05, 0.24, 0.05], Look::Tex([tex::STEEL; 3])),
    part([0.24, 0.28, 0.0], [0.05, 0.24, 0.05], Look::Tex([tex::STEEL; 3])),
    part([0.0, 0.12, 0.0], [0.84, 0.12, 0.46], Look::Tex([tex::STEEL, tex::MAT_GUNMETAL, tex::MAT_GUNMETAL])),
    part([0.34, 0.12, 0.24], [0.08, 0.08, 0.04], Look::Lamp),
    part([0.0, 0.02, 0.0], [0.1, 0.1, 0.1], Look::GrowLight),
];

impl Processor {
    /// Steps a Grow Light: sets `Status::Working` while powered and applies artificial daylight to nearby fields.
    pub(crate) fn step_grow_light(&mut self, world: &World, farms: &mut Farms, tick: u64) {
        if self.spec.pick != Pick::GrowLight || self.status == Status::Off {
            return;
        }
        if self.speed == 0 {
            self.status = Status::NoPower;
            return;
        }
        self.status = Status::Working;
        farms.apply_grow_light(world, self.pos, GROW_LIGHT_RADIUS, GROW_LIGHT_DROP, tick);
    }

    /// Status line for HUD readout (`None` for other processors).
    pub(super) fn grow_light_text(&self) -> Option<String> {
        if self.spec.pick != Pick::GrowLight {
            return None;
        }
        Some(match self.status {
            Status::Working => {
                format!("Shining full-spectrum light ({GROW_LIGHT_RADIUS}-block radius, {GROW_LIGHT_KW} kW)")
            }
            Status::NoPower => NOT_WIRED.to_string(),
            _ => "Switched off (0 kW)".to_string(),
        })
    }
}

/// Draws the bottom horticultural LED diode bar (glowing bright full-spectrum magenta when powered, dark glass off).
pub(super) fn draw_grow_light(p: &Processor, out: &mut Vec<f32>, pivot: Vec3) {
    let on = p.status == Status::Working && p.speed > 0;
    let tex = if on { [tex::GROW_DIODE; 3] } else { [tex::CAB_GLASS; 3] };
    push_box(out, pivot, 0.0, [0.76, 0.07, 0.38], 0.0, tex, on);
}
