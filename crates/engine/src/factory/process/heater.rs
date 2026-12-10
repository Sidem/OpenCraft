//! Electric Greenhouse Heater (`FARM-GLASS`): a 1×1×1 radiant convector heater (`15 kW`) that warms fields within
//! [`HEATER_RADIUS`] blocks horizontally (`±HEATER_VERT` vertically) by `+18.0 °C` inside a sealed greenhouse
//! (`+2.0 °C` outdoors where heat escapes), enabling winter crop growth at normal `k = 6` biology speed.
//!
//! Designed to pair with `LOGIC-CTRL` Temperature sensors (`StatKind::Temperature`) or Power Breakers so heating
//! runs automatically only when greenhouse air drops below the target threshold.

use crate::block::{tex, HEATER};
use crate::farm::Farms;
use crate::math::Vec3;
use crate::world::World;

use super::super::footprint::SINGLE;
use super::super::power::NOT_WIRED;
use super::super::render::push_box;
use super::model::{part, Look, Part};
use super::specs::{Energy, Pick, ProcessSpec, ProcessTier};
use super::{Processor, Status};

/// Electric draw (kW) of one active Greenhouse Heater.
pub const HEATER_KW: u32 = 15;
/// Horizontal radius (blocks) warmed by a Greenhouse Heater (`13 × 13` area).
pub const HEATER_RADIUS: i32 = 6;
/// Vertical reach (blocks above or below the heater).
pub const HEATER_VERT: i32 = 4;

/// 1×1×1 electric Greenhouse Heater (`block::HEATER`).
pub(super) const HEATER_SPEC: ProcessSpec = ProcessSpec {
    block: HEATER,
    categories: &[],
    pick: Pick::Heat,
    buffers: [0, 0, 0],
    side: 0,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: HEATER_KW }],
    footprint: SINGLE,
    verb: "Heating",
    products: "greenhouse heater",
    waiting: "Wire to power pole or temperature sensor",
    map_colour: 0xf97316,
    compute: 0,
    parts: &HEATER_PARTS,
};

/// Radiant greenhouse convector heater (zero coplanar faces): twin cast-iron feet, intake plinth, steel convector
/// cabinet with side ribs, brass louvered crown, status lamp, and dynamic glowing ceramic coil bars front & back.
const HEATER_PARTS: [Part; 9] = [
    part([-0.30, -0.46, 0.0], [0.16, 0.08, 0.72], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.30, -0.46, 0.0], [0.16, 0.08, 0.72], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.0, -0.35, 0.0], [0.78, 0.14, 0.62], Look::Tex([tex::MAT_GUNMETAL, tex::STEEL, tex::MAT_GUNMETAL])),
    part([0.0, 0.04, 0.0], [0.74, 0.64, 0.56], Look::Tex([tex::STEEL, tex::STEEL, tex::MAT_GUNMETAL])),
    part([-0.39, 0.04, 0.0], [0.04, 0.60, 0.48], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.39, 0.04, 0.0], [0.04, 0.60, 0.48], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.0, 0.41, 0.0], [0.66, 0.10, 0.48], Look::Tex([tex::MAT_BRASS; 3])),
    part([0.28, 0.30, 0.30], [0.08, 0.08, 0.04], Look::Lamp),
    part([0.0, 0.04, 0.0], [0.1, 0.1, 0.1], Look::Heater),
];

impl Processor {
    /// Steps a Greenhouse Heater: sets `Status::Working` while powered and warms nearby fields.
    pub(crate) fn step_heater(&mut self, world: &World, farms: &mut Farms, tick: u64) {
        if self.spec.pick != Pick::Heat || self.status == Status::Off {
            return;
        }
        if self.speed == 0 {
            self.status = Status::NoPower;
            return;
        }
        self.status = Status::Working;
        farms.apply_heater(world, self.pos, HEATER_RADIUS, HEATER_VERT, tick);
    }

    /// Status line for HUD readout (`None` for other processors).
    pub(super) fn heater_text(&self) -> Option<String> {
        if self.spec.pick != Pick::Heat {
            return None;
        }
        Some(match self.status {
            Status::Working => {
                format!("Heating greenhouse (+18°C enclosed, {HEATER_RADIUS}-block radius, {HEATER_KW} kW)")
            }
            Status::NoPower => NOT_WIRED.to_string(),
            _ => "Switched off (0 kW)".to_string(),
        })
    }
}

/// Draws the 3 glowing radiant heating coil bars on both front and back faces of the convector heater.
pub(super) fn draw_heater(p: &Processor, out: &mut Vec<f32>, pivot: Vec3) {
    let on = p.status == Status::Working && p.speed > 0;
    let tex = if on { [tex::LAMP_YELLOW; 3] } else { [tex::MAT_GUNMETAL; 3] };
    for dy in [-0.14_f64, 0.02, 0.18] {
        for dz in [-0.295_f64, 0.295] {
            let at = Vec3::new(pivot.x, pivot.y + dy, pivot.z + dz);
            push_box(out, at, 0.0, [0.54, 0.08, 0.04], 0.0, tex, on);
        }
    }
}
