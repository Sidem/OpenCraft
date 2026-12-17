//! Picking up a loose item by hand (I), part of the local player's hands: the item the crosshair rests on, within
//! reach and in front of the block aimed at, is sent as `PickupChange::Grab` (`pickup.rs`), so an item the pickup
//! filter leaves on the ground can still be taken. Presentation and input only: the authority pulls the item in.
//!
//! To change how close the crosshair must pass: [`AIM_RADIUS`].

use crate::action::Action;
use crate::item::ItemId;
use crate::math::{IVec3, Vec3};
use crate::pickup::PickupChange;
use crate::Game;

/// How close (blocks) the view ray must pass to a loose item's centre to point at it.
const AIM_RADIUS: f64 = 0.35;

/// How far along the unit ray `dir` from `eye` it enters the unit cell `c`, if it does.
fn cell_entry(eye: Vec3, dir: Vec3, c: IVec3) -> Option<f64> {
    let (lo, hi) = (c.as_vec3(), c.as_vec3() + Vec3::new(1.0, 1.0, 1.0));
    let (mut near, mut far) = (f64::MIN, f64::MAX);
    for axis in 0..3 {
        let (o, d) = (eye.get(axis), dir.get(axis));
        if d.abs() < 1e-12 {
            if o < lo.get(axis) || o > hi.get(axis) {
                return None;
            }
            continue;
        }
        let (a, b) = ((lo.get(axis) - o) / d, (hi.get(axis) - o) / d);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far && far >= 0.0).then_some(near.max(0.0))
}

impl Game {
    /// The loose item the crosshair rests on, within reach and nearer than the block aimed at: its id, item, and
    /// where it is.
    pub(crate) fn aimed_loose_item(&self) -> Option<(u32, ItemId, Vec3)> {
        let (eye, dir) = (self.body().eye(), self.body().look_dir());
        let wall = self.target.and_then(|h| cell_entry(eye, dir, h.block)).unwrap_or(f64::MAX);
        let reach = self.reach().min(wall);
        let along = |p: Vec3| {
            let t = (p - eye).dot(dir);
            let miss = (eye + dir * t - p).length();
            (t > 0.0 && t <= reach && miss <= AIM_RADIUS).then_some(t)
        };
        let best = self.loose_items().into_iter().filter_map(|(id, item, p)| Some((along(p)?, id, item, p)));
        best.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id, item, p)| (id, item, p))
    }

    /// I with a loose item in the crosshair: picks it up. False when none is aimed at.
    pub(crate) fn grab_aimed_item(&mut self) -> bool {
        let Some((id, _, _)) = self.aimed_loose_item() else { return false };
        self.act(Action::Pickup(PickupChange::Grab { id }));
        true
    }
}

#[cfg(test)]
mod tests;
