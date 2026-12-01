//! Architectural palettes for each town kind (`settlements/`): maps building roles to the appropriate
//! house, masonry, ceramic, wood, and lighting blocks (`block/house.rs`, `block/clay.rs`, `block/decor.rs`).
//!
//! To add a town kind: append a `Palette` row in `KINDS` order.

use crate::block::{
    door_of, floor_of, planks_of, BlockId, BASALT_TILES, CHIMNEY_BRICKS, CLAY_BRICKS, CONCRETE, FRAMED_GLASS,
    GRANITE_BRICKS, GREEN_ROOF, IRON_DOOR, LAMP, LOG, METAL_PANEL, PANEL_LIGHT, PLACED_PINE_LOG, PLANKS, PLASTER,
    PORCELAIN, RED_ROOF, SANDSTONE_BRICKS, SLAG_BRICKS, SLATE_ROOF, STONE_BRICKS, TERRACOTTA, THATCH, TIMBER_FRAME,
    WINDOW, WOOD_DOOR, WOOD_FLOOR,
};

/// The architectural material palette of one town kind.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Palette {
    /// Plinth and under-wall masonry foundation.
    pub foundation: BlockId,
    /// Corner stilts reaching down into shallow water.
    pub stilt: BlockId,
    /// Ground-floor exterior wall material.
    pub ground_wall: BlockId,
    /// Upper-storey exterior wall material (e.g. timber-frame above brick/stone).
    pub upper_wall: BlockId,
    /// Structural corner posts / masonry quoins.
    pub corner: BlockId,
    /// Interior floor decking.
    pub floor: BlockId,
    /// Window block (`WINDOW` or `FRAMED_GLASS`).
    pub window: BlockId,
    /// Standard residential 1×2 door.
    pub door: BlockId,
    /// Heavy workshop/hall/tower 1×2 door.
    pub heavy_door: BlockId,
    /// Rustic roof material used for Stage 1 (Camp) huts.
    pub camp_roof: BlockId,
    /// Permanent roof tile material for Hamlet through City.
    pub roof: BlockId,
    /// Cornice, eaves, windowsill, and parapet trim material.
    pub trim: BlockId,
    /// Entrance stair and porch step material.
    pub step: BlockId,
    /// Chimney stack material.
    pub chimney: BlockId,
    /// Interior ceiling light fixture.
    pub lamp: BlockId,
    /// Whether every building in this town kind gets a stove/forge chimney.
    pub chimneys: bool,
}

/// Per town kind (`KINDS` order: Harbour, River Town, Highland Workshop, Basalt Forge).
pub const PALETTES: [Palette; 4] = [
    // 0. Harbour: coastal stone-brick plinth on pine stilts, maritime planks + plaster upper walls, dark slate roofs.
    Palette {
        foundation: STONE_BRICKS,
        stilt: PLACED_PINE_LOG,
        ground_wall: PLANKS,
        upper_wall: PLASTER,
        corner: PLACED_PINE_LOG,
        floor: WOOD_FLOOR,
        window: WINDOW,
        door: door_of(1), // Pine Door
        heavy_door: WOOD_DOOR,
        camp_roof: THATCH,
        roof: SLATE_ROOF,
        trim: planks_of(1), // Pine Planks trim
        step: SANDSTONE_BRICKS,
        chimney: CHIMNEY_BRICKS,
        lamp: LAMP,
        chimneys: false,
    },
    // 1. River Town: river-clay bricks under terracotta roofs, half-timbered upper storeys (`orders.rs` WARES).
    Palette {
        foundation: STONE_BRICKS,
        stilt: LOG,
        ground_wall: CLAY_BRICKS,
        upper_wall: TIMBER_FRAME,
        corner: LOG,
        floor: floor_of(0), // Birch Floor
        window: WINDOW,
        door: WOOD_DOOR,
        heavy_door: door_of(0), // Birch Door
        camp_roof: THATCH,
        roof: TERRACOTTA,
        trim: PLANKS,
        step: CLAY_BRICKS,
        chimney: CHIMNEY_BRICKS,
        lamp: LAMP,
        chimneys: false,
    },
    // 2. Highland Workshop: dressed granite masonry & clean concrete/plaster, weathered green copper roofs, framed glass.
    Palette {
        foundation: GRANITE_BRICKS,
        stilt: GRANITE_BRICKS,
        ground_wall: GRANITE_BRICKS,
        upper_wall: CONCRETE,
        corner: GRANITE_BRICKS,
        floor: PORCELAIN,
        window: FRAMED_GLASS,
        door: door_of(1), // Pine Door
        heavy_door: IRON_DOOR,
        camp_roof: SLATE_ROOF,
        roof: GREEN_ROOF,
        trim: GRANITE_BRICKS,
        step: GRANITE_BRICKS,
        chimney: CHIMNEY_BRICKS,
        lamp: PANEL_LIGHT,
        chimneys: true,
    },
    // 3. Basalt Forge: dark volcanic basalt & slag brickwork, metal-panel upper halls, ember-red roofs, riveted iron doors.
    Palette {
        foundation: BASALT_TILES,
        stilt: BASALT_TILES,
        ground_wall: SLAG_BRICKS,
        upper_wall: METAL_PANEL,
        corner: BASALT_TILES,
        floor: BASALT_TILES,
        window: FRAMED_GLASS,
        door: IRON_DOOR,
        heavy_door: IRON_DOOR,
        camp_roof: SLATE_ROOF,
        roof: RED_ROOF,
        trim: BASALT_TILES,
        step: BASALT_TILES,
        chimney: CHIMNEY_BRICKS,
        lamp: PANEL_LIGHT,
        chimneys: true,
    },
];
