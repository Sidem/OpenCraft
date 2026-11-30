//! Local player's hands, outlines, HUD readouts and 3D presentation for Pallet Jacks and Electric Forklifts
//! (`lifters/`). Never mutates core state directly: queues `Action::PlaceLifter`, `TakeLifter`, `BoardLifter`,
//! `ParkLifter`, `LiftBox` and `DropBox`.

use std::f64::consts::FRAC_PI_2;

use crate::action::Action;
use crate::block;
use crate::factory;
use crate::lifters::{
    self, can_drop_box_loaded, in_lift_range, is_flat_floor_loaded, is_paved, model, spec, tier_of_item, Lifter,
};
use crate::math::{IVec3, Vec3};
use crate::sound;
use crate::Game;

const GHOST_GREEN: i32 = 0x4ade80;
const BLOCKED_RED: i32 = 0xff4a3d;
const LIFT_AMBER: i32 = 0xf59e0b;

/// Edge-triggered button latches for the local player's lifter interactions.
#[derive(Default)]
pub(crate) struct LifterHands {
    use_down: bool,
    mine_down: bool,
    park_down: bool,
}

impl Game {
    /// True while the local player is operating a Pallet Jack or Electric Forklift.
    pub(crate) fn operating_lifter(&self) -> bool {
        self.sim.lifters.operated_by(self.local).is_some()
    }

    /// Tier of the lifter item currently held in the right hand, if any.
    fn held_lifter_tier(&self) -> Option<u8> {
        let s = self.inventory().selected_stack();
        (!s.is_empty()).then_some(s.item).and_then(tier_of_item)
    }

    /// Local player's floor cell for lifter reach/range checks.
    fn lifter_feet_cell(&self) -> IVec3 {
        (self.body().pos + Vec3::new(0.0, 0.05, 0.0)).floor()
    }

    /// Placement cell and validity `(pos, ok)` when holding a lifter item and aiming at a block.
    fn lifter_place_aim(&self) -> Option<(u8, IVec3, bool)> {
        let tier = self.held_lifter_tier()?;
        let hit = self.target?;
        if hit.normal == IVec3::ZERO {
            return None;
        }
        let pos = hit.block + hit.normal;
        let ok = self.sim.lifters.parked_at(pos).is_none()
            && self.sim.factory.block_at(pos).is_none()
            && is_flat_floor_loaded(&self.sim.world, &self.sim.factory, pos);
        Some((tier, pos, ok))
    }

    /// Aimed drop cell and reason when operating a loaded lifter.
    fn lifter_drop_aim(&self, l: &Lifter) -> Option<(IVec3, Result<(), &'static str>)> {
        let hit = self.target?;
        if hit.normal == IVec3::ZERO {
            return None;
        }
        let target = hit.block + hit.normal;
        let from = self.lifter_feet_cell();
        let dy = target.y - from.y;
        let s = l.spec();
        let res = if l.lift_timer > 0 {
            Err("Lifting box...")
        } else if dy < 0 || dy > s.max_lift_dy {
            if s.max_lift_dy == 0 {
                Err("Floor level only on Pallet Jack")
            } else {
                Err("Too high for mast (max +3 blocks)")
            }
        } else if !in_lift_range(l.tier, from, target) {
            Err("Roll closer to set box down")
        } else if self.body_blocks(block::STORAGE, target) {
            Err("Back up slightly to clear space")
        } else if !can_drop_box_loaded(&self.sim.world, &self.sim.factory, &self.sim.lifters, target) {
            Err("Needs flat floor or storage box underneath")
        } else {
            Ok(())
        };
        Some((target, res))
    }

    /// Aimed storage box and reason when operating an empty lifter.
    fn lifter_pick_aim(&self, l: &Lifter) -> Option<(IVec3, Result<(), &'static str>)> {
        let hit = self.target.filter(|h| h.id == block::STORAGE)?;
        let from = self.lifter_feet_cell();
        let dy = hit.block.y - from.y;
        let s = l.spec();
        let res = if dy < 0 || dy > s.max_lift_dy {
            if s.max_lift_dy == 0 {
                Err("Floor level only on Pallet Jack")
            } else {
                Err("Too high for mast (max +3 blocks)")
            }
        } else if !in_lift_range(l.tier, from, hit.block) {
            Err("Roll closer to fork this box")
        } else {
            Ok(())
        };
        Some((hit.block, res))
    }

    /// Runs lifter interactions for one tick. Returns true when lifter mode or a held/aimed lifter handled input.
    pub(crate) fn update_lifter_hands(&mut self) -> bool {
        let use_edge = self.using && !self.lifter_hands.use_down;
        let mine_edge = self.mining && !self.lifter_hands.mine_down;
        let park_edge = self.body().input.jump && !self.lifter_hands.park_down;
        self.lifter_hands.use_down = self.using;
        self.lifter_hands.mine_down = self.mining;
        self.lifter_hands.park_down = self.body().input.jump;

        // 1. Currently operating a lifter.
        if let Some(l) = self.sim.lifters.operated_by(self.local) {
            let (tier, has_cargo, lift_timer) = (l.tier, l.cargo.is_some(), l.lift_timer);
            if park_edge {
                let pos = self.lifter_feet_cell();
                let facing = factory::dir_from_yaw(self.body().yaw);
                self.act(Action::ParkLifter { pos, facing });
                return true;
            }
            if use_edge {
                let from = self.lifter_feet_cell();
                if has_cargo {
                    if let Some((target, Ok(()))) =
                        self.sim.lifters.operated_by(self.local).and_then(|l| self.lifter_drop_aim(l))
                    {
                        self.act(Action::DropBox { target, from });
                    } else if lift_timer == 0 {
                        self.refuse_placing();
                    }
                } else if let Some((box_pos, Ok(()))) =
                    self.sim.lifters.operated_by(self.local).and_then(|l| self.lifter_pick_aim(l))
                {
                    self.act(Action::LiftBox { box_pos, from });
                } else if self.target.is_some_and(|h| h.id == block::STORAGE) {
                    self.refuse_placing();
                } else {
                    let _ = tier;
                }
            }
            return true;
        }

        // 2. Aiming at a parked lifter: RMB boards it, LMB picks it up if empty.
        if let Some(id) = self.target_lifter {
            if use_edge && !self.body().input.crouch {
                if let Some(l) = self.sim.lifters.by_id(id) {
                    let dest = Vec3::new(l.pos.x as f64 + 0.5, l.pos.y as f64, l.pos.z as f64 + 0.5);
                    self.act(Action::BoardLifter { id });
                    let body = self.body_mut();
                    body.pos = dest;
                    body.vel = Vec3::ZERO;
                    self.prev_eye = body.eye();
                }
                return true;
            }
            if mine_edge {
                let loaded = self.sim.lifters.by_id(id).is_some_and(|l| l.cargo.is_some());
                if loaded {
                    self.refuse_placing();
                } else {
                    self.act(Action::TakeLifter { id });
                }
                return true;
            }
        }

        // 3. Holding a Pallet Jack or Electric Forklift item: RMB places on flat floor.
        if self.held_lifter_tier().is_some() {
            if use_edge {
                if let Some((_, pos, true)) = self.lifter_place_aim() {
                    let slot = self.inventory().selected as u8;
                    let facing = factory::dir_from_yaw(self.body().yaw);
                    self.act(Action::PlaceLifter { pos, slot, facing });
                    self.play(sound::PLACE, block::sound::METAL, pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5), 0.7);
                } else {
                    self.refuse_placing();
                }
            }
            return true;
        }
        false
    }

    /// Cell outlines for lifter placement, box forking and box setting down (7 ints per box).
    pub(crate) fn lifter_boxes(&self) -> Vec<i32> {
        let cell = |p: IVec3, col| vec![p.x, p.y, p.z, p.x, p.y, p.z, col];
        if let Some(l) = self.sim.lifters.operated_by(self.local) {
            if l.cargo.is_some() {
                if let Some((target, res)) = self.lifter_drop_aim(l) {
                    return cell(target, if res.is_ok() { GHOST_GREEN } else { BLOCKED_RED });
                }
            } else if let Some((box_pos, res)) = self.lifter_pick_aim(l) {
                return cell(box_pos, if res.is_ok() { LIFT_AMBER } else { BLOCKED_RED });
            }
            return Vec::new();
        }
        if let Some((_, pos, ok)) = self.lifter_place_aim() {
            return cell(pos, if ok { GHOST_GREEN } else { BLOCKED_RED });
        }
        Vec::new()
    }

    /// Writes a translucent ghost model for either placing a lifter or setting down a carried box (`port_view.rs`).
    /// Returns `Some(blocked)` when a lifter ghost was written.
    pub(crate) fn write_lifter_ghost(&self, eye: Vec3, boxes: &mut Vec<f32>) -> Option<bool> {
        if let Some(l) = self.sim.lifters.operated_by(self.local) {
            let cargo = l.cargo.as_ref()?;
            let (target, res) = self.lifter_drop_aim(l)?;
            let rel = target.as_vec3() + Vec3::new(0.5, 0.5, 0.5) - eye;
            cargo.write_model(boxes, rel);
            return Some(res.is_err());
        }
        let (tier, pos, ok) = self.lifter_place_aim()?;
        let rel = pos.as_vec3() + Vec3::new(0.5, 0.0, 0.5) - eye;
        let yaw = f64::from(factory::dir_from_yaw(self.body().yaw)) * FRAC_PI_2;
        model::write_preview(boxes, tier, rel, yaw);
        Some(!ok)
    }

    /// HUD status card while operating a lifter or holding a lifter item.
    pub(crate) fn lifter_label(&self) -> Option<String> {
        if let Some(l) = self.sim.lifters.operated_by(self.local) {
            let s = l.spec();
            let under = (self.body().pos - Vec3::new(0.0, 0.1, 0.0)).floor();
            let paved = self.sim.world.get_block(under).is_some_and(is_paved);
            let floor_tag = if paved { " · Paved floor (+speed)" } else { "" };
            if let Some(cargo) = &l.cargo {
                let used = cargo.buf.slots.iter().filter(|st| !st.is_empty()).count();
                let cap = cargo.buf.slots.len();
                let mk = cargo.tier + 1;
                let note = match self.lifter_drop_aim(l) {
                    Some((_, Err(why))) => format!("\n{why}"),
                    _ if l.lift_timer > 0 => "\nLifting box...".to_string(),
                    _ => String::new(),
                };
                return Some(format!(
                    "{} · Loaded{floor_tag}\nStorage Box Mk{mk} ({used}/{cap} slots){note}\n\tRMB=Set down\tSpace=Park",
                    s.name
                ));
            }
            let note = match self.lifter_pick_aim(l) {
                Some((_, Err(why))) => format!("\n{why}"),
                Some((_, Ok(()))) => "\nReady to fork box".to_string(),
                None => {
                    if l.tier == 0 {
                        "\nAim at a floor-level storage box".to_string()
                    } else {
                        "\nAim at any storage box (up to +3 high)".to_string()
                    }
                }
            };
            return Some(format!("{}{floor_tag}{note}\n\tRMB=Fork box\tSpace=Park", s.name));
        }
        let tier = self.held_lifter_tier()?;
        let s = spec(tier);
        let note = match self.lifter_place_aim() {
            Some((_, _, false)) => "Needs a clear, flat solid floor",
            Some((_, _, true)) => "Place on flat floor",
            None => "Aim at flat floor to place",
        };
        Some(format!("{}\n{note}\n\tRMB=Place", s.name))
    }

    /// Target name when aiming at a parked lifter.
    pub(crate) fn lifter_target_name(&self) -> Option<String> {
        let l = self.sim.lifters.by_id(self.target_lifter?)?;
        Some(l.spec().name.to_string())
    }

    /// Target detail lines when aiming at a parked lifter.
    pub(crate) fn lifter_target_detail(&self) -> Option<String> {
        let l = self.sim.lifters.by_id(self.target_lifter?)?;
        if let Some(cargo) = &l.cargo {
            let used = cargo.buf.slots.iter().filter(|st| !st.is_empty()).count();
            let cap = cargo.buf.slots.len();
            let mk = cargo.tier + 1;
            Some(format!(
                "Loaded: Storage Box Mk{mk} ({used}/{cap} slots)\nSet box down before picking up\n\tRMB=Operate"
            ))
        } else {
            let mode =
                if l.tier == 0 { "Flat floor · Floor-level boxes" } else { "Climbs ramps · Lifts up to +3 high" };
            Some(format!("{mode}\n\tRMB=Operate\tLMB=Pick up"))
        }
    }

    /// Target highlight bounds (world-space cell fit) for an aimed parked lifter.
    pub(crate) fn lifter_target_fit(&self) -> Option<(IVec3, [f32; 6])> {
        let l = self.sim.lifters.by_id(self.target_lifter?)?;
        let h = if l.tier == 0 { 1.1 } else { 1.7 };
        Some((l.pos, [0.05, 0.0, 0.05, 0.9, h, 0.9]))
    }

    /// Draws all parked lifters, co-op players' active lifters, and the local player's first-person lifter rig.
    pub(crate) fn write_lifters(&mut self, eye: Vec3) {
        let local = self.local;
        let view_dist = self.sim.world.view_distance();
        // Anchor the first-person rig to the interpolated camera `eye` (not raw tick-rate `body().pos`) so driving
        // has zero 60 Hz sawtooth jitter relative to the view.
        let feet_rel = Vec3::new(0.0, -self.body().eye_height(), 0.0);
        let local_yaw = self.body().yaw;
        let aim_lift = self
            .sim
            .lifters
            .operated_by(local)
            .and_then(|l| self.lifter_drop_aim(l))
            .map_or(0.0, |(t, _)| (t.y - self.lifter_feet_cell().y).clamp(0, 3) as f64);

        for l in &self.sim.lifters.list {
            match l.operator {
                None => {
                    let base = Vec3::new(l.pos.x as f64 + 0.5, l.pos.y as f64, l.pos.z as f64 + 0.5);
                    if (base - eye).length() <= view_dist {
                        let yaw = f64::from(l.facing % 4) * FRAC_PI_2;
                        lifters::model::write_lifter(&mut self.instances, l, base - eye, yaw);
                    }
                }
                Some(op) if op == local => {
                    if self.third_person.feet.is_none() && !self.strategy.active() && !self.scope_active() {
                        lifters::model::write_first_person(&mut self.instances, l, feet_rel, local_yaw, aim_lift);
                    } else {
                        let feet = self.third_person.feet.unwrap_or(eye + feet_rel);
                        lifters::model::write_lifter(&mut self.instances, l, feet - eye, local_yaw);
                    }
                }
                Some(op) => {
                    let pose = self
                        .avatars
                        .shown_pose(op.0 as usize)
                        .or_else(|| self.bodies.get(op.0 as usize).and_then(Option::as_ref).map(|b| (b.pos, b.yaw)));
                    if let Some((pos, yaw)) = pose {
                        if (pos - eye).length() <= view_dist {
                            lifters::model::write_lifter(&mut self.instances, l, pos - eye, yaw);
                        }
                    }
                }
            }
        }
    }
}
