//! How lines hung between two points look (presentation only): the sag they all share (`sag_point`), the plain square
//! `wire` (fibre links, the grapple line) and the round `power_line`, a thin twisted silver cable whose thread shows its
//! grid's colour (`tex::CABLE_FIRST..`). Both are straight pieces along the sagging curve, each starting where the last ended.
//! A power line's texture runs at world scale (a metre a tile), so its twist keeps one pitch however long a piece is.
//! To change a power line: `LINE_THICK` here, its skins in `tools/art/later.py` (`cable`).

use crate::block::tex;
use crate::math::Vec3;

use super::render::{make_round, push_box, push_strand, Axis, INSTANCE_FLOATS, PITCH};

#[cfg(test)]
mod tests;

/// How thick a power line is across (a block is a metre): a 2.5 cm cable, ten texels round at the skin's scale.
pub const LINE_THICK: f32 = 0.025;
/// How thick a plain wire is across.
const WIRE_THICK: f32 = 0.035;

/// The point a share `t` (0..1) of the way along the line from `a` to `b`: the straight line dropped by a parabola
/// whose depth is a twenty-fifth of the span. Drawing and the props under wires (`wire_props.rs`) share it.
pub fn sag_point(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    let d = b - a;
    let sag = 0.04 * (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
    a + d * t - Vec3::new(0.0, sag * 4.0 * t * (1.0 - t), 0.0)
}

/// A wire from `a` to `b` (camera-relative) as one sagging string of square pieces, drawn with texture `layer`.
pub fn wire(out: &mut Vec<f32>, a: Vec3, b: Vec3, layer: u16) {
    pieces(a, b, |from, to| push_strand(out, from, to, WIRE_THICK, layer));
}

/// A power line from `a` to `b` (camera-relative) on the grid whose accent is layer `grid` (`tex::GRID_FIRST..`): one
/// sagging string of round pieces in that grid's cable skin.
pub fn power_line(out: &mut Vec<f32>, a: Vec3, b: Vec3, grid: u16) {
    let layer = tex::CABLE_FIRST + grid.saturating_sub(tex::GRID_FIRST).min(tex::GRID_COLOURS as u16 - 1);
    pieces(a, b, |from, to| rope(out, from, to, LINE_THICK, layer));
}

/// Calls `piece` for each straight piece of the sagging line from `a` to `b`, in order: one per two blocks of span, at
/// least two, so the joints meet however steep the span.
fn pieces(a: Vec3, b: Vec3, mut piece: impl FnMut(Vec3, Vec3)) {
    let n = (((b - a).length() * 0.5).ceil() as usize).max(2);
    let mut from = sag_point(a, b, 0.0);
    for i in 1..=n {
        let to = sag_point(a, b, i as f64 / n as f64);
        piece(from, to);
        from = to;
    }
}

/// A round piece `thick` across from `a` to `b` (camera-relative), a little longer so bends close: a box turned and
/// pitched to run from one to the other (as `push_strand` does), then made round along its length, skin at world scale.
fn rope(out: &mut Vec<f32>, a: Vec3, b: Vec3, thick: f32, layer: u16) {
    let d = b - a;
    let yaw = d.x.atan2(-d.z) as f32;
    push_box(out, (a + b) * 0.5, yaw, [thick, thick, d.length() as f32 + thick], 0.0, [layer; 3], true);
    let rec = out.len() - INSTANCE_FLOATS;
    out[rec + PITCH] = d.y.atan2(d.x.hypot(d.z)) as f32;
    make_round(out, Axis::Z, 1.0);
}
