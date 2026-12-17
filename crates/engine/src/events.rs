//! How the game reacts to the core's `SimEvent`s, every tick right after `Sim::step`: the authority
//! spawns loose items (block drops, throws from the right player's body), and the view plays sounds
//! (anyone's, heard from the local player's position) and queues toasts for the local player only.
//! Production counts go to the analytics (`analytics/`). Nothing here changes the core.
//!
//! To react to a new event: add its arm to `handle_sim_events`.

use crate::block;
use crate::item::ItemId;
use crate::math::Vec3;
use crate::sim::SimEvent;
use crate::sound;
use crate::Game;

/// Working miners are heard within this many blocks of the camera.
const MINER_SOUND_RANGE: f64 = 24.0;
/// Decaying leaves rustle softly within this many blocks.
const LEAF_SOUND_RANGE: f64 = 20.0;
/// Seconds before a broken block's drops can be picked up.
const DROP_PICKUP_DELAY: f32 = 0.25;

impl Game {
    pub(crate) fn handle_sim_events(&mut self) {
        let mut events = std::mem::take(&mut self.sim.events);
        let (mut picked_up, local) = (false, self.local);
        for &event in &events {
            match event {
                SimEvent::MinerWorking { pos } => {
                    let at = pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5);
                    if (at - self.body().eye()).length() < MINER_SOUND_RANGE {
                        self.play(sound::DIG, block::sound::STONE, at, 0.35);
                    }
                }
                SimEvent::Chopped { pos, struck, felled, .. } => {
                    let volume = if struck { 1.0 } else { 0.6 };
                    self.play(if felled { sound::BREAK } else { sound::DIG }, block::sound::WOOD, pos, volume);
                }
                SimEvent::BlockBroken { pos, block, .. } => {
                    self.play(sound::BREAK, block::def(block).sound, pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5), 1.0);
                }
                SimEvent::BlockPlaced { player, pos, block } => {
                    self.play(sound::PLACE, block::def(block).sound, pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5), 1.0);
                    if player == local {
                        self.note_placed(pos, block);
                    }
                }
                SimEvent::DoorMoved { pos, block } => {
                    self.play(sound::PLACE, block::def(block).sound, pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5), 0.7);
                }
                SimEvent::LeafDecayed { pos } => {
                    let at = pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5);
                    if (at - self.body().eye()).length() < LEAF_SOUND_RANGE {
                        self.play(sound::BREAK, block::sound::LEAVES, at, 0.2);
                    }
                }
                SimEvent::QuarryDug { pos, block } => {
                    let at = pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5);
                    if (at - self.body().eye()).length() < MINER_SOUND_RANGE {
                        self.play(sound::BREAK, block::def(block).sound, at, 0.7);
                    }
                }
                SimEvent::TreeGrew { pos } => {
                    let at = pos.as_vec3() + Vec3::new(0.5, 1.5, 0.5);
                    if (at - self.body().eye()).length() < LEAF_SOUND_RANGE {
                        self.play(sound::PLACE, block::sound::LEAVES, at, 0.6);
                    }
                }
                SimEvent::Gained { player, item, count } | SimEvent::Taken { player, item, count }
                    if player == local =>
                {
                    self.toast(item, count);
                    picked_up = true;
                }
                SimEvent::Crafted { player, item, count } if player == local => self.toast(item, count),
                SimEvent::HandMined { player, ore, kept, lost } if player == local => {
                    self.waste.record(ore, kept, lost)
                }
                SimEvent::Gained { .. }
                | SimEvent::Taken { .. }
                | SimEvent::Crafted { .. }
                | SimEvent::HandMined { .. } => {}
                SimEvent::Dropped { pos, vel, item, count } => {
                    self.spawn_item(pos, vel, item, count, DROP_PICKUP_DELAY)
                }
                SimEvent::Thrown { player, item, count } => self.throw(player, item, count),
                SimEvent::Grab { player, id } => self.grab(player, id),
                SimEvent::DroneNote { player, note, item } if player == local => self.drone_noted(note, item),
                SimEvent::DroneNote { .. } => {}
                SimEvent::Produced { item, count } => self.analytics.produced(item, count),
                SimEvent::Consumed { item, count } => self.analytics.consumed(item, count),
                SimEvent::ElevatorRose { .. } => {}
                SimEvent::Launched { .. } | SimEvent::PodSent { .. } | SimEvent::PodLanded { .. } => {
                    self.orbit_event(event)
                }
                SimEvent::DepositsUpgraded => self.surveyed = None,
                SimEvent::FireIgnited { pos } => {
                    let at = pos.as_vec3() + Vec3::new(0.5, 1.5, 0.5);
                    if (at - self.body().eye()).length() < MINER_SOUND_RANGE {
                        self.play(sound::FLAME, 0, at, 0.55);
                    }
                }
                SimEvent::TreeBurned { pos } => {
                    let at = pos.as_vec3() + Vec3::new(0.5, 1.0, 0.5);
                    if (at - self.body().eye()).length() < MINER_SOUND_RANGE {
                        self.play(sound::BREAK, block::sound::WOOD, at, 0.65);
                    }
                }
                SimEvent::Flamed { player, origin, dir } => {
                    if player != local {
                        self.note_flame_jet(player, origin, dir);
                        self.play(sound::FLAME, 0, origin + dir * 1.5, 0.85);
                    }
                }
                SimEvent::LifterMoved { pos, tier, lifted, .. } => {
                    let at = pos.as_vec3() + Vec3::new(0.5, 0.5, 0.5);
                    let kind = if lifted { sound::POWER_UP } else { sound::PLACE };
                    let vol = if tier == 0 { 0.65 } else { 0.8 };
                    self.play(kind, block::sound::METAL, at, vol);
                }
                SimEvent::PuzzleSolved { .. } => self.sounds.push(sound::ALL_BUILT, 0, Vec3::new(0.0, -0.6, 0.0), 0.8),
                SimEvent::SensorSwitched => {}
            }
        }
        if picked_up {
            self.sounds.push(sound::PICKUP, 0, Vec3::new(0.0, -0.6, 0.0), 1.0);
        }
        events.clear();
        self.sim.events = events;
    }

    /// Queues a pickup notification, merging with the previous one for the same item.
    fn toast(&mut self, item: ItemId, count: u32) {
        match self.pickups.back_mut() {
            Some((last, n)) if *last == item => *n += count,
            _ => self.pickups.push_back((item, count)),
        }
    }
}
