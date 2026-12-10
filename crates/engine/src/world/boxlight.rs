//! Light for things drawn as instanced boxes (machines, belt items, dropped items, other players):
//! `World::light_at` gives the sky and block light of a cell, so lamps and torches light them and
//! shade darkens them like the terrain beside them. The chunk mesher's light field (`light.rs`) is
//! only alive while a chunk meshes, so its interior is kept in a cache (`LIGHT_CHUNKS`) as the chunk meshes
//! (`offer_lit`), or a cell's chunk is lit again here on demand, at most `LIGHTS_PER_FRAME` new chunks a frame so no
//! view can stall one. A pass over many cells (a frame's instances) reads through a `LightReader`.
//!
//! Render cache only, derived from blocks, never core state. A chunk's entry goes stale when a block
//! changes within light's reach (`World::set_block`, the same chunks it marks dirty for the mesher): it is
//! lit again in the streaming budget, when nothing needs meshing (`World::work_step`), and reads as it was until
//! then. An entry for a chunk that couldn't be lit yet (a neighbour isn't loaded) is dropped when more chunks load. Until it can be lit,
//! a cell reads as plain daylight ([`DAYLIGHT`]), which is how boxes looked before they had light.

use std::rc::Rc;

use crate::block::{is_stained_glass, BlockId, DEFS};
use crate::chunk::{index, CHUNK_VOLUME, HOLDS_LIGHT};
use crate::light;
use crate::math::IVec3;
use crate::mesher::PAD;
use crate::worldgen::{WORLD_HEIGHT, WORLD_HEIGHT_CHUNKS};

use super::streaming::{chunks_above, neighbourhood};
use super::{chunk_of, local_of, World};

/// Chunks kept lit (32 KB each, so 16 MB at most; a base only pays for the chunks that hold its boxes). Every
/// chunk holding a box in view should fit, or the oldest are lit again and again.
const LIGHT_CHUNKS: usize = 512;
/// New chunks lit per frame (`World::begin_work` resets the count; about 2 ms each). A scene with many
/// unlit chunks (a base seen for the first time) fills the cache over a few frames, its boxes reading as
/// daylight until then, instead of one frame lighting them all.
pub(super) const LIGHTS_PER_FRAME: u8 = 2;
/// Full sky light and no block light, in `light.rs`'s byte (sky low nibble, block high nibble).
pub const DAYLIGHT: u8 = 15;

/// The lit cells of a chunk (`chunk::index` order), or `None` if it can't be lit yet.
pub(super) type Lit = Option<Rc<[u8]>>;

/// One cached chunk and when `light_at` last read it (`World::light_clock`). A `stale` entry is still
/// read, and lit again by `World::work_step` when it has nothing else to do.
pub(super) struct Entry {
    pub(super) lit: Lit,
    used: u64,
    stale: bool,
    /// Non-zero once `lit` is `Some`, bumped every time `lit` is recomputed (`static_boxes` staleness check).
    gen: u32,
}

/// Reads [`World::light_at`] for many cells in a row (a frame's box instances), looking a cell's chunk up only when it
/// differs from the last cell's: instances come chunk by chunk, so most reads are an index. Lives for one pass; an
/// entry relit or evicted meanwhile reads as it was when the pass first touched it.
#[derive(Default)]
pub struct LightReader {
    last: Option<(IVec3, Lit)>,
}

impl LightReader {
    /// The light byte of the cell at `p`, as `world.light_at(p)` gives it.
    #[inline]
    pub fn read(&mut self, world: &mut World, p: IVec3) -> u8 {
        if !(0..WORLD_HEIGHT).contains(&p.y) {
            return DAYLIGHT;
        }
        let c = chunk_of(p);
        if !matches!(&self.last, Some((at, _)) if *at == c) {
            self.load_chunk(world, c, p);
        }
        let (x, y, z) = local_of(p);
        self.last.as_ref().and_then(|(_, cells)| cells.as_deref()).map_or(DAYLIGHT, |cells| cells[index(x, y, z)])
    }

    #[cold]
    #[inline(never)]
    fn load_chunk(&mut self, world: &mut World, c: IVec3, p: IVec3) {
        world.light_at(p); // lights `c` within the frame's budget and marks it read
        self.last = Some((c, world.light_cache.get(&c).and_then(|e| e.lit.clone())));
    }
}

impl World {
    /// Monotonic counter bumped whenever any chunk's box light is computed, relit, cleared or unblocked.
    pub fn light_version(&self) -> u64 {
        self.light_version
    }

    /// Remaining per-frame chunk lighting budget (`LIGHTS_PER_FRAME`, reset by `begin_work`).
    pub fn light_budget(&self) -> u8 {
        self.light_budget
    }

    /// The generation of chunk `c`'s cached light (`0` if absent or unlit sentinel).
    pub fn chunk_light_gen(&self, c: IVec3) -> u32 {
        self.light_cache.get(&c).map_or(0, |e| e.gen)
    }

    /// True if `c` is cached as an unlit sentinel (`lit: None`, waiting for neighbour chunks to load).
    pub fn is_unlit_sentinel(&self, c: IVec3) -> bool {
        self.light_cache.get(&c).is_some_and(|e| e.lit.is_none())
    }

    /// The light byte (sky in the low nibble, block light in the high one, each 0..=15) of the cell at `p`.
    pub fn light_at(&mut self, p: IVec3) -> u8 {
        self.light_at_tracked(p).0
    }

    /// Like [`World::light_at`], also returning `true` when `DAYLIGHT` was returned only because this frame's
    /// `light_budget` ran out (so a static box cache should retry on a later frame).
    pub fn light_at_tracked(&mut self, p: IVec3) -> (u8, bool) {
        if !(0..WORLD_HEIGHT).contains(&p.y) {
            return (DAYLIGHT, false);
        }
        let c = chunk_of(p);
        self.light_clock += 1;
        if let Some(entry) = self.light_cache.get_mut(&c) {
            entry.used = self.light_clock;
            let (x, y, z) = local_of(p);
            return (entry.lit.as_ref().map_or(DAYLIGHT, |cells| cells[index(x, y, z)]), false);
        }
        if self.light_budget == 0 {
            return (DAYLIGHT, true); // lit on a later frame
        }
        let lit = self.light_chunk(c);
        let gen = if lit.is_some() {
            self.light_budget -= 1;
            self.next_light_gen()
        } else {
            0
        };
        if self.light_cache.len() >= LIGHT_CHUNKS {
            let stalest = self.light_cache.iter().min_by_key(|(_, e)| e.used).map(|(&k, _)| k);
            stalest.map(|k| self.light_cache.remove(&k));
        }
        let (x, y, z) = local_of(p);
        let out = lit.as_ref().map_or(DAYLIGHT, |cells| cells[index(x, y, z)]);
        self.light_cache.insert(c, Entry { lit, used: self.light_clock, stale: false, gen });
        (out, false)
    }

    fn next_light_gen(&mut self) -> u32 {
        self.light_gen_seq = self.light_gen_seq.wrapping_add(1).max(1);
        self.light_version = self.light_version.wrapping_add(1);
        self.light_gen_seq
    }

    /// The loaded chunks whose light can change when block `p` goes from `(old, old_shape)` to `(new, new_shape)`.
    /// Sky light changes within a full light's reach of `p` and of the sky column under it; block light (and its colour
    /// through stained glass) only where a source shines through `p`, so only with one within `light::MARGIN`, and
    /// then anywhere below. `boxlight/tests.rs` lights the chunks around random edits before and after: every chunk
    /// whose light changed must be in here.
    pub(super) fn light_reach(&self, p: IVec3, old: BlockId, old_shape: u8, new: BlockId, new_shape: u8) -> Vec<IVec3> {
        let (m, sky_only) = match light::reach_shaped(old, old_shape, new, new_shape) {
            // Stained glass lets light through as air does, but tints the sky under it and lamp light through it.
            (0, _) if old != new && (is_stained_glass(old) || is_stained_glass(new)) => (light::MARGIN as i32, false),
            (0, _) => return Vec::new(),
            reach => reach,
        };
        let (m, bottom) = if !sky_only && self.shines_within(p, m, old, new) {
            (m, 0)
        } else {
            let sky = i32::from(light::FULL);
            (sky, self.sky_column_end(p) - sky)
        };
        let (lo, hi) = (chunk_of(p - IVec3::new(m, 0, m)), chunk_of(p + IVec3::new(m, m, m)));
        let mut reached = Vec::new();
        for cz in lo.z..=hi.z {
            for cx in lo.x..=hi.x {
                for cy in chunk_of(IVec3::new(p.x, bottom.max(0), p.z)).y..=hi.y.min(WORLD_HEIGHT_CHUNKS - 1) {
                    let c = IVec3::new(cx, cy, cz);
                    if self.chunks.contains_key(&c) {
                        reached.push(c);
                    }
                }
            }
        }
        reached
    }

    /// Whether a light source can shine through `p`: `old` or `new` shines, or a loaded chunk within `r` blocks holds
    /// a block that does.
    fn shines_within(&self, p: IVec3, r: i32, old: BlockId, new: BlockId) -> bool {
        let shines = |b: BlockId| DEFS[b as usize].light != 0;
        let (lo, hi) = (chunk_of(p - IVec3::new(r, r, r)), chunk_of(p + IVec3::new(r, r, r)));
        let holds = |c: IVec3| self.chunks.get(&c).is_some_and(|e| e.chunk.holds(HOLDS_LIGHT));
        shines(old)
            || shines(new)
            || (lo.z..=hi.z).any(|z| (lo.y..=hi.y).any(|y| (lo.x..=hi.x).any(|x| holds(IVec3::new(x, y, z)))))
    }

    /// Marks `reached` (from [`Self::light_reach`]) dirty and their cached box light stale.
    pub(super) fn light_changed(&mut self, reached: &[IVec3]) {
        self.dirty.extend(reached.iter().copied());
        let mut missed = false;
        for c in reached {
            if let Some(e) = self.light_cache.get_mut(c) {
                e.stale = true;
            } else {
                missed = true;
            }
        }
        if missed {
            self.light_version = self.light_version.wrapping_add(1);
        }
    }

    /// The height where the sky column through `p` ends: the lowest y reached from `p` going down through
    /// blocks that let it through (loaded chunks only).
    fn sky_column_end(&self, p: IVec3) -> i32 {
        let mut y = p.y;
        while y > 0 && self.get_block(IVec3::new(p.x, y - 1, p.z)).is_some_and(light::passes_sky) {
            y -= 1;
        }
        y
    }

    /// Lights the most recently read stale chunk again (one unit of `World::work_step`). False if none is.
    pub(super) fn relight_one(&mut self) -> bool {
        let Some(at) = self.light_cache.iter().filter(|(_, e)| e.stale).max_by_key(|(_, e)| e.used).map(|(&c, _)| c)
        else {
            return false;
        };
        let lit = self.light_chunk(at);
        let gen = if lit.is_some() { Some(self.next_light_gen()) } else { None };
        if let Some(e) = self.light_cache.get_mut(&at) {
            e.stale = false;
            if let (Some(cells), Some(g)) = (lit, gen) {
                e.lit = Some(cells);
                e.gen = g;
            }
        }
        true
    }

    /// The mesher just lit chunk `c` (`self.lighting.pad` holds it): keeps that light for boxes instead of lighting the
    /// chunk again later, when its entry is stale or the cache has room. A fresh entry is left alone (same light).
    pub(super) fn offer_lit(&mut self, c: IVec3) {
        let room = self.light_cache.len() < LIGHT_CHUNKS;
        match self.light_cache.get(&c) {
            Some(e) if e.stale || e.lit.is_none() => {}
            None if room => {}
            _ => return,
        }
        let cells = self.lit_interior();
        let gen = self.next_light_gen();
        let used = self.light_clock;
        let e = self.light_cache.entry(c).or_insert(Entry { lit: None, used, stale: false, gen });
        (e.lit, e.stale, e.gen) = (Some(cells), false, gen);
    }

    /// Lights chunk `c` with the mesher's light code and copies out its interior.
    fn light_chunk(&mut self, c: IVec3) -> Lit {
        let refs = neighbourhood(&self.chunks, &self.air, &self.floor, c)?;
        let (above, count) = chunks_above(&self.chunks, &self.air, c)?;
        self.lighting.light(&refs, &std::array::from_fn(|i| &above[i][..count]));
        Some(self.lit_interior())
    }

    /// The interior of the chunk `self.lighting.pad` holds, in `chunk::index` order.
    fn lit_interior(&self) -> Rc<[u8]> {
        let mut cells = vec![0u8; CHUNK_VOLUME];
        for y in 0..32 {
            for z in 0..32 {
                let from = ((y + 1) * PAD + z + 1) * PAD + 1;
                let to = index(0, y, z);
                cells[to..to + 32].copy_from_slice(&self.lighting.pad[from..from + 32]);
            }
        }
        cells.into()
    }
}

#[cfg(test)]
mod tests;
