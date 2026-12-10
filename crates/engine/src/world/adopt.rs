//! Co-op resync (`net/snapshot.rs`): a world just read from a host's snapshot takes over the old world's render cache,
//! so nothing streams in again. Render cache only; the blocks are the snapshot's.

use crate::math::IVec3;

use super::World;

impl World {
    /// Co-op resync: this world, just read from a host's snapshot, takes over `old`'s render cache
    /// (loaded chunks, queues, pending renderer events), so nothing streams in again. A loaded chunk
    /// whose blocks differ from this world's is replaced and remeshed with its neighbours; the rest
    /// keep their meshes.
    pub fn adopt_loaded(&mut self, old: World) {
        let layers_changed = old.generator.layers() != self.generator.layers();
        let World { chunks, dirty, gen_queue, center, focus, others, observer, view_radius, events, cleared, .. } = old;
        (self.dirty, self.gen_queue, self.center, self.focus) = (dirty, gen_queue, center, focus);
        (self.others, self.view_radius, self.events) = (others, view_radius, events);
        self.observer = observer;
        self.light_cache.clear();
        self.light_version = self.light_version.wrapping_add(1);
        self.lit_pads.forget_all();
        let mut changed = Vec::new();
        for (p, mut e) in chunks {
            let fresh = match self.saved.remove(&p) {
                Some(chunk) => Some(chunk),
                None if e.chunk.modified || layers_changed => Some(self.generator.generate(p)),
                None => None,
            };
            if let Some(chunk) = fresh {
                if !chunk.same_blocks(&e.chunk) {
                    changed.push(p);
                }
                e.chunk = chunk;
            }
            self.chunks.insert(p, e);
        }
        self.dirty_around_chunks(&changed);
        // A loaded chunk column whose cleared cover differs from the host's redraws its plants.
        let redraw: Vec<IVec3> =
            self.chunks.keys().filter(|p| cleared.rows(p.x, p.z) != self.cleared.rows(p.x, p.z)).copied().collect();
        self.dirty.extend(redraw);
        self.mesh_queue_stale = true;
    }
}
