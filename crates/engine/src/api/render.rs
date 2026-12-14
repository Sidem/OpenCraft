//! Data the host needs to draw and play a frame: streaming work, chunk mesh events, the camera, the time of day (the calendar: api/calendar.rs),
//! box instances, name-tag anchors, sound events and the texture atlas. Bulk data is exposed as `*_ptr` + length
//! so the host reads it zero-copy from wasm memory.

use wasm_bindgen::prelude::*;

use crate::avatars::LABEL_FLOATS;
use crate::block;
use crate::box_pack::PACKED_WORDS;
use crate::daytime;
use crate::held_light;
use crate::math::IVec3;
use crate::textures;
use crate::world::Event;
use crate::Game;

#[wasm_bindgen]
impl Game {
    /// Prepares this frame's work queues. Call once per frame before [`Game::work_step`].
    pub fn begin_work(&mut self) {
        self.sim.world.begin_work();
    }

    /// Generates or meshes one chunk (nearest first). Returns false when there is nothing to do.
    /// The host calls this in a loop until its per-frame time budget is spent.
    pub fn work_step(&mut self) -> bool {
        self.sim.world.work_step()
    }

    pub fn ready(&self) -> bool {
        self.sim.world.area_ready(1)
    }

    /// Pops the next renderer event: 0 = none, 1 = chunk mesh (see `mesh_*`), 2 = chunk unloaded.
    /// The position of either event is available through `event_x/y/z`.
    pub fn next_event(&mut self) -> u32 {
        self.cur_mesh = None;
        match self.sim.world.events.pop_front() {
            None => 0,
            Some(Event::Mesh(m)) => {
                self.cur_event_pos = m.pos;
                if self.sim.world.player_sees_column(m.pos.x, m.pos.z)
                    || self.minimap.atlas.tile(m.pos.x, m.pos.z).is_some()
                {
                    self.minimap.touch(m.pos);
                }
                self.cur_mesh = Some(m);
                1
            }
            Some(Event::Unload(p)) => {
                self.cur_event_pos = p;
                2
            }
        }
    }

    pub fn event_x(&self) -> i32 {
        self.cur_event_pos.x
    }
    pub fn event_y(&self) -> i32 {
        self.cur_event_pos.y
    }
    pub fn event_z(&self) -> i32 {
        self.cur_event_pos.z
    }

    /// Byte offset of the current mesh's packed vertices in wasm memory.
    pub fn mesh_ptr(&self) -> usize {
        self.cur_mesh.as_ref().map_or(0, |m| m.verts.as_ptr() as usize)
    }

    /// Number of u32 vertices in the current mesh.
    pub fn mesh_len(&self) -> usize {
        self.cur_mesh.as_ref().map_or(0, |m| m.verts.len())
    }

    pub fn mesh_opaque_quads(&self) -> u32 {
        self.cur_mesh.as_ref().map_or(0, |m| m.opaque_quads)
    }
    pub fn mesh_cutout_quads(&self) -> u32 {
        self.cur_mesh.as_ref().map_or(0, |m| m.cutout_quads)
    }
    /// Liquid quads, stored after the cutout ones; the host draws them blended, last.
    pub fn mesh_liquid_quads(&self) -> u32 {
        self.cur_mesh.as_ref().map_or(0, |m| m.liquid_quads)
    }

    /// Translucent cube quads (stained glass), stored after the liquid ones; drawn blended after solid boxes and water.
    pub fn mesh_translucent_quads(&self) -> u32 {
        self.cur_mesh.as_ref().map_or(0, |m| m.translucent_quads)
    }

    /// Byte offset of the current mesh's shaped list (round trunks and canopies, engine `mesher/shaped.rs`).
    pub fn mesh_shaped_ptr(&self) -> usize {
        self.cur_mesh.as_ref().map_or(0, |m| m.shaped.as_ptr() as usize)
    }

    /// Number of u32 in the current mesh's shaped list (three a vertex).
    pub fn mesh_shaped_len(&self) -> usize {
        self.cur_mesh.as_ref().map_or(0, |m| m.shaped.len())
    }

    pub fn mesh_shaped_opaque(&self) -> u32 {
        self.cur_mesh.as_ref().map_or(0, |m| m.shaped_opaque)
    }

    /// Shaped cutout quads (the leafy shell of a canopy and cutout slabs/stairs), stored after the opaque ones.
    pub fn mesh_shaped_cutout(&self) -> u32 {
        self.cur_mesh.as_ref().map_or(0, |m| m.shaped_cutout)
    }

    /// Shaped translucent quads (stained glass slabs, stairs and skylight slopes), stored after the cutout ones.
    pub fn mesh_shaped_translucent(&self) -> u32 {
        self.cur_mesh.as_ref().map_or(0, |m| m.shaped_translucent)
    }
    /// Byte offset and `u32` length of the current mesh's far-LOD leaf cards (`mesher/foliage.rs`, GFX-LEAF).
    pub fn mesh_shaped_far_ptr(&self) -> usize {
        self.cur_mesh.as_ref().map_or(0, |m| m.shaped_far.as_ptr() as usize)
    }
    pub fn mesh_shaped_far_len(&self) -> usize {
        self.cur_mesh.as_ref().map_or(0, |m| m.shaped_far.len())
    }

    /// Camera position for this frame, interpolated between the last two ticks.
    pub fn eye_x(&self) -> f64 {
        self.render_eye.x
    }
    pub fn eye_y(&self) -> f64 {
        self.render_eye.y
    }
    pub fn eye_z(&self) -> f64 {
        self.render_eye.z
    }

    /// Whether first person shows your hand and what it holds (on by default).
    pub fn set_show_hand(&mut self, on: bool) {
        self.show_hand = on;
    }

    /// Third-person view: how many blocks behind the head the camera sits, 0 for first person
    /// (camera.rs). The camera position above is then behind the eye and the player's avatar is drawn.
    pub fn set_third_person(&mut self, distance: f64) {
        self.third_person.distance = distance.clamp(0.0, crate::camera::MAX_DISTANCE);
        if distance > 0.0 {
            self.strategy.shoulder_distance = self.third_person.distance;
        }
        if !self.strategy.active() {
            self.switch_view(u32::from(distance > 0.0));
        }
    }

    /// Blocks quarries near the camera are digging, 4 numbers each: x, y, z and progress in thousandths
    /// (the host draws the mining crack on them).
    pub fn quarry_cracks(&self) -> Vec<i32> {
        self.sim.factory.quarry_cracks(self.render_eye, 48.0)
    }

    /// The water texture layer, which every liquid vertex shares (`mesher/water.rs`).
    pub fn water_layer(&self) -> u32 {
        block::tex::WATER.into()
    }

    /// Whether the camera is below a water surface (drawn at the block's own water height, `mesher::water_height`),
    /// so the host draws the underwater fog.
    pub fn eye_in_water(&self) -> bool {
        let e = self.render_eye;
        let p = IVec3::new(e.x.floor() as i32, e.y.floor() as i32, e.z.floor() as i32);
        let at = |p| self.sim.world.water_block(p);
        at(p).is_some_and(|b| {
            e.y - f64::from(p.y) < f64::from(crate::mesher::water_height(b)) / 16.0
                || at(p + IVec3::new(0, 1, 0)).is_some()
        })
    }

    pub fn yaw(&self) -> f64 {
        self.body().yaw
    }

    pub fn pitch(&self) -> f64 {
        self.body().pitch
    }

    /// The clock's time of day (daytime.rs): 0 midnight, 0.5 noon; sunrise and sunset move with the season.
    pub fn time_of_day(&self) -> f64 {
        daytime::time_of_day(self.sim.tick)
    }

    /// The sun's place in its day, for the sky: 0 midnight, 0.25 sunrise, 0.5 noon, 0.75 sunset in every season.
    pub fn sun_time(&self) -> f64 {
        daytime::sun_time(self.sim.tick)
    }

    /// Seconds in one day (the console turns "time noon" into a number of seconds to skip).
    pub fn day_seconds(&self) -> f64 {
        (daytime::DAY_TICKS / crate::TICK_RATE as u64) as f64
    }

    /// Byte offset of this frame's boxes (dropped items, belt items, machine parts), packed for upload: `instance_count()`
    /// records of `instance_floats()` 4-byte words (`box_pack`), round bodies left out (`round_ptr`).
    pub fn instance_ptr(&self) -> usize {
        self.packed.boxes.as_ptr() as usize
    }

    pub fn instance_count(&self) -> usize {
        self.packed.boxes.len() / PACKED_WORDS
    }

    /// Record size for the renderer in 4-byte words; kept here so hosts never mirror the instance format.
    pub fn instance_floats(&self) -> usize {
        PACKED_WORDS
    }

    /// Byte offset of this frame's round bodies, packed like `instance_ptr`'s: `round_count()` records, drawn with a
    /// cylinder mesh.
    pub fn round_ptr(&self) -> usize {
        self.packed.round.as_ptr() as usize
    }

    pub fn round_count(&self) -> usize {
        self.packed.round.len() / PACKED_WORDS
    }

    /// Skinned 22-bone player avatar & POV-hand records for `web/src/render/avatars.ts` (`avatar_floats()` each).
    pub fn avatar_ptr(&self) -> usize {
        self.avatars.skins.as_ptr() as usize
    }

    pub fn avatar_count(&self) -> usize {
        self.avatars.skins.len() / crate::avatars::skeleton::AVATAR_FLOATS
    }

    pub fn avatar_floats(&self) -> usize {
        crate::avatars::skeleton::AVATAR_FLOATS
    }

    /// Byte offset of this frame's see-through boxes (a held machine's ghost, belt stubs at ports: `port_view.rs`),
    /// `ghost_count()` records like `instance_ptr`'s; the host draws them blended over the rest.
    pub fn ghost_ptr(&self) -> usize {
        self.packed.ghost.as_ptr() as usize
    }

    pub fn ghost_count(&self) -> usize {
        self.packed.ghost.len() / PACKED_WORDS
    }

    /// The round bodies among the see-through boxes.
    pub fn ghost_round_ptr(&self) -> usize {
        self.packed.ghost_round.as_ptr() as usize
    }

    pub fn ghost_round_count(&self) -> usize {
        self.packed.ghost_round.len() / PACKED_WORDS
    }

    /// Byte offset of this frame's port marks (arrows and riding items at a machine's ports: `port_view.rs`),
    /// `marks_count()` records; the host draws them solid after the ghost, so they show through it.
    pub fn marks_ptr(&self) -> usize {
        self.packed.marks.as_ptr() as usize
    }

    pub fn marks_count(&self) -> usize {
        self.packed.marks.len() / PACKED_WORDS
    }

    /// The round bodies among the port marks.
    pub fn marks_round_ptr(&self) -> usize {
        self.packed.marks_round.as_ptr() as usize
    }

    pub fn marks_round_count(&self) -> usize {
        self.packed.marks_round.len() / PACKED_WORDS
    }

    /// The see-through boxes drawn red: something is in their way. Their round bodies follow.
    pub fn red_ptr(&self) -> usize {
        self.packed.red.as_ptr() as usize
    }

    pub fn red_count(&self) -> usize {
        self.packed.red.len() / PACKED_WORDS
    }

    pub fn red_round_ptr(&self) -> usize {
        self.packed.red_round.as_ptr() as usize
    }

    pub fn red_round_count(&self) -> usize {
        self.packed.red_round.len() / PACKED_WORDS
    }

    /// Byte offset of this frame's name-tag anchors, one per other player in range: `label_count()`
    /// records of (player id, camera-relative x, y, z) as f32.
    pub fn label_ptr(&self) -> usize {
        self.avatars.labels.as_ptr() as usize
    }

    pub fn label_count(&self) -> usize {
        self.avatars.labels.len() / LABEL_FLOATS
    }

    /// Byte offset of this frame's held lights (a torch in a hand, `held_light.rs`): `held_light_count()` records of
    /// (camera-relative x, y, z, reach in blocks) as f32, at most one a player.
    pub fn held_light_ptr(&self) -> usize {
        self.avatars.lights.as_ptr() as usize
    }

    pub fn held_light_count(&self) -> usize {
        self.avatars.lights.len() / held_light::LIGHT_FLOATS
    }

    /// Byte offset of this frame's halos round light-giving blocks (`halos.rs`): `halo_count()` records of
    /// `halo_floats()` f32 (camera-relative x, y, z, radius, r, g, b, strength).
    pub fn halo_ptr(&self) -> usize {
        self.halos.as_ptr() as usize
    }

    pub fn halo_count(&self) -> usize {
        self.halos.len() / crate::halos::HALO_FLOATS
    }

    pub fn halo_floats(&self) -> usize {
        crate::halos::HALO_FLOATS
    }

    /// Byte offset of this frame's fire emitters (`fire_view.rs`): `fire_count()` records of `fire_floats()` f32.
    pub fn fire_ptr(&self) -> usize {
        self.fire_view.emitters.as_ptr() as usize
    }

    pub fn fire_count(&self) -> usize {
        self.fire_view.emitters.len() / crate::fire_view::FIRE_FLOATS
    }

    pub fn fire_floats(&self) -> usize {
        crate::fire_view::FIRE_FLOATS
    }

    /// Byte offset of this frame's packed smoke emitters (`factory/smoke.rs`): `smoke_count()` records of
    /// `smoke_floats()` 32-bit words (7 f32 + 1 u32 stream history bitmask).
    pub fn smoke_ptr(&self) -> usize {
        self.smoke.out.as_ptr() as usize
    }

    pub fn smoke_count(&self) -> usize {
        self.smoke.out.len() / crate::factory::smoke::SMOKE_FLOATS
    }

    pub fn smoke_floats(&self) -> usize {
        crate::factory::smoke::SMOKE_FLOATS
    }

    /// Wrapped plume phase synchronized with the engine's 32-bit smoke stream masks.
    pub fn smoke_phase(&self) -> f32 {
        self.smoke.gpu_phase()
    }

    /// Mirrors the host's wind-motion comfort toggle so the engine's plume clock matches the renderer's wind ease.
    pub fn set_wind_motion(&mut self, on: bool) {
        self.smoke.wind_motion = on;
    }

    /// Interpolated render time (seconds) for shader animations (fire flames, embers).
    pub fn render_time(&self) -> f32 {
        self.render_time as f32
    }

    /// Byte offset of this frame's sound events: `sound_count()` records of
    /// (kind, material, camera-relative x, y, z, volume) as f32.
    pub fn sound_ptr(&self) -> usize {
        self.sounds.as_ptr() as usize
    }

    pub fn sound_count(&self) -> usize {
        self.sounds.count()
    }

    /// Call after the host has played this frame's sounds.
    pub fn clear_sounds(&mut self) {
        self.sounds.clear();
    }

    /// Whether the local player is actively burning the flamethrower this frame (drives continuous torch audio).
    pub fn torch_burning(&self) -> bool {
        self.flamethrower_burning()
    }

    pub fn texture_ptr(&self) -> usize {
        self.textures.as_ptr() as usize
    }

    pub fn texture_byte_len(&self) -> usize {
        self.textures.len()
    }

    pub fn texture_size(&self) -> u32 {
        textures::TEX_SIZE as u32
    }

    pub fn texture_layers(&self) -> u32 {
        block::tex::COUNT as u32
    }

    /// One bit per texture layer the terrain shader may turn and mirror per block (`block::turn`), 16 words.
    pub fn texture_turns(&self) -> Vec<u32> {
        block::turn::MASK.to_vec()
    }

    /// The 17-entry RGB surface paint palette (`0` = unpainted, `1..=16` = Red..Navy), 51 floats.
    pub fn colour_palette(&self) -> Vec<f32> {
        crate::colour::palette_flat()
    }
}
