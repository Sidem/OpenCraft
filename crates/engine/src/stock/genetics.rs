//! Real Mendelian diploid heredity, visible phenotypes, and pleiotropy (`FARM-STOCK`, `D-052`).
//!
//! Each animal carries an 8-locus diploid [`Genome`] (`[u8; 8]`), where every byte packs two 4-bit alleles
//! (`a = byte & 0xF`, `b = byte >> 4`, each `0..=15`). Offspring inherit exactly one randomly chosen allele per locus
//! from their mother and one from their sire, with a small deterministic mutation chance (~4% ±1 step).
//!
//! Pleiotropic gene linkages (one locus driving BOTH visible morphology AND physiological/behavioral traits):
//! - **Locus 0 (`COAT_BASE`):** Pigment shade & warmth (incomplete dominance).
//! - **Locus 1 (`NEURAL_CREST`):** Visible piebald/belted/spotted coat markings ↔ calmer temperament, reduced
//!   fence-pacing, and steadier milk/egg let-down (Belyaev neural-crest domestication syndrome).
//! - **Locus 2 (`GROWTH_IGF1`):** Visible body build & size (`0.82×..1.24×`) ↔ higher milk/meat yield AND higher
//!   metabolic hunger rate & slightly slower movement speed.
//! - **Locus 3 (`COAT_DENSITY`):** Visible thick wool/shaggy coat ↔ higher wool yield & cold hardiness AND higher
//!   summer heat fatigue penalty.
//! - **Locus 4 (`HORN_CREST`):** Visible horns / rooster comb (recessive horned vs dominant polled on cattle/sheep!)
//!   ↔ higher courtship attraction AND slightly higher social energy draw.
//! - **Locus 5 (`EAR_SHAPE`):** Visible ear droop / tail tuft morphology (incomplete dominance).
//! - **Locus 6 (`FERTILITY_MATERNAL`):** Reproductive vigor & stronger maternal kin-following bond.
//! - **Locus 7 (`TEMPERAMENT_DELTA`):** Heritable behavioral bias nudging curiosity vs grazing focus in the NN brain.

use super::species::Species;

/// Locus indices inside [`Genome::loci`].
pub const L_COAT_BASE: usize = 0;
pub const L_NEURAL_CREST: usize = 1;
pub const L_GROWTH_IGF1: usize = 2;
pub const L_COAT_DENSITY: usize = 3;
pub const L_HORN_CREST: usize = 4;
pub const L_EAR_SHAPE: usize = 5;
pub const L_FERTILITY: usize = 6;
pub const L_TEMPERAMENT: usize = 7;

/// Compact 8-locus diploid genome (8 bytes total; every locus holds two 4-bit alleles `0..=15`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Genome {
    pub loci: [u8; 8],
}

impl Genome {
    /// Packs two 4-bit alleles (`0..=15`) into one diploid locus byte.
    #[inline]
    pub const fn pack(a: u8, b: u8) -> u8 {
        (a & 0x0F) | ((b & 0x0F) << 4)
    }

    /// Extracts the diploid allele pair `(a, b)` at `locus`.
    #[inline]
    pub const fn alleles(&self, locus: usize) -> (u8, u8) {
        let byte = self.loci[locus];
        (byte & 0x0F, byte >> 4)
    }

    /// Incomplete-dominance (additive) expression `0..=30` of `locus`.
    #[inline]
    pub const fn additive(&self, locus: usize) -> u16 {
        let (a, b) = self.alleles(locus);
        a as u16 + b as u16
    }

    /// Complete-recessive expression `0..=15` (takes the minimum of the two alleles, e.g. polled dominant over horned).
    #[inline]
    pub const fn recessive(&self, locus: usize) -> u8 {
        let (a, b) = self.alleles(locus);
        if a < b {
            a
        } else {
            b
        }
    }

    /// Generates a genetically diverse founder genome for `species` from deterministic `rng`.
    pub fn founder(species: Species, rng: &mut u64) -> Genome {
        let mut loci = [0u8; 8];
        for (i, slot) in loci.iter_mut().enumerate() {
            let r = next_u64(rng);
            // Species-appropriate realistic founder allele distributions while preserving rich diversity.
            let (a, b) = match (species, i) {
                (Species::Cattle, L_COAT_BASE) => ((r & 15) as u8, ((r >> 4) & 15) as u8),
                (Species::Cattle, L_NEURAL_CREST) => (((r & 7) + 4) as u8, (((r >> 4) & 7) + 4) as u8),
                (Species::Sheep, L_COAT_BASE) => (((r & 7) + 1) as u8, (((r >> 4) & 7) + 1) as u8),
                (Species::Sheep, L_COAT_DENSITY) => (((r & 7) + 7) as u8, (((r >> 4) & 7) + 7) as u8),
                (Species::Pig, L_COAT_DENSITY) => ((r & 3) as u8, ((r >> 4) & 3) as u8),
                (Species::Pig, L_HORN_CREST) => ((r & 3) as u8, ((r >> 4) & 3) as u8),
                _ => ((r & 15) as u8, ((r >> 4) & 15) as u8),
            };
            *slot = Self::pack(a, b);
        }
        Genome { loci }
    }

    /// Real Mendelian diploid crossover: for every locus, picks 1 allele from `mom` and 1 allele from `dad`
    /// independently, with a ~4% per-allele mutation chance of ±1 step (clamped to `0..=15`).
    pub fn crossover(mom: Genome, dad: Genome, rng: &mut u64) -> Genome {
        let mut loci = [0u8; 8];
        for (i, slot) in loci.iter_mut().enumerate() {
            let r = next_u64(rng);
            let (ma, mb) = mom.alleles(i);
            let (da, db) = dad.alleles(i);
            let mut a = if (r & 1) == 0 { ma } else { mb };
            let mut b = if (r & 2) == 0 { da } else { db };
            // Rare small mutation (~4% per allele = 1 in 25).
            if (r >> 2).is_multiple_of(25) {
                a = if (r & (1 << 8)) != 0 { a.saturating_add(1).min(15) } else { a.saturating_sub(1) };
            }
            if (r >> 10).is_multiple_of(25) {
                b = if (r & (1 << 16)) != 0 { b.saturating_add(1).min(15) } else { b.saturating_sub(1) };
            }
            *slot = Self::pack(a, b);
        }
        Genome { loci }
    }

    /// Computes both visible morphological traits and pleiotropic gameplay multipliers from this diploid genome.
    pub fn phenotype(&self, species: Species, male: bool) -> Phenotype {
        // Locus 0: coat pigment shade (0..=255).
        let coat_tone = ((self.additive(L_COAT_BASE) * 255) / 30) as u8;

        // Locus 1 (PLEIOTROPY: Neural-Crest Domestication): piebald/spotting ↔ docility & steady yield.
        let nc = self.additive(L_NEURAL_CREST); // 0..=30
        let spot_amount = if nc <= 6 { 0 } else { (((nc - 6) * 255) / 24).min(255) as u8 };
        // Higher neural-crest spotting gives calmer foraging focus (+0..+18% docility/letdown stability).
        let docility_mul = 920 + (nc * 9); // 920..=1190 permille

        // Locus 2 (PLEIOTROPY: Growth IGF-1): body size ↔ yield ↑, hunger ↑, sprint speed ↓.
        let igf = self.additive(L_GROWTH_IGF1); // 0..=30
        let body_scale_pct = (82 + (igf * 42) / 30) as u8; // 82%..124% visual & weight build
        let yield_mul = 800 + (igf * 450) / 30; // 0.80×..1.25× milk/egg/carcass yield
        let hunger_rate_mul = 840 + (igf * 360) / 30; // 0.84×..1.20× metabolic feed demand
        let speed_mul = 1120 - (igf * 240) / 30; // 1.12× (lithe) .. 0.88× (heavy)

        // Locus 3 (PLEIOTROPY: Coat/Fleece Density): visual fluff ↔ wool ↑, cold hardiness ↑, heat fatigue ↑.
        let coat = self.additive(L_COAT_DENSITY); // 0..=30
        let fleece_thickness = ((coat * 255) / 30) as u8;
        let wool_mul = 700 + (coat * 700) / 30; // 0.70×..1.40× wool yield
        let cold_bonus_t = ((coat as i16) * 60) / 30; // up to +6.0 °C extra cold tolerance
        let heat_penalty_t = ((coat as i16) * 45) / 30; // up to -4.5 °C lower heat comfort ceiling

        // Locus 4 (PLEIOTROPY: Horn / Comb Crest): polled is dominant on cattle/sheep (both alleles must be high
        // for full horns); roosters show bold combs; linked to courtship attraction & slightly higher energy draw.
        let horn_raw = match species {
            Species::Cattle | Species::Sheep => u16::from(self.recessive(L_HORN_CREST)) * 2, // recessive horned!
            Species::Chicken => self.additive(L_HORN_CREST),
            Species::Pig => self.additive(L_HORN_CREST) / 3, // subtle tusks
        };
        let sex_horn: u32 = if male { 100 } else { 55 };
        let horn_size = ((u32::from(horn_raw) * sex_horn * 255) / (30 * 100)).min(255) as u8;
        let courtship_mul = (900 + (u32::from(horn_size) * 260) / 255) as u16;

        // Locus 5: ear droop / plumage tuft (0..=255).
        let ear_droop = ((self.additive(L_EAR_SHAPE) * 255) / 30) as u8;

        // Locus 6: fertility & maternal kin-bond (850..=1200 permille).
        let fert = self.additive(L_FERTILITY);
        let fertility_mul = 850 + (fert * 350) / 30;

        // Locus 7: heritable temperament delta (-150..=+150 nudging NN graze vs explore balance).
        let temperament_delta = (self.additive(L_TEMPERAMENT) as i16 - 15) * 10;

        // Deterministic pattern seed from allele arrangement so identical twins/siblings differ slightly in spot layout.
        let pattern_seed = self.loci[L_COAT_BASE] ^ self.loci[L_NEURAL_CREST].rotate_left(3) ^ self.loci[L_EAR_SHAPE];

        Phenotype {
            coat_tone,
            spot_amount,
            body_scale_pct,
            fleece_thickness,
            horn_size,
            ear_droop,
            pattern_seed,
            yield_mul,
            hunger_rate_mul,
            speed_mul,
            wool_mul,
            cold_bonus_t,
            heat_penalty_t,
            docility_mul,
            courtship_mul,
            fertility_mul,
            temperament_delta,
        }
    }

    /// Compact human-readable phenotype badge summary for HUD inspection (zero prose).
    pub fn trait_badges(&self, species: Species, male: bool) -> String {
        let p = self.phenotype(species, male);
        let mut out = Vec::new();
        if p.spot_amount >= 140 {
            out.push("Spotted/Calm");
        } else if p.spot_amount == 0 {
            out.push("Solid");
        }
        if p.body_scale_pct >= 112 {
            out.push("Large/+Yield");
        } else if p.body_scale_pct <= 90 {
            out.push("Lithe/+Speed");
        }
        if p.fleece_thickness >= 185 {
            out.push("Thick Coat/+Cold");
        }
        if p.horn_size >= 135 {
            out.push(if species == Species::Chicken { "Tall Comb" } else { "Horned" });
        } else if matches!(species, Species::Cattle | Species::Sheep) && p.horn_size <= 25 {
            out.push("Polled");
        }
        if out.is_empty() {
            "Balanced".to_string()
        } else {
            out.join(" · ")
        }
    }
}

/// Expressed visible morphology + pleiotropic gameplay multipliers derived purely from [`Genome`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Phenotype {
    // Visual parameters streamed directly to GPU animal shader:
    pub coat_tone: u8,
    pub spot_amount: u8,
    pub body_scale_pct: u8,
    pub fleece_thickness: u8,
    pub horn_size: u8,
    pub ear_droop: u8,
    pub pattern_seed: u8,
    // Pleiotropic gameplay multipliers (permille unless noted):
    pub yield_mul: u16,
    pub hunger_rate_mul: u16,
    pub speed_mul: u16,
    pub wool_mul: u16,
    pub cold_bonus_t: i16,
    pub heat_penalty_t: i16,
    pub docility_mul: u16,
    pub courtship_mul: u16,
    pub fertility_mul: u16,
    pub temperament_delta: i16,
}

impl Phenotype {
    /// Packs the 6 visual phenotype bytes into two `u32` words for the GPU instanced animal vertex/fragment shader.
    #[inline]
    pub const fn pack_gpu(&self) -> (u32, u32) {
        let w0 = (self.coat_tone as u32)
            | ((self.spot_amount as u32) << 8)
            | ((self.body_scale_pct as u32) << 16)
            | ((self.fleece_thickness as u32) << 24);
        let w1 = (self.horn_size as u32) | ((self.ear_droop as u32) << 8) | ((self.pattern_seed as u32) << 16);
        (w0, w1)
    }
}

/// Fast deterministic SplitMix64 step for Mendelian assortment and mutation (never touches host RNG).
#[inline]
pub fn next_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
