//! Streaming and meshing, the render cache side of `World`: re-centring on the player, the
//! generation and mesh queues, one unit of work per `work_step`, and remeshing edited chunks.
//!
//! Chunks load within the view radius of the local player and within `OTHERS_RADIUS` of every other
//! player the authority moves (their bodies and the items near them need ground); only the local
//! player's are meshed. Nearest chunks first (`priority`, to the nearest player). A chunk is meshed
//! only once all 26 neighbours and every chunk above them are loaded, because AO, face culling and
//! light (`light.rs`) read across borders. None of this is core state (DEV_PLAN 3.4).

use rustc_hash::{FxHashMap, FxHashSet};

use crate::chunk::{Chunk, CHUNK_SHIFT};
use crate::math::{IVec3, Vec3};
use crate::mesher::{neighbor_index, Cover, Mesher};
use crate::worldgen::WORLD_HEIGHT_CHUNKS;

use super::{Entry, Event, MeshData, World};

/// Chunks loaded around each other player, in chunks (plus the neighbours generation needs).
pub const OTHERS_RADIUS: i32 = 1;
/// The smallest view radius, in chunks: meshing needs a ring of neighbours.
pub const MIN_VIEW_RADIUS: i32 = 2;

impl World {
    pub fn set_observer_columns(&mut self, columns: Vec<IVec3>) {
        if self.observer != columns {
            self.observer = columns;
            self.center = None;
        }
    }

    /// Changes how far chunks load and draw while playing; the next `update_streaming` unloads or queues the difference.
    pub fn set_view_radius(&mut self, radius: i32) {
        let radius = radius.max(MIN_VIEW_RADIUS);
        if self.view_radius != radius {
            self.view_radius = radius;
            self.center = None;
        }
    }

    /// Enables or disables outer-edge rounding on soft natural ground (presentation only); marks already-meshed chunks
    /// dirty so the streaming budget remeshes them live.
    pub fn set_soft_blocks(&mut self, on: bool) {
        if self.mesher.soft_blocks() == on {
            return;
        }
        self.mesher.set_soft_blocks(on);
        for (&p, e) in &self.chunks {
            if e.has_mesh {
                self.dirty.insert(p);
            }
        }
        if !self.dirty.is_empty() {
            self.mesh_queue_stale = true;
        }
    }

    pub fn soft_blocks(&self) -> bool {
        self.mesher.soft_blocks()
    }

    pub fn player_sees_column(&self, cx: i32, cz: i32) -> bool {
        ring_dist2(cx - self.focus.x, cz - self.focus.z, 0) <= self.view_radius * self.view_radius
    }

    pub fn visible_column(&self, cx: i32, cz: i32) -> bool {
        self.player_sees_column(cx, cz) || self.observer.contains(&IVec3::new(cx, 0, cz))
    }

    /// Re-centres streaming on the local player and the `others`: unloads distant chunks and
    /// rebuilds the generation queue.
    pub fn update_streaming(&mut self, player: Vec3, others: &[Vec3]) {
        self.focus = focus_of(player);
        let (px, pz) = (self.focus.x, self.focus.z);
        let foci: Vec<IVec3> = others.iter().map(|&p| focus_of(p)).collect();
        if self.center == Some((px, pz)) && foci == self.others {
            return;
        }
        self.center = Some((px, pz));
        self.others = foci;
        let r2 = self.view_radius * self.view_radius;
        let others = &self.others;
        let observer = &self.observer;
        let keep = |cx: i32, cz: i32| {
            ring_dist2(cx - px, cz - pz, 2) <= r2
                || others.iter().any(|o| ring_dist2(cx - o.x, cz - o.z, 2) <= OTHERS_RADIUS * OTHERS_RADIUS)
                || observer.iter().any(|o| (cx - o.x).abs() <= 1 && (cz - o.z).abs() <= 1)
        };

        let far: Vec<IVec3> = self.chunks.keys().filter(|p| !keep(p.x, p.z)).copied().collect();
        for p in far {
            self.lit_pads.forget_around(p); // a neighbour gone (lit as air) changes the light next to it
            let e = self.chunks.remove(&p).expect("key collected above");
            if e.chunk.modified {
                self.saved.insert(p, e.chunk);
            }
            if e.has_mesh {
                self.events.push_back(Event::Unload(p));
            }
            self.dirty.remove(&p);
            self.glows.remove(&p);
        }
        self.generator.retain_columns(keep);

        // A chunk is generated if any of its neighbours is inside the view radius (so that
        // every visible chunk has all the neighbour data it needs for meshing). Rings of several
        // players may overlap; `work_step` skips a chunk that is already loaded.
        self.gen_queue.clear();
        let rings = self
            .others
            .iter()
            .map(|o| (o.x, o.z, OTHERS_RADIUS))
            .chain([(px, pz, self.view_radius)])
            .chain(self.observer.iter().map(|o| (o.x, o.z, 0)));
        for (cx, cz, radius) in rings {
            let r = radius + 1;
            for dz in -r..=r {
                for dx in -r..=r {
                    if ring_dist2(dx, dz, 1) > radius * radius {
                        continue;
                    }
                    for cy in 0..WORLD_HEIGHT_CHUNKS {
                        let p = IVec3::new(cx + dx, cy, cz + dz);
                        if !self.chunks.contains_key(&p) {
                            self.gen_queue.push(p);
                        }
                    }
                }
            }
        }
        let mut queued = FxHashSet::default();
        self.gen_queue.retain(|p| queued.insert(*p));
        sort_nearest_last(&mut self.gen_queue, self.focus, &self.others);
        self.mesh_queue_stale = true;
    }

    /// Collects dirty chunks that can be meshed now, farthest first (popped from the back).
    pub fn begin_work(&mut self) {
        self.light_budget = super::boxlight::LIGHTS_PER_FRAME;
        self.flush_settled();
        if !self.mesh_queue_stale && !self.holding() {
            return;
        }
        self.mesh_queue_stale = false;
        let Some((cx, cz)) = self.center else { return };
        let r2 = self.view_radius * self.view_radius;
        let mut q = std::mem::take(&mut self.mesh_queue);
        q.clear();
        q.extend(
            self.dirty
                .iter()
                .filter(|p| {
                    (ring_dist2(p.x - cx, p.z - cz, 0) <= r2 || self.observer.contains(&IVec3::new(p.x, 0, p.z)))
                        && self.neighbors_loaded(**p)
                })
                .copied(),
        );
        self.hold_for_liquid(&mut q);
        sort_nearest_last(&mut q, self.focus, &[]);
        self.mesh_queue = q;
    }

    /// Performs one unit of streaming work, nearest first. Returns false when idle.
    pub fn work_step(&mut self) -> bool {
        while self.gen_queue.last().is_some_and(|p| self.chunks.contains_key(p)) {
            self.gen_queue.pop();
        }
        while self.mesh_queue.last().is_some_and(|p| !self.dirty.contains(p)) {
            self.mesh_queue.pop();
        }
        let gen_next = self.gen_queue.last().map(|&p| nearest(self.focus, &self.others, p));
        let mesh_next = self.mesh_queue.last().map(|&p| priority(self.focus, p));
        let mesh = match (gen_next, mesh_next) {
            (None, None) => return self.relight_one(),
            (Some(g), Some(m)) => m <= g,
            (None, Some(_)) => true,
            (Some(_), None) => false,
        };
        if mesh {
            let p = *self.mesh_queue.last().expect("checked above");
            if !self.light_ahead(p) {
                self.mesh_queue.pop();
                self.remesh(p);
            }
        } else {
            let p = self.gen_queue.pop().expect("checked above");
            let chunk = self.saved.remove(&p).unwrap_or_else(|| self.generator.generate(p));
            self.chunks.insert(p, Entry { chunk, has_mesh: false });
            self.lit_pads.forget_around(p);
            let before = self.light_cache.len();
            self.light_cache.retain(|_, e| e.lit.is_some()); // what couldn't be lit may be now
            if self.light_cache.len() != before {
                self.light_version = self.light_version.wrapping_add(1);
            }
            self.dirty.insert(p);
            self.mesh_queue_stale = true;
        }
        true
    }

    /// True once everything within `radius` chunks of the player is generated and meshed.
    pub fn area_ready(&self, radius: i32) -> bool {
        let f = self.focus;
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                for cy in 0..WORLD_HEIGHT_CHUNKS {
                    let p = IVec3::new(f.x + dx, cy, f.z + dz);
                    if !self.chunks.contains_key(&p) || self.dirty.contains(&p) {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Whether the chunk of the block at `p` is on screen yet, so nobody stands on ground still to be drawn.
    pub fn drawn_at(&self, p: IVec3) -> bool {
        self.chunks.get(&super::chunk_of(p)).is_some_and(|e| e.has_mesh)
    }

    pub fn loaded_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn pending_count(&self) -> usize {
        self.gen_queue.len()
    }

    pub fn dirty_count(&self) -> usize {
        self.dirty.len()
    }

    fn neighbors_loaded(&self, p: IVec3) -> bool {
        for dz in -1..=1 {
            for y in (p.y - 1).max(0)..WORLD_HEIGHT_CHUNKS {
                for dx in -1..=1 {
                    if !self.chunks.contains_key(&IVec3::new(p.x + dx, y, p.z + dz)) {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Meshes `p` if all neighbours are present; emits a mesh event when the visible result changes.
    pub(super) fn remesh(&mut self, p: IVec3) -> bool {
        self.flush_near(p);
        self.growth_meshed(p);
        let Some(refs) = neighbourhood(&self.chunks, &self.air, &self.floor, p) else { return false };
        self.mesher.set_origin([p.x << CHUNK_SHIFT, p.y << CHUNK_SHIFT, p.z << CHUNK_SHIFT]);
        let lit = !Mesher::is_trivially_empty(&refs);
        let out = if !lit {
            self.mesher.mesh(&refs, &[], None)
        } else {
            let Some((above, count)) = chunks_above(&self.chunks, &self.air, p) else { return false };
            let origin = IVec3::new(p.x << CHUNK_SHIFT, p.y << CHUNK_SHIFT, p.z << CHUNK_SHIFT);
            let (above, leds) = (std::array::from_fn(|i| &above[i][..count]), &self.led_colours);
            let settled = !self.liquid_waits_over(p);
            self.lit_pads.light(p, settled, &mut self.lighting, |l| l.light_with_leds(&refs, &above, origin, leds));
            let biomes = self.generator.biomes(p.x, p.z);
            let cleared = self.cleared.rows(p.x, p.z);
            let (x0, z0) = (p.x << CHUNK_SHIFT, p.z << CHUNK_SHIFT);
            let cover = Cover { x0, z0, biomes: &biomes, cleared };
            let rgb: &[u16] = if self.lighting.has_rgb { &self.lighting.pad_rgb } else { &[] };
            self.mesher.mesh_rgb(&refs, &self.lighting.pad, rgb, Some(&cover))
        };
        self.dirty.remove(&p);
        if lit {
            self.offer_lit(p);
        }
        let entry = self.chunks.get_mut(&p).expect("centre chunk is loaded");
        match super::glows::scan(&entry.chunk, p) {
            g if g.is_empty() => self.glows.remove(&p),
            g => self.glows.insert(p, g),
        };
        let quads = out.opaque_quads
            + out.cutout_quads
            + out.liquid_quads
            + out.translucent_quads
            + out.shaped_opaque
            + out.shaped_cutout
            + out.shaped_translucent;
        if quads == 0 && !entry.has_mesh {
            return true;
        }
        entry.has_mesh = quads > 0;
        self.events.push_back(Event::Mesh(MeshData {
            pos: p,
            verts: out.verts,
            opaque_quads: out.opaque_quads,
            cutout_quads: out.cutout_quads,
            liquid_quads: out.liquid_quads,
            translucent_quads: out.translucent_quads,
            shaped: out.shaped,
            shaped_opaque: out.shaped_opaque,
            shaped_cutout: out.shaped_cutout,
            shaped_translucent: out.shaped_translucent,
            shaped_far: out.shaped_far,
        }));
        true
    }
}

#[cfg(test)]
impl World {
    /// Remeshes every loaded chunk holding a tree block (`block::is_tree`), for the tree meshing bench
    /// (`tests/forest_bench.rs`): how many chunks, their meshes and the seconds it took.
    pub(crate) fn remesh_trees(&mut self) -> (u32, Vec<super::MeshData>, f64) {
        let trees = |c: &Chunk| match c.dense() {
            Some(d) => d.iter().any(|&b| crate::block::is_tree(b)),
            None => crate::block::is_tree(c.get(0, 0, 0)),
        };
        let mut at: Vec<IVec3> = self.chunks.iter().filter(|(_, e)| trees(&e.chunk)).map(|(p, _)| *p).collect();
        at.sort_unstable_by_key(|p| (p.x, p.y, p.z));
        self.events.clear();
        let start = std::time::Instant::now();
        for &p in &at {
            self.remesh(p);
        }
        let secs = start.elapsed().as_secs_f64();
        let meshes =
            self.events.drain(..).filter_map(|e| if let Event::Mesh(m) = e { Some(m) } else { None }).collect();
        (at.len() as u32, meshes, secs)
    }
}

/// Every chunk holding a block within `r` blocks of `p` on each axis.
pub(super) fn chunks_around(p: IVec3, r: i32) -> Vec<IVec3> {
    let (lo, hi) = (super::chunk_of(p - IVec3::new(r, r, r)), super::chunk_of(p + IVec3::new(r, r, r)));
    let mut out = Vec::with_capacity(8);
    for z in lo.z..=hi.z {
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                out.push(IVec3::new(x, y, z));
            }
        }
    }
    out
}

/// The 27 chunks around `p` (`neighbor_index`), or `None` while one of them isn't loaded.
pub(super) fn neighbourhood<'a>(
    chunks: &'a FxHashMap<IVec3, Entry>,
    air: &'a Chunk,
    floor: &'a Chunk,
    p: IVec3,
) -> Option<[&'a Chunk; 27]> {
    let mut refs: [&Chunk; 27] = [air; 27];
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let q = p + IVec3::new(dx, dy, dz);
                refs[neighbor_index(dx, dy, dz)] = if q.y < 0 {
                    floor
                } else if q.y >= WORLD_HEIGHT_CHUNKS {
                    air
                } else {
                    &chunks.get(&q)?.chunk
                };
            }
        }
    }
    Some(refs)
}

/// The chunks above `p`'s neighbourhood, per column of it (for the sky light), and how many each column
/// holds; `None` while one of them isn't loaded.
pub(super) fn chunks_above<'a>(
    chunks: &'a FxHashMap<IVec3, Entry>,
    air: &'a Chunk,
    p: IVec3,
) -> Option<([[&'a Chunk; WORLD_HEIGHT_CHUNKS as usize]; 9], usize)> {
    let mut above = [[air; WORLD_HEIGHT_CHUNKS as usize]; 9];
    let first = (p.y + 2).max(0);
    let count = (WORLD_HEIGHT_CHUNKS - first).max(0) as usize;
    for (i, column) in above.iter_mut().enumerate() {
        let (dx, dz) = (i as i32 % 3 - 1, i as i32 / 3 - 1);
        for (k, slot) in column[..count].iter_mut().enumerate() {
            *slot = &chunks.get(&IVec3::new(p.x + dx, first + k as i32, p.z + dz))?.chunk;
        }
    }
    Some((above, count))
}

/// The chunk a player at `p` stands in, its height clamped into the world.
fn focus_of(p: Vec3) -> IVec3 {
    let b = p.floor();
    IVec3::new(b.x >> CHUNK_SHIFT, (b.y >> CHUNK_SHIFT).clamp(0, WORLD_HEIGHT_CHUNKS - 1), b.z >> CHUNK_SHIFT)
}

/// Squared horizontal distance in chunks, after shrinking each axis by `shrink` chunks.
#[inline]
fn ring_dist2(dx: i32, dz: i32, shrink: i32) -> i32 {
    let ax = (dx.abs() - shrink).max(0);
    let az = (dz.abs() - shrink).max(0);
    ax * ax + az * az
}

#[inline]
fn priority(focus: IVec3, p: IVec3) -> i32 {
    let d = p - focus;
    d.x * d.x + d.z * d.z + d.y * d.y
}

/// Sorts a work queue so the chunk nearest a player comes last (popped first). The one sort both
/// queues share: each distinct sort closure adds 5–9 KB of wasm.
fn sort_nearest_last(queue: &mut [IVec3], focus: IVec3, others: &[IVec3]) {
    queue.sort_unstable_by_key(|&p| std::cmp::Reverse(nearest(focus, others, p)));
}

/// `priority` to the nearest player: the local one at `focus` or one of the `others`. Kept out of line:
/// inlined into the sort's comparisons it costs about 9 KB of wasm.
#[inline(never)]
fn nearest(focus: IVec3, others: &[IVec3], p: IVec3) -> i32 {
    others.iter().fold(priority(focus, p), |d, &o| d.min(priority(o, p)))
}
