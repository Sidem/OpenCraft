//! Fenced livestock grazing pen (`FARM-STOCK`): anchored at a `PASTURE_GATE`, detects enclosed open-sky world grass
//! event-driven on placement & `Sim::block_changed` (zero per-tick scanning), grows grass cover (`0..=5000 kg DM/ha`)
//! from season/rain/climate + animal excretion N/P/K, and steps up to [`MAX_PEN_AGENTS`] autonomous neural-net animals.

use std::collections::VecDeque;

use crate::block::{self, BlockId, AIR, PASTURE_GATE, RAILING, WOOD_FENCE};
use crate::daytime::{sunlight, DAY_TICKS, YEAR_DAYS};
use crate::item::ItemId;
use crate::math::IVec3;
use crate::weather::{Atmosphere, Climate, Reading};
use crate::world::World;

use super::agent::{Animal, PeerView, PenEnv, BRAIN_INTERVAL, TAU_MRAD};
use super::collide::{body_radius_mm, resolve_pen_collisions};
use super::genetics::{next_u64, Genome};
use super::species::Species;

/// Maximum span (blocks along X or Z) of one pasture pen's O(1) occupancy bitset (`32 × 32 = 1024` cells).
pub const MAX_PEN_SPAN: i32 = 32;
/// Maximum individual autonomous neural-net agents simulated inside a single pen (`D-052`).
pub const MAX_PEN_AGENTS: usize = 32;
/// Maximum grass cover (kg dry matter per hectare) on a rested lush pasture.
pub const MAX_COVER_KG_HA: u16 = 5000;
/// Grazing residual floor (kg DM/ha): animals stop grazing grass below this and eat from the feed trough.
pub const MIN_GRAZE_COVER: u16 = 1500;
/// Starting grass cover on a freshly fenced natural meadow.
pub const INITIAL_COVER_KG_HA: u16 = 3400;
/// Default target herd size before surplus mature animals are crated for output/abattoir.
pub const DEFAULT_TARGET_HEAD: u8 = 12;

/// Compact 32×32 O(1) walkable-cell bitset (128 bytes, zero heap allocations).
pub type CellMask = [u64; 16];

/// Side-effect outputs emitted by a pen for its `PASTURE_GATE` processor buffers.
#[derive(Default, Debug)]
pub struct PenOutput {
    pub main_item: ItemId,
    pub main_count: u32,
    pub crate_item: ItemId,
    pub crate_count: u32,
    pub manure_count: u32,
}

/// One fenced pasture pen anchored at a `PASTURE_GATE` block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pen {
    pub id: u32,
    /// World coordinates of the anchoring `PASTURE_GATE` block.
    pub gate: IVec3,
    pub species: Option<Species>,
    pub enclosed: bool,
    /// Minimum `(x, z)` corner of the 32×32 interior occupancy bitset.
    pub min_x: i32,
    pub min_z: i32,
    pub width: u8,
    pub depth: u8,
    /// O(1) walkable cell bitset (`bit = (z - min_z) * 32 + (x - min_x)`).
    pub mask: CellMask,
    /// Cached counts of walkable cells and open-sky turf/grass cells inside the enclosure.
    pub total_cells: u16,
    pub grass_cells: u16,
    /// Pasture grass cover (`0..=5000` kg DM/ha; drives grazing AND `LUSH-GRASS` blade height!).
    pub cover_kg_ha: u16,
    /// Accumulated excretion fertility bonus (0..=1000) boosting daily grass regrowth.
    pub dung_fertility: u16,
    /// Stored dry-matter feed in the gate's trough (tenths of kg DM, max 20_000 = 2,000 kg).
    pub trough_dm_tenths: u32,
    /// Fractional accumulators (milli-items; every 1000 emits 1 item to `PASTURE_GATE` buffers).
    pub product_milli: u32,
    pub manure_milli: u32,
    /// Last game-day on which daily grass growth & product yield ran.
    pub last_day: u64,
    /// Target adult head count before surplus mature animals are crated out (0 = `DEFAULT_TARGET_HEAD`).
    pub target_head: u8,
    /// Deterministic PRNG state for Mendelian crossover, litter sex, and mutations.
    pub rng: u64,
    pub next_animal_id: u32,
    /// Individual autonomous neural-net animals living inside this pasture.
    pub animals: Vec<Animal>,
}

/// True if `b` blocks animals at fence height (wood fence, railing, gate, door, or any solid wall).
#[inline]
pub fn is_fence_or_wall(b: BlockId) -> bool {
    matches!(b, WOOD_FENCE | RAILING | PASTURE_GATE) || block::is_door(b) || block::SOLID[b as usize]
}

/// True if a column `(x, y, z)` is walkable ground inside a pen (solid ground below, non-solid air/plant at `y`).
fn is_walkable_cell(world: &mut World, x: i32, y: i32, z: i32) -> bool {
    let floor = world.block_anywhere_or_generate(IVec3::new(x, y - 1, z));
    if !block::SOLID[floor as usize] || block::LIQUID[floor as usize] {
        return false;
    }
    let at = world.block_anywhere_or_generate(IVec3::new(x, y, z));
    let above = world.block_anywhere_or_generate(IVec3::new(x, y + 1, z));
    !is_fence_or_wall(at) && !block::LIQUID[at as usize] && !block::SOLID[above as usize]
}

impl Pen {
    pub fn new(id: u32, gate: IVec3, seed: u32, tick: u64) -> Pen {
        let mut rng = (u64::from(seed) << 32)
            ^ (u64::from(id) * 0x9E37_79B9)
            ^ ((gate.x as i64 as u64).wrapping_mul(73856093))
            ^ ((gate.z as i64 as u64).wrapping_mul(19349663));
        next_u64(&mut rng);
        Pen {
            id,
            gate,
            species: None,
            enclosed: false,
            min_x: gate.x,
            min_z: gate.z,
            width: 0,
            depth: 0,
            mask: [0u64; 16],
            total_cells: 0,
            grass_cells: 0,
            cover_kg_ha: INITIAL_COVER_KG_HA,
            dung_fertility: 200,
            trough_dm_tenths: 0,
            product_milli: 0,
            manure_milli: 0,
            last_day: tick / DAY_TICKS,
            target_head: DEFAULT_TARGET_HEAD,
            rng,
            next_animal_id: 1,
            animals: Vec::new(),
        }
    }

    /// O(1) bitset test whether world cell `(wx, wz)` is inside this pen's walkable pasture.
    #[inline]
    pub fn contains_cell(&self, wx: i32, wz: i32) -> bool {
        if !self.enclosed || self.width == 0 || self.depth == 0 {
            return false;
        }
        let dx = wx - self.min_x;
        let dz = wz - self.min_z;
        if dx < 0 || dz < 0 || dx >= i32::from(self.width) || dz >= i32::from(self.depth) {
            return false;
        }
        let bit = (dz as usize) * (MAX_PEN_SPAN as usize) + (dx as usize);
        (self.mask[bit >> 6] & (1u64 << (bit & 63))) != 0
    }

    /// True if a block edit at `pos` could alter this pen's fence perimeter or grass turf count.
    #[inline]
    pub fn affected_by(&self, pos: IVec3) -> bool {
        (pos.y - self.gate.y).abs() <= 2
            && (pos.x - self.gate.x).abs() <= MAX_PEN_SPAN
            && (pos.z - self.gate.z).abs() <= MAX_PEN_SPAN
    }

    /// Event-driven bounded 2D flood-fill detecting an enclosed paddock on any cardinal side of `self.gate`.
    /// Zero per-tick scanning; runs only when placed or when a nearby fence/turf block changes.
    pub fn refresh_enclosure(&mut self, world: &mut World) {
        const SIDES: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        let gy = self.gate.y;

        for (sx, sz) in SIDES {
            let start = (self.gate.x + sx, self.gate.z + sz);
            if !is_walkable_cell(world, start.0, gy, start.1) {
                continue;
            }
            if let Some((min_x, min_z, w, d, mask, total, grass)) = flood_paddock(world, self.gate, start) {
                self.enclosed = true;
                self.min_x = min_x;
                self.min_z = min_z;
                self.width = w;
                self.depth = d;
                self.mask = mask;
                self.total_cells = total;
                self.grass_cells = grass;
                self.clamp_animals_inside();
                return;
            }
        }
        self.enclosed = false;
        self.width = 0;
        self.depth = 0;
        self.mask = [0u64; 16];
        self.total_cells = 0;
        self.grass_cells = 0;
    }

    /// Adds a starter breeding pair (1 male + 1 female with diverse founder genomes) from a livestock crate.
    /// Returns `true` if accepted (pen must be enclosed, matching or empty species, and below cap).
    pub fn stock_from_crate(&mut self, species: Species) -> bool {
        if !self.enclosed || self.total_cells == 0 {
            return false;
        }
        if self.species.is_some_and(|s| s != species) {
            return false;
        }
        if self.animals.len() + 2 > MAX_PEN_AGENTS {
            return false;
        }
        self.species = Some(species);
        let mature_age = u64::from(species.spec().mature_days) * DAY_TICKS;
        for male in [false, true] {
            let (wx, wz) = self.random_cell();
            let yaw = (next_u64(&mut self.rng) % (TAU_MRAD as u64)) as i32;
            let genome = Genome::founder(species, &mut self.rng);
            let id = self.alloc_animal_id();
            self.animals.push(Animal::new(
                id,
                species,
                male,
                wx * 1000 + 500,
                self.gate.y * 1000,
                wz * 1000 + 500,
                yaw,
                mature_age,
                0,
                genome,
            ));
        }
        true
    }

    /// Adds feed dry matter to the pen's trough (returns true if accepted).
    pub fn add_feed(&mut self, dm_tenths: u16) -> bool {
        const MAX_TROUGH: u32 = 20_000;
        if dm_tenths == 0 || self.trough_dm_tenths >= MAX_TROUGH {
            return false;
        }
        self.trough_dm_tenths = (self.trough_dm_tenths + u32::from(dm_tenths)).min(MAX_TROUGH);
        true
    }

    /// Advances all autonomous agents in this pen by one 60 Hz tick, plus daily pasture growth & production.
    pub fn step(&mut self, world: &World, atmosphere: &Atmosphere, tick: u64) -> PenOutput {
        let mut out = PenOutput::default();
        if !self.enclosed || self.total_cells == 0 {
            return out;
        }

        // 1. Daily pasture grass growth, animal product yield, manure yield, and surplus crating.
        let day = tick / DAY_TICKS;
        if day > self.last_day {
            self.last_day = day;
            self.step_day(world, atmosphere, tick, &mut out);
        }

        if self.animals.is_empty() {
            return out;
        }

        // 2. Build lockstep-safe peer snapshot once per tick for cone-of-sight sensing.
        let peers: Vec<PeerView> = self
            .animals
            .iter()
            .map(|a| PeerView {
                id: a.id,
                male: a.male,
                mature: a.is_mature(),
                pregnant: a.gestation_ticks > 0,
                mother_id: a.mother_id,
                x_mm: a.x_mm,
                z_mm: a.z_mm,
                genome: a.genome,
                courtship_mul: a.phenotype().courtship_mul,
            })
            .collect();

        let sun = sunlight(tick); // 0..=1000
        let reading = Reading::at(atmosphere, world.generator(), self.gate.x, self.gate.y, self.gate.z);
        let climate = Climate::at(world.generator(), self.gate.x, self.gate.z);
        let temp_tenths = climate.day_mean(self.gate.y, tick).clamp(-300, 500) as i16;
        let night_or_rain: i16 = if sun < 250 {
            850
        } else if reading.sky.precip > 300 {
            450
        } else {
            -400
        };
        let env = PenEnv {
            cover_kg_ha: self.cover_kg_ha,
            has_trough_feed: self.trough_dm_tenths >= 10,
            trough_x_mm: self.gate.x * 1000 + 500,
            trough_z_mm: self.gate.z * 1000 + 500,
            night_or_rain,
            temp_tenths,
        };
        let can_breed = self.animals.len() < MAX_PEN_AGENTS;
        let min_x = self.min_x;
        let min_z = self.min_z;
        let width = self.width;
        let depth = self.depth;
        let mask = self.mask;
        let contains = |wx: i32, wz: i32| -> bool {
            let dx = wx - min_x;
            let dz = wz - min_z;
            if dx < 0 || dz < 0 || dx >= i32::from(width) || dz >= i32::from(depth) {
                return false;
            }
            let bit = (dz as usize) * (MAX_PEN_SPAN as usize) + (dx as usize);
            (mask[bit >> 6] & (1u64 << (bit & 63))) != 0
        };

        let mut grazed_bites = 0u32;
        let mut trough_bites = 0u32;
        let mut excretes = 0u32;
        let mut births: Vec<(Genome, Genome, u32, i32, i32, Species)> = Vec::new();

        for a in &mut self.animals {
            if (tick + u64::from(a.id)).is_multiple_of(BRAIN_INTERVAL) {
                a.think(&env, &peers, contains, can_breed);
            }
            let r = a.step_physics(&env, &peers, contains, can_breed, tick);
            if r.grazed_grass {
                grazed_bites += 1;
            }
            if r.ate_trough {
                trough_bites += 1;
            }
            if r.excreted {
                excretes += 1;
            }
            if let Some((sire_g, mom_id)) = r.newborn {
                births.push((a.genome, sire_g, mom_id, a.x_mm, a.z_mm, a.species));
            }
        }

        // Apply grazing impact to pasture cover (stopping at MIN_GRAZE_COVER = 1500 residual).
        if grazed_bites > 0 && self.grass_cells > 0 && self.cover_kg_ha > MIN_GRAZE_COVER {
            let drop = ((grazed_bites * 18) / u32::from(self.grass_cells).max(1)).max(1) as u16;
            self.cover_kg_ha = self.cover_kg_ha.saturating_sub(drop).max(MIN_GRAZE_COVER);
        }
        if trough_bites > 0 {
            self.trough_dm_tenths = self.trough_dm_tenths.saturating_sub(trough_bites * 4);
        }
        if excretes > 0 {
            let dung_n = self.species.map_or(15, |s| s.spec().dung_n_units);
            self.dung_fertility = self.dung_fertility.saturating_add((excretes as u16) * (dung_n / 4).max(2)).min(1000);
        }

        // Spawn genetically crossed Mendelian newborns beside their mothers (offset clear of mom's body)!
        for (mom_g, sire_g, mom_id, mx, mz, sp) in births {
            let spec = sp.spec();
            let span = (spec.litter_max - spec.litter_min + 1).max(1);
            let litter = spec.litter_min + (next_u64(&mut self.rng) % u64::from(span)) as u8;
            for _ in 0..litter {
                if self.animals.len() >= MAX_PEN_AGENTS {
                    break;
                }
                let child_g = Genome::crossover(mom_g, sire_g, &mut self.rng);
                let male = (next_u64(&mut self.rng) & 1) != 0;
                let yaw = (next_u64(&mut self.rng) % (TAU_MRAD as u64)) as i32;
                let id = self.alloc_animal_id();
                let mut child = Animal::new(id, sp, male, mx, self.gate.y * 1000, mz, yaw, 0, mom_id, child_g);
                let step = body_radius_mm(&child) * 2;
                let (s, c) = super::brain::sincos_mrad(yaw);
                let cx = mx + (c * step) / 1000;
                let cz = mz + (s * step) / 1000;
                if contains(cx.div_euclid(1000), cz.div_euclid(1000)) {
                    child.x_mm = cx;
                    child.z_mm = cz;
                }
                self.animals.push(child);
            }
        }

        // Hard pairwise push-apart collision solver so animals physically shove each other aside and never overlap!
        resolve_pen_collisions(&mut self.animals, contains);

        out
    }

    /// Daily pasture grass regrowth (`k = 6`, seasonal 2×/1.5×/0.5×/0×, ATMOS rain + dung N/P/K) & herd outputs.
    fn step_day(&mut self, world: &World, atmosphere: &Atmosphere, tick: u64, out: &mut PenOutput) {
        // 1. Seasonal grass cover growth (saturating at MAX_COVER_KG_HA = 5,000 kg DM/ha).
        let season = ((tick / DAY_TICKS) / (YEAR_DAYS / 4)) % 4;
        let season_mul: u32 = match season {
            0 => 200, // Spring: 2.0× flush
            1 => 150, // Summer: 1.5×
            2 => 50,  // Autumn: 0.5×
            _ => 0,   // Winter: dormant (0 growth)
        };
        if self.grass_cells > 0 && season_mul > 0 && self.cover_kg_ha < MAX_COVER_KG_HA {
            let r = Reading::at(atmosphere, world.generator(), self.gate.x, self.gate.y, self.gate.z);
            let rain_bonus = if !r.snow && r.sky.precip > 0 { 130 } else { 100 };
            let fert_bonus = 75 + (u32::from(self.dung_fertility) * 55) / 1000; // 75%..130% from excretion!
            let headroom = u32::from(MAX_COVER_KG_HA - self.cover_kg_ha);
            let growth = ((320 * season_mul / 100) * rain_bonus / 100 * fert_bonus / 100).min(headroom) as u16;
            self.cover_kg_ha = (self.cover_kg_ha + growth).min(MAX_COVER_KG_HA);
            self.dung_fertility = self.dung_fertility.saturating_sub(18);
        }

        // 2. Compute herd daily renewable production (milk/eggs/wool) & manure, weighted by each animal's genome!
        let Some(sp) = self.species else { return };
        let spec = sp.spec();
        for a in &self.animals {
            if a.hunger >= 900 {
                continue; // Starving animals pause production until fed.
            }
            let p = a.phenotype();
            let fed_factor = if a.hunger < 600 { 1000u32 } else { 500 };
            if a.is_mature() {
                // Manure output from every fed adult.
                self.manure_milli += (u32::from(spec.manure_milli_day) * fed_factor) / 1000;
                // Renewable product: females produce Milk / Eggs; all sheep produce Wool (scaled by fleece gene!).
                if spec.product_milli_day > 0 && (!a.male || sp == Species::Sheep) {
                    let trait_mul = if sp == Species::Sheep {
                        u32::from(p.wool_mul)
                    } else {
                        (u32::from(p.yield_mul) * u32::from(p.docility_mul)) / 1000
                    };
                    self.product_milli += ((u32::from(spec.product_milli_day) * trait_mul) / 1000 * fed_factor) / 1000;
                }
            } else {
                // Growing young produce 1/3 adult manure.
                self.manure_milli += u32::from(spec.manure_milli_day) / 3;
            }
        }

        if spec.product_item != ItemId::NONE && self.product_milli >= 1000 {
            out.main_item = spec.product_item;
            out.main_count = self.product_milli / 1000;
            self.product_milli %= 1000;
        }
        if self.manure_milli >= 1000 {
            out.manure_count = self.manure_milli / 1000;
            self.manure_milli %= 1000;
        }

        // 3. Auto-crate surplus mature animals above target_head (preserving breeding stock & high-yield genetics!).
        let target = usize::from(if self.target_head == 0 { DEFAULT_TARGET_HEAD } else { self.target_head });
        let mature_count = self.animals.iter().filter(|a| a.is_mature()).count();
        if mature_count > target {
            let males = self.animals.iter().filter(|a| a.is_mature() && a.male).count();
            let females = self.animals.iter().filter(|a| a.is_mature() && !a.male).count();
            // Pick one surplus mature non-pregnant animal (preferring surplus males > 2, else oldest mature).
            let cull_idx = if males > 2 {
                self.animals.iter().position(|a| a.is_mature() && a.male)
            } else if females > 2 {
                self.animals.iter().position(|a| a.is_mature() && !a.male && a.gestation_ticks == 0)
            } else {
                None
            };
            if let Some(idx) = cull_idx {
                self.animals.remove(idx);
                out.crate_item = spec.crate_item;
                out.crate_count = 1;
            }
        }
    }

    fn alloc_animal_id(&mut self) -> u32 {
        let id = self.next_animal_id.max(1);
        self.next_animal_id = id.wrapping_add(1).max(1);
        id
    }

    fn random_cell(&mut self) -> (i32, i32) {
        if self.total_cells == 0 {
            return (self.gate.x, self.gate.z);
        }
        let target = (next_u64(&mut self.rng) % u64::from(self.total_cells)) as u16;
        let mut seen = 0u16;
        for dz in 0..i32::from(self.depth) {
            for dx in 0..i32::from(self.width) {
                let bit = (dz as usize) * (MAX_PEN_SPAN as usize) + (dx as usize);
                if (self.mask[bit >> 6] & (1u64 << (bit & 63))) != 0 {
                    if seen == target {
                        return (self.min_x + dx, self.min_z + dz);
                    }
                    seen += 1;
                }
            }
        }
        (self.min_x, self.min_z)
    }

    fn clamp_animals_inside(&mut self) {
        if self.total_cells == 0 {
            return;
        }
        let mut fallback = (self.min_x, self.min_z);
        'find: for dz in 0..i32::from(self.depth) {
            for dx in 0..i32::from(self.width) {
                if self.contains_cell(self.min_x + dx, self.min_z + dz) {
                    fallback = (self.min_x + dx, self.min_z + dz);
                    break 'find;
                }
            }
        }
        for i in 0..self.animals.len() {
            let cx = self.animals[i].x_mm.div_euclid(1000);
            let cz = self.animals[i].z_mm.div_euclid(1000);
            if !self.contains_cell(cx, cz) {
                self.animals[i].x_mm = fallback.0 * 1000 + 500;
                self.animals[i].y_mm = self.gate.y * 1000;
                self.animals[i].z_mm = fallback.1 * 1000 + 500;
            }
        }
    }

    /// Compact HUD readout for the Pasture Gate (show, don't write).
    pub fn describe(&self) -> String {
        if !self.enclosed {
            return "Open · Enclose grass with Wood Fence around gate".to_string();
        }
        let sp_name = self.species.map_or("Empty Pasture", |s| s.spec().name);
        let adults = self.animals.iter().filter(|a| a.is_mature()).count();
        let young = self.animals.len().saturating_sub(adults);
        let cover_tone = if self.cover_kg_ha >= 2800 {
            "ok"
        } else if self.cover_kg_ha > MIN_GRAZE_COVER {
            "warn"
        } else {
            "err"
        };
        let trough_kg = self.trough_dm_tenths / 10;
        let feed_pct = (self.trough_dm_tenths * 100 / 20_000).min(100);
        format!(
            "{sp_name} · {adults} adult, {young} young · {} grass cells\n@bar|Grass|{}|{}|{} kg/ha|{cover_tone}\n@bar|Trough|{feed_pct}|100|{trough_kg} kg|ok",
            self.grass_cells, self.cover_kg_ha, MAX_COVER_KG_HA, self.cover_kg_ha
        )
    }
}

/// Bounded 2D BFS from `start` inside `±MAX_PEN_SPAN` of `gate`; returns `None` if it leaks to the box edge.
fn flood_paddock(world: &mut World, gate: IVec3, start: (i32, i32)) -> Option<(i32, i32, u8, u8, CellMask, u16, u16)> {
    let bx0 = gate.x - MAX_PEN_SPAN + 1;
    let bx1 = gate.x + MAX_PEN_SPAN - 1;
    let bz0 = gate.z - MAX_PEN_SPAN + 1;
    let bz1 = gate.z + MAX_PEN_SPAN - 1;
    let gy = gate.y;

    let mut visited = rustc_hash::FxHashSet::default();
    let mut queue = VecDeque::new();
    visited.insert(start);
    queue.push_back(start);

    let (mut min_x, mut max_x) = (start.0, start.0);
    let (mut min_z, mut max_z) = (start.1, start.1);
    const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

    while let Some((x, z)) = queue.pop_front() {
        for (dx, dz) in DIRS {
            let (nx, nz) = (x + dx, z + dz);
            if nx < bx0 || nx > bx1 || nz < bz0 || nz > bz1 {
                return None; // Open to world — not enclosed!
            }
            if visited.contains(&(nx, nz)) || (nx, nz) == (gate.x, gate.z) {
                continue;
            }
            let b = world.block_anywhere_or_generate(IVec3::new(nx, gy, nz));
            if is_fence_or_wall(b) {
                continue; // Bounded by fence/wall/gate!
            }
            if !is_walkable_cell(world, nx, gy, nz) {
                return None; // Open cliff drop or un-fenced water edge does not count as enclosed!
            }
            min_x = min_x.min(nx);
            max_x = max_x.max(nx);
            min_z = min_z.min(nz);
            max_z = max_z.max(nz);
            if max_x - min_x + 1 > MAX_PEN_SPAN || max_z - min_z + 1 > MAX_PEN_SPAN {
                return None;
            }
            visited.insert((nx, nz));
            if visited.len() > (MAX_PEN_SPAN * MAX_PEN_SPAN) as usize {
                return None;
            }
            queue.push_back((nx, nz));
        }
    }

    if visited.len() < 4 {
        return None;
    }

    let w = (max_x - min_x + 1) as u8;
    let d = (max_z - min_z + 1) as u8;
    let mut mask = [0u64; 16];
    let mut grass = 0u16;
    for &(x, z) in &visited {
        let bit = ((z - min_z) as usize) * (MAX_PEN_SPAN as usize) + ((x - min_x) as usize);
        mask[bit >> 6] |= 1u64 << (bit & 63);
        let floor = world.block_anywhere_or_generate(IVec3::new(x, gy - 1, z));
        let above = world.block_anywhere_or_generate(IVec3::new(x, gy, z));
        if block::is_turf(floor) && above == AIR {
            grass = grass.saturating_add(1);
        }
    }
    Some((min_x, min_z, w, d, mask, visited.len() as u16, grass))
}
