//! Player input from the host: movement, look, mining and using, hotbar selection, fly toggle,
//! turning a belt (R) and dropping a belt line being dragged.
//! Movement, look and the mining/using buttons drive the body and hands directly; hotbar changes and
//! drops are actions, applied at the next tick.

use wasm_bindgen::prelude::*;

use crate::action::Action;
use crate::block;
use crate::math::Vec3;
use crate::player::PlayerInput;
use crate::sound;
use crate::Game;

#[wasm_bindgen]
impl Game {
    /// Whether belts carry you along (on by default; off lets you stand on a line to build). Local only.
    pub fn set_ride_belts(&mut self, on: bool) {
        self.ride_belts = on;
    }

    pub fn set_move(&mut self, forward: f64, strafe: f64, jump: bool, sprint: bool, crouch: bool) {
        self.body_mut().input = PlayerInput { forward, strafe, jump, sprint, crouch };
    }

    /// Mouse look, in radians.
    pub fn look(&mut self, d_yaw: f64, d_pitch: f64) {
        let body = self.body_mut();
        body.yaw = (body.yaw + d_yaw).rem_euclid(std::f64::consts::TAU);
        body.pitch = (body.pitch - d_pitch).clamp(-1.55, 1.55);
    }

    /// B: ghost mode on or off (`ghost_mode.rs`). Returns why it stays off while research locks it, else "".
    pub fn toggle_ghost_mode(&mut self) -> String {
        if !self.ghost_mode {
            let lock = self.ghost_lock_note();
            if !lock.is_empty() {
                return lock;
            }
        }
        self.ghost_mode = !self.ghost_mode;
        if !self.ghost_mode {
            self.forget_blueprint_box();
        }
        // A line half dragged would stay drawn while ghost mode skips the line tool (without Auto-Routing).
        self.cancel_belt_line();
        self.using = false;
        self.till_hold.clear();
        self.mine_block = None;
        self.mine_progress = 0.0;
        String::new()
    }

    pub fn ghost_mode(&self) -> bool {
        self.ghost_mode
    }

    /// X: builds the ghost under the crosshair, taking its item from anywhere in the pack (`ghost_build.rs`). Returns
    /// a line to show when it could not be tried (nothing aimed, item missing), else "".
    pub fn build_ghost(&mut self) -> String {
        self.build_aimed_ghost()
    }

    /// Why ghost mode and blueprints are not open yet ("" once researched).
    pub fn ghost_mode_lock(&self) -> String {
        self.ghost_lock_note()
    }

    /// Turns the targeted belt, router, sensor, outlet, quarry or built building a quarter turn clockwise at the next
    /// tick (refusing if turning would overlap another block, machine or player body), or the box of a quarry or
    /// footprint of a multi-block machine in hand at once; when nothing in hand or under the crosshair turns, an
    /// advanced scanner steps its ore filter instead. False when nothing turns or when turning is blocked.
    pub fn rotate_target(&mut self) -> bool {
        if self.wire_toggle() || self.eyedrop_paint_colour() {
            return true;
        }
        if self.ghost_mode || self.holds_boxed() || self.holds_outlet() || self.held_footprint().is_some() {
            if !(self.ghost_mode && self.turn_held_blueprint()) {
                self.turn_placement();
            }
            self.play(sound::PLACE, block::sound::METAL, self.body().eye(), 0.4);
            return true;
        }
        let Some(hit) = self.target else {
            return self.turn_held_shape() || self.cycle_scan_filter();
        };
        if crate::shape::is_rotatable(self.sim.world.get_shape(hit.block)) {
            self.act(Action::Rotate { pos: hit.block });
            self.play(sound::PLACE, block::sound::STONE, hit.block.as_vec3() + Vec3::new(0.5, 0.5, 0.5), 0.5);
            return true;
        }
        if !self.sim.factory.can_rotate_machine(hit.block) {
            return self.turn_held_shape() || self.cycle_scan_filter();
        }
        if self.rotate_block_reason(hit.block).is_some() {
            self.play(sound::DENIED, 0, hit.block.as_vec3() + Vec3::new(0.5, 0.5, 0.5), 0.8);
            return false;
        }
        self.act(Action::Rotate { pos: hit.block });
        self.play(sound::PLACE, block::sound::METAL, hit.block.as_vec3() + Vec3::new(0.5, 0.5, 0.5), 0.6);
        true
    }

    /// Why turning the aimed building with R is blocked, or "" when it is clear (or not a rotatable building).
    pub fn rotate_refusal(&self) -> String {
        if self.ghost_mode || self.holds_boxed() || self.holds_outlet() || self.held_footprint().is_some() {
            return String::new();
        }
        self.target.and_then(|h| self.rotate_block_reason(h.block)).unwrap_or("").to_string()
    }

    fn rotate_block_reason(&self, pos: crate::math::IVec3) -> Option<&'static str> {
        let plan = self.sim.factory.rotate_plan(pos)?;
        for &c in &plan.added_cells {
            if !self.sim.world.get_block(c).is_some_and(|b| crate::factory::cell_free_for(plan.block, b))
                || self.sim.factory.has_machine_at(c)
            {
                return Some("Cannot turn: something is in the way");
            }
        }
        for &c in &plan.added_cells {
            if self.body_blocks(plan.block, c) {
                return Some("Cannot turn: you are standing in the way");
            }
        }
        None
    }

    /// Shift+R: bends the targeted flat belt or held belt (`belt_bend.rs`), cycles paint colour when holding a
    /// Paint Sprayer (`colour_hands.rs`), else cycles the shape mode when holding a shapeable building block.
    pub fn bend_target(&mut self) -> bool {
        self.bend_target_belt() || self.cycle_paint_colour(1) || self.cycle_shape_mode(1)
    }

    /// Active Paint Sprayer status line (empty when not holding a Paint Sprayer).
    pub fn held_paint_info(&self) -> String {
        self.held_paint_status()
    }

    /// Active Paint Sprayer swatch CSS hex string (empty when not holding a Paint Sprayer or in Strip mode).
    pub fn held_paint_hex(&self) -> String {
        self.held_paint_hex_str().to_string()
    }

    /// Current shape placement mode (`0..shape::MODE_COUNT`) and whether the selected item is shapeable.
    pub fn held_shape_mode(&self) -> u8 {
        self.held_shape_mode
    }

    pub fn held_shapeable_block(&self) -> bool {
        self.held_shapeable().is_some()
    }

    pub fn held_shape_name(&self) -> String {
        if self.held_shapeable().is_some() {
            crate::shape::mode_name(self.held_shape_mode).to_string()
        } else {
            String::new()
        }
    }

    /// The bend the next belt laid by hand gets: 0 straight, 1 taking items in from its left, 2 from its right.
    pub fn held_bend(&self) -> u8 {
        self.next_bend()
    }

    /// Drops a belt line being dragged out (the host calls this when it frees the pointer).
    pub fn cancel_line(&mut self) {
        self.cancel_belt_line();
    }

    pub fn set_look(&mut self, yaw: f64, pitch: f64) {
        let body = self.body_mut();
        body.yaw = yaw.rem_euclid(std::f64::consts::TAU);
        body.pitch = pitch.clamp(-1.55, 1.55);
    }

    /// The mining button, told each frame. Pressing it also selects the belt item under the crosshair (`item_select.rs`).
    pub fn set_mining(&mut self, on: bool) {
        if on && !self.mining {
            self.release_mine_hold();
            if !self.scope_active() {
                self.click_item();
            }
        }
        self.mining = on;
    }

    /// Hold to place blocks: places immediately, then repeats while held.
    pub fn set_using(&mut self, on: bool) {
        self.use_spent &= on;
        let on = on && !self.use_spent;
        if on && !self.using {
            self.use_cooldown = 0.0;
            self.refuse_cooldown = 0.0;
        }
        self.using = on;
    }

    /// `G`, told each frame: works the item in the left hand (`left_hand.rs`).
    pub fn set_left_using(&mut self, on: bool) {
        self.left.using = on;
    }

    pub fn select_slot(&mut self, slot: u32) {
        self.act(Action::SelectSlot { slot: slot.min(u8::MAX as u32) as u8 });
    }

    /// Unselects the active hotbar slot so the player holds nothing (`Inventory::NO_SLOT`).
    pub fn unselect_slot(&mut self) {
        self.act(Action::SelectSlot { slot: crate::inventory::NO_SLOT as u8 });
    }

    /// The wheel, one notch: zooms the telescope while one is up (`telescope.rs`), resizes a box while Z holds one
    /// (`blueprint/sizing.rs`), else changes the slot.
    pub fn scroll_slot(&mut self, delta: i32) {
        if !self.scope_wheel(delta) && !self.resize_box(delta) {
            self.act(Action::ScrollSlot { delta: delta.signum() as i8 });
        }
    }

    /// Free flight on or off; only in a creative world (`Sim::may_fly`).
    pub fn toggle_fly(&mut self) {
        if !self.sim.may_fly() {
            return;
        }
        let body = self.body_mut();
        body.flying = !body.flying;
        body.vel.y = 0.0;
    }

    /// Middle-click / V: selects the block, machine or ghost under the crosshair into the player's hand (`pipette.rs`).
    /// Returns a short notice when the item is missing from the pack, else "".
    pub fn pipette(&mut self) -> String {
        self.pipette_aimed()
    }

    /// Throws one item from the selected slot.
    pub fn drop_selected(&mut self) {
        self.act(Action::DropSelected { count: 1 });
    }
}
