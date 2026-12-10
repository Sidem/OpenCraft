//! The render cache's mirror of custom LED colours (`led/mod.rs`) for coloured light (GFX-RGB): a colour change
//! relights the chunks it reaches. Render cache only.

use crate::math::IVec3;
use crate::worldgen::WORLD_HEIGHT_CHUNKS;

use super::{chunk_of, World};

impl World {
    /// Updates one LED's render-cache colour and marks loaded chunks in its light radius dirty (GFX-RGB).
    pub fn set_led_colour(&mut self, pos: IVec3, rgb: Option<u32>) {
        let changed = match rgb {
            Some(c) => self.led_colours.insert(pos, c) != Some(c),
            None => self.led_colours.remove(&pos).is_some(),
        };
        if changed {
            self.lit_pads.forget_around(chunk_of(pos));
            self.dirty_in_radius(pos, crate::light::MARGIN as i32);
        }
    }

    /// Replaces the render-cache LED colour mirror after loading a save or snapshot (GFX-RGB).
    pub fn sync_led_colours(&mut self, entries: impl Iterator<Item = (IVec3, u32)>) {
        self.led_colours.clear();
        self.led_colours.extend(entries);
        self.lit_pads.forget_all();
    }

    fn dirty_in_radius(&mut self, pos: IVec3, radius: i32) {
        let lo = chunk_of(pos - IVec3::new(radius, radius, radius));
        let hi = chunk_of(pos + IVec3::new(radius, radius, radius));
        let mut any = false;
        for cz in lo.z..=hi.z {
            for cy in lo.y.max(0)..=hi.y.min(WORLD_HEIGHT_CHUNKS - 1) {
                for cx in lo.x..=hi.x {
                    let c = IVec3::new(cx, cy, cz);
                    if self.chunks.contains_key(&c) {
                        self.dirty.insert(c);
                        any = true;
                    }
                }
            }
        }
        if any {
            self.mesh_queue_stale = true;
        }
    }
}
