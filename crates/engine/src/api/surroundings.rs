//! The local player's surroundings for the host's ambient sound (`surroundings/mod.rs` has the layout).

use wasm_bindgen::prelude::*;

use crate::surroundings;
use crate::Game;

#[wasm_bindgen]
impl Game {
    /// Ten floats describing where the camera is (biome, sky, openness, height, depth, sea, fresh water, trees,
    /// machine din, nearest awake town stage); the host polls this a few times a second.
    pub fn surroundings(&self) -> Vec<f32> {
        surroundings::survey(&self.sim.world, &self.sim.factory, &self.sim.settlements, self.render_eye).to_vec()
    }

    /// Where rain and snow stop around the camera: the grid's corner (x, z), then the landing height of each column
    /// (`surroundings/roof.rs`); the host polls it while it is precipitating.
    pub fn rain_roof(&self) -> Vec<f32> {
        surroundings::roof::roof_grid(&self.sim.world, self.render_eye)
    }

    /// Nearby lit, open turf cells around the camera for GPU-instanced 3D grass blades (`surroundings/grass.rs`):
    /// origin `(ox, oy, oz)` as `i32` bits, then packed `u32` grass cells.
    pub fn grass_cells(&mut self) -> Vec<u32> {
        surroundings::grass::grass_cells(&mut self.sim.world, &self.sim.stock, self.render_eye)
    }

    /// Nearby planted farmland cells around the camera for GPU-instanced 3D crops (`surroundings/crops.rs`):
    /// origin `(ox, oy, oz)` as `i32` bits, then 2 `u32` words per planted cell (0 remeshes while growing).
    pub fn crop_cells(&mut self) -> Vec<u32> {
        surroundings::crops::crop_cells(&mut self.sim.world, &self.sim.farms, self.sim.tick, self.render_eye)
    }

    /// Nearby livestock around the camera as drawn this frame (`animal_view.rs`), `animal_floats()` each, for
    /// `web/src/render/animals.ts`. Call once per frame: it eases the animals toward the core by the frame's time.
    pub fn visible_animals(&mut self) -> Vec<f32> {
        self.animal_view.pack(&self.sim.stock, &mut self.sim.world, self.render_eye, self.render_time)
    }

    /// The people of nearby towns as drawn this frame (`townsfolk/`), `townsfolk_floats()` each, for
    /// `web/src/render/townsfolk.ts`. Call once per frame, like `visible_animals`.
    pub fn visible_townsfolk(&mut self) -> Vec<f32> {
        self.townsfolk.pack(&mut self.sim, self.render_eye, self.render_time)
    }

    /// Floats per person in `visible_townsfolk`.
    pub fn townsfolk_floats(&self) -> usize {
        crate::townsfolk::FOLK_FLOATS
    }

    /// Floats per animal in `visible_animals`.
    pub fn animal_floats(&self) -> usize {
        crate::animal_view::ANIMAL_FLOATS
    }
}
