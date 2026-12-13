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
    /// Breaks the block at `pos` by hand: ore keeps `HAND_YIELD` (more with a better Tool Belt: `tool_belt/`) and
    /// costs its deposit a block; machines drop their contents.
    BreakBlock {
        pos: IVec3,
    },
    /// Crouch-mining with a Tool Belt Mk3 or better (`tool_belt/`): breaks the block at `pos` and the cells its
    /// tier takes with it, hit through face `face` (`tool_belt::FACES`). Never another kind of block or a machine.
    MineWide {
        pos: IVec3,
        face: u8,
    },
    /// The authority's sweep saw dirt at `pos` that could green (`grass_sweep.rs`): the core checks again and starts
    /// its grass timer (`Sim::check_grass`). The authority's to issue, like pickups.
    GrowGrass {
        pos: IVec3,
    },
    /// The authority's ice sweep saw exposed top-layer still water at `pos` below freezing (`ice_sweep.rs`): the core
    /// checks again and turns it into `block::ICE` (`Sim::freeze_water`).
    FreezeWater {
        pos: IVec3,
    },
    /// The authority's ice sweep saw `block::ICE` at `pos` above freezing (`ice_sweep.rs`): the core checks again and
    /// schedules `TimerKind::IceMelt` (`Sim::check_ice`).
    CheckIceMelt {
        pos: IVec3,
    },
    /// The authority's once-per-second check for a player carrying `ICE_ITEM` at `pos` above freezing (`ice_sweep.rs`):
    /// the core applies half-life decay to the player's ice stacks (`Sim::melt_inventory_ice`).
    MeltInventoryIce {
        pos: IVec3,
    },
    /// Places one item from `slot` at `pos`. `facing` is the belt direction (`factory::dir_from_yaw`;
    /// a multi-block machine's turn); `against` is the clicked block, which gives a miner its drill face
    /// and deposit. A multi-block machine takes `pos` as its anchor and needs every cell free.
    PlaceBlock {
        pos: IVec3,
        slot: u8,
        facing: u8,
        against: IVec3,
    },
    /// Opens or closes the door at `pos`, with the doors of its state stacked above and below it (`doors.rs`).
    ToggleDoor {
        pos: IVec3,
    },
    /// Turns the belt or router at `pos` a quarter turn clockwise (the R key).
    Rotate {
        pos: IVec3,
    },
    /// Bends the flat belt at `pos` to take items in from its back, left or right (`factory::BENDS`; Shift+R).
    BendBelt {
        pos: IVec3,
        bend: u8,
    },
    /// Writes line `line` of the sign with a cell at `pos` (`text`: UTF-8, zero-padded) and sets its board and ink
    /// colours (0xRRGGBB); `signs/`.
    EditSign {
        pos: IVec3,
        line: u8,
        text: [u8; crate::signs::LINE_BYTES],
        back: u32,
        ink: u32,
    },
    /// Sets the LED lamp at `pos` to brightness step `step` (an index of `block::LED_STEPS`) and colour `rgb`
    /// (0xRRGGBB); `led/`.
    SetLed {
        pos: IVec3,
        step: u8,
        rgb: u32,
    },
    /// Switches the active machine at `pos` on or off (`factory/switch.rs`): off draws no power or fuel.
    SetMachineEnabled {
        pos: IVec3,
        on: bool,
    },
    /// Empties the box or miner at `pos` into the inventory, or takes a machine's output.
    TakeContents {
        pos: IVec3,
    },
    /// Takes the stack in slot `slot` of the processor at `pos` (its panel's order: inputs, fuel, outputs) into the
    /// inventory; what doesn't fit stays.
    TakeMachineSlot {
        pos: IVec3,
        slot: u8,
    },
    /// Puts as much of the stack held on the cursor into the machine at `pos` as it takes (the inventory screen
    /// opened beside a machine panel); the rest stays held.
    InsertCursor {
        pos: IVec3,
    },
    /// Chooses what the harbour whose depot is at `pos` sends out (`NONE` for nothing): a product it offers that the
    /// players' machines have made (`Settlements::set_product`).
    SetHarbourProduct {
        pos: IVec3,
        item: ItemId,
    },
    /// Turns the rings of the vault door at `pos` to `dials` (`sim/vault.rs`: the digits packed in base 5): opens it if they fit.
    OpenVault {
        pos: IVec3,
        dials: u32,
    },
    /// Tunes the pod launcher or landing pad at `pos` to `channel` (a `grid_colour::PALETTE` index; `pods.rs`).
    SetChannel {
        pos: IVec3,
        channel: u8,
    },
    /// Cuts the ground plants of the 3 × 3 columns centred on the column of the ground block at `pos`, under the
    /// player's thrown Bladerang (`bladerang.rs`, `world/cover_clear.rs`). Does nothing without one in the pack or left hand.
    ClearCover {
        pos: IVec3,
    },
    /// Hangs a coil of rope from `slot` down from the free cell `pos`, or on from the bottom of the strand when `pos`
    /// holds rope: up to `rope::PER_COIL` cells, to the floor below (`action/rope.rs`).
    HangRope {
        pos: IVec3,
        slot: u8,
    },
    /// Takes one `item` riding the belt at `pos` into the player's inventory (`factory/belt_items.rs`): of the belt's items
    /// of that kind, the one nearest `at` (its progress along the belt, in 255ths). Does nothing if none is there any more
    /// (it moved on while the action travelled) or the inventory has no room.
    TakeBeltItem {
        pos: IVec3,
        item: ItemId,
        at: u8,
    },
    /// Marks lesson `bit` taught for the whole world (`lessons.rs`): the player saw it through or waved it away.
    LessonTaught {
        bit: u8,
    },
    /// Chooses what the machine at `pos` makes (`MACHINE_RECIPES` index; `u16::MAX` for nothing).
    /// The inputs it held go back to the player.
    SetRecipe {
        pos: IVec3,
        recipe: u16,
    },
    /// Also sends `item` out output `out` of the filter at `pos` (`factory::filter_rules`: straight, left, right;
    /// `UNPICKED` drops it from every list, `DROP + o` from output `o`'s only).
    FilterPick {
        pos: IVec3,
        item: ItemId,
        out: u8,
    },
    /// Makes output `out` of the filter at `pos` the one that takes everything not picked.
    FilterRest {
        pos: IVec3,
        out: u8,
    },
    /// A swing at the grown tree's log `pos`, landing at `at` from the side `from` (sixteenths of a turn from +x
    /// towards +z): `sim/felling.rs`.
    ChopTree {
        pos: IVec3,
        at: Vec3,
        from: u8,
    },
    /// Chooses the rule of the sensor at `pos` (`factory::sensor::RULES` index).
    SetSensor {
        pos: IVec3,
        rule: u8,
    },
    /// Plants a ghost (`ghosts.rs`) of what the item in `slot` places, at `pos` and `facing`; nothing is used.
    PlaceGhost {
        pos: IVec3,
        slot: u8,
        facing: u8,
    },
    /// Builds the ghost covering `pos` for real, paying with its item from anywhere in the player's pack (`ghosts.rs`).
    BuildGhost {
        pos: IVec3,
    },
    /// Plants a ghost of `block` at `pos` outright (a stamped blueprint: `blueprint/`); nothing is used.
    PlantGhost {
        pos: IVec3,
        block: BlockId,
        facing: u8,
        tier: u8,
    },
    /// Adds how the ghost anchored at `pos` is to be set up once built (`factory::Setup`: recipe, wires, shape); sent
    /// after its `PlantGhost`.
    SetGhost {
        pos: IVec3,
        setup: Setup,
    },
    /// Whether ghosts are built with exactly the Mk they name, or with any (the closest first).
    ExactPlans {
        on: bool,
    },
    /// Marks the block (or machine) at `pos` for tear-down: a ghost of air that drones break (`drones/`).
    MarkRemoval {
        pos: IVec3,
    },
    /// Starts or stops the jetpack's thrust (`helpers/`): the player holds jump in the air with one in the pack.
    Jetpack {
        on: bool,
    },
    /// An order to the personal drone; `at` is the player's cell, the drone's home (`helpers/drone/`). Tag 38, the
    /// old `Fetch { item, at }`, reads as a fetch of a stack.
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
    /// Sets the cargo route of the drone port with a cell at `from` to the port with one at `to`, or with `clear`
    /// removes it (`drones/cargo.rs`).
    SetRoute {
        from: IVec3,
        to: IVec3,
        clear: bool,
    },
    /// The hover pack starts (`on`) or stops charging from the power pole at `pole` (`helpers/`): the hands send it
    /// as the player walks into or out of the pole's reach.
    Charge {
        pole: IVec3,
        on: bool,
    },
    /// Raises the tiered machine at `pos` one tier, to `tier` (the held kit's), with kits from the inventory
    /// (`factory/upgrades.rs`); nothing when its next tier is another, so a click held or sent twice never climbs on.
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
    /// Queues `times` crafts of a hand recipe (`crafting.rs`), with the crafts of any missing parts; what
    /// the inventory can't pay for is left out.
    Craft {
        recipe: u16,
        times: u32,
    },
    /// Cancels the player's `order`th queued craft, giving back what it took.
    CancelCraft {
        order: u16,
    },
    /// Takes `times` batches of hand recipe `recipe`'s item apart at once (`take_apart.rs`): most of its inputs come
    /// back, some iron as scrap. Does nothing for what cannot be taken apart or is not held.
    TakeApart {
        recipe: u16,
        times: u16,
    },
    /// Equipment-panel click on worn-gear `slot` (`equipment.rs`): the cursor stack swaps with the gear (only gear for
    /// that slot goes on); `shift` takes it off into the inventory.
    ClickGear {
        slot: u8,
        shift: bool,
    },
    /// Raises the gear worn in equipment `slot` (the pack, gloves or Tool Belt) one tier in place, for what that step
    /// takes from the inventory (`equipment::next_tier`).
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
    /// Box-screen click on the box's `slot`: like `ClickSlot` with the cursor stack; `shift` moves the
    /// stack into the inventory (what doesn't fit stays).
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
    /// Shift-right-click on inventory `slot`: moves every stack of its item between hotbar and backpack
    /// (until the other side is full).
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
    /// Right-click on inventory `slot` with the cursor stack: takes half of the slot (rounded up) onto an empty cursor,
    /// or half of what is left onto a cursor holding the same item. With `shift` (the cursor holds a stack): puts one
    /// item of the cursor into the slot.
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
    /// Locks (`on`) or unlocks slot `slot` of the storage box at `pos`: a locked stack never leaves by belt
    /// (`factory/box_locks.rs`).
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
    /// The player joins (nothing happens if it is already here): with what it had when it left, if
    /// `key` is away, else with an empty inventory.
    Join {
        key: u64,
    },
    /// The player leaves and its id is free again. With a key, its inventory and `pos` (where its
    /// body stood) wait in `Sim::away`; without one they are gone.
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
