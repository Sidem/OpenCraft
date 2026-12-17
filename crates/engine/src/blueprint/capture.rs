//! Reading what stands in the world as blueprint pieces (read-only): a machine with everything it was set up with
//! (`factory/setup.rs`), a sign, or a building block with its shape and paint. Wires between two copied pieces are
//! copied; a pole wired to something left outside is remembered as the copy's way in for power (`Setup::Feed`).
//!
//! Not copied: the ground and other natural blocks (a placed dirt block cannot be told from a natural one), trees, a
//! town's own buildings, tracks between rail nodes, signal wires to a logic bench's posts, what machines and boxes hold, and the words on signs.
//! To copy another kind of fixture: an arm in [`Sim::fixture_at`].

use crate::block::{self, mine_kind, BlockId, MineKind, LADDER, LED, LED_STEPS, ROPE, SIGN, STREET, TORCH};
use crate::factory::{face_of, machine, Kind, Setup, DIRS};
use crate::item::ItemId;
use crate::math::IVec3;
use crate::shape;
use crate::sim::Sim;

use super::{bounds, Blueprint, Entry};

const UP: IVec3 = IVec3::new(0, 1, 0);
/// Signal wires leading away that a copied piece keeps (a blueprint's piece may carry only so many setups).
const MAX_LEADS: usize = 40;

/// Whether `block` stands a way round, so its facing means something (a box or a plain block has none).
pub(super) fn turns(block: BlockId) -> bool {
    match machine(block) {
        Some(m) => !matches!(
            m.kind,
            Kind::Miner | Kind::Storage | Kind::Generator | Kind::Pole | Kind::Lab | Kind::Rail | Kind::Node
        ),
        None => block::is_door(block) || matches!(block, LADDER | SIGN | STREET),
    }
}

impl Blueprint {
    /// Copies what stands in the box between corners `a` and `b`, trimmed to it. `Err` says why not.
    pub fn copy(sim: &Sim, a: IVec3, b: IVec3, name: String) -> Result<Blueprint, &'static str> {
        let (lo, hi) = bounds([a, b].into_iter()).unwrap_or((a, b));
        let mut pieces = sim.pieces_in(lo, hi);
        sim.copy_pass_partners(&mut pieces);
        sim.copy_wires(&mut pieces);
        Blueprint::of(pieces, name)
    }

    /// Copies the pieces anchored at `anchors`.
    pub fn copy_of(sim: &Sim, anchors: &[IVec3]) -> Result<Blueprint, &'static str> {
        let mut pieces = anchors.iter().filter_map(|&a| sim.piece_at(a)).collect::<Vec<_>>();
        sim.copy_pass_partners(&mut pieces);
        sim.copy_wires(&mut pieces);
        Blueprint::of(pieces, String::new())
    }
}

impl Sim {
    /// Every piece in the box, a machine as soon as one of its cells is (`off` is left as the world's cell).
    pub(crate) fn pieces_in(&self, lo: IVec3, hi: IVec3) -> Vec<Entry> {
        let inside =
            |c: IVec3| (lo.x..=hi.x).contains(&c.x) && (lo.y..=hi.y).contains(&c.y) && (lo.z..=hi.z).contains(&c.z);
        let mut out = Vec::new();
        // Anchors outside the box already taken: a machine that reaches in is met once per cell.
        let mut reaching: Vec<IVec3> = Vec::new();
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                for x in lo.x..=hi.x {
                    let cell = IVec3::new(x, y, z);
                    let anchor = self.factory.footprint_at(cell).map_or(cell, |f| f.0);
                    if anchor != cell {
                        if inside(anchor) || reaching.contains(&anchor) {
                            continue;
                        }
                        reaching.push(anchor);
                    }
                    out.extend(self.piece_at(anchor));
                }
            }
        }
        out
    }

    /// Whether something a copy takes stands at `cell` (any cell of it).
    pub(crate) fn copyable(&self, cell: IVec3) -> bool {
        self.factory.occupies(cell) || self.piece_at(cell).is_some()
    }

    /// What a copy takes at `cell` (`off` is left as the cell): the piece anchored there, if any.
    pub(crate) fn piece_at(&self, cell: IVec3) -> Option<Entry> {
        if let Some((facing, tier)) = self.factory.placed_as(cell) {
            let id = self.world.block_anywhere(cell)?;
            let (block, tier) = self.factory.tiered_at(cell).unwrap_or((id, tier));
            return Some(Entry { off: cell, block, facing, tier, setup: self.factory.setup_of(cell) });
        }
        if let Some(s) = self.signs.list.iter().find(|s| s.pos == cell) {
            let block = self.world.block_anywhere(cell)?;
            return Some(Entry { off: cell, block, facing: s.dir, tier: 0, setup: Vec::new() });
        }
        self.fixture_at(cell).filter(|_| !self.settlements.in_plot(cell))
    }

    /// A building block or fixture: what a player placed that is no machine.
    fn fixture_at(&self, cell: IVec3) -> Option<Entry> {
        let id = self.world.block_anywhere(cell).filter(|&id| mine_kind(id) == MineKind::Built)?;
        let worn = self.world.shape_anywhere(cell);
        let piece = |block, facing, setup| Some(Entry { off: cell, block, facing, tier: 0, setup });
        let against = |d: IVec3| face_of(d).map(Setup::Against).into_iter().collect::<Vec<_>>();
        if let Some((dir, upper)) = shape::door_part(worn) {
            let closed = if block::is_closed_door(id) { id } else { block::toggled(id)? };
            return (!upper).then(|| piece(closed, (dir + 2) & 3, Vec::new())).flatten();
        }
        if let Some(dir) = shape::ladder_dir(worn) {
            return piece(id, dir, against(DIRS[dir as usize]));
        }
        if let Some(dir) = block::wall_torch_dir(id) {
            return piece(TORCH, 0, against(DIRS[dir as usize]));
        }
        // A street lamp is built from its foot up: three posts, then the head.
        if let Some(dir) = (0..4).find(|&d| block::street_post(d) == id) {
            let foot = self.world.block_anywhere(cell - UP).is_none_or(|b| !block::is_street(b));
            return foot.then(|| piece(STREET, dir, Vec::new())).flatten();
        }
        if id == STREET {
            return None;
        }
        if let Some(step) = LED_STEPS.iter().position(|&s| s == id) {
            return piece(LED, 0, vec![Setup::Led { step: step as u8, rgb: self.leds.colour(cell) }]);
        }
        if ItemId::block(id).places() != Some(id) || matches!(id, ROPE | SIGN) {
            return None;
        }
        let paint = self.world.paint_anywhere(cell);
        let mut setup = Vec::new();
        if worn != shape::FULL {
            setup.push(Setup::Shape(worn));
        }
        if paint != 0 {
            setup.push(Setup::Paint(paint));
        }
        piece(id, 0, setup)
    }

    /// Like multi-cell machines, a copied underpass includes its complete pair.
    fn copy_pass_partners(&self, pieces: &mut Vec<Entry>) {
        let partners: Vec<_> = pieces.iter().filter_map(|e| self.factory.pass_partner(e.off)).collect();
        for p in partners {
            if !pieces.iter().any(|e| e.off == p) {
                pieces.extend(self.piece_at(p));
            }
        }
    }

    /// Adds the wires between `pieces` (their `off` still the world's cells) and marks each way power came in.
    pub(crate) fn copy_wires(&self, pieces: &mut [Entry]) {
        let anchors: Vec<IVec3> = pieces.iter().map(|e| e.off).collect();
        let mut feeds = 0;
        for e in pieces.iter_mut() {
            let mut outside = false;
            for to in self.factory.wires_of(e.off) {
                let inside = anchors.contains(&to);
                outside |= !inside && self.factory.pole_slots(to).is_some();
                if inside {
                    e.setup.push(Setup::Wire(to - e.off));
                }
            }
            let (to, from) = self.factory.signals_of(e.off);
            let near = |c: &IVec3| anchors.contains(c);
            e.setup.extend(to.into_iter().filter(near).take(MAX_LEADS).map(|c| Setup::SignalTo(c - e.off)));
            e.setup.extend(from.into_iter().filter(near).map(|c| Setup::SignalFrom(c - e.off)));
            if outside && self.factory.pole_slots(e.off).is_some() {
                e.setup.push(Setup::Feed);
                feeds += 1;
            }
        }
        // A whole grid copied with no wire leading out: its first pole is the way in.
        if feeds == 0 {
            if let Some(e) = pieces.iter_mut().find(|e| self.factory.pole_slots(e.off).is_some()) {
                e.setup.push(Setup::Feed);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
