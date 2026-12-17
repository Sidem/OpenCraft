//! TekBloom engine: the whole simulation (world streaming, terrain generation, meshing, physics,
//! interaction, inventory, ore deposits and factory machines) compiled to WebAssembly.
//!
//! The JavaScript host only owns the platform: WebGL2, input and DOM UI. Bulk data (chunk meshes,
//! box instances, textures) never gets copied across the boundary; the host reads it straight out
//! of wasm linear memory through `*_ptr` / `*_len` accessors.
//!
//! This file holds the `Game` struct, its constructor and the fixed tick (`run_tick`); the per-frame `update` is in
//! `frame.rs`. `Game` wraps the deterministic core (`sim.rs`) with the authority (every player's
//! body, loose items: `authority.rs`) and the local player's view (hands, camera, sounds, instances).
//! The JS-facing API lives in `api/*.rs` (one `#[wasm_bindgen] impl Game` block per area); every method
//! there only forwards to a module, and acts for the local player. `Game` never edits the core
//! directly: it queues `Action`s (`act`), applied at the next tick (in co-op, through the host's
//! frames: `net/mod.rs`). The hands (mining, right-click,
//! footsteps) live in `interaction.rs`, reactions to core events in `events.rs`.
//! To add a wasm method: put it in the matching `api/` file (see docs/CODEMAP.md).
//!
//! Invariant: game state advances only in `run_tick`, by exactly [`TICK`] seconds, so the same inputs
//! give the same results at any frame rate. `update` turns frame time into whole ticks and does the
//! per-frame presentation work (streaming, the interpolated camera, box instances). Look direction is
//! the one input applied per frame, for responsiveness.

mod action;
mod analytics;
mod animal_view;
mod api;
mod authority;
mod avatars;
mod belt_bend;
mod belt_line;
mod bladerang;
mod block;
mod blueprint;
mod blueprint_lesson;
mod box_pack;
mod bytes;
mod camera;
mod cargo_tools;
mod chunk;
mod codex;
pub mod colour;
mod colour_hands;
mod companion_view;
mod crafting;
mod daytime;
mod deposits;
mod dock_tools;
mod doors;
mod drone_hands;
mod drone_view;
mod drones;
mod elevator;
mod entities;
mod equipment;
mod events;
mod factory;
mod farm;
mod fire_view;
mod first_steps;
pub mod fish;
mod flame_hands;
mod flares;
mod food;
mod footprint_preview;
mod forester_preview;
mod frame;
mod fruit_view;
mod ghost_build;
mod ghost_mode;
mod ghost_models;
mod ghosts;
mod grab;
mod grass_sweep;
mod halos;
mod hand_waste;
mod held_light;
mod helper_hands;
mod helpers;
mod hints;
mod hitbox;
mod ice_sweep;
mod interaction;
mod inventory;
mod item;
mod item_guide;
mod item_models;
mod item_select;
mod join;
pub mod led;
mod left_hand;
mod lessons;
mod lifter_hands;
mod lifters;
mod light;
mod line_hook;
mod map_lesson;
mod math;
mod mesher;
mod milestones;
mod minimap;
mod mode;
mod need_lesson;
mod net;
mod net_preview;
mod noise;
mod offhand;
mod opening;
mod orbit_fx;
mod ore_guide;
mod perks;
mod physics;
mod pickup;
mod pipette;
mod place_refusal;
mod plan_parts;
mod planner_lesson;
mod player;
mod pods;
mod port_view;
mod power_tools;
mod prospect;
mod quarry_preview;
mod quarry_view;
mod quests;
mod rail_snap;
mod rail_tools;
mod raycast;
mod recipe_lesson;
mod recipes;
mod research;
mod rest;
mod rod_hands;
mod rope_hands;
mod satellites;
mod save;
mod seismic;
mod settlements;
pub mod shape;
mod shape_hands;
pub mod signs;
mod sim;
mod site_hands;
mod sound;
mod stall_lesson;
mod static_boxes;
pub mod stock;
mod strategy;
pub mod street;
mod surroundings;
mod survey;
mod take_apart;
mod telescope;
mod textures;
mod tier_palette;
mod tool_belt;
mod tools;
mod town_preview;
mod townsfolk;
mod train_tools;
mod up;
mod upgrade_aim;
mod upgrade_lesson;
mod view_cone;
mod weather;
mod wire_props;
pub mod wood;
mod world;
mod worldgen;
mod xray;

use std::collections::VecDeque;

use wasm_bindgen::prelude::*;

use action::Action;
use avatars::Avatars;
use belt_line::BeltLine;
use camera::{CrouchGlide, RestGlide, StepGlide, ThirdPerson};
use deposits::DepositState;
use entities::Items;
use inventory::Inventory;
use item::ItemId;
use math::{IVec3, Vec3};
use minimap::Minimap;
use net::Role;
use player::Player;
use power_tools::PowerTools;
use prospect::Prospect;
use rail_tools::RailTools;
use raycast::RayHit;
use sim::{PlayerId, Sim};
use sound::Sounds;
use world::MeshData;
use worldgen::WorldGen;

/// Simulation ticks per second.
pub const TICK_RATE: u32 = 60;
/// Length of one tick, in seconds.
pub const TICK: f64 = 1.0 / TICK_RATE as f64;

#[wasm_bindgen]
pub struct Game {
    /// The deterministic core: world blocks, factory, deposits, inventories, tick.
    sim: Sim,
    /// The player this game shows and takes input for (0 in single-player).
    local: PlayerId,
    /// Solo, or host or client of a co-op session: where actions go (net/mod.rs).
    role: Role,
    /// Every player's body, indexed by `PlayerId` (authority, see authority.rs).
    bodies: Vec<Option<Player>>,
    items: Items,
    /// Other players as drawn here (avatars.rs).
    avatars: Avatars,
    spawn: Vec3,
    /// Frame time not yet run as ticks, in seconds.
    accumulator: f64,
    /// Real-time gameplay ticks played in this world (excludes extra accelerated sleep ticks; `save.rs`, `api/save.rs`).
    play_ticks: u64,
    /// The console's time speed (`frame.rs`, `set_time_speed`): extra ticks run silently each frame.
    fast: frame::FastTime,
    /// Lying down and this machine's rest pace (`rest/hands.rs`).
    rest_hands: rest::hands::RestHands,
    /// The last weather forecast, kept until the air steps (`api/weather.rs`).
    forecast_memo: api::weather::ForecastMemo,
    /// Player eye at the start of the latest tick, and this frame's camera, interpolated between it
    /// and the current eye (presentation only).
    prev_eye: Vec3,
    render_eye: Vec3,
    /// Eases the eye between standing and crouching height (camera.rs).
    crouch_glide: CrouchGlide,
    /// Eases vertical step-up / step-down shifts on stairs, slabs and slopes (camera.rs).
    step_glide: StepGlide,
    /// Eases the eye down onto the pillow while lying in bed (camera.rs).
    rest_glide: RestGlide,
    /// The optional third-person camera and the avatar it shows (camera.rs).
    third_person: ThirdPerson,
    strategy: strategy::Strategy,
    /// The local player's hands (interaction.rs). Other players run their own on their machines.
    target: Option<RayHit>,
    /// Where in the target's cell its model is (lowest corner, size), for a pole or belt; None for the whole cell.
    target_fit: Option<[f32; 6]>,
    /// The belt item the crosshair is on, if the target is a belt (`factory/belt_items.rs`).
    target_item: Option<factory::ItemAim>,
    /// The train car the crosshair is on (`target` is then None: a car is no block; `interaction.rs`).
    target_car: Option<factory::CarAim>,
    /// The parked Pallet Jack or Electric Forklift the crosshair is on (`lifter_hands.rs`).
    target_lifter: Option<u32>,
    /// Edge-triggered controls for Pallet Jacks and Electric Forklifts (`lifter_hands.rs`).
    lifter_hands: lifter_hands::LifterHands,
    /// The belt item a click selected (`item_select.rs`).
    selected_item: Option<item_select::Selection>,
    mining: bool,
    mine_block: Option<IVec3>,
    mine_progress: f32,
    /// The kind of block this press of the mining button started on (`interaction/hold.rs`).
    mine_hold: Option<block::MineKind>,
    /// The grown tree's trunk under the crosshair, by the block aimed at (`interaction/chop.rs`).
    chop: Option<(IVec3, crate::sim::Trunk)>,
    mine_cooldown: f32,
    using: bool,
    /// This press of the use button has done its one thing (`spend_use`): it counts as up until it is released.
    use_spent: bool,
    use_cooldown: f32,
    /// Hold-to-till progress on dirt/turf (`interaction/till.rs`).
    till_hold: interaction::TillHold,
    /// Seconds until a refused placement may sound again (`place_refusal.rs`).
    refuse_cooldown: f32,
    /// A machine the player right-clicked whose panel the host should open (`take_panel_request`).
    panel_request: Option<IVec3>,
    /// Ghost mode (B): the use button plants ghosts instead of building (`ghost_mode.rs`).
    ghost_mode: bool,
    /// Whether the jetpack thrust was last sent on (`helper_hands.rs`).
    jet_sent: bool,
    /// Whether the hover was last sent on, and the pole the pack was last sent to charge from (`helper_hands.rs`).
    hover_sent: bool,
    charge_sent: Option<IVec3>,
    /// Whether the hover pack was last heard charging, for the power-up and power-down sounds (`helper_hands.rs`).
    charge_heard: bool,
    /// Whether the three above have been taken from the core yet (a loaded save may be mid-thrust).
    hands_synced: bool,
    /// X held to build ghosts (`ghost_build.rs`), and the parts for them being got (`plan_parts.rs`).
    builder: ghost_build::Builder,
    gather: plan_parts::Gather,
    /// The personal drone's hands (`drone_hands.rs`) and every player's drone as drawn (`companion_view.rs`).
    drone_hands: drone_hands::DroneHands,
    companions: companion_view::Companions,
    /// Livestock as drawn: eased positions, headings, poses and leg phases (`animal_view.rs`).
    animal_view: animal_view::AnimalView,
    /// The people of towns near the camera (`townsfolk/`).
    townsfolk: townsfolk::Townsfolk,
    /// The first port of the cargo route being set, and whether the use button was down (`cargo_tools.rs`).
    cargo_from: Option<IVec3>,
    cargo_down: bool,
    /// The player's blueprints and what the hands are doing with them (`blueprint/`).
    library: blueprint::Library,
    /// The planner's corner and the request for the site panel (`site_hands.rs`).
    planner: site_hands::Planner,
    /// The telescope's zoom, aim and the pins it draws (`telescope.rs`).
    scope: telescope::Telescope,
    /// `G` and the core drill's forecast (`left_hand.rs`).
    left: left_hand::LeftHand,
    /// The thrown bladerang (`bladerang.rs`).
    blade: bladerang::Blade,
    rod: rod_hands::Rod,
    /// Co-op flares burning (`flares.rs`).
    flares: flares::Flares,
    dig_timer: f32,
    step_distance: f64,
    sounds: Sounds,
    textures: Vec<u8>,
    minimap: Minimap,
    /// Box instances (dropped items, belt items, machine parts) for the current frame.
    instances: Vec<f32>,
    /// This frame's round bodies, copied out of `instances` (`factory::split_round`) for the host's cylinder pass.
    /// This frame's box lists packed for the host (`box_pack`).
    packed: box_pack::Packed,
    /// This frame's halos round light-giving blocks (`halos.rs`), `halos::HALO_FLOATS` each.
    halos: Vec<f32>,
    /// Smoke stream history tracker and this frame's packed GPU emitters (`factory/smoke.rs`).
    smoke: factory::smoke::SmokeTrack,
    /// This frame's fire emitters and active flamethrower jets (`fire_view.rs`).
    fire_view: fire_view::FireView,
    /// The fruit trees round the camera (`fruit_view.rs`).
    fruit_view: fruit_view::FruitView,
    /// Whether first person shows the local player's hand and what it holds (a comfort setting; `avatars.rs`).
    show_hand: bool,
    /// Whether belts carry the local player's body (a local setting, `authority.rs` `step_bodies`).
    ride_belts: bool,
    /// The props under power wires that would touch the ground, routed and cached (`wire_props.rs`).
    wire_props: wire_props::WireProps,
    /// Per-chunk cached static machine and wire box instances (`static_boxes/`).
    static_boxes: static_boxes::StaticBoxes,
    /// Interpolated render time (seconds) for shader-driven animations (`belt_scroll`).
    render_time: f64,
    /// The host's widest vertical field of view and screen aspect (`set_view_cone`; 0 until sent): the instance
    /// writers skip what lies outside the camera's `view_cone::ViewCone`.
    view_shape: [f64; 2],
    /// Box instances drawn see-through: a held machine's ghost and the belt stubs at ports (`port_view.rs`).
    ghosts: port_view::Ghosts,
    /// The X-ray goggles' view: the local on/off choice and this frame's records (`xray.rs`).
    xray: xray::Xray,
    pickups: VecDeque<(ItemId, u32)>,
    /// Ore the local player wasted by hand mining this session (`hand_waste.rs`).
    waste: hand_waste::HandWaste,
    /// The machine stall lesson being watched for the local player (`stall_lesson.rs`); never saved.
    stall: stall_lesson::StallWatch,
    /// The need lessons being watched for (`need_lesson.rs`); never saved.
    need: need_lesson::NeedWatch,
    /// The copper starter patch the Go electric tip points at, worked out once (`first_steps.rs`); never saved.
    copper_patch: std::cell::OnceCell<Option<IVec3>>,
    /// Currently tracked or pinned quest on the HUD (`api/quests.rs`), so map & build-menu highlights match; never saved.
    tracked_quest: Option<usize>,
    /// Launch and landing effects, and launches the HUD has yet to toast (`orbit_fx.rs`).
    orbit_fx: orbit_fx::OrbitFx,
    cur_pickup: (ItemId, u32),
    cur_mesh: Option<MeshData>,
    cur_event_pos: IVec3,
    /// Figures of the last untracked deposit `target_detail` showed, so looking stays cheap
    /// without making the core track it.
    surveyed: Option<DepositState>,
    /// The scanner's and core drill's latest reading (prospect.rs).
    prospect: Prospect,
    /// The seismic thumper's latest cached cross-section (seismic/mod.rs).
    seismic: seismic::SeismicView,
    /// A belt line being dragged out or built (belt_line.rs).
    line: BeltLine,
    /// Quarter turns R added to a held quarry's or multi-block machine's facing (quarry_preview.rs).
    place_turn: u8,
    /// The bend Shift+R gives the first belt of a line laid by hand (`belt_bend.rs`).
    held_bend: u8,
    /// Placement shape mode (`0..shape::MODE_COUNT`) for shapeable building blocks (`shape_hands.rs`).
    held_shape_mode: u8,
    /// Active Paint Sprayer swatch (`0 = Strip`, `1..=16 = Red..Navy`), sound cooldown and spray mist (`colour_hands.rs`).
    held_paint_colour: u8,
    paint_cooldown: f32,
    paint_spray: colour_hands::PaintSpray,
    /// Which note sign each text slot of the texture array shows (`signs/view.rs`).
    sign_slots: signs::view::Slots,
    /// Pole and cable placing (`power_tools.rs`).
    tools: PowerTools,
    /// Track laying (`rail_tools.rs`).
    rails: RailTools,
    /// Power and production history and machine efficiency (`analytics/`; presentation, not saved).
    analytics: analytics::Analytics,
    /// Which tier-colour palette this player chose (`tier_palette.rs`; a local setting, not saved).
    tier_palette: u8,
}

#[wasm_bindgen]
impl Game {
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32, view_radius: u32) -> Game {
        Game::with_generator(WorldGen::new(seed), view_radius)
    }
}

impl Game {
    pub(crate) fn with_generator(generator: WorldGen, view_radius: u32) -> Game {
        let sim = Sim::with_generator(generator, view_radius as i32);
        let spawn = Vec3::new(0.5, sim.world.generator().height_at(0, 0) as f64 + 1.0, 0.5);
        let player = Player::new(spawn);
        let eye = player.eye();
        let textures = textures::atlas();
        Game {
            sim,
            local: PlayerId(0),
            role: Role::Solo,
            bodies: vec![Some(player)],
            items: Items::default(),
            avatars: Avatars::default(),
            spawn,
            accumulator: 0.0,
            play_ticks: 0,
            fast: frame::FastTime::default(),
            rest_hands: Default::default(),
            forecast_memo: Default::default(),
            prev_eye: eye,
            render_eye: eye,
            crouch_glide: CrouchGlide::default(),
            step_glide: StepGlide::default(),
            rest_glide: RestGlide::default(),
            third_person: ThirdPerson::default(),
            strategy: strategy::Strategy::default(),
            target: None,
            target_fit: None,
            target_item: None,
            target_car: None,
            target_lifter: None,
            lifter_hands: lifter_hands::LifterHands::default(),
            selected_item: None,
            mining: false,
            mine_block: None,
            mine_progress: 0.0,
            mine_hold: None,
            chop: None,
            mine_cooldown: 0.0,
            using: false,
            use_spent: false,
            use_cooldown: 0.0,
            till_hold: Default::default(),
            refuse_cooldown: 0.0,
            panel_request: None,
            ghost_mode: false,
            jet_sent: false,
            hover_sent: false,
            charge_sent: None,
            charge_heard: false,
            hands_synced: false,
            builder: Default::default(),
            gather: Default::default(),
            drone_hands: Default::default(),
            companions: Default::default(),
            animal_view: Default::default(),
            townsfolk: Default::default(),
            cargo_from: None,
            cargo_down: false,
            library: blueprint::Library::default(),
            planner: site_hands::Planner::default(),
            scope: telescope::Telescope::default(),
            left: left_hand::LeftHand::default(),
            blade: bladerang::Blade::default(),
            rod: rod_hands::Rod::default(),
            flares: flares::Flares::default(),
            dig_timer: 0.0,
            step_distance: 0.0,
            sounds: Sounds::default(),
            minimap: Minimap::new(&textures),
            textures,
            instances: Vec::new(),
            packed: box_pack::Packed::default(),
            halos: Vec::new(),
            smoke: factory::smoke::SmokeTrack::default(),
            fire_view: fire_view::FireView::default(),
            fruit_view: Default::default(),
            show_hand: true,
            ride_belts: true,
            wire_props: Default::default(),
            static_boxes: static_boxes::StaticBoxes::default(),
            render_time: 0.0,
            view_shape: [0.0; 2],
            ghosts: port_view::Ghosts::default(),
            xray: xray::Xray::default(),
            pickups: VecDeque::new(),
            waste: hand_waste::HandWaste::default(),
            stall: stall_lesson::StallWatch::default(),
            need: need_lesson::NeedWatch::default(),
            copper_patch: Default::default(),
            tracked_quest: None,
            orbit_fx: orbit_fx::OrbitFx::default(),
            cur_pickup: (ItemId::NONE, 0),
            cur_mesh: None,
            cur_event_pos: IVec3::ZERO,
            surveyed: None,
            prospect: Prospect::default(),
            seismic: seismic::SeismicView::default(),
            line: BeltLine::default(),
            tools: PowerTools::default(),
            rails: RailTools::default(),
            place_turn: 0,
            held_bend: 0,
            held_shape_mode: 0,
            held_paint_colour: 1,
            paint_cooldown: 0.0,
            paint_spray: colour_hands::PaintSpray::default(),
            sign_slots: Default::default(),
            analytics: analytics::Analytics::default(),
            tier_palette: tier_palette::STANDARD,
        }
    }
}

impl Game {
    /// Advances the game by one tick of exactly [`TICK`] seconds: every body, the local player's hands,
    /// loose items, the grass sweep (`grass_sweep.rs`), then the core (a co-op client only through the tick the host
    /// confirmed), then what
    /// co-op peers see of the bodies and items (`net_tick`).
    fn run_tick(&mut self) {
        self.prev_eye = self.body().eye();
        let feet = self.body().pos;
        self.step_navigation();
        self.update_jetpack();
        self.update_drone_hands();
        self.hold_rest();
        self.step_bodies();
        let step_dy = std::mem::take(&mut self.body_mut().step_delta);
        if step_dy.abs() > 1e-9 {
            self.prev_eye.y += step_dy;
            self.step_glide.add(step_dy);
        }
        self.update_movement_sounds(feet);
        self.update_target();
        self.update_mining(TICK as f32);
        self.update_placing(TICK as f32);
        self.update_left_hand(TICK as f32);
        self.update_building();
        self.update_gather();
        self.step_blade();
        self.step_rod();
        self.body_mut().gesture = u8::from(self.mining) | (u8::from(self.using) << 1);

        self.step_items();
        self.sweep_grass();
        self.sweep_ice();
        if self.role.may_step(self.sim.tick) {
            self.step_core();
            self.play_ticks += 1;
        }
        self.net_tick();
    }

    /// One core tick (`Sim::step` applies its actions), the host's frame for it, then its events and the analytics.
    fn step_core(&mut self) {
        self.sim.step();
        self.role.end_tick(&mut self.sim);
        self.handle_sim_events();
        self.analytics.record(&self.sim.factory);
        self.watch_stalls();
        self.watch_needs();
    }

    /// Queues an action by the local player for the coming tick.
    fn act(&mut self, action: Action) {
        self.act_as(self.local, action);
    }

    /// Queues an action by any player (the authority's pickups, joins, tests): for the coming tick
    /// solo; in co-op through the host (net/mod.rs).
    fn act_as(&mut self, player: PlayerId, action: Action) {
        self.role.route(&mut self.sim, self.local, player, action);
    }

    /// The local player's body, which always exists.
    fn body(&self) -> &Player {
        self.bodies[self.local.0 as usize].as_ref().expect("local body")
    }

    fn body_mut(&mut self) -> &mut Player {
        self.bodies[self.local.0 as usize].as_mut().expect("local body")
    }

    /// The local player's inventory; empty until a co-op client's `Join` applies.
    fn inventory(&self) -> &Inventory {
        self.sim.player(self.local).map_or(&Inventory::EMPTY, |p| &p.inventory)
    }
}

#[cfg(test)]
mod tests;
