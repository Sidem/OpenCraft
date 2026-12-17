//! Dropped item entities: physics, magnet pickup and GPU instance data.
//!
//! Items fall and slide only while their position is in a loaded chunk (elsewhere they wait), float up
//! through water and bob at its surface, drifting slowly each its own way, are
//! pulled towards the nearest [`Collector`] (a player) in reach once their pickup delay has passed and
//! that collector has room (and doesn't leave that item on the ground: `pickup.rs`; one picked up by hand, `grab`,
//! flies to that player from further), and despawn after [`DESPAWN_SECONDS`]. Drawn as small boxes through
//! `factory::push_box` (`push_item_box`, which a co-op client's view of the host's items uses too).
//! Every item gets an `id` when spawned, unique while the game runs (not saved), so a client can
//! follow it between the host's updates. Items lying still merge into stacks (`merge.rs`), so `count` can
//! be more than one.

use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::{push_box, push_shape};
use crate::inventory::Inventory;
use crate::item::{self, ItemId};
use crate::item_models;
#[cfg(test)]
use crate::math::IVec3;
use crate::math::Vec3;
use crate::physics::{move_axis_boxes, Aabb};
use crate::shape::CellBoxes;
use crate::up::gravity_at;

mod merge;

const HALF: f64 = 0.125;
const GRAVITY: f64 = 22.0;
const DESPAWN_SECONDS: f32 = 300.0;
const MAGNET_RADIUS: f64 = 2.4;
const PICKUP_RADIUS: f64 = 0.7;
/// A loose item picked up by hand (`ItemEntity::grab`) flies to its player from this far (a little past arm's reach).
const GRAB_RADIUS: f64 = 7.0;
/// Rising speed in water, and how quickly water brings an item to it (per second).
const FLOAT_SPEED: f64 = 1.0;
const WATER_DRAG: f64 = 3.0;
/// Speed of the slow drift of a floating item.
const DRIFT_SPEED: f64 = 0.15;

pub struct ItemEntity {
    pub id: u32,
    pub pos: Vec3,
    pub vel: Vec3,
    pub item: ItemId,
    pub count: u32,
    pub age: f32,
    pub pickup_delay: f32,
    on_ground: bool,
    /// The player (slot) who picked it up by hand (`pickup.rs`): it flies to them whatever their filter says and
    /// whoever else is near. Not saved.
    pub grab: Option<u8>,
}

#[derive(Default)]
pub struct Items {
    pub list: Vec<ItemEntity>,
    next_id: u32,
    /// Seconds since the last merge pass (`merge.rs`; not saved).
    merge_clock: f32,
}

/// Something items fly to: a player's body centre and a scratch copy of its inventory, which the
/// pickups fill so later items see the room that is left; its player slot, and the items it leaves on the ground
/// unless grabbed (`pickup.rs`).
pub struct Collector {
    pub center: Vec3,
    pub room: Inventory,
    pub player: u8,
    pub skip: Vec<ItemId>,
}

impl Collector {
    /// Whether loose item `e` flies to this collector from `dist` away, if it has room.
    fn pulls(&self, e: &ItemEntity, dist: f64) -> bool {
        match e.grab {
            Some(p) if p == self.player => dist < GRAB_RADIUS,
            Some(_) => false,
            None => dist < MAGNET_RADIUS && e.age >= e.pickup_delay && self.skip.binary_search(&e.item).is_err(),
        }
    }
}

impl Items {
    pub fn spawn(&mut self, pos: Vec3, vel: Vec3, item: ItemId, count: u32, pickup_delay: f32) {
        self.next_id = self.next_id.wrapping_add(1);
        let id = self.next_id;
        self.list.push(ItemEntity { id, pos, vel, item, count, age: 0.0, pickup_delay, on_ground: false, grab: None });
    }

    /// What a save keeps of each item (`on_ground` is recomputed every step).
    pub fn write_state(&self, w: &mut ByteWriter) {
        w.count(self.list.len());
        for e in &self.list {
            w.vec3(e.pos);
            w.vec3(e.vel);
            w.item(e.item);
            w.u32(e.count);
            w.f32(e.age);
            w.f32(e.pickup_delay);
        }
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Items> {
        let mut items = Items::default();
        for _ in 0..r.count()? {
            let (pos, vel, item, count, age, delay) = (r.vec3()?, r.vec3()?, r.item()?, r.u32()?, r.f32()?, r.f32()?);
            if item == ItemId::NONE || count == 0 {
                return None;
            }
            items.spawn(pos, vel, item, count, delay);
            items.list.last_mut()?.age = age;
        }
        Some(items)
    }

    /// Steps all items. `collected(collector, item, n)` is called for every successful pickup, with the
    /// collector's index; ties in distance go to the lower index.
    #[cfg(test)]
    pub fn update(
        &mut self,
        dt: f64,
        collectors: &mut [Collector],
        solid: &mut impl FnMut(i32, i32, i32) -> bool,
        water: &impl Fn(Vec3) -> bool,
        loaded: &impl Fn(Vec3) -> bool,
        collected: impl FnMut(usize, ItemId, u32),
    ) {
        let mut boxes = |x, y, z| if solid(x, y, z) { CellBoxes::full(IVec3::new(x, y, z)) } else { CellBoxes::EMPTY };
        self.update_boxes(dt, collectors, &mut boxes, water, loaded, collected);
    }

    /// Steps all items against exact sub-voxel collision boxes so dropped items rest cleanly on slabs and stairs.
    pub fn update_boxes(
        &mut self,
        dt: f64,
        collectors: &mut [Collector],
        boxes: &mut impl FnMut(i32, i32, i32) -> CellBoxes,
        water: &impl Fn(Vec3) -> bool,
        loaded: &impl Fn(Vec3) -> bool,
        mut collected: impl FnMut(usize, ItemId, u32),
    ) {
        let mut i = 0;
        while i < self.list.len() {
            let e = &mut self.list[i];
            e.age += dt as f32;
            if e.age > DESPAWN_SECONDS {
                self.list.swap_remove(i);
                continue;
            }

            let mut nearest: Option<(usize, f64)> = None;
            for (c, col) in collectors.iter().enumerate() {
                let dist = (col.center - e.pos).length();
                if col.pulls(e, dist) && nearest.is_none_or(|(_, d)| dist < d) && col.room.space_for(e.item) > 0 {
                    nearest = Some((c, dist));
                }
            }
            if let Some((c, dist)) = nearest {
                let col = &mut collectors[c];
                let to_player = col.center - e.pos;
                if dist < PICKUP_RADIUS {
                    let left = col.room.add(e.item, e.count);
                    let taken = e.count - left;
                    if taken > 0 {
                        collected(c, e.item, taken);
                    }
                    if left == 0 {
                        self.list.swap_remove(i);
                        continue;
                    }
                    e.count = left;
                }
                // Fly straight at the player, accelerating as it gets closer.
                let speed = 5.0 + (MAGNET_RADIUS - dist).max(0.0) * 8.0;
                e.vel = to_player * (speed / dist.max(1e-3));
                e.pos += e.vel * dt;
                e.on_ground = false;
            } else if loaded(e.pos) {
                if water(e.pos) {
                    // Buoyancy and a current of its own; above the surface gravity pulls it back.
                    let k = 1.0 - (-WATER_DRAG * dt).exp();
                    let angle = f64::from(e.id) * 2.4;
                    let drift = Vec3::new(angle.cos(), FLOAT_SPEED / DRIFT_SPEED, angle.sin()) * DRIFT_SPEED;
                    e.vel += (drift - e.vel) * k;
                } else {
                    e.vel.y = (e.vel.y + gravity_at(e.pos, GRAVITY).y * dt).max(-40.0);
                }
                let mut bb = Aabb::centered(e.pos, HALF);
                let want_y = e.vel.y * dt;
                let dy = move_axis_boxes(&mut bb, 1, want_y, boxes);
                e.on_ground = want_y < 0.0 && (dy - want_y).abs() > 1e-9;
                if (dy - want_y).abs() > 1e-9 {
                    e.vel.y = 0.0;
                }
                for axis in [0, 2] {
                    let want = e.vel.get(axis) * dt;
                    if (move_axis_boxes(&mut bb, axis, want, boxes) - want).abs() > 1e-9 {
                        e.vel.set(axis, 0.0);
                    }
                }
                if e.on_ground {
                    let f = 1.0 - (10.0 * dt).min(1.0);
                    e.vel.x *= f;
                    e.vel.z *= f;
                }
                e.pos = bb.center();
            }
            i += 1;
        }
        self.merge_resting(dt as f32, loaded);
    }

    /// Appends camera-relative box instances (see `factory::INSTANCE_FLOATS`) for the renderer.
    pub fn write_instances(&self, out: &mut Vec<f32>, eye: Vec3) {
        for e in &self.list {
            push_item_box(out, e.item, e.pos - eye, e.age);
        }
    }
}

/// Pushes a loose item's box assembly at camera-relative `at`, spinning and bobbing with its `age`.
pub fn push_item_box(out: &mut Vec<f32>, item: ItemId, at: Vec3, age: f32) {
    let Some(def) = item::def(item) else { return };
    let size = def.size.map(|s| s * (HALF * 2.0) as f32);
    // Resting on the same floor as a full cube, bobbing a little.
    let bob = (age as f64 * 2.6).sin() * 0.05 + 0.05 - HALF * (1.0 - def.size[1] as f64);
    let at = at + Vec3::new(0.0, bob, 0.0);
    let yaw = age * 1.7;
    if !push_item_model(out, item, at, yaw, HALF * 2.0) {
        push_box(out, at, yaw, size, 0.0, def.tex, false);
    }
}

/// Pushes the box assembly of `item` (`item_models`) with its box centred at camera-relative `at`, turned by
/// `yaw`, a full cube being `unit` blocks across. False when the item has no assembly: draw its plain box.
/// Belts, splitters and dropped items all draw items through this, so an item looks the same everywhere.
pub fn push_item_model(out: &mut Vec<f32>, item: ItemId, at: Vec3, yaw: f32, unit: f64) -> bool {
    let parts = item_models::parts(item);
    let (sin, cos) = yaw.sin_cos();
    for p in parts {
        let x = p.center[0] as f64 * unit;
        let z = p.center[2] as f64 * unit;
        let center =
            at + Vec3::new(x * cos as f64 - z * sin as f64, p.center[1] as f64 * unit, x * sin as f64 + z * cos as f64);
        push_shape(out, p.form, center, yaw + p.yaw, p.size.map(|s| s * unit as f32), p.tex, false);
    }
    !parts.is_empty()
}

#[cfg(test)]
mod tests;
