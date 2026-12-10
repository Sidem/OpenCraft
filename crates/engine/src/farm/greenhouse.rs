//! Event-driven freeform glass greenhouse detection (`FARM-GLASS`): detects when a player encloses farmland inside
//! any player-built room of walls, glass, framed glass, stained glass, or doors — purely on field creation and
//! relevant `Sim::block_changed` events (zero per-tick flood-fill).
//!
//! Physics:
//! - Passive solar warming: enclosed rooms with ≥20% glass/framed-glass glazing gain up to `+8.0 °C` (`+80` tenths)
//!   passively from solar trapping; solid insulated indoor grow rooms without glass gain `+2.0 °C` (`+20` tenths).
//! - Humidity & moisture: enclosed rooms block outdoor rainfall (requiring water channels or piped Sprinklers),
//!   halve daily evapotranspiration, and raise interior relative humidity by `+15%..+25%` RH (readable by `LOGIC-CTRL`).
//! - Active electric heating: powered Greenhouse Heaters add `+18.0 °C` (`+180` tenths) inside an enclosed room
//!   (enabling winter growth at normal `k = 6`), dropping to `+2.0 °C` outdoors where heat escapes.

use std::collections::VecDeque;

use rustc_hash::FxHashSet;

use crate::block::{self, BlockId, AIR, FRAMED_GLASS};
use crate::math::IVec3;
use crate::world::World;

/// Horizontal padding (blocks) outside a field's bounds searched for enclosing greenhouse walls.
pub const GH_PAD_XZ: i32 = 10;
/// Maximum ceiling height (blocks above `field.min.y`) searched for an enclosing greenhouse roof.
pub const GH_MAX_HEIGHT: i32 = 12;
/// Maximum enclosed interior air volume (blocks) scanned before treating the space as outdoors.
pub const GH_MAX_VOLUME: usize = 4096;

/// Maximum passive solar warming (tenths of °C) of a glazed enclosed greenhouse (`+8.0 °C`).
pub const PASSIVE_GLASS_WARMTH_TENTHS: i16 = 80;
/// Passive thermal buffer (tenths of °C) of a sealed solid-walled indoor room without glass (`+2.0 °C`).
pub const PASSIVE_INDOOR_WARMTH_TENTHS: i16 = 20;
/// Active warming (tenths of °C) from a powered Greenhouse Heater inside an enclosed room (`+18.0 °C`).
pub const ACTIVE_HEATER_ENCLOSED_TENTHS: i16 = 180;
/// Residual local warming (tenths of °C) from a heater running outdoors in open air (`+2.0 °C`).
pub const ACTIVE_HEATER_OPEN_TENTHS: i16 = 20;

/// True if `b` is transparent greenhouse glazing (clear glass, stained glass, or framed glass).
#[inline]
pub const fn is_glazing(b: BlockId) -> bool {
    block::is_glass(b) || b == FRAMED_GLASS
}

/// True if `b` seals the greenhouse thermal envelope (solid structural blocks, glazing, or doors).
/// Interior farming fixtures (Grow Lights, Heaters, Sprinklers, Sensors, Pipes, Poles) do not block air traversal.
#[inline]
pub fn is_envelope(b: BlockId) -> bool {
    if b == AIR || block::LIQUID[b as usize] || block::PLANT[b as usize] {
        return false;
    }
    if is_glazing(b) || block::is_door(b) {
        return true;
    }
    if matches!(
        b,
        block::GROW_LIGHT
            | block::HEATER
            | block::SPRINKLER
            | block::SENSOR
            | block::POWER_BREAKER
            | block::PIPE
            | block::POLE
            | block::LONG_POLE
            | block::TORCH
    ) {
        return false;
    }
    block::SOLID[b as usize]
}

/// Result of a bounded event-driven enclosure check around a field.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Enclosure {
    pub enclosed: bool,
    /// Glazing share of the room's enclosing wall + roof faces (`0..=1000`).
    pub glass_permille: u16,
}

impl Enclosure {
    pub const OPEN: Enclosure = Enclosure { enclosed: false, glass_permille: 0 };
}

/// Computes passive warming (tenths of °C) from cached enclosure & glazing share.
#[inline]
pub fn passive_warmth_tenths(enclosed: bool, glass_permille: u16) -> i16 {
    if !enclosed {
        return 0;
    }
    if glass_permille == 0 {
        return PASSIVE_INDOOR_WARMTH_TENTHS;
    }
    // Reaches full +8.0 °C passive solar gain once ≥20% of wall/roof faces are glass (e.g. a glass roof).
    let extra = (i32::from(PASSIVE_GLASS_WARMTH_TENTHS - PASSIVE_INDOOR_WARMTH_TENTHS)
        * i32::from(glass_permille.min(200)))
        / 200;
    PASSIVE_INDOOR_WARMTH_TENTHS + extra as i16
}

/// Detects whether a field at `(field_min, width, depth)` sits inside a sealed player-built enclosure and measures
/// its glazing share (`glass_permille`). Strictly deterministic (`World::block_anywhere_or_generate`), bounded to
/// [`GH_MAX_VOLUME`] cells, and called only on field creation or relevant block edits.
pub fn detect_enclosure(world: &mut World, field_min: IVec3, width: u8, depth: u8) -> Enclosure {
    let max_x = field_min.x + i32::from(width) - 1;
    let max_z = field_min.z + i32::from(depth) - 1;
    let cx = field_min.x + i32::from(width) / 2;
    let cz = field_min.z + i32::from(depth) / 2;
    let floor_y = field_min.y;
    let max_y = floor_y + GH_MAX_HEIGHT;

    // Fast O(GH_MAX_HEIGHT) open-sky reject: if there is no roof block anywhere above the field center,
    // the field is outdoors and cannot be enclosed (zero allocations for outdoor building).
    let mut has_roof = false;
    for y in (floor_y + 1)..=max_y {
        if is_envelope(world.block_anywhere_or_generate(IVec3::new(cx, y, cz))) {
            has_roof = true;
            break;
        }
    }
    if !has_roof {
        return Enclosure::OPEN;
    }

    // Pick a non-envelope air seed cell directly above the field (prefer center, fall back to any cell above field).
    let mut seed = None;
    let center_air = IVec3::new(cx, floor_y + 1, cz);
    if !is_envelope(world.block_anywhere_or_generate(center_air)) {
        seed = Some(center_air);
    } else {
        'find: for dz in 0..i32::from(depth) {
            for dx in 0..i32::from(width) {
                let p = IVec3::new(field_min.x + dx, floor_y + 1, field_min.z + dz);
                if !is_envelope(world.block_anywhere_or_generate(p)) {
                    seed = Some(p);
                    break 'find;
                }
            }
        }
    }
    let Some(start) = seed else {
        return Enclosure::OPEN;
    };

    let bx0 = field_min.x - GH_PAD_XZ;
    let bx1 = max_x + GH_PAD_XZ;
    let bz0 = field_min.z - GH_PAD_XZ;
    let bz1 = max_z + GH_PAD_XZ;
    let by0 = floor_y;
    let by1 = max_y;

    let mut visited = FxHashSet::default();
    let mut queue = VecDeque::new();
    visited.insert(start);
    queue.push_back(start);

    let mut wall_faces = 0u32;
    let mut glass_faces = 0u32;
    const DIRS: [IVec3; 6] = [
        IVec3::new(1, 0, 0),
        IVec3::new(-1, 0, 0),
        IVec3::new(0, 1, 0),
        IVec3::new(0, -1, 0),
        IVec3::new(0, 0, 1),
        IVec3::new(0, 0, -1),
    ];

    while let Some(p) = queue.pop_front() {
        for d in DIRS {
            let n = p + d;
            if n.x < bx0 || n.x > bx1 || n.y < by0 || n.y > by1 || n.z < bz0 || n.z > bz1 {
                return Enclosure::OPEN;
            }
            let b = world.block_anywhere_or_generate(n);
            if is_envelope(b) {
                // Exclude the bottom floor face so dirt/farmland doesn't dilute the wall+roof glazing ratio.
                if d.y >= 0 {
                    wall_faces += 1;
                    if is_glazing(b) {
                        glass_faces += 1;
                    }
                }
            } else if visited.insert(n) {
                if visited.len() > GH_MAX_VOLUME {
                    return Enclosure::OPEN;
                }
                queue.push_back(n);
            }
        }
    }

    let glass_permille = ((glass_faces * 1000) / wall_faces.max(1)).min(1000) as u16;
    Enclosure { enclosed: true, glass_permille }
}
