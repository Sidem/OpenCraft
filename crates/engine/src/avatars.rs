//! Human surveyors: presentation-only poses, interpolated co-op bodies and name anchors.
//! `motion` blends locomotion and hand gestures; `model` draws the articulated procedural rig.
//! No animation changes physics, saves or the deterministic core. Tune the rig in `model.rs`.

use std::f64::consts::{PI, TAU};

use crate::equipment::SLOTS;
use crate::held_light;
use crate::item::{ItemId, FISHING_ROD};
use crate::math::Vec3;
use crate::sim::PlayerId;
use crate::tool_belt::hand_item;
use crate::Game;
use motion::Motion;

mod grasp;
mod grip;
mod model;
mod motion;
pub(crate) mod rod;
pub(crate) mod skeleton;
mod tool_hold;
mod view_hand;
mod worn;

pub const LABEL_FLOATS: usize = 4;
const LABEL_RANGE: f64 = 64.0;
const GLIDE_RATE: f64 = 14.0;
const SNAP: f64 = 8.0;
/// From an avatar's feet to where its held light shines.
const CHEST: Vec3 = Vec3::new(0.0, 1.2, 0.0);

/// Camera-relative wick tip of a rendered handheld torch this frame (first-person or 3rd-person avatar).
#[derive(Clone, Copy)]
pub(crate) struct HeldTorchFlame {
    pub rel: Vec3,
    pub width: f32,
    pub first_person: bool,
    pub seed: f32,
}

#[derive(Default)]
pub struct Avatars {
    shown: Vec<Option<Shown>>,
    local_motion: Motion,
    pub labels: Vec<f32>,
    /// Skinned 22-bone avatar records for `web/src/render/avatars.ts`, `skeleton::AVATAR_FLOATS` floats each.
    pub skins: Vec<f32>,
    /// The held lights this frame: `held_light::LIGHT_FLOATS` a lit player, camera-relative.
    pub lights: Vec<f32>,
    /// Exact world-space `(player_id, muzzle_tip, barrel_dir, bell_diameter)` of every rendered flamethrower this frame,
    /// and a rendered fishing rod's tip.
    pub(crate) muzzles: Vec<(u8, Vec3, Vec3, f32)>,
    /// Exact camera-relative ember-crown tips of every rendered handheld torch this frame (`fire_view/hand_torch.rs`).
    pub(crate) torch_flames: Vec<HeldTorchFlame>,
}

impl Avatars {
    /// World-space nozzle mouth, barrel axis and chrome bell diameter for `player`, if rendered this frame.
    pub(crate) fn muzzle_of(&self, player: u8) -> Option<(Vec3, Vec3, f32)> {
        self.muzzles.iter().find(|m| m.0 == player).map(|m| (m.1, m.2, m.3))
    }

    /// Where the line of `player`'s fishing rod runs, as their rendered rod moves.
    pub(crate) fn rod_line(&self, player: PlayerId, local: PlayerId) -> Option<rod::Line> {
        if player == local {
            return Some(self.local_motion.rod.line());
        }
        self.shown.get(usize::from(player.0)).and_then(Option::as_ref).map(|s| s.motion.rod.line())
    }

    /// Interpolated world feet position and yaw of remote co-op player `slot`, if shown this frame.
    pub(crate) fn shown_pose(&self, slot: usize) -> Option<(Vec3, f64)> {
        self.shown.get(slot).and_then(Option::as_ref).map(|s| (s.pos, s.yaw))
    }
}

/// Adds a light at `at` (relative to the camera) to `lights` if `reach` is more than none.
fn add_light(lights: &mut Vec<f32>, at: Vec3, reach: f32) {
    if reach > 0.0 && lights.len() < held_light::MAX_LIGHTS * held_light::LIGHT_FLOATS {
        lights.extend_from_slice(&[at.x as f32, at.y as f32, at.z as f32, reach]);
    }
}

struct Shown {
    pos: Vec3,
    yaw: f64,
    pitch: f64,
    motion: Motion,
}

impl Game {
    pub(crate) fn write_avatars(&mut self, dt: f64, eye: Vec3) {
        let dt = dt.clamp(0.0, 0.1);
        let k = 1.0 - (-GLIDE_RATE * dt).exp();
        let local = self.local.0 as usize;
        let inv = self.inventory();
        let right = hand_item(&self.sim.world, self.body(), inv, inv.selected_stack().item);
        let (hands, reach) = ([right, inv.offhand.item], held_light::reach_of(inv));
        let outfit = worn::Outfit { hands, worn: inv.worn };
        let focus = self.avatar_focus() - eye;
        let local_lying = self.sim.rest.of(self.local).is_some() || self.rest_hands.lying_cell().is_some();
        // The first-person hand: not from behind or above, nor while resting in bed, looking through the telescope,
        // operating a lifter or planning a blueprint (it would hide what it is planned on).
        let view_hand = self.show_hand
            && !local_lying
            && self.third_person.feet.is_none()
            && !self.strategy.active()
            && !self.scope_active()
            && !self.operating_lifter()
            && !(self.ghost_mode && self.library.held.is_some());
        let a = &mut self.avatars;
        a.labels.clear();
        a.skins.clear();
        a.lights.clear();
        a.muzzles.clear();
        a.torch_flames.clear();
        a.shown.resize_with(self.bodies.len(), || None);
        for (slot, body) in self.bodies.iter().enumerate() {
            let Some(body) = body.as_ref() else {
                a.shown[slot] = None;
                continue;
            };
            if slot == local {
                let local_bed = self.sim.rest.of(self.local).map(|l| l.at).or_else(|| self.rest_hands.lying_cell());
                let local_pose = local_bed.and_then(|at| self.sim.bed_lie_pose(at));
                a.local_motion.advance(body, dt);
                a.local_motion.set_lying(local_bed.is_some(), dt);
                a.local_motion.focus = (!self.third_person.showing_portrait && local_bed.is_none()).then_some(focus);
                a.local_motion.rod.advance(right == FISHING_ROD, self.sim.fish.cast(self.local), self.sim.tick, dt);
                // In first person the light sits just below the eye; seen from behind, at the avatar's chest.
                let at = self.third_person.feet.map_or(Vec3::new(0.0, -0.3, 0.0), |feet| feet - eye + CHEST);
                add_light(&mut a.lights, at, reach);
                let light = self.sim.world.light_at((body.pos + Vec3::new(0.0, 1.1, 0.0)).floor());
                let mut muzzle = None;
                if let Some(feet) = self.third_person.feet {
                    let (draw_feet, draw_yaw) = local_pose.unwrap_or((feet, body.yaw));
                    let mut torches = Vec::new();
                    model::push_avatar_muzzle(
                        &mut self.instances,
                        &mut a.skins,
                        draw_feet - eye,
                        draw_yaw,
                        if self.third_person.showing_portrait || local_bed.is_some() { 0.0 } else { body.pitch },
                        &a.local_motion,
                        &outfit,
                        light,
                        &mut muzzle,
                        &mut torches,
                    );
                    for (i, t) in torches.into_iter().enumerate() {
                        a.torch_flames.push(HeldTorchFlame {
                            rel: t.tip,
                            width: t.width,
                            first_person: false,
                            seed: 2.3 + i as f32 * 6.2,
                        });
                    }
                } else if view_hand {
                    let (yaw, pitch, m) = (body.yaw, body.pitch, &a.local_motion);
                    let raise = f64::from(u8::from(self.left.using));
                    let (m_out, right_torch, left_torch) = view_hand::push_view_hands(
                        &mut self.instances,
                        &mut a.skins,
                        yaw,
                        pitch,
                        m,
                        hands[0],
                        hands[1],
                        raise,
                        light,
                    );
                    muzzle = m_out;
                    if let Some(t) = right_torch {
                        a.torch_flames.push(HeldTorchFlame {
                            rel: t.tip,
                            width: t.width,
                            first_person: true,
                            seed: 1.7,
                        });
                    }
                    if let Some(t) = left_torch {
                        a.torch_flames.push(HeldTorchFlame {
                            rel: t.tip,
                            width: t.width,
                            first_person: true,
                            seed: 7.9,
                        });
                    }
                }
                if let Some(m) = muzzle {
                    a.muzzles.push((slot as u8, eye + m.tip, m.dir, m.bell));
                }
                continue;
            }
            let s = a.shown[slot].get_or_insert_with(|| Shown {
                pos: body.pos,
                yaw: body.yaw,
                pitch: body.pitch,
                motion: Motion::default(),
            });
            if (body.pos - s.pos).length() >= SNAP {
                s.pos = body.pos;
                s.motion = Motion::default();
            } else {
                s.pos += (body.pos - s.pos) * k;
            }
            s.yaw += ((body.yaw - s.yaw + PI).rem_euclid(TAU) - PI) * k;
            s.pitch += (body.pitch - s.pitch) * k;
            let player = PlayerId(slot as u8);
            let remote_bed = self.sim.rest.of(player).map(|l| l.at);
            let remote_pose = remote_bed.and_then(|at| self.sim.bed_lie_pose(at));
            s.motion.advance(body, dt);
            s.motion.set_lying(remote_bed.is_some(), dt);
            let (draw_pos, draw_yaw) = remote_pose.unwrap_or((s.pos, s.yaw));
            let at = draw_pos - eye;
            let inv = self.sim.players.get(slot).and_then(Option::as_ref).map(|p| &p.inventory);
            let world = &mut self.sim.world;
            let outfit =
                inv.map_or(worn::Outfit { hands: [ItemId::NONE; 2], worn: [ItemId::NONE; SLOTS] }, |i| worn::Outfit {
                    hands: [hand_item(world, body, i, i.selected_stack().item), i.offhand.item],
                    worn: i.worn,
                });
            add_light(&mut a.lights, at + CHEST, inv.map_or(0.0, held_light::reach_of));
            let light = world.light_at((draw_pos + Vec3::new(0.0, 1.1, 0.0)).floor());
            s.motion.rod.advance(outfit.hands[0] == FISHING_ROD, self.sim.fish.cast(player), self.sim.tick, dt);
            let mut muzzle = None;
            let mut torches = Vec::new();
            let shown = model::push_avatar_muzzle(
                &mut self.instances,
                &mut a.skins,
                at,
                draw_yaw,
                if remote_bed.is_some() { 0.0 } else { s.pitch },
                &s.motion,
                &outfit,
                light,
                &mut muzzle,
                &mut torches,
            );
            if let Some(m) = muzzle {
                a.muzzles.push((slot as u8, eye + m.tip, m.dir, m.bell));
            }
            for (i, t) in torches.into_iter().enumerate() {
                a.torch_flames.push(HeldTorchFlame {
                    rel: t.tip,
                    width: t.width,
                    first_person: false,
                    seed: slot as f32 * 17.3 + i as f32 * 6.2 + 2.3,
                });
            }
            if shown && at.length() < LABEL_RANGE {
                let tag = at + Vec3::new(0.0, 2.05 - s.motion.crouch * 0.3, 0.0);
                a.labels.extend_from_slice(&[slot as f32, tag.x as f32, tag.y as f32, tag.z as f32]);
            }
        }
    }
}

#[cfg(test)]
mod tests;
