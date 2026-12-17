//! Ghosts: blocks and machines the player has planned but not built (core state, saved since version 26,
//! so co-op peers share them and construction drones can build them: Milestone 7).
//!
//! A ghost names an anchor cell, a block, a facing and a tier. Placing a ghost (`Action::PlaceGhost`) costs
//! nothing: it takes the block from the item in a slot and needs every cell it would occupy free. Building
//! the block for real on a ghost's anchor (`Sim::place_block`) uses the ghost's facing and clears the
//! ghost; `Action::RemoveGhost` clears one by hand. Ghosts never block anything: the world is untouched
//! until something is built.
//!
//! Invariants: kept sorted by anchor (so the state bytes are canonical), at most [`MAX_GHOSTS`], at most
//! one per anchor. A multi-block machine's ghost covers its footprint (`covers`).
//!
//! A ghost can carry how its piece is to be set up (`factory::Setup`: recipe, wires, shape; `Action::SetGhost`), and
//! `build.rs` puts it up for real with that. `Action::BuildGhost` (X, aimed by `ghost_build.rs`) builds one from the pack.
//! The hands that plant ghosts and the outlines that draw them are presentation (`ghost_mode.rs`).

use crate::block::{self, BlockId};
use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::{self, footprint, tiers, Setup};
use crate::item::ItemId;
use crate::math::IVec3;
use crate::sim::{PlayerId, Sim};

mod build;

/// Ghosts one world can hold.
pub const MAX_GHOSTS: usize = 4096;
/// Setups one ghost can carry (a filter's picks, a box's kept slots).
const MAX_SETUPS: usize = 80;
/// No footprint reaches further than this from its anchor, along any axis.
const REACH: i32 = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ghost {
    pub pos: IVec3,
    pub block: BlockId,
    pub facing: u8,
    pub tier: u8,
}

impl Ghost {
    /// Every cell the ghost covers, the anchor first.
    pub fn cells(&self) -> Vec<IVec3> {
        footprint::of(self.block)
            .map_or_else(|| vec![self.pos], |f| f.cells(self.pos, footprint::layout_dir(self.block, self.facing)))
    }

    /// The item that builds it (a tiered machine's tier item).
    pub fn item(&self) -> ItemId {
        tiers::item_of(self.block, self.tier).unwrap_or(ItemId::block(self.block))
    }

    fn key(&self) -> (i32, i32, i32) {
        key(self.pos)
    }
}

fn key(p: IVec3) -> (i32, i32, i32) {
    (p.x, p.y, p.z)
}

#[derive(Default, Clone, PartialEq, Debug)]
pub struct Ghosts {
    list: Vec<Ghost>,
    /// How ghosts are to be set up: by anchor like the list, a ghost's own in the order to apply them.
    setups: Vec<(IVec3, Setup)>,
    /// Plans are built with exactly the Mk they name; otherwise any Mk will do, the closest first (`build.rs`).
    pub exact: bool,
}

impl Ghosts {
    pub fn iter(&self) -> impl Iterator<Item = &Ghost> {
        self.list.iter()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// The ghost whose cells include `cell`.
    pub fn covering(&self, cell: IVec3) -> Option<&Ghost> {
        let near = |g: &Ghost| (g.pos.x - cell.x).abs().max((g.pos.z - cell.z).abs()) <= REACH;
        self.list
            .iter()
            .find(|g| g.pos == cell || near(g) && footprint::of(g.block).is_some() && g.cells().contains(&cell))
    }

    /// How the ghost anchored at `pos` is to be set up.
    pub fn setups_of(&self, pos: IVec3) -> impl Iterator<Item = Setup> + '_ {
        let from = self.setups.partition_point(|s| key(s.0) < key(pos));
        self.setups[from..].iter().take_while(move |s| s.0 == pos).map(|s| s.1)
    }

    /// Adds a setup to the ghost anchored at `pos`; nothing when there is none (or it has its fill).
    pub fn add_setup(&mut self, pos: IVec3, setup: Setup) {
        let planned =
            self.list.binary_search_by_key(&key(pos), Ghost::key).is_ok_and(|i| self.list[i].block != block::AIR);
        let from = self.setups.partition_point(|s| key(s.0) <= key(pos));
        if planned && self.setups_of(pos).count() < MAX_SETUPS && !self.setups_of(pos).any(|s| s == setup) {
            self.setups.insert(from, (pos, setup));
        }
    }

    /// Adds `g`, replacing any ghost with the same anchor and its setups. False when the world is at [`MAX_GHOSTS`].
    pub fn set(&mut self, g: Ghost) -> bool {
        self.setups.retain(|s| s.0 != g.pos);
        match self.list.binary_search_by_key(&g.key(), Ghost::key) {
            Ok(i) => self.list[i] = g,
            Err(_) if self.list.len() >= MAX_GHOSTS => return false,
            Err(i) => self.list.insert(i, g),
        }
        true
    }

    /// Removes the ghost covering `cell`; false when there is none.
    pub fn remove_at(&mut self, cell: IVec3) -> bool {
        let Some(g) = self.covering(cell).copied() else { return false };
        if let Some(p) = self.pass_plan(&g).filter(|_| matches!(g.block, block::UNDERPASS_IN | block::UNDERPASS_OUT)) {
            self.drop_at(if g.pos == p.entry { p.exit } else { p.entry });
        }
        self.drop_at(g.pos);
        true
    }

    /// Clears the ghost of `block` anchored at `pos` (it has been built); false when there is none.
    pub fn built(&mut self, pos: IVec3, block: BlockId) -> bool {
        let there = self.at(pos, block).is_some();
        if there {
            self.drop_at(pos);
        }
        there
    }

    fn drop_at(&mut self, anchor: IVec3) {
        self.list.retain(|g| g.pos != anchor);
        self.setups.retain(|s| s.0 != anchor);
    }

    pub fn write_state(&self, w: &mut ByteWriter) {
        w.count(self.list.len());
        for g in &self.list {
            w.ivec3(g.pos);
            w.block(g.block);
            w.u8(g.facing);
            w.u8(g.tier);
        }
    }

    /// How the ghosts are to be set up, which ends the core (before save 104 a ghost was only its block).
    pub fn write_setups(&self, w: &mut ByteWriter) {
        w.bool(self.exact);
        w.count(self.setups.len());
        for (pos, s) in &self.setups {
            w.ivec3(*pos);
            s.write(w);
        }
    }

    pub fn read_setups(&mut self, r: &mut ByteReader) -> Option<()> {
        self.exact = r.bool()?;
        for _ in 0..r.count()? {
            let (pos, s) = (r.ivec3()?, Setup::read(r)?);
            let known = self.list.binary_search_by_key(&key(pos), Ghost::key).is_ok();
            if !known || self.setups.last().is_some_and(|l| key(l.0) > key(pos)) {
                return None;
            }
            self.setups.push((pos, s));
        }
        Some(())
    }

    pub fn read_state(r: &mut ByteReader) -> Option<Ghosts> {
        let n = r.count()?;
        if n > MAX_GHOSTS {
            return None;
        }
        let mut ghosts = Ghosts::default();
        for _ in 0..n {
            let g = Ghost { pos: r.ivec3()?, block: r.block()?, facing: r.u8()?, tier: r.u8()? };
            // Damage: a ghost out of order or twice, or a facing that is not a quarter turn (plus a flat belt's bend).
            if g.facing != factory::clean_facing(g.block, g.facing)
                || ghosts.list.last().is_some_and(|l| l.key() >= g.key())
            {
                return None;
            }
            ghosts.list.push(g);
        }
        Some(ghosts)
    }

    /// The ghost of `block` anchored at `pos`.
    pub fn at(&self, pos: IVec3, block: BlockId) -> Option<&Ghost> {
        let i = self.list.binary_search_by_key(&key(pos), Ghost::key).ok()?;
        Some(&self.list[i]).filter(|g| g.block == block)
    }
}

/// What building `ghosts` needs: the items and how many of each, most needed first (tear-down marks need nothing).
/// Unless the Mk must be `exact`, a family is one row under its most wanted Mk.
pub fn needs_of(ghosts: &[Ghost], exact: bool) -> Vec<(ItemId, u32)> {
    let mut out: Vec<(ItemId, u32)> = Vec::new();
    for g in ghosts.iter().filter(|g| g.block != block::AIR) {
        match out.iter_mut().find(|r| r.0 == g.item()) {
            Some(row) => row.1 += 1,
            None => out.push((g.item(), 1)),
        }
    }
    for (item, n) in &mut out {
        if matches!(item.places(), Some(block::UNDERPASS_IN | block::UNDERPASS_OUT)) {
            *n = n.div_ceil(2);
        }
    }
    let by_need = |&(item, n): &(ItemId, u32)| (u32::MAX - n, item.0);
    crate::math::sort_small_by_key(&mut out, by_need);
    if !exact {
        let family = |i: ItemId| tiers::placed_by(i).map(|f| f.0);
        let mut merged: Vec<(ItemId, u32)> = Vec::new();
        for (item, n) in out {
            match merged.iter_mut().find(|r| family(item).is_some() && family(r.0) == family(item)) {
                Some(row) => row.1 += n,
                None => merged.push((item, n)),
            }
        }
        crate::math::sort_small_by_key(&mut merged, by_need);
        out = merged;
    }
    out
}

impl Sim {
    /// Plants a ghost of the block the item in `slot` places, at `pos` facing `facing`, without using
    /// the item. Nothing happens if the slot is empty or holds no block, a cell it would take is solid
    /// or held by a machine, or the world is full of ghosts.
    pub(crate) fn place_ghost(&mut self, player: PlayerId, pos: IVec3, slot: u8, facing: u8) {
        let Some(Some(core)) = self.players.get(player.0 as usize) else { return };
        let Some(stack) = core.inventory.slots.get(slot as usize).copied() else { return };
        let Some(block) = stack.item.places().filter(|_| !stack.is_empty()) else { return };
        let tier = tiers::placed_by(stack.item).map_or(0, |(_, t)| t);
        self.plant_ghost(pos, block, facing, tier);
    }

    /// Marks the block at `pos` (a multi-block machine by its anchor) for tear-down by drones: a ghost of air.
    /// Nothing happens if there is nothing breakable there or the world is full of ghosts.
    pub(crate) fn mark_removal(&mut self, pos: IVec3) {
        let at = self.factory.footprint_at(pos).map_or(pos, |f| f.0);
        let id = self.world.block_anywhere_or_generate(at);
        if id != block::AIR && block::def(id).break_time >= 0.0 {
            self.ghosts.set(Ghost { pos: at, block: block::AIR, facing: 0, tier: 0 });
        }
    }

    /// Plants a ghost of `block` outright (what a stamped blueprint does). Nothing happens for air, a tier
    /// the block has no item for, a cell it would take being solid or held by a machine, or a full world. A dock
    /// is a piece of rail: its ghost goes only onto a rail node a dock fits now (`DockFit`), and nowhere else.
    pub(crate) fn plant_ghost(&mut self, pos: IVec3, block: BlockId, facing: u8, tier: u8) {
        let ghost = Ghost { pos, block, facing: factory::clean_facing(block, facing), tier };
        let valid = block != block::AIR && (tier == 0 || tiers::item_of(block, tier).is_some());
        if valid && self.ghost_fits(&ghost) {
            self.ghosts.set(ghost);
        }
    }
}

#[cfg(test)]
mod tests;
