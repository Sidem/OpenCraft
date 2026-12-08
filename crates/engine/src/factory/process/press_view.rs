//! Smooth, deliberate hydraulic stamping-press animation for the Constructor (`Look::Constructor` in `model.rs`).
//!
//! Each batch follows a clean, continuous 4-phase mechanical cycle along the flat through-conveyor track:
//! 1. **Feed In (`0.00..0.28`)**: The recipe's actual input item glides smoothly from the rear inlet (`-z`) onto the
//!    central machined steel anvil die (`z = 0`), easing gently to a stop.
//! 2. **Press Down (`0.28..0.48`)**: The overhead chrome hydraulic piston, steel stamping head, and brass platen glide
//!    smoothly downward in one solid stroke onto the workpiece while the subtle cyan press indicator illuminates.
//! 3. **Dwell & Form (`0.48..0.56`)**: The platen holds pressure briefly and swaps the input into the finished output
//!    product cleanly beneath the press head at `t = 0.52`.
//! 4. **Lift & Glide Out (`0.56..1.00`)**: The ram smoothly retracts (`0.56..0.74`) and the freshly stamped product
//!    glides straight out the front conveyor (`0.72..1.00`) at constant belt height. Output-full constructors hold a
//!    finished item waiting neatly on the front exit track.

use crate::block::tex;
use crate::item::{self, ItemId};
use crate::math::Vec3;

use super::super::render::{mark_beacon_tinted, push_box, push_round, Axis};
use super::display::{draw_item, NEAR};
use super::model::{batch_seconds, batch_share, local_sc, DIR_SC};
use super::{Processor, Status};

/// Shortest visual pressing cycle (seconds) so high-tier constructors stay calm, smooth, and easy to read.
const MIN_CYCLE: f64 = 2.6;
/// Vertical geometry of the open 2-post press portal (crown underside at +0.26, flat belt/anvil surface at -0.18).
const CROWN_BOTTOM: f64 = 0.26;
const RAM_UP: f64 = 0.12;
const RAM_DOWN: f64 = -0.070;
const TRACK_TOP: f64 = -0.18;
const ENTRY_Z: f64 = -0.40;
const EXIT_Z: f64 = 0.40;
const ITEM_WIDTH: f32 = 0.19;
const ITEM_HEIGHT: f32 = 0.11;

/// Cubic smoothstep easing in `[0, 1]` for silky acceleration and deceleration with zero jerky snaps.
fn smooth(u: f64) -> f64 {
    let x = u.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn rgb(r: f32, g: f32, b: f32) -> u32 {
    let ch = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
    (ch(r) << 16) | (ch(g) << 8) | ch(b)
}

/// Draws the Constructor's smooth hydraulic ram, subtle press-indicator strip, and gliding workpiece.
pub(super) fn draw_constructor(p: &Processor, out: &mut Vec<f32>, centre: Vec3, yaw: f32, time: f64) {
    let working = p.status == Status::Working;
    let output_full = p.status == Status::OutputFull;
    let (sy, cy) = DIR_SC[p.dir as usize & 3];
    let loc = |x: f64, y: f64, z: f64| local_sc(centre, sy, cy, [x, y, z]);

    let t = if working {
        match batch_seconds(p) {
            Some(s) if s < MIN_CYCLE => (time / MIN_CYCLE).fract(),
            _ => batch_share(p, time).unwrap_or_else(|| (time / MIN_CYCLE).fract()),
        }
    } else {
        0.0
    };

    // Single deliberate hydraulic press stroke: smooth down (0.28..0.48), firm dwell (0.48..0.56), smooth lift (0.56..0.74).
    let press = if !working || !(0.28..=0.74).contains(&t) {
        0.0
    } else if t < 0.48 {
        smooth((t - 0.28) / 0.20)
    } else if t <= 0.56 {
        1.0
    } else {
        1.0 - smooth((t - 0.56) / 0.18)
    };

    // Overhead chrome hydraulic piston rod, steel stamping head, and brass lower platen (always cleanly aligned).
    let head_y = RAM_UP + (RAM_DOWN - RAM_UP) * press;
    let rod_len = (CROWN_BOTTOM - (head_y + 0.03)).max(0.04);
    push_round(
        out,
        loc(0.0, head_y + 0.03 + rod_len * 0.5, 0.0),
        yaw,
        Axis::Up,
        [0.11, rod_len as f32, 0.11],
        1.0,
        [tex::STEEL; 3],
        false,
    );
    push_box(out, loc(0.0, head_y, 0.0), yaw, [0.34, 0.06, 0.24], 0.0, [tex::STEEL; 3], false);
    push_box(out, loc(0.0, head_y - 0.045, 0.0), yaw, [0.28, 0.030, 0.20], 0.0, [tex::MAT_BRASS; 3], false);
    let platen_bottom = head_y - 0.060;

    // Subtle recessed cyan work-pressure indicator bars on front and back of the steel ram head.
    let glow = if working { (0.20 + 0.80 * press) as f32 } else { 0.0 };
    for sz in [-0.122, 0.122] {
        let tex_bar = if working { [tex::LAMP_BLUE; 3] } else { [tex::SOOT; 3] };
        push_box(out, loc(0.0, head_y, sz), yaw, [0.18, 0.014, 0.010], 0.0, tex_bar, false);
        if working {
            mark_beacon_tinted(out, rgb(0.22 * glow, 0.82 * glow, 0.96 * glow));
        }
    }

    // Actual workpiece gliding smoothly along the constant-height track (`y = TRACK_TOP`, zero jumping or clipping).
    let recipe = p.batch_recipe().or_else(|| p.chosen());
    let work_h = (platen_bottom - TRACK_TOP - 0.008).clamp(0.036, f64::from(ITEM_HEIGHT)) as f32;
    let draw_workpiece = |out: &mut Vec<f32>, item_id: ItemId, z: f64, slot_h: f32| {
        if centre.length() <= NEAR {
            draw_item(out, item_id, loc(0.0, TRACK_TOP, z), yaw, [ITEM_WIDTH, slot_h], false);
        } else if let Some(def) = item::def(item_id) {
            let h = slot_h.min(0.07);
            push_box(
                out,
                loc(0.0, TRACK_TOP + f64::from(h) * 0.5 + 0.004, z),
                yaw,
                [0.15, h, 0.15],
                0.0,
                def.tex,
                false,
            );
        }
    };

    if working {
        let Some(r) = recipe else { return };
        let input_item = r.inputs.first().map(|&(i, _)| i);
        let output_item = crate::wood::made_from(r.main().0, p.taken.iter().map(|s| s.item));
        if t < 0.52 {
            if let Some(in_id) = input_item {
                let z = ENTRY_Z + (0.0 - ENTRY_Z) * smooth(t / 0.28);
                draw_workpiece(out, in_id, z, work_h);
            }
        } else {
            let z = EXIT_Z * smooth((t - 0.72) / 0.28);
            draw_workpiece(out, output_item, z, work_h);
        }
    } else if output_full {
        if let Some(out_id) =
            p.out.slots.iter().find(|s| !s.is_empty()).map(|s| s.item).or_else(|| recipe.map(|r| r.main().0))
        {
            draw_workpiece(out, out_id, 0.30, ITEM_HEIGHT);
        }
    }
}
