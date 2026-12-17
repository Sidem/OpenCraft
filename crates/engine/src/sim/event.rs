//! What the core reports outward (`SimEvent`): pushed into `Sim::events` during a tick, drained by `Game::handle_sim_events`
//! (`events.rs`) every tick. To tell the game about something new: a variant here and its arm there.

use crate::block::BlockId;
use crate::item::ItemId;
use crate::math::{IVec3, Vec3};

use super::PlayerId;

/// Something that happened in the core that the authority or the view reacts to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SimEvent {
    /// A miner is drawing ore; `pos` is the block it drills. Sent every `MINER_PULSE_TICKS`.
    MinerWorking {
        pos: IVec3,
    },
    BlockBroken {
        player: PlayerId,
        pos: IVec3,
        block: BlockId,
    },
    /// A block was placed, or the machine there upgraded in place (`block` is its family's).
    BlockPlaced {
        player: PlayerId,
        pos: IVec3,
        block: BlockId,
    },
    /// A door at `pos` swung to `block` (its new state: `doors.rs`).
    DoorMoved {
        pos: IVec3,
        block: BlockId,
    },
    /// Items entered a player's inventory from the world (a pickup, harvest, catch, or machine output).
    Gained {
        player: PlayerId,
        item: ItemId,
        count: u32,
    },
    /// Items moved from a storage box into a player's inventory (toasts & sounds without awarding production codex
    /// achievements from preloaded starter stock).
    Taken {
        player: PlayerId,
        item: ItemId,
        count: u32,
    },
    /// A player crafted `count` of `item` (some may have been thrown for lack of room).
    Crafted {
        player: PlayerId,
        item: ItemId,
        count: u32,
    },
    /// A swing at a grown tree landed at `pos`: on its mark or not, and whether it brought the tree down.
    Chopped {
        player: PlayerId,
        pos: Vec3,
        struck: bool,
        felled: bool,
    },
    /// Loose items to spawn at `pos` with velocity `vel` (a broken block's drops).
    Dropped {
        pos: Vec3,
        vel: Vec3,
        item: ItemId,
        count: u32,
    },
    /// A player broke a deposit's ore block by hand: they keep `kept` ore and `lost` units of the deposit are gone.
    HandMined {
        player: PlayerId,
        ore: BlockId,
        kept: u32,
        lost: u32,
    },
    /// The space elevator anchored at `pos` finished its `built`th section (`elevator/`).
    ElevatorRose {
        pos: IVec3,
        built: u8,
    },
    /// A launch site's rocket went up with a satellite (`item`); `pos` is the site's anchor.
    Launched {
        pos: IVec3,
        item: ItemId,
    },
    /// The pod launcher at `pos` sent a drop pod up.
    PodSent {
        pos: IVec3,
    },
    /// A drop pod touched down on the landing pad at `pos` (its cargo lands as the pad has room).
    PodLanded {
        pos: IVec3,
    },
    /// A leaf decayed (block timers): it is gone (a sapling it left comes as a `Dropped`).
    LeafDecayed {
        pos: IVec3,
    },
    /// The sapling at `pos` grew into a tree.
    TreeGrew {
        pos: IVec3,
    },
    /// A quarry dug the `block` at `pos` (its drop went into the quarry).
    QuarryDug {
        pos: IVec3,
        block: BlockId,
    },
    /// A machine made `count` of `item` (a miner's ore, a quarry's block, a finished batch, byproducts included),
    /// for the production graphs (`analytics/`).
    Produced {
        item: ItemId,
        count: u32,
    },
    /// A machine used up `count` of `item` (a batch's inputs, burned fuel, research packs), for the graphs.
    Consumed {
        item: ItemId,
        count: u32,
    },
    /// A player's personal drone could not do what it was told, and why (`helpers/drone/`; `item` may be none).
    DroneNote {
        player: PlayerId,
        note: crate::helpers::drone::Note,
        item: ItemId,
    },
    /// Loose items to throw out in front of a player (dropping, or no room in the inventory).
    Thrown {
        player: PlayerId,
        item: ItemId,
        count: u32,
    },
    /// A player picks up loose item `id` by hand (`pickup.rs`): the authority pulls it to them.
    Grab {
        player: PlayerId,
        id: u32,
    },
    /// The world's `deposits` generator layer upgraded in place (`Action::UpgradeDeposits`).
    DepositsUpgraded,
    /// A grown tree caught fire (`sim/fire/blaze.rs`).
    FireIgnited {
        pos: IVec3,
    },
    /// A burning tree finished collapsing to charcoal (`sim/fire/blaze.rs`).
    TreeBurned {
        pos: IVec3,
    },
    /// A player fired a flamethrower burst from `origin` along unit vector `dir` (`sim/fire/`).
    Flamed {
        player: PlayerId,
        origin: Vec3,
        dir: Vec3,
    },
    /// A Pallet Jack or Electric Forklift was placed, boarded, parked, lifted or set down a box (`lifters/`).
    LifterMoved {
        player: PlayerId,
        pos: IVec3,
        tier: u8,
        lifted: bool,
    },
    /// A logic bench's circuit passed puzzle `puzzle` with `parts` sensors in it (`factory/process/bench/`).
    PuzzleSolved {
        puzzle: u8,
        parts: u8,
    },
    /// A sensor other than a switch turned something on: a machine it faces or is wired to, or a breaker.
    SensorSwitched,
}
