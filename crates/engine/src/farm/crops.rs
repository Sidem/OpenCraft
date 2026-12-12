//! The crop table (`FARM-FIELD`, `FOOD-SYM`): three crops for three climates (wheat temperate, potatoes cool and wet,
//! soybeans warm and nitrogen-fixing; `docs/specs/archive/food.md` section 3) with real agronomic parameters (thermal time,
//! base/sow/frost temperatures, maximum yield, seed rate, straw ratio, optimal moisture range, nitrogen fixation).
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
    Wheat = 0,
    Soybeans = 1,
    Potatoes = 2,
}

pub const CROP_COUNT: usize = 3;

impl CropId {
    pub const fn from_u8(v: u8) -> Option<CropId> {
        match v {
            0 => Some(CropId::Wheat),
            1 => Some(CropId::Soybeans),
            2 => Some(CropId::Potatoes),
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
    /// True for legumes (soybeans) that fix atmospheric nitrogen (`FARM-SOIL`).
    pub fixes_n: bool,
    /// Whole-crop nutrient uptake per tonne of main product (kg N, kg P₂O₅, kg K₂O) (`FARM-SOIL`).
    pub n_per_t: f64,
    pub p_per_t: f64,
    pub k_per_t: f64,
    /// Share of whole-crop N carried away in the harvested product (remainder stays in straw/stubble).
    pub n_in_product: f64,
    /// Atmospheric nitrogen fixed per crop cycle (kg N/ha; >0 for legumes).
    pub fixes_n_kg: f64,
    /// Visual canopy height in blocks at full maturity (hundredths of a block, for GPU crop renderer).
    pub height_cm: u16,
}

pub const CROPS: [CropSpec; CROP_COUNT] = [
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
        fixes_n: false,
        n_per_t: 32.0,
        p_per_t: 7.0,
        k_per_t: 10.5,
        n_in_product: 25.0 / 32.0,
        fixes_n_kg: 0.0,
        height_cm: 95,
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
        fixes_n: true,
        n_per_t: 0.0,
        p_per_t: 12.0,
        k_per_t: 22.0,
        n_in_product: 0.0,
        fixes_n_kg: 110.0,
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
        fixes_n: false,
        n_per_t: 18.0,
        p_per_t: 6.0,
        k_per_t: 26.0,
        n_in_product: 0.80,
        fixes_n_kg: 0.0,
        height_cm: 58,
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
    /// Crops lose yield in drought and in saturated waterlogged beds.
    pub fn moisture_factor(&self, moisture: u16) -> u32 {
        let m = u32::from(moisture);
        let lo = u32::from(self.opt_moisture_min);
        let hi = u32::from(self.opt_moisture_max);
        if m >= lo && m <= hi {
            return 1000;
        }
        if m < lo {
            return 300 + 700 * m / lo.max(1);
        }
        // Above optimal moisture: waterlogged.
        let span = (1000 - hi).max(1);
        let excess = (m - hi).min(span);
        1000 - 350 * excess / span
    }
}
