//! Autonomous non-voxel livestock, Mendelian heredity, pleiotropy & grazing pastures (`FARM-STOCK`, `D-052`).
//!
//! Core state on [`crate::sim::Sim`]: compact [`Pen`] records anchored by `PASTURE_GATE` machines, each stepping
//! up to 32 individual fixed-point neural-net agents (`14 → 10 → 6`) with diploid 8-locus genomes.
//!
//! Presentation helpers:
//! - [`Stock::pack_visible_animals`]: packs nearby animals into a flat `Vec<f32>` (12 floats per animal) consumed by
//!   `web/src/render/animals.ts` (smooth low-poly sculpted organic species meshes — zero blocky voxels!).
//! - [`Stock::grass_cover_at`]: O(1) pasture grass height lookup for `surroundings/grass.rs` (zero chunk remeshes).

pub mod agent;
pub mod brain;
pub mod collide;
pub mod genetics;
pub mod pen;
mod save;
pub mod species;

#[cfg(test)]
mod tests;

pub use agent::{Animal, AnimalAction};
pub use genetics::{Genome, Phenotype};
pub use pen::{Pen, PenOutput, MAX_COVER_KG_HA, MAX_PEN_AGENTS, MIN_GRAZE_COVER};
pub use species::{feed_value_tenths, is_feed_item, is_livestock_crate, species_of_crate, Species};

use crate::math::{IVec3, Vec3};
use crate::world::World;

/// Horizontal reach (blocks) for streaming sculpted animal instances to the GPU renderer.
pub const ANIMAL_DRAW_RADIUS: f64 = 72.0;
/// Number of `f32` values packed per visible animal for `web/src/render/animals.ts`.
pub const ANIMAL_STRIDE: usize = 12;

/// World-wide collection of fenced livestock pens (`Sim::stock`).
#[derive(Default, Clone, Debug)]
pub struct Stock {
    pub pens: Vec<Pen>,
    pub(super) next_pen_id: u32,
}

impl Stock {
    /// Finds the pen anchored at `gate`, if any.
    pub fn pen_at(&self, gate: IVec3) -> Option<&Pen> {
        self.pens.iter().find(|p| p.gate == gate)
    }

    pub fn pen_at_mut(&mut self, gate: IVec3) -> Option<&mut Pen> {
        self.pens.iter_mut().find(|p| p.gate == gate)
    }

    /// Finds the nearest enclosed pen whose pasture contains `(x, y, z)` (or whose gate is within `radius` blocks).
    pub fn pen_near(&self, pos: IVec3, radius: i32) -> Option<&Pen> {
        self.pens.iter().find(|p| (p.gate.y - pos.y).abs() <= 2 && p.contains_cell(pos.x, pos.z)).or_else(|| {
            self.pens.iter().find(|p| {
                (p.gate.y - pos.y).abs() <= 2
                    && (p.gate.x - pos.x).abs() <= radius
                    && (p.gate.z - pos.z).abs() <= radius
            })
        })
    }

    /// Returns the existing pen anchored at `gate`, or creates and flood-fills it once when first placed.
    /// Zero per-tick flood-fill: subsequent perimeter edits refresh exclusively via [`Stock::block_changed`].
    pub fn ensure_pen(&mut self, world: &mut World, gate: IVec3, tick: u64) -> &mut Pen {
        if let Some(i) = self.pens.iter().position(|p| p.gate == gate) {
            return &mut self.pens[i];
        }
        let id = self.next_pen_id;
        self.next_pen_id = self.next_pen_id.wrapping_add(1);
        let mut pen = Pen::new(id, gate, world.generator().seed(), tick);
        pen.refresh_enclosure(world);
        self.pens.push(pen);
        self.pens.last_mut().expect("just pushed")
    }

    /// Removes the pen anchored at `gate` when its `PASTURE_GATE` is broken.
    pub fn remove_pen(&mut self, gate: IVec3) {
        self.pens.retain(|p| p.gate != gate);
    }

    /// Event-driven response to any block edit at `pos`: updates affected pens' fence enclosures and grass counts.
    pub fn block_changed(&mut self, world: &mut World, pos: IVec3) {
        for p in &mut self.pens {
            if p.affected_by(pos) {
                p.refresh_enclosure(world);
            }
        }
    }

    /// O(1) pasture grass height scale (`0..=255`, 255 = full lush 5000 kg/ha, 75 = grazed 1500 kg/ha) for a turf
    /// block at `(x, y, z)` inside any grazed pen; returns `None` outside pens (`surroundings/grass.rs`).
    #[inline]
    pub fn grass_height_scale_at(&self, x: i32, y: i32, z: i32) -> Option<u8> {
        for p in &self.pens {
            if p.enclosed && p.gate.y == y + 1 && p.contains_cell(x, z) {
                let s = (u32::from(p.cover_kg_ha) * 255 / u32::from(MAX_COVER_KG_HA)).clamp(55, 255) as u8;
                return Some(s);
            }
        }
        None
    }

    /// Packs visible sculpted animals around `eye` into a flat float buffer (`ANIMAL_STRIDE = 12` floats each)
    /// for `web/src/render/animals.ts`:
    /// `[x, y, z, yawRad, species, action, ageFrac, gaitRad, bodyScale, packedPheno0Bits, packedPheno1Bits, lightByte]`
    /// (packed phenotype words stored as exact `f32` integer values in low 24 bits / split cleanly so zero bit-cast drift!).
    pub fn pack_visible_animals(&self, world: &mut World, eye: Vec3) -> Vec<f32> {
        if self.pens.is_empty() {
            return Vec::new();
        }
        let r2 = ANIMAL_DRAW_RADIUS * ANIMAL_DRAW_RADIUS;
        let mut out = Vec::new();
        for p in &self.pens {
            if !p.enclosed || p.animals.is_empty() {
                continue;
            }
            let cx = f64::from(p.min_x) + f64::from(p.width) * 0.5;
            let cz = f64::from(p.min_z) + f64::from(p.depth) * 0.5;
            let pdx = cx - eye.x;
            let pdz = cz - eye.z;
            if pdx * pdx + pdz * pdz > (ANIMAL_DRAW_RADIUS + 36.0) * (ANIMAL_DRAW_RADIUS + 36.0) {
                continue;
            }
            for a in &p.animals {
                let ax = f64::from(a.x_mm) * 0.001;
                let ay = f64::from(a.y_mm) * 0.001;
                let az = f64::from(a.z_mm) * 0.001;
                let dx = ax - eye.x;
                let dz = az - eye.z;
                if dx * dx + dz * dz > r2 {
                    continue;
                }
                let ph = a.phenotype();
                let cell = IVec3::new(a.x_mm.div_euclid(1000), a.y_mm.div_euclid(1000), a.z_mm.div_euclid(1000));
                let light = world.light_at(cell);
                // Pack 3 bytes cleanly per float (exact up to 2^24 = 16,777,216 in IEEE-754 f32!).
                let p0 = (u32::from(ph.coat_tone))
                    | (u32::from(ph.spot_amount) << 8)
                    | (u32::from(ph.fleece_thickness) << 16);
                let p1 =
                    (u32::from(ph.horn_size)) | (u32::from(ph.ear_droop) << 8) | (u32::from(ph.pattern_seed) << 16);
                let age_frac = f32::from(a.growth_permille()) * 0.001;
                let body_scale = f32::from(ph.body_scale_pct) * 0.01;
                let male_flag = if a.male { 1.0 } else { 0.0 };
                // Pack species (0..3) + male_flag*4 into float 4 so shader knows both species and sex!
                out.extend_from_slice(&[
                    ax as f32,
                    ay as f32,
                    az as f32,
                    a.yaw_mrad as f32 * 0.001,
                    (a.species as u8) as f32 + male_flag * 4.0,
                    (a.action as u8) as f32,
                    age_frac,
                    f32::from(a.gait_mrad) * 0.001,
                    body_scale,
                    p0 as f32,
                    p1 as f32,
                    f32::from(light),
                ]);
            }
        }
        out
    }

    /// Ray-hit inspection of an individual animal for HUD display (species, sex, age, NN action, genetics/pleiotropy!).
    pub fn describe_animal_near(&self, origin: Vec3, dir: Vec3, max_dist: f64) -> Option<(String, String)> {
        let mut best_t = max_dist;
        let mut hit: Option<&Animal> = None;
        for p in &self.pens {
            for a in &p.animals {
                let ax = f64::from(a.x_mm) * 0.001;
                let h = f64::from(a.species.spec().visual_height_cm)
                    * 0.005
                    * (0.55 + 0.45 * f64::from(a.growth_permille()) * 0.001);
                let ay = f64::from(a.y_mm) * 0.001 + h;
                let az = f64::from(a.z_mm) * 0.001;
                let rx = ax - origin.x;
                let ry = ay - origin.y;
                let rz = az - origin.z;
                let t = rx * dir.x + ry * dir.y + rz * dir.z;
                if t <= 0.3 || t >= best_t {
                    continue;
                }
                let px = rx - dir.x * t;
                let py = ry - dir.y * t;
                let pz = rz - dir.z * t;
                let rad = (h * 1.15).max(0.45);
                if px * px + py * py + pz * pz <= rad * rad {
                    best_t = t;
                    hit = Some(a);
                }
            }
        }
        let a = hit?;
        let spec = a.species.spec();
        let stage = if a.is_mature() { spec.name } else { spec.young_name };
        let sex = if a.male { "♂" } else { "♀" };
        let title = format!("{stage} {sex} #{}", a.id);
        let hunger_pct = (u32::from(a.hunger) / 10).min(100);
        let rest_pct = (100 - u32::from(a.tiredness) / 10).min(100);
        let preg = if a.gestation_ticks > 0 { " · Pregnant" } else { "" };
        let traits = a.genome.trait_badges(a.species, a.male);
        let detail = format!(
            "{}{preg}\n{traits}\n@bar|Hunger|{hunger_pct}|100|{hunger_pct}%|{}\n@bar|Energy|{rest_pct}|100|{rest_pct}%|{}",
            a.action.label(),
            if hunger_pct >= 75 { "err" } else if hunger_pct >= 50 { "warn" } else { "ok" },
            if rest_pct <= 25 { "err" } else if rest_pct <= 50 { "warn" } else { "ok" },
        );
        Some((title, detail))
    }
}
