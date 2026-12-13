//! The town depot (step 13.1, tech Settlements) as a spec row: a 3×3×2 warehouse that belts on its back and sides fill.
//! It holds what it is given like a silo (`Pick::Depot`), but only what its town wants (`Processor::wants`, set each
//! tick by `Sim::sync_depots`); belts never empty its store (`out`), its town uses it up (`settlements/run.rs`, through
//! `depot_store`). Placed at a fitting site it founds a town (`settlements/`, checked in `action/multiblock.rs`).
//!
//! The town's perk (step 13.4, `settlements/perks/`) has buffers of its own, so it never crowds the store: what the
//! perk takes in (a `Want` with `perk` set) waits in `input`, and what it gives waits in `side`, which belts take from
//! at the front (the byproduct port) and the player by hand. Saves before version 52 had neither.
//! The look is a placeholder from existing textures (`docs/ART_HANDOVER.md` has the request).

use crate::block::{tex, TOWN_DEPOT};
use crate::item::{stack_size, ItemId};
use crate::math::IVec3;
use crate::wood;

use super::super::buffer::Buffer;
use super::super::footprint::{Footprint, Port, Role, Side, Which};
use super::super::Factory;
use super::model::{leaned, part, Look, Part};
use super::specs::{Energy, Pick, ProcessSpec, ProcessTier};
use super::{Extra, Processor};

/// Stacks a depot's store holds.
const SLOTS: usize = 24;
/// Stacks for what its perk takes in, and for what it gives.
const PERK_SLOTS: usize = 8;

const IN: Role = Role::In;

/// One good a depot takes in, up to `cap` held: for its town's store, or (`perk`) for its perk. A `bonus` good (food,
/// wool: never asked for) takes only the store's slots its town's own goods leave free, so it can never stall a town.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Want {
    pub item: ItemId,
    pub cap: u32,
    pub perk: bool,
    pub bonus: bool,
}

pub const DEPOT_SPEC: ProcessSpec = ProcessSpec {
    block: TOWN_DEPOT,
    categories: &[],
    pick: Pick::Depot,
    buffers: [PERK_SLOTS, 0, SLOTS],
    side: PERK_SLOTS,
    tiers: &[ProcessTier { energy: Energy::Recipe, speed: 1000, fuel: 0, power: 0 }],
    footprint: Footprint {
        size: [3, 3, 2],
        ports: &[
            Port { side: Side::Front, role: Role::Side, cell: Which::All },
            Port { side: Side::Back, role: IN, cell: Which::All },
            Port { side: Side::Left, role: IN, cell: Which::All },
            Port { side: Side::Right, role: IN, cell: Which::All },
        ],
    },
    verb: "Receiving",
    products: "goods",
    waiting: "",
    map_colour: 0xd08a4a,
    compute: 0,
    parts: &DEPOT_PARTS,
};

impl Factory {
    /// The store of the depot (or elevator anchor: any `Pick::Depot`) anchored at `pos`, for its town (or the elevator)
    /// to use up; `None` when none stands there.
    pub fn depot_store(&mut self, pos: IVec3) -> Option<&mut Buffer> {
        let p = self.processors.iter_mut().find(|p| p.pos == pos && p.spec.pick == Pick::Depot)?;
        Some(&mut p.out)
    }

    /// What the depot anchored at `pos` holds, for the readout.
    pub fn depot_held(&self, pos: IVec3) -> Option<&Buffer> {
        let p = self.processors.iter().find(|p| p.pos == pos && p.spec.pick == Pick::Depot)?;
        Some(&p.out)
    }

    /// What the perk of the depot anchored at `pos` has taken in, and where it puts what it gives.
    pub fn depot_perk(&mut self, pos: IVec3) -> Option<(&mut Buffer, &mut Buffer)> {
        let p = self.processors.iter_mut().find(|p| p.pos == pos && p.spec.pick == Pick::Depot)?;
        Some((&mut p.input, &mut p.side))
    }

    /// Sets what the depot anchored at `pos` takes in (its town's goods) and up to how many it holds of each.
    pub fn set_depot_wants(&mut self, pos: IVec3, wants: Vec<Want>) {
        let depot = self.processors.iter_mut().find(|p| p.pos == pos && p.spec.pick == Pick::Depot);
        if let Some(Extra::Depot { wants: held }) = depot.map(|p| &mut p.extra) {
            *held = wants;
        }
    }
}

impl Processor {
    /// How many of `item` a depot takes now: up to its want's cap, in the buffer the want names.
    pub(super) fn depot_room(&self, item: ItemId) -> u32 {
        let Extra::Depot { wants } = &self.extra else { return 0 };
        let Some(w) = wants.iter().find(|w| wood::like(item, w.item)) else { return 0 };
        let buf = if w.perk { &self.input } else { &self.out };
        let room = w.cap.saturating_sub(buf.count_like(w.item)).min(buf.space_for(item));
        if !w.bonus {
            return room;
        }
        // Empty slots the town's own goods still need, up to their caps, are kept for them.
        let stack = stack_size(item);
        let empty = buf.empty_slots();
        let own = buf.space_for(item).saturating_sub(empty * stack);
        let kept: u32 = (wants.iter().filter(|o| !o.perk && !o.bonus))
            .map(|o| o.cap.saturating_sub(buf.count_like(o.item)).div_ceil(stack_size(o.item)))
            .sum();
        room.min(own + empty.saturating_sub(kept) * stack)
    }

    /// Whether `item` goes to the depot's perk (`input`) rather than its store.
    pub(super) fn for_perk(&self, item: ItemId) -> bool {
        matches!(&self.extra, Extra::Depot { wants } if wants.iter().any(|w| wood::like(item, w.item) && w.perk))
    }
}

/// Whether a saved processor of `spec` is a depot from before the perks (save 52), saved without their buffers.
pub(super) fn before_perks(spec: &ProcessSpec, version: u32) -> bool {
    spec.block == TOWN_DEPOT && version < 52
}

const BRICK: Look = Look::Tex([tex::STONE_BRICKS; 3]);
const WOOD: Look = Look::Tex([tex::PLANKS; 3]);
const ROOF: Look = Look::Tex([tex::TURQUOISE_TILES, tex::FRAME, tex::FRAME]);
const PANE: Look = Look::Tex([tex::CAB_GLASS; 3]);

/// A stone-brick plinth, plank walls under a pitched tiled roof, a shutter and two windows on the front.
const DEPOT_PARTS: [Part; 14] = [
    part([0.0, -0.85, 0.0], [2.96, 0.3, 2.96], BRICK),
    part([0.0, -0.2, 0.0], [2.56, 1.0, 2.36], WOOD),
    part([0.0, 0.41, 0.0], [2.55, 0.22, 1.66], WOOD),
    part([0.0, 0.60, 0.0], [2.54, 0.16, 0.82], WOOD),
    leaned([0.0, 0.53, 0.69], [2.97, 0.12, 1.55], ROOF, 0.0, 0.37),
    leaned([0.0, 0.53, -0.69], [2.97, 0.12, 1.55], ROOF, 0.0, -0.37),
    part([0.0, 0.83, 0.0], [2.99, 0.13, 0.18], Look::Tex([tex::MAT_BRASS; 3])),
    part([0.0, -0.31, 1.20], [0.92, 0.74, 0.10], Look::Tex([tex::FRAME, tex::TOWER_SIDE, tex::FRAME])),
    part([-0.88, -0.08, 1.19], [0.48, 0.40, 0.06], PANE),
    part([0.88, -0.08, 1.19], [0.48, 0.40, 0.06], PANE),
    part([-1.21, -0.2, 1.20], [0.13, 1.02, 0.14], Look::Tex([tex::LOG_SIDE; 3])),
    part([1.21, -0.2, 1.20], [0.13, 1.02, 0.14], Look::Tex([tex::LOG_SIDE; 3])),
    leaned([0.0, 0.14, 1.31], [1.28, 0.08, 0.36], Look::Tex([tex::MAT_EMBER; 3]), 0.0, 0.24),
    part([0.94, -0.49, 1.33], [0.32, 0.39, 0.26], Look::Tex([tex::PLANKS; 3])),
];
