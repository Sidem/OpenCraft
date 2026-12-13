//! Fishing grounds and their fish stocks (`FISH-GROUND`, `docs/specs/fish.md`; core state on `Sim`).
//!
//! Where the grounds are is a pure function of seed and column (`grounds.rs`); what one holds is a Schaefer stock
//! (`stock.rs`) whose unfished size `K` comes from the real shelf-sea yield ([`SHELF_KG_KM2`], `Q-06`) over the
//! ground's area: MSY `= r·K/4` a real year, so `K = 4·yield·area/r`. Cooler water is richer (±25%).
//!
//! Invariants: only fished grounds have a record (`records`, saved in id order; an untouched ground saves 0 bytes).
//! The per-ground survey cache is derived and never saved. To add a stock kind: a row in [`KINDS`] (append only, its
//! index is saved nowhere but picked by [`Fisheries::ground`]). Managed fishing lands fish through [`Fisheries::haul`]
//! (platforms and boats, `haul.rs`), the rod through [`Fisheries::take_kg`] (`rod.rs`, whose lines in the water are `casts`).

pub mod card;
mod grounds;
pub mod haul;
pub mod rod;
mod save;
pub mod stock;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::math::hash2;
use crate::worldgen::WorldGen;

pub use grounds::{Layout, CELL, HOTSPOTS, STRIDE};
pub use rod::Cast;
use stock::Record;

/// Sustainable yield of a shelf sea, kg a km² a real year (North Sea: about 2 Mt over 575,000 km², ICES).
pub const SHELF_KG_KM2: u64 = 3500;
/// Grounds hold and give this many times the real shelf yield, so a few platforms feed a city (D-068; measured in
/// `food/tests/pull.rs`). The largest ground's `K` stays far below `u32` kg (`Record::b_kg`).
pub const FISH_YIELD: u64 = 20;
/// Ground area of one cell (`D-043`: 1 cell = 225 m²).
pub const CELL_M2: u64 = 225;

/// A kind of fish stock: a name and intrinsic growth `r` (thousandths a real year; CMSY priors, Froese et al. 2017).
pub struct Kind {
    pub name: &'static str,
    pub r_milli: u64,
}

/// Oily open-water fish (herring), white bottom fish (cod) and slow-growing cold-water stock.
pub const KINDS: [Kind; 3] = [
    Kind { name: "Oily fish", r_milli: 1000 },
    Kind { name: "White fish", r_milli: 500 },
    Kind { name: "Slow stock", r_milli: 250 },
];
pub const OILY: u8 = 0;
pub const WHITE: u8 = 1;
pub const SLOW: u8 = 2;

/// One fishing ground: what it holds and where sea birds gather over it.
#[derive(Clone, Debug)]
pub struct Ground {
    pub id: (i32, i32),
    pub kind: u8,
    /// Patch cells (`STRIDE²` per lattice sample) and richness (thousandths of the shelf yield).
    pub cells: u32,
    pub rich_milli: u32,
    /// Unfished stock, kg of whole fish.
    pub k_kg: u64,
    pub hot: Vec<(i32, i32)>,
}

impl Ground {
    pub fn r_milli(&self) -> u64 {
        KINDS[usize::from(self.kind)].r_milli
    }

    /// Maximum sustainable yield, kg a game year (at biology k).
    pub fn msy_kg_year(&self) -> u64 {
        self.r_milli() * stock::BIOLOGY_K * self.k_kg / 4000
    }
}

/// The world's fishing: the fished grounds' stocks and the rods' lines in the water (by player).
#[derive(Default)]
pub struct Fisheries {
    pub records: BTreeMap<(i32, i32), Record>,
    pub casts: BTreeMap<u8, Cast>,
    cache: RefCell<Cache>,
}

/// Grounds surveyed so far, and the noise fields of the seed they belong to (derived, never saved).
#[derive(Default)]
struct Cache {
    layout: Option<Rc<Layout>>,
    grounds: FxHashMap<(i32, i32), Option<Rc<Ground>>>,
}

impl Fisheries {
    /// The noise fields for `gen`'s seed (built once).
    pub fn layout(&self, gen: &WorldGen) -> Rc<Layout> {
        let mut c = self.cache.borrow_mut();
        if c.layout.as_ref().is_none_or(|l| l.seed() != gen.seed()) {
            *c = Cache { layout: Some(Rc::new(Layout::new(gen.seed()))), grounds: FxHashMap::default() };
        }
        c.layout.clone().expect("built above")
    }

    /// Ground `id`, if its square holds one.
    pub fn ground(&self, gen: &WorldGen, id: (i32, i32)) -> Option<Rc<Ground>> {
        let layout = self.layout(gen);
        if let Some(g) = self.cache.borrow().grounds.get(&id) {
            return g.clone();
        }
        let ground = layout.survey(gen, id).map(|s| Rc::new(make_ground(gen, &layout, id, s)));
        self.cache.borrow_mut().grounds.insert(id, ground.clone());
        ground
    }

    /// The ground whose fish live at column `(x, z)`.
    pub fn ground_at(&self, gen: &WorldGen, x: i32, z: i32) -> Option<Rc<Ground>> {
        let layout = self.layout(gen);
        if !layout.in_patch(Layout::depth(gen, x, z), x, z) {
            return None;
        }
        self.ground(gen, layout.owner(x, z))
    }

    /// Stock of `ground` on `today`, kg (a ground nobody fished is full; nothing is written).
    pub fn stock_kg(&self, ground: &Ground, today: u32) -> u64 {
        match self.records.get(&ground.id) {
            Some(r) => {
                let mut r = *r;
                r.catch_up(ground.k_kg, ground.r_milli(), today);
                u64::from(r.b_kg)
            }
            None => ground.k_kg,
        }
    }

    /// Fishes `ground` for one game day at mortality `f_milli` (thousandths of the stock a game year) on `today`:
    /// brings its stock up to date, takes the catch and returns the kilograms caught.
    pub fn take(&mut self, ground: &Ground, today: u32, f_milli: u32) -> u32 {
        let r = self.records.entry(ground.id).or_insert_with(|| Record::unfished(ground.k_kg, today));
        r.catch_up(ground.k_kg, ground.r_milli(), today);
        r.take(f_milli)
    }

    /// Takes `kg` from `ground` on `today` (one fish on a rod), as much as it holds; returns the kilograms taken.
    pub fn take_kg(&mut self, ground: &Ground, today: u32, kg: u32) -> u32 {
        let r = self.records.entry(ground.id).or_insert_with(|| Record::unfished(ground.k_kg, today));
        r.catch_up(ground.k_kg, ground.r_milli(), today);
        let taken = kg.min(r.b_kg);
        r.b_kg -= taken;
        taken
    }
}

/// A ground from its survey: kind by depth and water temperature, richness by temperature, `K` from its area.
fn make_ground(gen: &WorldGen, layout: &Layout, id: (i32, i32), s: grounds::Survey) -> Ground {
    let (ax, az) = layout.anchor(id.0, id.1);
    let (temp, _) = gen.climate_at(ax, az);
    let mean_depth = s.depth_sum / s.samples;
    let roll = hash2(layout.seed() ^ 0xF15C_1D00, id.0, id.1) % 100;
    let kind = if temp < -0.2 && roll < 35 {
        SLOW
    } else if roll < if mean_depth >= 8 { 65 } else { 30 } {
        OILY
    } else {
        WHITE
    };
    let rich_milli = (1000.0 - (temp * 600.0).clamp(-250.0, 250.0)) as u32;
    let cells = s.samples * (STRIDE * STRIDE) as u32;
    let r_milli = KINDS[usize::from(kind)].r_milli;
    // K = 4 · yield · area / r, with area = cells · 225 m².
    let k_kg =
        4 * FISH_YIELD * SHELF_KG_KM2 * u64::from(cells) * CELL_M2 * u64::from(rich_milli) / (1_000_000 * r_milli);
    Ground { id, kind, cells, rich_milli, k_kg, hot: s.hot }
}
