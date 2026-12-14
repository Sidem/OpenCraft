//! Actions: the only way anything changes the core (`Sim`). Players' input, the authority (pickups) and debug helpers
//! all queue actions with `Sim::queue`; `Sim::step` applies them at a tick boundary.
//!
//! Actions carry resolved data (positions, slots, facing), never "what the player is looking at", so any peer can apply
//! them without that player's camera. `apply` validates against the current state and quietly does nothing when an
//! action no longer fits (the block changed, the slot is empty). Results leave as `SimEvent`s. To add an action: a
//! variant here, its arm in `action/apply.rs` (`apply_to_player`, or `apply` if it doesn't need the player to be here
//! yet) and its bytes in `action/codec.rs` (co-op sends actions to every peer).

use crate::block::BlockId;
use crate::factory::{FloorStack, Job, Setup};
use crate::helpers::drone::DroneOrder;
use crate::item::ItemId;
use crate::math::{IVec3, Vec3};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    /// Breaks the block at `pos` by hand (ores yield `HAND_YIELD`; machines drop their contents).
    BreakBlock {
        pos: IVec3,
    },
    /// Crouch-mining with a Tool Belt Mk3+ (`tool_belt/`): breaks `pos` and neighbours on `face`.
    MineWide {
        pos: IVec3,
        face: u8,
    },
    /// Authority sweep: checks dirt at `pos` and starts its grass timer (`Sim::check_grass`).
    GrowGrass {
        pos: IVec3,
    },
    /// Authority sweep: freezes exposed still water at `pos` into `block::ICE`.
    FreezeWater {
        pos: IVec3,
    },
    /// Authority sweep: schedules `TimerKind::IceMelt` for `block::ICE` at `pos` above freezing.
    CheckIceMelt {
        pos: IVec3,
    },
    /// Authority check: applies half-life melt decay to inventory `ICE_ITEM` at `pos` above freezing.
    MeltInventoryIce {
        pos: IVec3,
    },
    /// Places one item from `slot` at `pos` with `facing` against `against` (multi-block uses `pos` as anchor).
    PlaceBlock {
        pos: IVec3,
        slot: u8,
        facing: u8,
        against: IVec3,
    },
    /// Opens or closes the door stack at `pos` (`doors.rs`).
    ToggleDoor {
        pos: IVec3,
    },
    /// Turns the belt or router at `pos` a quarter turn clockwise (R).
    Rotate {
        pos: IVec3,
    },
    /// Bends the flat belt at `pos` to take items from back, left, or right (`factory::BENDS`; Shift+R).
    BendBelt {
        pos: IVec3,
        bend: u8,
    },
    /// Writes sign `line` at `pos` (`text` UTF-8 zero-padded) with board/ink RGB colours (`signs/`).
    EditSign {
        pos: IVec3,
        line: u8,
        text: [u8; crate::signs::LINE_BYTES],
        back: u32,
        ink: u32,
    },
    /// Sets LED lamp at `pos` to brightness `step` and colour `rgb` (`led/`).
    SetLed {
        pos: IVec3,
        step: u8,
        rgb: u32,
    },
    /// Switches the active machine at `pos` on or off (`factory/switch.rs`).
    SetMachineEnabled {
        pos: IVec3,
        on: bool,
    },
    /// Empties the box or miner at `pos` into the inventory, or takes a machine's output.
    TakeContents {
        pos: IVec3,
    },
    /// Takes processor slot `slot` at `pos` into the inventory.
    TakeMachineSlot {
        pos: IVec3,
        slot: u8,
    },
    /// Puts held cursor stack into the machine at `pos`.
    InsertCursor {
        pos: IVec3,
    },
    /// Sets harbour depot product at `pos` (`NONE` clears; `Settlements::set_product`).
    SetHarbourProduct {
        pos: IVec3,
        item: ItemId,
    },
    /// Turns the vault dials at `pos` (`sim/vault.rs`).
    OpenVault {
        pos: IVec3,
        dials: u32,
    },
    /// Tunes pod launcher or landing pad at `pos` to `channel` (`pods.rs`).
    SetChannel {
        pos: IVec3,
        channel: u8,
    },
    /// Cuts ground plants in a 3×3 around `pos` under a thrown Bladerang.
    ClearCover {
        pos: IVec3,
    },
    /// Hangs a coil of rope from `slot` starting at `pos` (`action/rope.rs`).
    HangRope {
        pos: IVec3,
        slot: u8,
    },
    /// Takes one `item` nearest `at` (in 255ths) off belt `pos` into inventory.
    TakeBeltItem {
        pos: IVec3,
        item: ItemId,
        at: u8,
    },
    /// Marks lesson `bit` taught for the world (`lessons.rs`).
    LessonTaught {
        bit: u8,
    },
    /// Sets machine recipe at `pos` (`MACHINE_RECIPES` index; `u16::MAX` clears).
    SetRecipe {
        pos: IVec3,
        recipe: u16,
    },
    /// Routes `item` out filter output `out` at `pos` (`factory::filter_rules`).
    FilterPick {
        pos: IVec3,
        item: ItemId,
        out: u8,
    },
    /// Sets default catch-all output `out` on filter `pos`.
    FilterRest {
        pos: IVec3,
        out: u8,
    },
    /// Swings at tree log `pos` at `at` from direction `from` (`sim/felling.rs`).
    ChopTree {
        pos: IVec3,
        at: Vec3,
        from: u8,
    },
    /// Sets sensor rule index at `pos` (`factory::sensor::RULES`).
    SetSensor {
        pos: IVec3,
        rule: u8,
    },
    /// Plants a ghost from inventory `slot` at `pos` and `facing`.
    PlaceGhost {
        pos: IVec3,
        slot: u8,
        facing: u8,
    },
    /// Builds the ghost at `pos` using matching item from pack.
    BuildGhost {
        pos: IVec3,
    },
    /// Plants a blueprint ghost of `block`/`tier` at `pos` and `facing`.
    PlantGhost {
        pos: IVec3,
        block: BlockId,
        facing: u8,
        tier: u8,
    },
    /// Attaches post-build `setup` to ghost at `pos`.
    SetGhost {
        pos: IVec3,
        setup: Setup,
    },
    /// Toggles exact Mk matching when building ghosts.
    ExactPlans {
        on: bool,
    },
    /// Marks block or machine at `pos` for drone removal.
    MarkRemoval {
        pos: IVec3,
    },
    /// Toggles jetpack thrust (`helpers/`).
    Jetpack {
        on: bool,
    },
    /// Personal drone order anchored at `at` (`helpers/drone/`).
    Drone {
        order: DroneOrder,
        at: IVec3,
    },
    /// Removes the ghost covering `pos`.
    RemoveGhost {
        pos: IVec3,
    },
    /// Sets the quarry at `pos`'s box (its width and its depth in layers, `factory/quarry/dig_box.rs`) and whether it
    /// is paused.
    SetQuarry {
        pos: IVec3,
        width: u8,
        depth: u8,
        paused: bool,
    },
    /// Marks a terraforming site between corners `a` and `b`: `job` to `level` (`Sites::mark` refuses misfits).
    MarkSite {
        a: (i32, i32),
        b: (i32, i32),
        level: i32,
        job: Job,
    },
    /// Marks a tunnel site from `from` towards `to` with section `size` (`Sites::mark_tunnel` refuses what doesn't fit).
    MarkTunnel {
        from: IVec3,
        to: IVec3,
        size: u8,
    },
    /// Removes the terraforming site with this id.
    RemoveSite {
        id: u32,
    },
    /// Wires the power pole at `pole` to the machine or pole at `to` (`Factory::connect`: in range, free slots).
    Connect {
        pole: IVec3,
        to: IVec3,
    },
    /// Cuts the wire between the pole at `pole` and what stands at `to`.
    Disconnect {
        pole: IVec3,
        to: IVec3,
    },
    /// Puts the locomotive in `slot` on the rail node at `pos` (`place_train`), or couples the wagon there (`couple`).
    PlaceTrain {
        pos: IVec3,
        slot: u8,
    },
    /// Picks up the train nearest the rail node at `pos`, wagons and cargo too, as items.
    TakeTrain {
        pos: IVec3,
    },
    /// Adds `dock` to the schedule of the train near `node`, or with `clear` empties it (`Factory::set_stop`).
    TrainStop {
        node: IVec3,
        dock: IVec3,
        clear: bool,
    },
    /// Takes stop `index` off the schedule of the train with id `train` (`DROP_ALL`: every stop; `Factory::drop_stop`).
    DropStop {
        train: u32,
        index: u8,
    },
    /// Takes the signal off the rail node at `pos` back into the inventory, or puts the one in `slot` on it.
    ToggleSignal {
        pos: IVec3,
        slot: u8,
    },
    /// Starts or stops the hover pack's hover (`helpers/`): the player holds jump in the air with one in the pack.
    Hover {
        on: bool,
    },
    /// Sets or clears (`clear`) the cargo drone route from `from` to `to` (`drones/cargo.rs`).
    SetRoute {
        from: IVec3,
        to: IVec3,
        clear: bool,
    },
    /// Starts (`on`) or stops charging the hover pack from `pole` (`helpers/`).
    Charge {
        pole: IVec3,
        on: bool,
    },
    /// Raises the tiered machine at `pos` one tier to `tier` with kits from inventory (`factory/upgrades.rs`).
    Upgrade {
        pos: IVec3,
        tier: u8,
    },
    /// Chooses what every lab in the world researches (`u8::MAX` to stop); only an available tech.
    SetResearch {
        tech: u8,
    },
    /// Adds a tech to the end of the research queue, with the prerequisites it is missing (`research/queue.rs`).
    QueueResearch {
        tech: u8,
    },
    /// Takes a tech, and the queued techs that need it, out of the research queue.
    UnqueueResearch {
        tech: u8,
    },
    /// Puts as many of `item` from the inventory into the machine at `pos` as it takes.
    Insert {
        pos: IVec3,
        item: ItemId,
    },
    /// Queues `times` crafts of hand recipe `recipe` plus missing parts (`crafting.rs`).
    Craft {
        recipe: u16,
        times: u32,
    },
    /// Cancels the player's `order`th queued craft, giving back what it took.
    CancelCraft {
        order: u16,
    },
    /// Disassembles `times` batches of hand recipe `recipe` (`take_apart.rs`).
    TakeApart {
        recipe: u16,
        times: u16,
    },
    /// Equipment-panel click on worn-gear `slot` (`equipment.rs`; `shift` removes to inventory).
    ClickGear {
        slot: u8,
        shift: bool,
    },
    /// Upgrades gear worn in equipment `slot` one tier in place (`equipment::next_tier`).
    UpgradeGear {
        slot: u8,
    },
    /// The left hand (`offhand.rs`): `swap` trades the selected hotbar stack with it; otherwise the cursor clicks it.
    Offhand {
        swap: bool,
    },
    /// Inventory-screen click; `shift` moves the stack between hotbar and backpack (gear goes on instead).
    ClickSlot {
        slot: u16,
        shift: bool,
    },
    /// Box-screen click on `slot` (`shift` moves to inventory).
    ClickBox {
        pos: IVec3,
        slot: u8,
        shift: bool,
    },
    /// Box-screen shift-click on inventory `slot`: moves the stack into the box (what doesn't fit stays).
    StoreSlot {
        pos: IVec3,
        slot: u16,
    },
    /// Shift-right-click on inventory `slot`: moves all stacks of its item between hotbar and backpack.
    QuickMoveAll {
        slot: u16,
    },
    /// Box-screen shift-right-click on inventory `slot`: moves every stack of its item into the box.
    StoreAll {
        pos: IVec3,
        slot: u16,
    },
    /// Box-screen shift-right-click on the box's `slot`: moves every stack of its item into the inventory.
    TakeAll {
        pos: IVec3,
        slot: u8,
    },
    /// Right-click on inventory `slot` (takes half; with `shift`, places one from cursor).
    RightClickSlot {
        slot: u16,
        shift: bool,
    },
    /// The same right-click on the box's `slot`.
    RightClickBox {
        pos: IVec3,
        slot: u8,
        shift: bool,
    },
    /// Ctrl-click on inventory `slot`: takes one item of it onto the cursor (empty, or holding the same item).
    TakeOneSlot {
        slot: u16,
    },
    /// The same ctrl-click on the box's `slot`.
    TakeOneBox {
        pos: IVec3,
        slot: u8,
    },
    /// Shift-right-click outside the inventory screen: throws one item of the cursor stack (a tool goes whole).
    ThrowCursor,
    /// A stack dragged out of the inventory screen and let go outside it: throws the whole cursor stack.
    ThrowCursorAll,
    /// Sorts the backpack (the hotbar keeps its layout): stacks merged, then ordered by item.
    SortInventory,
    /// Sorts the slots of the box at `pos` the same way.
    SortBox {
        pos: IVec3,
    },
    /// Labels the storage box at `pos` with `label` (a `factory::box_label::LABELS` index).
    LabelBox {
        pos: IVec3,
        label: u8,
    },
    /// Locks (`on`) or unlocks box `slot` at `pos` against belt withdrawal (`factory/box_locks.rs`).
    LockBoxSlot {
        pos: IVec3,
        slot: u8,
        on: bool,
    },
    /// The inventory screen closed: the cursor stack goes back, or is thrown if there is no room.
    CloseInventory,
    SelectSlot {
        slot: u8,
    },
    ScrollSlot {
        delta: i8,
    },
    DropSelected {
        count: u32,
    },
    /// Issued by the authority when a loose item reaches the player.
    PickUp {
        item: ItemId,
        count: u32,
    },
    /// Debug and creative only.
    Give {
        item: ItemId,
        count: u32,
    },
    /// Player joins (restores `Sim::away` state if `key` is away, else fresh inventory).
    Join {
        key: u64,
    },
    /// Player leaves (persists inventory and `pos` in `Sim::away` when keyed).
    Leave {
        pos: Vec3,
    },
    /// Host/owner upgrades this world's `deposits` generator layer to the newest version (`worldgen/layers.rs`).
    UpgradeDeposits,
    /// Lights a grown tree, sapling or grass front at `pos` with spread budget `heat` (`sim/fire/`).
    Ignite {
        pos: IVec3,
        heat: u8,
    },
    /// Fires the held flamethrower from `origin` along `dir` (`sim/fire/`, `flame_hands.rs`).
    Flame {
        origin: Vec3,
        dir: Vec3,
    },
    /// Places a shapeable building block from `slot` at `pos` with shape modifier `shape` (`shape/mod.rs`),
    /// or grows an existing same-material slab in place (¼ -> ½ -> ¾ -> Full).
    PlaceShaped {
        pos: IVec3,
        slot: u8,
        shape: u8,
    },
    /// Sprays surface paint `colour` (`0` = strip, `1..=16` = pigment hue) onto face `face` (`0..6`) of `pos`
    /// (`colour/mod.rs`, `colour_hands.rs`).
    PaintFace {
        pos: IVec3,
        face: u8,
        colour: u8,
    },
    /// Configures the Site Grader at `pos`: ore sparing, layered floor profile, and custom area size/shift.
    SetGrader {
        pos: IVec3,
        spare_ores: bool,
        floors: FloorStack,
        width: u8,
        depth: u8,
        offset: i8,
    },
    /// Places a Pallet Jack or Electric Forklift from `slot` onto flat floor cell `pos` (`lifters/`).
    PlaceLifter {
        pos: IVec3,
        slot: u8,
        facing: u8,
    },
    /// Picks up an empty, unoperated lifter `id` into the player's inventory (`lifters/`).
    TakeLifter {
        id: u32,
    },
    /// Boards an unoperated lifter `id` (`lifters/`).
    BoardLifter {
        id: u32,
    },
    /// Steps off the player's operated lifter, parking it at `pos` with `facing` (`lifters/`).
    ParkLifter {
        pos: IVec3,
        facing: u8,
    },
    /// Lifts the full storage box at `box_pos` intact onto the player's operated lifter standing at `from`.
    LiftBox {
        box_pos: IVec3,
        from: IVec3,
    },
    /// Sets down the carried storage box intact at `target` from the player's operated lifter standing at `from`.
    DropBox {
        target: IVec3,
        from: IVec3,
    },
    /// Tills flat dirt or turf at `pos` into `FARMLAND` and creates or joins a hand plot (`farm/`).
    Till {
        pos: IVec3,
    },
    /// Sows the crop seed held in inventory `slot` onto the fallow farmland field at `pos` (`farm/`).
    Sow {
        pos: IVec3,
        slot: u8,
    },
    /// Hand-harvests a ripe crop (or clears a frosted crop) on the farmland field at `pos` (`farm/`).
    Harvest {
        pos: IVec3,
    },
    /// Configures a universal Logic Sensor / Timer / Gate at `pos` (`LOGIC-CTRL`, `factory/sensor.rs`).
    ConfigureSensor {
        pos: IVec3,
        config: crate::factory::SensorConfig,
    },
    /// Configures a Power Breaker switchgear at `pos` (`channel`: 0 manual/adjacent sensor, 1..=8 signal channel).
    SetBreaker {
        pos: IVec3,
        channel: u8,
        closed: bool,
    },
    /// Spreads 1 unit of the fertiliser held in hotbar `slot` onto the farmland field at `pos` (`FARM-SOIL`).
    Fertilize {
        pos: IVec3,
        slot: u8,
    },
    /// Casts the fishing rod in hotbar `slot` onto the water cell at `pos` (`fish/rod.rs`).
    CastRod {
        pos: IVec3,
        slot: u8,
    },
    /// Reels the rod's line in, landing a fish if one is biting (`fish/rod.rs`).
    ReelRod,
    /// Strings a signal wire from the output at `from` to what stands at `to` (`factory/signal.rs`), or takes it off; with
    /// both the same cell, takes off every wire there.
    ConnectSignal {
        from: IVec3,
        to: IVec3,
    },
    CutSignal {
        from: IVec3,
        to: IVec3,
    },
    /// Flips the hand switch at `pos` (`LogicOp::Switch`).
    FlipSwitch {
        pos: IVec3,
    },
    /// Puts a puzzle on the logic bench at `pos`, starts or stops its run, or flips one of its input posts by hand
    /// (`factory/process/bench/`).
    BenchPick {
        pos: IVec3,
        puzzle: u8,
    },
    BenchRun {
        pos: IVec3,
    },
    BenchPost {
        pos: IVec3,
        post: u8,
    },
    /// Lies down in the bed (or town house) at `at`, at the pace this player's machine holds; pace 0 gets up (`rest/`).
    Rest(crate::rest::Lying),
    /// Picks up the fruit fallen under the fruit tree whose log is at `pos`, as much as fits (`food/fruit.rs`).
    Gather {
        pos: IVec3,
    },
    /// Claims any pending first-entry food supplies that overflowed a full inventory (`food/starter.rs`).
    ClaimStarter,
    /// Eats one food from `slot` (`u16::MAX` = reserve); refuses waste unless `allow_waste` (`HUNGER`).
    Eat {
        slot: u16,
        allow_waste: bool,
    },
    /// Packs `count` edible items from `slot` into reserve, or unpacks when `slot == u16::MAX` (`HUNGER`).
    PackMeal {
        slot: u16,
        count: u32,
    },
    /// Toggles safe automatic eating from the meal reserve (`HUNGER`).
    ToggleAutoEat {
        on: bool,
    },
    /// Binds a sheltered bed as home and optionally designates one adjacent meal box (`HOME-REST`).
    SetHome {
        bed: IVec3,
        meal_box: Option<IVec3>,
    },
    /// Refills this player's meal reserve from one designated box beside a sheltered bed (`HOME-REST`).
    RefillReserve {
        bed: IVec3,
        box_pos: IVec3,
    },
    /// Selects an optional wake target (`WakeTarget` byte) for resting (`HOME-REST`).
    SetWake {
        target: u8,
    },
}

mod apply;
mod blocks;
mod clicks;
mod codec;
mod docks;
mod multiblock;
mod rope;
pub use rope::PER_COIL;
#[cfg(test)]
mod tests;
