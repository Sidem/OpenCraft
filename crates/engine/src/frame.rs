//! One frame of the host (`Game::update`): turns frame time into whole ticks (`run_tick` in `lib.rs`), then does the
//! per-frame presentation work: the interpolated camera, targeting, box instances, previews and the map.
//!
//! Invariant: game state advances only in ticks, so the same inputs give the same results at any frame rate; nothing
//! here changes the core. To draw something new each frame: its `write_*` call at the end of `update`.

use wasm_bindgen::prelude::*;

use crate::math::Vec3;
use crate::view_cone::ViewCone;
use crate::{block, factory, Game, TICK};

/// Most ticks one frame may run. A 0.1 s frame (the host's cap) plus a leftover partial tick needs
/// 7; anything longer (e.g. a hidden tab) drops the excess instead of spiralling.
pub(crate) const MAX_TICKS_PER_FRAME: u32 = 8;
/// Float slack when comparing accumulated frame time with `TICK`, so 60 frames of 1/60 s run 60 ticks.
const TICK_SLACK: f64 = 1e-9;
/// The fastest the console may run the world (`set_time_speed`): a 20-minute day in 10 seconds.
pub const MAX_TIME_SPEED: u32 = 120;

/// The extra ticks of a faster world: the console's time speed (testing only) or the rest speed while every player lies
/// down (`rest/`). The world runs that many times as fast, the extra ticks silent (as `skip_time`); never saved, and the
/// core still advances in whole ticks, so it stays deterministic.
#[derive(Default)]
pub(crate) struct FastTime {
    /// 0 or 1 is normal speed.
    speed: u32,
    /// Extra time not yet run as ticks, in seconds.
    carry: f64,
}

#[wasm_bindgen]
impl Game {
    /// Runs the world `speed` times as fast (1 is normal, at most `MAX_TIME_SPEED`): for testing days and seasons.
    pub fn set_time_speed(&mut self, speed: u32) {
        self.fast = FastTime { speed: speed.clamp(1, MAX_TIME_SPEED), carry: 0.0 };
    }

    pub fn time_speed(&self) -> u32 {
        self.fast.speed.max(1)
    }

    /// Per frame: runs the whole ticks that `dt` seconds of frame time add up to, then prepares this
    /// frame's camera and box instances.
    pub fn update(&mut self, dt: f64) {
        self.sim.world.advance_clock(dt);
        self.stream_around_players();
        let (t0, tick0) = (crate::rest::hands::now_ms(), self.sim.tick);
        self.run_fast(dt);
        self.accumulator += dt.max(0.0);
        let mut ran = 0;
        while self.accumulator >= TICK - TICK_SLACK && ran < MAX_TICKS_PER_FRAME {
            self.run_tick();
            self.accumulator -= TICK;
            ran += 1;
        }
        if self.accumulator >= TICK {
            self.accumulator = 0.0;
        }
        self.catch_up();
        self.note_tick_cost(crate::rest::hands::now_ms() - t0, self.sim.tick - tick0, dt);

        let alpha = (self.accumulator / TICK).clamp(0.0, 1.0);
        let eye = self.prev_eye + (self.body().eye() - self.prev_eye) * alpha;
        let feet = eye - Vec3::new(0.0, self.body().eye_height(), 0.0);
        let eye = self.crouch_glide.apply(eye, self.body().crouched(), dt);
        let eye = self.step_glide.apply(eye, dt);
        let lying_eye = self.local_lying_eye(feet);
        let fp_eye = self.rest_glide.apply(eye, lying_eye, dt);
        let cam_eye = if self.third_person.distance > 0.0 {
            lying_eye.map_or(fp_eye, |p| p + Vec3::new(0.0, 0.45, 0.0))
        } else {
            fp_eye
        };
        let (look, solid) = (self.body().look_dir(), &self.sim.world);
        let solid =
            |p| solid.get_block(p).is_some_and(|b| block::SOLID[b as usize] && !block::is_leaves(b) && b != block::BED);
        let before = self.render_eye;
        if self.strategy.active() {
            self.advance_strategy(feet, dt);
            self.render_eye = self.strategy.eye();
        } else {
            self.render_eye = self.third_person.camera(cam_eye, feet, look, dt, solid);
        }
        self.settle_view(before, self.render_eye, dt);
        if self.strategy.active() {
            self.strategy_target();
        } else if self.third_person.active() {
            self.update_target_at(self.render_eye);
        } else {
            self.update_target();
        }
        // Keep targeting and the saved view separate from a temporary orbit.
        self.third_person.showing_portrait = false;
        if let Some(view) = &mut self.third_person.portrait {
            let world = &self.sim.world;
            let p_eye = lying_eye.map_or(fp_eye, |p| p + Vec3::new(0.0, 0.35, 0.0));
            if let Some((pos, yaw, pitch)) = view
                .camera(feet, p_eye, |p| world.get_block(p).is_none_or(|b| block::SOLID[b as usize] && b != block::BED))
            {
                self.third_person.feet = Some(feet);
                self.third_person.showing_portrait = true;
                self.render_eye = pos;
                self.strategy.render_yaw = yaw;
                self.strategy.render_pitch = pitch;
                self.target = None;
                self.target_item = None;
                self.target_car = None;
                self.target_lifter = None;
            }
        }
        self.track_selected_item();
        self.update_scope(dt, self.render_eye);
        let (eye, time) = (self.render_eye, (self.sim.tick as f64 + alpha) * TICK);
        self.render_time = time;
        self.wire_props.step(&self.sim.world, &self.sim.factory, eye);
        let (strategy, explored_changes, atlas) =
            (self.strategy.active(), self.minimap.atlas.changes as usize, &self.minimap.atlas);
        self.static_boxes.update(
            &self.sim.factory,
            &self.wire_props,
            &mut self.sim.world,
            eye,
            strategy,
            explored_changes,
            |cx, cz| atlas.tile(cx, cz).is_some(),
        );
        self.instances.clear();
        let wind_ms = self.reading_here().wind() as f32 * 0.01;
        self.smoke.begin_frame(dt, wind_ms);
        self.write_item_instances(dt, eye);
        self.write_fruit_instances(eye);
        self.write_avatars(dt, eye);
        self.write_move_marker(eye);
        self.write_drone_instances(eye, alpha);
        let factory_from = self.instances.len() / crate::factory::INSTANCE_FLOATS;
        let [fov_y, aspect] = self.view_shape;
        let cone = ViewCone::new(self.strategy.render_yaw, self.strategy.render_pitch, fov_y, aspect);
        self.sim.factory.write_dynamic_instances(
            &self.static_boxes.index,
            &mut self.instances,
            eye,
            time,
            self.sim.world.view_distance(),
            &cone,
        );
        self.sim.factory.record_smoke(
            &self.static_boxes.index,
            &mut self.smoke,
            eye,
            time,
            self.sim.world.view_distance(),
        );
        let factory_to = self.instances.len() / crate::factory::INSTANCE_FLOATS;
        self.write_signs(eye);
        self.write_beds(eye);
        self.write_leds(eye);
        self.write_streets(eye);
        self.write_placed_torches(eye);
        self.write_lifters(eye);
        self.write_port_pads(eye);
        self.write_fire(dt, eye, time);
        self.write_paint_spray(dt, eye, time);
        {
            let world = &mut self.sim.world;
            let mut reader = crate::world::LightReader::default();
            factory::light_boxes(&mut self.instances, eye, |c| reader.read(world, c));
            let strategy = self.strategy.active();
            let atlas = &self.minimap.atlas;
            let max_range = world.view_distance();
            self.smoke.finish(
                eye,
                max_range,
                &cone,
                |c| reader.read(world, c),
                |w| !strategy || atlas.tile((w.x.floor() as i32) >> 5, (w.z.floor() as i32) >> 5).is_some(),
            );
        }
        self.write_elevator(eye);
        self.write_line_preview(eye, time);
        self.write_power_preview(eye);
        self.write_hook_line(eye);
        self.write_blade(eye);
        self.write_rods(eye);
        self.write_flares(dt, eye);
        self.write_rail_preview(eye);
        self.write_dock_preview(eye);
        self.update_plans();
        self.write_port_view(eye, time);
        self.hide_unexplored_instances(eye);
        self.write_scope_beacons(eye);
        self.write_strategy_fog(eye);
        self.write_halos(eye);
        self.append_fire_halos();
        let xray_ranges = self.pack_boxes(factory_from..factory_to);
        self.write_xray(xray_ranges, eye, &cone);
        self.minimap.atlas.refresh_some(&self.sim.world);
    }
}

impl Game {
    /// How many times as fast the world runs here: the console's speed, or while every player rests the rest speed
    /// (`rest/`). A co-op client never runs ahead: it follows the host's frames (`catch_up`).
    pub(crate) fn world_speed(&self) -> u32 {
        let rest = if matches!(self.role, crate::net::Role::Client(_)) { 1 } else { self.sim.rest_speed() };
        self.fast.speed.max(rest).max(1)
    }

    /// The extra ticks the time speed adds for `dt` seconds of frame time (the host's cap of 0.1 s), run silently.
    fn run_fast(&mut self, dt: f64) {
        let speed = self.world_speed();
        if speed <= 1 {
            self.fast.carry = 0.0;
            return;
        }
        self.fast.carry += dt.clamp(0.0, 0.1) * f64::from(speed - 1);
        let n = ((self.fast.carry + TICK_SLACK) / TICK) as u32;
        self.fast.carry = (self.fast.carry - f64::from(n) * TICK).max(0.0);
        for _ in 0..n {
            if self.world_speed() <= 1 {
                self.fast.carry = 0.0;
                break;
            }
            self.skip_time(TICK);
        }
    }
}
