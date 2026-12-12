//! The bench's posts (`Look::Bench`): a lettered pillar for each signal in and out with a lamp on top that shows it, and
//! a strip of lights along the front that fills as a run goes, red where it stopped. Posts the puzzle does not use stand
//! without their letter.

use crate::block::tex;
use crate::math::Vec3;

use super::super::super::render::push_box;
use super::super::model::{local_sc, DIR_SC};
use super::puzzles::INPUTS;
use super::{Processor, Run};

/// Lights of the strip.
const LIGHTS: usize = 16;

pub(in crate::factory::process) fn draw_bench(p: &Processor, out: &mut Vec<f32>, centre: Vec3, yaw: f32) {
    let Some(b) = p.bench() else { return };
    let (s, c) = DIR_SC[p.dir as usize & 3];
    let at = |x: f64, y: f64, z: f64| local_sc(centre, s, c, [x, y, z]);
    let puzzle = b.puzzle();
    for post in 0..5u16 {
        let x = f64::from(post) - 2.0;
        let i = usize::from(post);
        let used = if i < INPUTS { i < puzzle.ins.len() } else { i - INPUTS < puzzle.outs.len() };
        let face = if used { tex::POST_FIRST + post } else { tex::STEEL };
        push_box(out, at(x, 0.15, 0.0), yaw, [0.44, 0.24, 0.40], 0.0, [tex::FRAME, face, tex::FRAME], false);
        let on = if i < INPUTS { p.post_on(post as u8) } else { b.got >> (i - INPUTS) & 1 == 1 };
        let wrong = i >= INPUTS && b.run == Run::Wrong && b.wrong >> (i - INPUTS) & 1 == 1;
        let lamp = match (wrong, on) {
            (true, _) => tex::LAMP_RED,
            (false, true) => tex::LAMP_YELLOW,
            (false, false) => tex::MAT_RUBBER,
        };
        push_box(out, at(x, 0.31, 0.0), yaw, [0.20, 0.09, 0.20], 0.0, [lamp; 3], false);
    }
    let lit = (b.progress() as usize * LIGHTS).div_ceil(1000);
    for k in 0..LIGHTS {
        let x = (k as f64 + 0.5) / LIGHTS as f64 * 4.4 - 2.2;
        let colour = match b.run {
            Run::Wrong if k + 1 == lit.max(1) => tex::LAMP_RED,
            _ if k < lit => tex::LAMP_GREEN,
            _ => tex::MAT_RUBBER,
        };
        push_box(out, at(x, -0.11, 0.36), yaw, [0.16, 0.05, 0.04], 0.0, [colour; 3], false);
    }
}
