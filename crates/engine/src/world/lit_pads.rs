//! The mesher's light for the last few remeshed chunks (`streaming.rs` `remesh`), kept so that an edit light treats
//! alike (grass spreading over dirt: `light::reach_shaped` 0) remeshes its chunk without lighting the chunk's whole
//! field again (a flood of up to 98³ cells to light 34³, half of such a remesh). Render cache only. The streaming work
//! also lights a chunk here as a unit of its own before meshing it ([`World::light_ahead`]), so no one unit is a
//! whole remesh: a slow machine's frame takes half of one.
//!
//! Invariant: kept light is used only while lighting would compute it again. Every change that can alter a chunk's
//! light drops it before anything is lit again: a block, the chunks `World::light_reach` names (`settle.rs`
//! `invalidate_shaped`, [`LitPads::forget`]); a waterlogged cell (`waterlog.rs`), an LED colour (`leds.rs`) or a chunk
//! loaded or unloaded (`streaming.rs`), the chunks whose light it [`reaches`] ([`LitPads::forget_around`]); a world
//! regenerated or adopted, all (`upgrade.rs`, `adopt.rs`).
//! A liquid edit still settling (`settle.rs`) where a chunk's light comes from is in the blocks but not yet announced,
//! so such a chunk is neither kept nor taken from here. Debug test builds light every taken chunk again and compare.
//! To add a change that alters light: call `self.lit_pads.forget_around(chunk)` where it happens, before any remesh.

use rustc_hash::FxHashMap;

use super::streaming::{chunks_above, neighbourhood};
use super::World;
use crate::chunk::CHUNK_SHIFT;
use crate::light::Lighting;
use crate::math::IVec3;
use crate::mesher::Mesher;

/// Chunks kept; the least recently used goes first. Growth near the player remeshes a few dozen chunks in turn (33 in
/// the bench factory save), and a turn a little longer than this would never find one kept.
const KEPT: usize = 96;

/// Whether a change in chunk `e` (a block, a chunk loaded or gone) can alter chunk `c`'s light: `c`'s field is read from
/// its 3×3×3 neighbours and from the chunk columns above them (`light.rs`).
pub(super) fn reaches(e: IVec3, c: IVec3) -> bool {
    let d = e - c;
    d.x.abs() <= 1 && d.z.abs() <= 1 && d.y >= -1
}

#[derive(Default)]
pub(super) struct LitPads {
    pads: FxHashMap<IVec3, Pad>,
    clock: u64,
    /// Chunks lit from here instead of from scratch, chunks lit from scratch, and calls to `forget` (tests check the cache
    /// is used at all; `bench_save_still` reports how often).
    #[cfg(test)]
    pub(super) taken: u32,
    #[cfg(test)]
    pub(super) lit: u32,
    #[cfg(test)]
    pub(super) forgot: u32,
    #[cfg(test)]
    pub(super) unsettled: u32,
}

struct Pad {
    used: u64,
    light: Vec<u8>,
    /// Coloured light, when the chunk has any (`Lighting::has_rgb`).
    rgb: Option<Vec<u16>>,
}

impl LitPads {
    /// Something changed that can alter light anywhere: drops every kept chunk.
    pub(super) fn forget_all(&mut self) {
        #[cfg(test)]
        {
            self.forgot += u32::from(!self.pads.is_empty());
        }
        self.pads.clear();
    }

    /// A block changed the light of `chunks` (`World::light_reach`): drops those.
    pub(super) fn forget(&mut self, chunks: &[IVec3]) {
        for c in chunks {
            #[cfg(test)]
            {
                self.forgot += u32::from(self.pads.contains_key(c));
            }
            self.pads.remove(c);
        }
    }

    /// Something in chunk `e` changed that can alter light: drops the kept chunks it can reach ([`reaches`]).
    pub(super) fn forget_around(&mut self, e: IVec3) {
        #[cfg(test)]
        let before = self.pads.len();
        self.pads.retain(|&c, _| !reaches(e, c));
        #[cfg(test)]
        {
            self.forgot += u32::from(self.pads.len() != before);
        }
    }

    /// Leaves chunk `c`'s light in `lighting` (as `Lighting::light_with_leds` does): the kept copy when there is one and
    /// `settled` (no liquid edit waits where its light comes from), else from `light`, then kept if `settled`.
    pub(super) fn light(
        &mut self,
        c: IVec3,
        settled: bool,
        lighting: &mut Lighting,
        light: impl FnOnce(&mut Lighting),
    ) {
        if settled && self.restore(c, lighting) {
            #[cfg(test)]
            {
                self.taken += 1;
            }
            #[cfg(all(test, debug_assertions))]
            {
                let (kept, kept_rgb) = (lighting.pad.clone(), lighting.has_rgb.then(|| lighting.pad_rgb.clone()));
                light(lighting);
                assert!(kept == lighting.pad, "kept light of {c:?} differs from lighting it again");
                assert!(kept_rgb == lighting.has_rgb.then(|| lighting.pad_rgb.clone()), "kept colours of {c:?} differ");
            }
            return;
        }
        #[cfg(test)]
        {
            self.lit += 1;
            self.unsettled += u32::from(!settled);
        }
        light(lighting);
        if settled {
            self.keep(c, lighting);
        }
    }

    fn restore(&mut self, c: IVec3, lighting: &mut Lighting) -> bool {
        let Some(pad) = self.pads.get_mut(&c) else { return false };
        self.clock += 1;
        pad.used = self.clock;
        lighting.pad.copy_from_slice(&pad.light);
        lighting.has_rgb = pad.rgb.is_some();
        if let Some(rgb) = &pad.rgb {
            lighting.pad_rgb.copy_from_slice(rgb);
        }
        true
    }

    fn keep(&mut self, c: IVec3, lighting: &Lighting) {
        if self.pads.len() >= KEPT && !self.pads.contains_key(&c) {
            if let Some(stalest) = self.pads.iter().min_by_key(|(_, p)| p.used).map(|(&k, _)| k) {
                self.pads.remove(&stalest);
            }
        }
        self.clock += 1;
        let rgb = lighting.has_rgb.then(|| lighting.pad_rgb.clone());
        self.pads.insert(c, Pad { used: self.clock, light: lighting.pad.clone(), rgb });
    }
}

impl World {
    /// Lights chunk `p` and keeps the light, as one unit of the streaming work before the unit that meshes it. False
    /// when there is nothing to do first: its light is kept already, it needs none, a liquid edit settles where its
    /// light comes from (no light is kept then), or a neighbour isn't loaded.
    pub(super) fn light_ahead(&mut self, p: IVec3) -> bool {
        if self.lit_pads.pads.contains_key(&p) {
            return false;
        }
        self.flush_near(p); // as the remesh will: what it announces is in the light
        if self.liquid_waits_over(p) {
            return false;
        }
        let Some(refs) = neighbourhood(&self.chunks, &self.air, &self.floor, p) else { return false };
        let Some((above, count)) = chunks_above(&self.chunks, &self.air, p) else { return false };
        if Mesher::is_trivially_empty(&refs) {
            return false;
        }
        let origin = IVec3::new(p.x << CHUNK_SHIFT, p.y << CHUNK_SHIFT, p.z << CHUNK_SHIFT);
        let (above, leds) = (std::array::from_fn(|i| &above[i][..count]), &self.led_colours);
        self.lit_pads.light(p, true, &mut self.lighting, |l| l.light_with_leds(&refs, &above, origin, leds));
        true
    }
}

#[cfg(test)]
mod tests;
