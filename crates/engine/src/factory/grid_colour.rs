//! Colour-coded power grids: every grid wears one accent colour, so a glance tells whether a pole joins the main grid
//! or stands alone. Presentation only (derived at every relink, never saved, nothing in the core reads it).
//!
//! - `assign` gives each grid (`Power::pole_grid`) a palette index: the grid with the most poles is the main grid and
//!   always wears `PALETTE[0]`; the others take `PALETTE[1..]` by size, then lowest pole, repeating when there are more
//!   grids than colours. Joining two grids makes one grid, so both take one colour.
//! - `write_accents` draws the grid's colour as an accent on every pole (a slim ring under the crossarm and its end
//!   caps); power lines (`lines.rs`: a thread in a silver cable) and cable knots (`cable.rs`) take the colour through
//!   `Power::pole_layer`.
//! - The palette is the Okabe-Ito set (readable with common colour blindness) and each entry has a name, which the
//!   pole readout uses (`Power::grid_label`). To add a colour: one row here and one in `tex::GRID_COLOURS`.

use crate::block::tex;
use crate::math::Vec3;

use super::power::Power;
use super::render::{push_box, push_round, Axis};
use super::Factory;

/// Name and colour of each accent. The first is the main grid's.
pub const PALETTE: [(&str, [u8; 3]); tex::GRID_COLOURS] = [
    ("blue", [0, 114, 178]),
    ("orange", [230, 159, 0]),
    ("pink", [204, 121, 167]),
    ("green", [0, 158, 115]),
    ("yellow", [240, 228, 66]),
    ("red", [213, 40, 30]),
];

/// The palette index of each grid, from the grid of each pole (grids are numbered from 0).
pub(super) fn assign(pole_grid: &[u32]) -> Vec<u8> {
    let grids = pole_grid.iter().max().map_or(0, |&g| g as usize + 1);
    let mut size = vec![0u32; grids];
    for &g in pole_grid {
        size[g as usize] += 1;
    }
    // A grid's rank: how many grids come before it (bigger, or as big with a lower number).
    (0..grids)
        .map(|g| {
            let rank = (0..grids).filter(|&h| size[h] > size[g] || size[h] == size[g] && h < g).count();
            if rank == 0 {
                0
            } else {
                1 + ((rank - 1) % (PALETTE.len() - 1)) as u8
            }
        })
        .collect()
}

impl Power {
    /// The accent texture layer of pole `pole`'s grid (the main grid's when unknown).
    pub(super) fn pole_layer(&self, pole: u32) -> u16 {
        let colour = self.pole_grid.get(pole as usize).and_then(|&g| self.grid_colour.get(g as usize));
        tex::GRID_FIRST + u16::from(colour.copied().unwrap_or(0))
    }

    /// The accent texture layer of Power Belt `belt`'s collar (its grid's colour, or copper when unwired).
    pub(super) fn belt_layer(&self, belt: u32) -> u16 {
        self.belt_pole.get(belt as usize).copied().flatten().map_or(tex::COPPER_INGOT, |p| self.pole_layer(p))
    }

    /// What a pole's readout calls its grid: "Main grid (blue)" or "Separate grid (orange)".
    #[cfg(test)]
    pub(super) fn grid_label(&self, pole: u32) -> String {
        let colour = (self.pole_layer(pole) - tex::GRID_FIRST) as usize;
        let kind = if colour == 0 { "Main grid" } else { "Separate grid" };
        format!("{kind} ({})", PALETTE[colour].0)
    }

    /// Structured grid header badge (`@grid|Main grid|#0072b2`) for `target-card.ts`.
    pub(super) fn grid_badge(&self, pole: u32) -> String {
        let colour = (self.pole_layer(pole) - tex::GRID_FIRST) as usize;
        let kind = if colour == 0 { "Main grid" } else { "Separate grid" };
        let [r, g, b] = PALETTE[colour].1;
        format!("@grid|{kind}|#{r:02x}{g:02x}{b:02x}")
    }
}

impl Factory {
    /// The power lines and poles touching block columns `lo..=hi` (x, z), for the maps' power layer: `[ax, az, bx, bz,
    /// 0xRRGGBB]` each, in the colour of its grid; a pole is a line from itself to itself. Cables and the wires between
    /// them are left out (they hang under a pole).
    pub fn map_power_lines(&self, lo: (i32, i32), hi: (i32, i32)) -> Vec<i32> {
        let mut out = Vec::new();
        if self.dirty {
            return out;
        }
        let rgb = |i: u32| {
            let [r, g, b] = PALETTE[usize::from(self.power.pole_layer(i) - tex::GRID_FIRST)].1;
            i32::from(r) << 16 | i32::from(g) << 8 | i32::from(b)
        };
        let mut line = |i: u32, j: u32| {
            let (Some(a), Some(b)) = (self.poles.get(i as usize), self.poles.get(j as usize)) else { return };
            let (a, b) = (a.pos, b.pos);
            let seen = a.x.max(b.x) >= lo.0 && a.x.min(b.x) <= hi.0 && a.z.max(b.z) >= lo.1 && a.z.min(b.z) <= hi.1;
            if seen {
                out.extend([a.x, a.z, b.x, b.z, rgb(i)]);
            }
        };
        let cable = |i: u32| self.poles.get(i as usize).is_none_or(|p| p.is_cable());
        for &(i, j) in self.power.wires.iter().filter(|&&(i, j)| !cable(i) && !cable(j)) {
            line(i, j);
        }
        for i in (0..self.poles.len() as u32).filter(|&i| !cable(i)) {
            line(i, i);
        }
        out
    }

    /// Grid accent boxes for pole `i` at offset-relative `rel`.
    pub(super) fn write_pole_accent(&self, out: &mut Vec<f32>, i: usize, rel: Vec3) {
        let p = &self.poles[i];
        if p.is_cable() {
            return;
        }
        if p.is_breaker() {
            let layer = [self.power.pole_layer(i as u32); 3];
            for z in [-0.32, 0.32] {
                push_box(out, rel + Vec3::new(0.0, -0.315, z), 0.0, [0.76, 0.05, 0.06], 0.0, layer, false);
            }
            return;
        }
        if p.is_long() {
            let c = rel + super::pole::LONG_FOOTPRINT.centre(0);
            return super::pole_tower::long_accent(out, c, self.power.pole_layer(i as u32));
        }
        // A slim ring round the post under the crossarm and a thin cap on each of the crossarm's ends.
        let layer = [self.power.pole_layer(i as u32); 3];
        let rise = super::pole::POLE_RISE;
        push_round(out, rel + Vec3::new(0.0, 0.22 + rise, 0.0), 0.0, Axis::Up, [0.13, 0.04, 0.13], 1.0, layer, false);
        for x in [-0.367, 0.367] {
            push_box(out, rel + Vec3::new(x, 0.34 + rise, 0.0), 0.0, [0.016, 0.086, 0.116], 0.0, layer, false);
        }
    }

    /// The grid-colour accents of every pole (and Power Belt tap) within `range`.
    pub(super) fn write_accents(&self, out: &mut Vec<f32>, eye: Vec3, range: f64) {
        for (i, p) in self.poles.iter().enumerate().filter(|(_, p)| !p.is_cable()) {
            let rel = p.pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5) - eye;
            if rel.x * rel.x + rel.y * rel.y + rel.z * rel.z <= range * range {
                self.write_pole_accent(out, i, rel);
            }
        }
        for (i, b) in self.belts.iter().enumerate().filter(|(_, b)| b.shape.is_power()) {
            let rel = b.pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5) - eye;
            if rel.x * rel.x + rel.y * rel.y + rel.z * rel.z <= range * range {
                self.write_belt_accent(out, i, rel);
            }
        }
    }
}

#[cfg(test)]
mod tests;
