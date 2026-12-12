//! Fishing grounds for the host (`FISH-GROUND`): the world map's grounds layer (`web/src/ui/map-fish.ts`), what a
//! ground holds under the pointer, and where sea birds circle over grounds near the camera
//! (`web/src/render/sea-birds.ts`). Presentation reads only; the grounds and stocks are `fish/`'s. The map shows
//! grounds only once the Fishing Grounds tech is done (`FISH-HAND`); the birds need no tech, they are the clue.

use wasm_bindgen::prelude::*;

use crate::chunk::CHUNK_SHIFT;
use crate::daytime::DAY_TICKS;
use crate::fish::{Ground, Layout, CELL, KINDS};
use crate::hints::FISH_SIDE;
use crate::lessons::{mask, SIDE_BIT};
use crate::math::hash2;
use crate::minimap::atlas::column_index;
use crate::research::{Feature, Unlock};
use crate::worldgen::SEA_LEVEL;
use crate::Game;

/// Most map cells one call fills.
const MAP_MAX: usize = 256 * 256;
/// Sea birds: how far from the camera a flock still circles, and its size over a full and an empty ground.
const BIRD_REACH: i32 = 160;
const BIRDS_FULL: f32 = 11.0;
const BIRDS_EMPTY: f32 = 2.0;
/// Floats per flock in `sea_birds`.
const FLOCK_FLOATS: usize = 5;
/// How near a flock (blocks, on the ground plane) brings the fishing tip: near enough to see the birds and walk there.
const BIRDS_NOTICED: f32 = 80.0;

#[wasm_bindgen]
impl Game {
    /// The grounds layer of the world map: `w`×`h` cells, cell (i, j) for block column (x0 + i·step, z0 + j·step),
    /// one byte each: 0 where no ground lies or the player has not seen, else 1 + the ground's kind.
    pub fn fish_map(&self, x0: i32, z0: i32, step: i32, w: usize, h: usize) -> Vec<u8> {
        let (step, n) = (step.max(1), (w * h).min(MAP_MAX));
        if !self.fish_mapped() {
            return vec![0; n];
        }
        let gen = self.sim.world.generator();
        let layout = self.sim.fish.layout(gen);
        let atlas = &self.minimap.atlas;
        let mut out = vec![0u8; n];
        for (i, cell) in out.iter_mut().enumerate() {
            let (x, z) = (x0 + (i % w) as i32 * step, z0 + (i / w) as i32 * step);
            let seen =
                atlas.tile(x >> CHUNK_SHIFT, z >> CHUNK_SHIFT).is_some_and(|t| t.columns[column_index(x, z)] != 0);
            if seen && layout.in_patch(Layout::depth(gen, x, z), x, z) {
                if let Some(g) = self.sim.fish.ground(gen, layout.owner(x, z)) {
                    *cell = 1 + g.kind;
                }
            }
        }
        out
    }

    /// The ground whose fish live at column (x, z): `kind name<TAB>stock (thousandths of unfished)<TAB>cells<TAB>MSY
    /// in kg a game year`, or empty.
    pub fn fish_describe(&self, x: i32, z: i32) -> String {
        let gen = self.sim.world.generator();
        let Some(g) = self.sim.fish.ground_at(gen, x, z).filter(|_| self.fish_mapped()) else { return String::new() };
        format!("{}\t{}\t{}\t{}", KINDS[usize::from(g.kind)].name, self.fish_permille(&g), g.cells, g.msy_kg_year())
    }

    /// Flocks of sea birds circling over grounds near the camera, five floats each: x, y, z of the flock's centre,
    /// how many birds (fewer over a fished-down ground) and a seed for its flight.
    pub fn sea_birds(&self) -> Vec<f32> {
        let gen = self.sim.world.generator();
        let layout = self.sim.fish.layout(gen);
        let eye = self.render_eye.floor();
        let (cx, cz) = (eye.x.div_euclid(CELL), eye.z.div_euclid(CELL));
        let mut out = Vec::new();
        for dz in -1..=1 {
            for dx in -1..=1 {
                let Some(g) = self.sim.fish.ground(gen, (cx + dx, cz + dz)) else { continue };
                let share = self.fish_permille(&g) as f32 / 1000.0;
                for &(x, z) in &g.hot {
                    if (x - eye.x).abs().max((z - eye.z).abs()) > BIRD_REACH {
                        continue;
                    }
                    let seed = (hash2(layout.seed() ^ 0x05EA_B1D5, x, z) >> 8) as f32;
                    let count = (BIRDS_EMPTY + (BIRDS_FULL - BIRDS_EMPTY) * share).round();
                    out.extend([x as f32 + 0.5, (SEA_LEVEL + 1) as f32, z as f32 + 0.5, count, seed]);
                }
            }
        }
        debug_assert!(out.len().is_multiple_of(FLOCK_FLOATS));
        out
    }

    /// Floats per flock in `sea_birds`.
    pub fn sea_bird_floats(&self) -> u32 {
        FLOCK_FLOATS as u32
    }
}

impl Game {
    /// Whether the map shows the grounds (the Fishing Grounds tech is done).
    pub(crate) fn fish_mapped(&self) -> bool {
        self.sim.factory.research.locked_by(Unlock::Feature(Feature::FishingGrounds)).is_none()
    }

    /// Whether the world knows how to fish: its fishing tip is done (`hints::FISH_SIDE`).
    pub(crate) fn fish_known(&self) -> bool {
        self.sim.taught & mask(SIDE_BIT as u8 + FISH_SIDE as u8) != 0
    }

    /// Called once a second by `watch_needs` until the world fishes: notes that the player came near circling birds.
    pub(crate) fn scan_birds(&mut self) {
        let eye = self.render_eye;
        let near = |f: &[f32]| (f[0] - eye.x as f32).hypot(f[2] - eye.z as f32) < BIRDS_NOTICED;
        self.need.birds = self.need.birds || self.sea_birds().chunks_exact(FLOCK_FLOATS).any(near);
    }

    /// `g`'s stock now, thousandths of unfished.
    fn fish_permille(&self, g: &Ground) -> u32 {
        let today = (self.sim.tick / DAY_TICKS) as u32;
        (self.sim.fish.stock_kg(g, today) * 1000 / g.k_kg.max(1)) as u32
    }
}
