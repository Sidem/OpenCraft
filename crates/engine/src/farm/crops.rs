//! Global staple crop table (`FARM-FIELD`): eight crops with real agronomic parameters (thermal time, base/sow/frost
//! temperatures, maximum yield, seed rate, straw ratio, optimal moisture range, paddy flooding, and nitrogen fixation).
//!
//! Invariants: [`CropId`] discriminants are append-only (`u8` stored in saves). Every crop maps 1:1 to a sowable
//! [`ItemId`] in `item/later.rs`. To add a crop: append a [`CropId`] variant, add its item constant, and append a row
//! to [`CROPS`].

use crate::item::{self, ItemId};

/// Square metres represented by one world farmland cell (15 × 15 m = 225 m² = 0.0225 ha).
pub const CELL_M2: u64 = 225;
/// Kilograms of grain, tubers, forage or straw represented by one inventory item.
pub const ITEM_KG: u64 = 10;
/// Biology speed multiplier relative to the 36-day game year (`D-043`, `docs/specs/farm.md`).
pub const BIOLOGY_SPEED: u64 = 6;
/// Hand harvest captures this percentage of full yield (lossy by design; Farm machine gathers 100%).
pub const HAND_RECOVERY_PCT: u64 = 65;

/// Append-only crop species ids saved as a single byte per field.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum CropId {
    Barley = 0,
    Wheat = 1,
    Maize = 2,
    Rice = 3,
    Soybeans = 4,
    Potatoes = 5,
    Clover = 6,
    CoverCrop = 7,
}

pub const CROP_COUNT: usize = 8;

impl CropId {
    pub const fn from_u8(v: u8) -> Option<CropId> {
        match v {
            0 => Some(CropId::Barley),
            1 => Some(CropId::Wheat),
            2 => Some(CropId::Maize),
            3 => Some(CropId::Rice),
            4 => Some(CropId::Soybeans),
            5 => Some(CropId::Potatoes),
            6 => Some(CropId::Clover),
            7 => Some(CropId::CoverCrop),
            _ => None,
        }
    }

    #[inline]
    pub const fn spec(self) -> &'static CropSpec {
        &CROPS[self as usize]
    }
}

/// Agronomic specification of one crop species (integer tenths-of-degree and kg/ha units for determinism).
#[derive(Clone, Copy, Debug)]
pub struct CropSpec {
    pub id: CropId,
    pub name: &'static str,
    /// Item that sows this crop and is harvested from it.
    pub item: ItemId,
    /// Base temperature for GDD accumulation (tenths of °C).
    pub base_t: i32,
    /// Minimum daily mean temperature to begin growing (tenths of °C); colder seed waits in soil.
    pub sow_above_t: i32,
    /// Daily mean temperature below which an active crop is killed by frost (tenths of °C).
    pub frost_t: i32,
    /// Thermal time required from emergence to harvest (tenths of °C · real days).
    pub gdd_tenths: u32,
    /// Potential yield with optimal soil, moisture and light (kg/ha).
    pub ymax_kg_ha: u32,
    /// Seed required per hectare (kg/ha).
    pub seed_kg_ha: u32,
    /// Straw byproduct per tonne of main harvest (tenths of a tonne; e.g. 13 = 1.3 t straw / t grain).
    pub straw_tenths: u16,
    /// Optimal soil moisture band (thousandths of field capacity, 0..=1000).
    pub opt_moisture_min: u16,
    pub opt_moisture_max: u16,
    /// True for paddy crops (rice) that thrive in flooded/saturated beds and suffer heavily in dry soil.
    pub paddy: bool,
    /// True for legumes (soybeans, clover) that fix atmospheric nitrogen (`FARM-SOIL`).
    pub fixes_n: bool,
    /// Whole-crop nutrient uptake per tonne of main product (kg N, kg P₂O₅, kg K₂O) (`FARM-SOIL`).
    pub n_per_t: f64,
    pub p_per_t: f64,
    pub k_per_t: f64,
    /// Share of whole-crop N carried away in the harvested product (remainder stays in straw/stubble).
    pub n_in_product: f64,
    /// Atmospheric nitrogen fixed per crop cycle (kg N/ha; >0 for legumes & cover crop).
    pub fixes_n_kg: f64,
    /// Multiplier on winter mineral-N leaching (`1.0` normal, `0.5` for Cover Crop halving leaching).
    pub leach_scale: f64,
    /// Visual canopy height in blocks at full maturity (hundredths of a block, for GPU crop renderer).
    pub height_cm: u16,
}

pub const CROPS: [CropSpec; CROP_COUNT] = [
    CropSpec {
        id: CropId::Barley,
        name: "Barley",
        item: item::BARLEY,
        base_t: 0,
        sow_above_t: 50,
        frost_t: -40,
        gdd_tenths: 14_000,
        ymax_kg_ha: 6_500,
        seed_kg_ha: 175,
        straw_tenths: 13,
        opt_moisture_min: 400,
        opt_moisture_max: 850,
        paddy: false,
        fixes_n: false,
        n_per_t: 32.0,
        p_per_t: 7.0,
        k_per_t: 10.5,
        n_in_product: 25.0 / 32.0,
        fixes_n_kg: 0.0,
        leach_scale: 1.0,
        height_cm: 82,
    },
    CropSpec {
        id: CropId::Wheat,
        name: "Wheat",
        item: item::WHEAT,
        base_t: 0,
        sow_above_t: 60,
        frost_t: -40,
        gdd_tenths: 17_000,
        ymax_kg_ha: 8_000,
        seed_kg_ha: 175,
        straw_tenths: 13,
        opt_moisture_min: 450,
        opt_moisture_max: 850,
        paddy: false,
        fixes_n: false,
        n_per_t: 32.0,
        p_per_t: 7.0,
        k_per_t: 10.5,
        n_in_product: 25.0 / 32.0,
        fixes_n_kg: 0.0,
        leach_scale: 1.0,
        height_cm: 95,
    },
    CropSpec {
        id: CropId::Maize,
        name: "Maize",
        item: item::MAIZE,
        base_t: 100,
        sow_above_t: 120,
        frost_t: 0,
        gdd_tenths: 15_000,
        ymax_kg_ha: 10_000,
        seed_kg_ha: 25,
        straw_tenths: 10,
        opt_moisture_min: 500,
        opt_moisture_max: 850,
        paddy: false,
        fixes_n: false,
        n_per_t: 22.0,
        p_per_t: 8.0,
        k_per_t: 18.0,
        n_in_product: 0.65,
        fixes_n_kg: 0.0,
        leach_scale: 1.0,
        height_cm: 165,
    },
    CropSpec {
        id: CropId::Rice,
        name: "Rice",
        item: item::RICE,
        base_t: 100,
        sow_above_t: 140,
        frost_t: 20,
        gdd_tenths: 16_000,
        ymax_kg_ha: 7_500,
        seed_kg_ha: 100,
        straw_tenths: 12,
        opt_moisture_min: 750,
        opt_moisture_max: 1000,
        paddy: true,
        fixes_n: false,
        n_per_t: 24.0,
        p_per_t: 7.5,
        k_per_t: 14.0,
        n_in_product: 0.70,
        fixes_n_kg: 0.0,
        leach_scale: 1.0,
        height_cm: 92,
    },
    CropSpec {
        id: CropId::Soybeans,
        name: "Soybeans",
        item: item::SOYBEANS,
        base_t: 100,
        sow_above_t: 120,
        frost_t: 0,
        gdd_tenths: 13_500,
        ymax_kg_ha: 3_500,
        seed_kg_ha: 75,
        straw_tenths: 8,
        opt_moisture_min: 450,
        opt_moisture_max: 850,
        paddy: false,
        fixes_n: true,
        n_per_t: 0.0,
        p_per_t: 12.0,
        k_per_t: 22.0,
        n_in_product: 0.0,
        fixes_n_kg: 110.0,
        leach_scale: 1.0,
        height_cm: 72,
    },
    CropSpec {
        id: CropId::Potatoes,
        name: "Potatoes",
        item: item::POTATO,
        base_t: 40,
        sow_above_t: 60,
        frost_t: -20,
        gdd_tenths: 12_000,
        ymax_kg_ha: 12_000,
        seed_kg_ha: 200,
        straw_tenths: 0,
        opt_moisture_min: 550,
        opt_moisture_max: 850,
        paddy: false,
        fixes_n: false,
        n_per_t: 18.0,
        p_per_t: 6.0,
        k_per_t: 26.0,
        n_in_product: 0.80,
        fixes_n_kg: 0.0,
        leach_scale: 1.0,
        height_cm: 58,
    },
    CropSpec {
        id: CropId::Clover,
        name: "Clover",
        item: item::CLOVER,
        base_t: 50,
        sow_above_t: 70,
        frost_t: -60,
        gdd_tenths: 9_000,
        ymax_kg_ha: 8_000,
        seed_kg_ha: 12,
        straw_tenths: 0,
        opt_moisture_min: 450,
        opt_moisture_max: 900,
        paddy: false,
        fixes_n: true,
        n_per_t: 0.0,
        p_per_t: 6.0,
        k_per_t: 25.0,
        n_in_product: 0.0,
        fixes_n_kg: 150.0,
        leach_scale: 1.0,
        height_cm: 42,
    },
    CropSpec {
        id: CropId::CoverCrop,
        name: "Cover Crop",
        item: item::COVER_SEED,
        base_t: 20,
        sow_above_t: 30,
        frost_t: -100,
        gdd_tenths: 8_000,
        ymax_kg_ha: 4_000,
        seed_kg_ha: 40,
        straw_tenths: 0,
        opt_moisture_min: 350,
        opt_moisture_max: 900,
        paddy: false,
        fixes_n: false,
        n_per_t: 0.0,
        p_per_t: 2.0,
        k_per_t: 4.0,
        n_in_product: 0.0,
        fixes_n_kg: 25.0,
        leach_scale: 0.5,
        height_cm: 52,
    },
];

/// Returns the crop sown by `item`, if `item` is a crop seed/grain.
pub const fn crop_of_item(item: ItemId) -> Option<CropId> {
    let mut i = 0;
    while i < CROP_COUNT {
        if CROPS[i].item.0 == item.0 {
            return Some(CROPS[i].id);
        }
        i += 1;
    }
    None
}

impl CropSpec {
    /// Seed items needed to sow a field of `cells` farmland cells (at least 1 item).
    pub fn seed_items(&self, cells: u16) -> u32 {
        let denom = 10_000 * ITEM_KG;
        let num = u64::from(cells) * u64::from(self.seed_kg_ha) * CELL_M2;
        num.div_ceil(denom).max(1) as u32
    }

    /// Moisture multiplier in thousandths (`200..=1000`) for a soil moisture reading (`0..=1000`).
    /// Dryland crops lose yield in drought and in saturated waterlogged beds; paddy rice thrives when flooded.
    pub fn moisture_factor(&self, moisture: u16) -> u32 {
        let m = u32::from(moisture);
        let lo = u32::from(self.opt_moisture_min);
        let hi = u32::from(self.opt_moisture_max);
        if m >= lo && m <= hi {
            return 1000;
        }
        if m < lo {
            let floor = if self.paddy { 150 } else { 300 };
            return floor + (1000 - floor) * m / lo.max(1);
        }
        // Above optimal moisture (only non-paddy crops can get waterlogged).
        let span = (1000 - hi).max(1);
        let excess = (m - hi).min(span);
        1000 - 350 * excess / span
    }
}
