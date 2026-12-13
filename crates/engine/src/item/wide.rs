//! Which item each wide block (id 256 and up) is: `ItemId::block` and `as_block` read these pairs (`item.rs`).
//! To add one: its pair here, in block order, beside the block's row and its `EXTRA` row.

use super::*;
use crate::block::{self, BlockId};

/// Blocks with ids of 256 and up and the item each is. Item ids stay dense (the tables are `0..ITEM_COUNT`), so
/// such an item is an ordinary `EXTRA` row whose `places` is the block; list the pair here, in block order.
pub const WIDE_BLOCK_ITEMS: [(BlockId, ItemId); 44] = [
    (block::GAS_WELL, GAS_WELL_ITEM),
    (block::WELLHEAD_SEPARATOR, WELLHEAD_SEPARATOR_ITEM),
    (block::GAS_PLANT, GAS_PLANT_ITEM),
    (block::GAS_TURBINE, GAS_TURBINE_ITEM),
    (block::STEAM_REFORMER, STEAM_REFORMER_ITEM),
    (block::THUMPER, THUMPER_ITEM),
    (block::GLASS_KILN, GLASS_KILN_ITEM),
    (block::CLAY, CLAY_ITEM),
    (block::KAOLIN, KAOLIN_ITEM),
    (block::CLAY_BRICKS, CLAY_BRICKS_ITEM),
    (block::TERRACOTTA, TERRACOTTA_ITEM),
    (block::PORCELAIN, PORCELAIN_ITEM),
    (block::TURQUOISE_TILES, TURQUOISE_TILES_ITEM),
    (block::AMBER_TILES, AMBER_TILES_ITEM),
    (block::ELEVATOR_ANCHOR, ELEVATOR_ANCHOR_ITEM),
    (block::WEATHER_STATION, WEATHER_STATION_ITEM),
    (block::SITE_GRADER, SITE_GRADER_ITEM),
    (block::ROPE, ROPE_ITEM),
    (block::ICE, ICE_ITEM),
    (block::PLACED_BIRCH_LOG, ItemId(FIRST_WOOD_LOG.0)),
    (block::PLACED_PINE_LOG, ItemId(FIRST_WOOD_LOG.0 + 1)),
    (block::PLACED_PALM_LOG, ItemId(FIRST_WOOD_LOG.0 + 2)),
    (block::PLACED_CHERRY_LOG, ItemId(FIRST_WOOD_LOG.0 + 3)),
    (block::PLACED_BAOBAB_LOG, ItemId(FIRST_WOOD_LOG.0 + 4)),
    (block::PLACED_ACACIA_LOG, ItemId(FIRST_WOOD_LOG.0 + 5)),
    (block::PLACED_REDWOOD_LOG, ItemId(FIRST_WOOD_LOG.0 + 6)),
    (block::PLACED_EUCALYPTUS_LOG, ItemId(FIRST_WOOD_LOG.0 + 7)),
    (block::PLACED_BAMBOO, ItemId(FIRST_WOOD_LOG.0 + 8)),
    (block::POWER_BELT, POWER_BELT_ITEM),
    (block::MILL, MILL_ITEM),
    (block::GRAIN_SILO, GRAIN_SILO_ITEM),
    (block::FARM_DEPOT, FARM_DEPOT_ITEM),
    (block::SPRINKLER, SPRINKLER_ITEM),
    (block::POWER_BREAKER, POWER_BREAKER_ITEM),
    (block::GROW_LIGHT, GROW_LIGHT_ITEM),
    (block::HEATER, HEATER_ITEM),
    (block::PASTURE_GATE, PASTURE_GATE_ITEM),
    (block::WOOD_FENCE, WOOD_FENCE_ITEM),
    (block::DAIRY, DAIRY_ITEM),
    (block::ABATTOIR, ABATTOIR_ITEM),
    (block::FISHING_PLATFORM, FISHING_PLATFORM_ITEM),
    (block::FISH_HOUSE, FISH_HOUSE_ITEM),
    (block::LOGIC_BENCH, LOGIC_BENCH_ITEM),
    (block::BED, BED_ITEM),
];
