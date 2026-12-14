//! Data-driven livestock species specifications (`FARM-STOCK`), calibrated directly to `tools/farm-model/src/herd.rs`
//! at `k = 6`× biology speed (`D-043`, `D-052`).

use crate::item::{
    self, ItemId, BRAN, CATTLE_CRATE, CATTLE_PAIR, CHICKEN_CRATE, CHICKEN_PAIR, EGGS, MILK, PIG_CRATE, PIG_PAIR,
    POTATO, SHEEP_CRATE, SHEEP_PAIR, STRAW, WHEAT, WHEY, WOOL,
};

/// Livestock species index (saved as `u8`; append-only).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Species {
    Cattle = 0,
    Sheep = 1,
    Pig = 2,
    Chicken = 3,
}

pub const SPECIES_COUNT: usize = 4;

impl Species {
    pub const ALL: [Species; SPECIES_COUNT] = [Species::Cattle, Species::Sheep, Species::Pig, Species::Chicken];

    pub const fn from_u8(v: u8) -> Option<Species> {
        match v {
            0 => Some(Species::Cattle),
            1 => Some(Species::Sheep),
            2 => Some(Species::Pig),
            3 => Some(Species::Chicken),
            _ => None,
        }
    }

    #[inline]
    pub const fn spec(self) -> &'static SpeciesSpec {
        &SPECIES[self as usize]
    }
}

/// Biological and production parameters of one livestock species.
#[derive(Clone, Copy, Debug)]
pub struct SpeciesSpec {
    pub id: Species,
    pub name: &'static str,
    pub young_name: &'static str,
    /// Surplus livestock transport crate item (relocate to another pen or process in an Abattoir).
    pub crate_item: ItemId,
    /// Starter breeding pair delivered by a Harbour (accepted only by an empty enclosed gate; never processed).
    pub pair_item: ItemId,
    /// Primary renewable product (`MILK`, `WOOL`, `EGGS`, or `ItemId::NONE` for meat-only pigs).
    pub product_item: ItemId,
    /// True if this species grazes world grass pasture (`Cattle`, `Sheep`); false for grain/forage trough feeders.
    pub grazes_grass: bool,
    /// Game-days from birth to breeding maturity (scaled by `k = 6`).
    pub mature_days: u16,
    /// Game-days of gestation between mating and birth.
    pub gestation_days: u16,
    /// Minimum offspring per birth (1 for cattle/sheep, 2..3 for pigs/chicks).
    pub litter_min: u8,
    pub litter_max: u8,
    /// Daily dry-matter grass/feed intake per adult head (tenths of kg DM per game-day).
    pub feed_tenths_day: u16,
    /// Renewable product output per mature adult female per game-day (milli-items; 1000 = 1 item/day), before the pen's
    /// `YIELD` (`pen.rs`). Ten times the calibrated rows, which a pen gave in play: it collected a whole day's worth ten
    /// times a day.
    pub product_milli_day: u16,
    /// Manure FYM output per adult head per game-day (milli-items; 1000 = 1 Manure item/day).
    pub manure_milli_day: u16,
    /// Pasture excretion N returned directly to grass cover growth per defecation (units).
    pub dung_n_units: u16,
    /// Base walk speed in mm per 60 Hz tick (1000 mm = 1 block; e.g. 24 mm/tick ≈ 1.44 blocks/sec).
    pub base_speed_mm: i32,
    /// Thermal comfort band (tenths of °C) before cold/heat discomfort slows output or raises tiredness.
    pub comfort_min_t: i16,
    pub comfort_max_t: i16,
    /// Target visual adult shoulder height in hundredths of a block (for bounding/culling & HUD).
    pub visual_height_cm: u16,
    /// Adult torso as a capsule along the heading (mm), matching the barrel of the sculpted mesh
    /// (`web/src/render/animal-meshes.ts`): its centre's offset forward of the animal's position, the half-length of
    /// its core segment and its radius (half the barrel's width). Heads and tails stay outside, so herd mates can
    /// stand flank to flank (`collide.rs`).
    pub body_center_mm: i32,
    pub body_half_mm: i32,
    pub body_radius_mm: i32,
    /// Adult walk stride (cm the body travels per full four-beat leg cycle); the renderer steps the legs by distance
    /// walked over this, so hooves plant instead of sliding (`animal_view.rs`).
    pub stride_cm: u16,
}

pub const SPECIES: [SpeciesSpec; SPECIES_COUNT] = [
    // Cattle: dairy/beef dual-purpose grazers. Calibrated to herd.rs (21 kg DM/d, ~12 Milk crates/day at k=6 before YIELD, rich FYM).
    SpeciesSpec {
        id: Species::Cattle,
        name: "Cattle",
        young_name: "Calf",
        crate_item: CATTLE_CRATE,
        pair_item: CATTLE_PAIR,
        product_item: MILK,
        grazes_grass: true,
        mature_days: 12,
        gestation_days: 6,
        litter_min: 1,
        litter_max: 1,
        feed_tenths_day: 210,
        product_milli_day: 12_000,
        manure_milli_day: 650,
        dung_n_units: 40,
        base_speed_mm: 20,
        comfort_min_t: -40,
        comfort_max_t: 260,
        visual_height_cm: 135,
        body_center_mm: -30,
        body_half_mm: 400,
        body_radius_mm: 310,
        stride_cm: 110,
    },
    // Sheep: hardy grazers yielding wool fleece and grazing hills/pastures cleanly.
    SpeciesSpec {
        id: Species::Sheep,
        name: "Sheep",
        young_name: "Lamb",
        crate_item: SHEEP_CRATE,
        pair_item: SHEEP_PAIR,
        product_item: WOOL,
        grazes_grass: true,
        mature_days: 9,
        gestation_days: 4,
        litter_min: 1,
        litter_max: 2,
        feed_tenths_day: 45,
        product_milli_day: 4_500,
        manure_milli_day: 240,
        dung_n_units: 18,
        base_speed_mm: 24,
        comfort_min_t: -80,
        comfort_max_t: 230,
        visual_height_cm: 88,
        body_center_mm: -30,
        body_half_mm: 200,
        body_radius_mm: 290,
        stride_cm: 75,
    },
    // Pigs: fast-breeding grain/whey/potato trough feeders yielding high carcass crates & manure.
    SpeciesSpec {
        id: Species::Pig,
        name: "Pig",
        young_name: "Piglet",
        crate_item: PIG_CRATE,
        pair_item: PIG_PAIR,
        product_item: ItemId::NONE,
        grazes_grass: false,
        mature_days: 6,
        gestation_days: 3,
        litter_min: 2,
        litter_max: 3,
        feed_tenths_day: 80,
        product_milli_day: 0,
        manure_milli_day: 360,
        dung_n_units: 22,
        base_speed_mm: 26,
        comfort_min_t: 20,
        comfort_max_t: 270,
        visual_height_cm: 78,
        body_center_mm: -20,
        body_half_mm: 200,
        body_radius_mm: 260,
        stride_cm: 62,
    },
    // Chickens: prolific egg layers eating grain and bran.
    SpeciesSpec {
        id: Species::Chicken,
        name: "Chicken",
        young_name: "Chick",
        crate_item: CHICKEN_CRATE,
        pair_item: CHICKEN_PAIR,
        product_item: EGGS,
        grazes_grass: false,
        mature_days: 4,
        gestation_days: 2,
        litter_min: 2,
        litter_max: 3,
        feed_tenths_day: 16,
        product_milli_day: 7_000,
        manure_milli_day: 90,
        dung_n_units: 8,
        base_speed_mm: 30,
        comfort_min_t: 40,
        comfort_max_t: 290,
        visual_height_cm: 48,
        body_center_mm: -20,
        body_half_mm: 70,
        body_radius_mm: 150,
        stride_cm: 30,
    },
];

/// Returns which species a surplus livestock transport crate holds, if any.
pub const fn species_of_crate(item: ItemId) -> Option<Species> {
    match item {
        CATTLE_CRATE => Some(Species::Cattle),
        SHEEP_CRATE => Some(Species::Sheep),
        PIG_CRATE => Some(Species::Pig),
        CHICKEN_CRATE => Some(Species::Chicken),
        _ => None,
    }
}

/// True if `item` is a surplus livestock transport crate (relocation or Abattoir).
#[inline]
pub const fn is_livestock_crate(item: ItemId) -> bool {
    species_of_crate(item).is_some()
}

/// Returns which species a harbour starter breeding pair holds, if any.
pub const fn species_of_pair(item: ItemId) -> Option<Species> {
    match item {
        CATTLE_PAIR => Some(Species::Cattle),
        SHEEP_PAIR => Some(Species::Sheep),
        PIG_PAIR => Some(Species::Pig),
        CHICKEN_PAIR => Some(Species::Chicken),
        _ => None,
    }
}

/// True if `item` is a harbour starter breeding pair (accepted only by an empty enclosed gate; never processed).
#[inline]
pub const fn is_breeding_pair(item: ItemId) -> bool {
    species_of_pair(item).is_some()
}

/// Feed dry-matter value (tenths of kg DM) of one item deposited into a Pasture Gate's feed trough.
pub const fn feed_value_tenths(item: ItemId) -> u16 {
    match item {
        WHEAT | BRAN => 100, // 10 kg grain or bran
        WHEY => 85,          // 8.5 kg liquid dairy whey
        STRAW => 75,         // 7.5 kg forage/straw
        POTATO => 60,        // 6.0 kg DM root feed
        _ => 0,
    }
}

/// True if `item` is accepted by a Pasture Gate as livestock feed.
#[inline]
pub const fn is_feed_item(item: ItemId) -> bool {
    feed_value_tenths(item) > 0
}

/// All livestock products produced by pens (re-exported for town upkeep and tests).
pub const STOCK_PRODUCTS: [ItemId; 4] = [item::MILK, item::EGGS, item::WOOL, item::MANURE];
