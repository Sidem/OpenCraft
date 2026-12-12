//! Individual autonomous livestock agent (`FARM-STOCK`, `D-052`): fixed-point position & heading, internal needs
//! (hunger, tiredness, gut digestion, excretion fullness, reproduction/gestation), spatial cone-of-sight perception,
//! fixed-point NN decision making, and Mendelian diploid [`Genome`].

use crate::daytime::DAY_TICKS;

use super::bouts;
use super::brain::{eval_brain, sincos_mrad, BrainOut, Inputs};
use super::forage;
use super::genetics::{Genome, Phenotype};
use super::pasture::Grass;
use super::species::Species;

/// Milliradians per full circle (`2π × 1000`).
pub const TAU_MRAD: i32 = 6283;
/// Evaluation cadence for the fixed-point NN brain (every 10 ticks = 6 Hz, staggered by `id % 10`).
pub const BRAIN_INTERVAL: u64 = 10;

/// Current behavioral action chosen by the agent's neural network (streamed directly to GPU animation shader!).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum AnimalAction {
    #[default]
    Idle = 0,
    Walk = 1,
    Graze = 2,
    Rest = 3,
    Court = 4,
    Excrete = 5,
}

impl AnimalAction {
    pub const fn from_u8(v: u8) -> Option<AnimalAction> {
        match v {
            0 => Some(AnimalAction::Idle),
            1 => Some(AnimalAction::Walk),
            2 => Some(AnimalAction::Graze),
            3 => Some(AnimalAction::Rest),
            4 => Some(AnimalAction::Court),
            5 => Some(AnimalAction::Excrete),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            AnimalAction::Idle => "Standing",
            AnimalAction::Walk => "Wandering",
            AnimalAction::Graze => "Grazing",
            AnimalAction::Rest => "Resting",
            AnimalAction::Court => "Courting / Following",
            AnimalAction::Excrete => "Fertilising Pasture",
        }
    }
}

/// One individual autonomous animal living in a [`super::pen::Pen`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Animal {
    pub id: u32,
    pub species: Species,
    pub male: bool,
    /// Fixed-point world coordinates in millimetres (`1000 mm = 1 block`).
    pub x_mm: i32,
    pub y_mm: i32,
    pub z_mm: i32,
    /// Heading in milliradians (`0..6283`; `0 = +X`, `1571 = +Z`).
    pub yaw_mrad: i32,
    /// Age in simulation ticks (`0` = newborn).
    pub age_ticks: u64,
    /// Internal needs (`0..=1000`):
    pub hunger: u16,
    pub tiredness: u16,
    pub gut: u16,
    pub excretion: u16,
    /// Reproduction cooldown / gestation state:
    /// `0` = not pregnant; `> 0` = ticks remaining until birth of offspring from `sire_genome`.
    pub gestation_ticks: u32,
    pub repro_cooldown: u32,
    pub sire_genome: Genome,
    /// Mother's agent `id` (`0` = founder / no tracked mother) for juvenile kin-following sight.
    pub mother_id: u32,
    /// Current neural-net action & cached steering/speed drives between 6 Hz NN ticks.
    pub action: AnimalAction,
    pub steer: i16,
    pub move_speed: i16,
    /// Diploid 8-locus genome driving visible phenotypes and pleiotropic physiology.
    pub genome: Genome,
}

/// Snapshot of a peer animal used for lockstep-safe cone-of-sight sensing within a pen.
#[derive(Clone, Copy)]
pub struct PeerView {
    pub id: u32,
    pub male: bool,
    pub mature: bool,
    pub pregnant: bool,
    pub mother_id: u32,
    pub x_mm: i32,
    pub z_mm: i32,
    pub genome: Genome,
    pub courtship_mul: u16,
}

/// Environment summary passed to an agent's sensor tick.
pub struct PenEnv<'a> {
    /// The pen's grass per block, as it stood at the start of this tick.
    pub grass: Grass<'a>,
    pub has_trough_feed: bool,
    pub trough_x_mm: i32,
    pub trough_z_mm: i32,
    pub night_or_rain: i16,
    pub temp_tenths: i16,
}

/// Side effects emitted by one agent step (consumed by `Pen` to update grass cover, trough, manure, births).
#[derive(Default)]
pub struct AgentStepResult {
    /// The block it bit grass off, if it grazed.
    pub grazed_at: Option<(i32, i32)>,
    pub ate_trough: bool,
    pub excreted: bool,
    pub newborn: Option<(Genome, u32)>,
}

impl Animal {
    /// Creates a new animal (adult founder or newborn juvenile) at `(x_mm, y_mm, z_mm)`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u32,
        species: Species,
        male: bool,
        x_mm: i32,
        y_mm: i32,
        z_mm: i32,
        yaw_mrad: i32,
        age_ticks: u64,
        mother_id: u32,
        genome: Genome,
    ) -> Animal {
        Animal {
            id,
            species,
            male,
            x_mm,
            y_mm,
            z_mm,
            yaw_mrad: yaw_mrad.rem_euclid(TAU_MRAD),
            age_ticks,
            hunger: 280,
            tiredness: 180,
            gut: 350,
            excretion: 120,
            gestation_ticks: 0,
            repro_cooldown: 0,
            sire_genome: Genome::default(),
            mother_id,
            action: AnimalAction::Idle,
            steer: 0,
            move_speed: 0,
            genome,
        }
    }

    #[inline]
    pub fn phenotype(&self) -> Phenotype {
        self.genome.phenotype(self.species, self.male)
    }

    /// True once this animal has reached breeding/productive adulthood.
    #[inline]
    pub fn is_mature(&self) -> bool {
        let mature_ticks = u64::from(self.species.spec().mature_days) * DAY_TICKS;
        self.age_ticks >= mature_ticks
    }

    /// Growth fraction `0..=1000` (0 = newborn calf/lamb/piglet/chick, 1000 = full adult).
    #[inline]
    pub fn growth_permille(&self) -> u16 {
        let mature_ticks = (u64::from(self.species.spec().mature_days) * DAY_TICKS).max(1);
        ((self.age_ticks.min(mature_ticks) * 1000) / mature_ticks) as u16
    }

    /// Evaluates cone-of-sight sensors and runs the fixed-point NN brain (called at 6 Hz).
    pub fn think(
        &mut self,
        env: &PenEnv,
        peers: &[PeerView],
        contains_cell: impl Fn(i32, i32) -> bool,
        can_breed: bool,
    ) -> BrainOut {
        let pheno = self.phenotype();
        let mature = self.is_mature();

        // 1. Visual cone-of-sight (160° forward FOV, 14-block sight radius) for mates and kin!
        let (sin_y, cos_y) = sincos_mrad(self.yaw_mrad);
        let (mut mate_ang, mut mate_cls) = (0i16, 0i16);
        let (mut kin_ang, mut kin_cls) = (0i16, 0i16);
        let mut best_mate_score = 0i32;
        let mut best_kin_dist = i32::MAX;
        let min_sep_dm = personal_radius_mm(self.species, self.growth_permille()) / 100;

        for peer in peers {
            if peer.id == self.id {
                continue;
            }
            let dx = peer.x_mm - self.x_mm;
            let dz = peer.z_mm - self.z_mm;
            let dist_sq = (dx / 100) * (dx / 100) + (dz / 100) * (dz / 100); // in decimetres²
            if dist_sq == 0 || dist_sq > 140 * 140 {
                continue;
            }
            let dist = isqrt(dist_sq).max(1); // decimetres (10 = 1 block)
                                              // Forward dot and right cross in milliscale:
            let fwd = ((dx / 10) * cos_y + (dz / 10) * sin_y) / (dist * 10);
            let right = (-(dx / 10) * sin_y + (dz / 10) * cos_y) / (dist * 10);
            if fwd < -200 {
                continue; // outside ~160° forward visual cone
            }
            let angle_norm = right.clamp(-1000, 1000) as i16;
            let closeness = (1000 - (dist * 1000) / 140).clamp(0, 1000) as i16;

            // Eligible opposite-sex adult mate (weighted by horn/comb courtship pleiotropy!).
            if can_breed
                && mature
                && peer.mature
                && peer.male != self.male
                && self.gestation_ticks == 0
                && !peer.pregnant
                && self.repro_cooldown == 0
                && dist >= min_sep_dm
            {
                let score = i32::from(closeness) * i32::from(peer.courtship_mul) / 1000;
                if score > best_mate_score {
                    best_mate_score = score;
                    mate_ang = angle_norm;
                    mate_cls = closeness;
                }
            }

            // Kin sensor: juveniles track their mother until comfortably beside her; adults avoid crowding peers.
            let is_direct_kin =
                (!mature && self.mother_id != 0 && peer.id == self.mother_id) || (mature && peer.mother_id == self.id);
            let comfort_dm = if is_direct_kin { (min_sep_dm * 12) / 10 } else { min_sep_dm * 2 };
            if dist < comfort_dm {
                continue;
            }
            let eff_dist = if is_direct_kin { dist / 3 } else { dist };
            if eff_dist < best_kin_dist {
                best_kin_dist = eff_dist;
                kin_ang = angle_norm;
                kin_cls = if is_direct_kin { closeness.max(450) } else { closeness / 3 };
            }
        }

        // 2. Food sight: grass under the muzzle, the lushest grass nearby, else the trough (`forage.rs`).
        let (food_ang, food_cls) = forage::sense_food(self, env);

        // 3. Left & right fence feeler rays (1.6 blocks ahead at ±35°) so agents steer gracefully inside fences.
        let feeler = |delta_mrad: i32| -> i16 {
            let (fs, fc) = sincos_mrad(self.yaw_mrad + delta_mrad);
            let px = (self.x_mm + (fc * 1600) / 1000).div_euclid(1000);
            let pz = (self.z_mm + (fs * 1600) / 1000).div_euclid(1000);
            if contains_cell(px, pz) {
                0
            } else {
                1000
            }
        };
        let fence_left = feeler(-610);
        let fence_right = feeler(610);

        // 4. Reproduction drive: high when mature, well-fed, rested, non-pregnant, and herd has room.
        let repro_drive = if can_breed
            && mature
            && self.gestation_ticks == 0
            && self.repro_cooldown == 0
            && self.hunger < 550
            && self.tiredness < 600
        {
            ((700 * u32::from(pheno.fertility_mul)) / 1000).min(1000) as i16
        } else if !mature && self.mother_id != 0 {
            650 // Juveniles feel strong kin-following drive toward their mother!
        } else {
            0
        };

        let inputs: Inputs = [
            self.hunger as i16,
            self.tiredness as i16,
            self.gut as i16,
            self.excretion as i16,
            repro_drive,
            env.night_or_rain,
            food_ang,
            food_cls,
            mate_ang,
            mate_cls,
            kin_ang,
            kin_cls,
            fence_left,
            fence_right,
        ];

        let brain = eval_brain(&inputs, pheno.temperament_delta, pheno.docility_mul);
        self.steer = brain.turn;
        self.move_speed = brain.speed;

        // Grazing and lying run as bouts until the need is met (`bouts.rs`); the rest follows the drives.
        self.action = bouts::choose(self, &brain, env, food_cls, mate_cls, kin_cls);
        brain
    }

    /// Advances 60 Hz internal physiology, smooth locomotion inside pen bounds, mating contact, and births.
    pub fn step_physics(
        &mut self,
        env: &PenEnv,
        peers: &[PeerView],
        contains_cell: impl Fn(i32, i32) -> bool,
        can_breed: bool,
        tick: u64,
    ) -> AgentStepResult {
        let mut res = AgentStepResult::default();
        self.age_ticks = self.age_ticks.saturating_add(super::pen::COLLECTIONS);
        self.repro_cooldown = self.repro_cooldown.saturating_sub(super::pen::COLLECTIONS as u32);

        let spec = self.species.spec();

        // Gestation countdown -> real Mendelian birth!
        if self.gestation_ticks > 0 {
            self.gestation_ticks = self.gestation_ticks.saturating_sub(super::pen::COLLECTIONS as u32);
            if self.gestation_ticks == 0 {
                res.newborn = Some((self.sire_genome, self.id));
                self.repro_cooldown = (DAY_TICKS * 2) as u32;
            }
        }

        // Needs and eating step with the brain, every 10 ticks (6 Hz; `bouts.rs`).
        if (tick + u64::from(self.id)).is_multiple_of(BRAIN_INTERVAL) {
            bouts::step_needs(self, env, peers, can_breed, tick, &mut res);
        }

        // Smooth 60 Hz steering & locomotion: walking at the brain's speed, grazing at a slow head-down amble,
        // standing still while resting or excreting.
        let walk = match self.action {
            AnimalAction::Walk | AnimalAction::Court if self.move_speed > 80 => {
                spec.base_speed_mm * i32::from(self.move_speed) / 1000
            }
            // Grazing ambles while there is food at the muzzle, and walks on to find more when there isn't.
            AnimalAction::Graze => match forage::bite_now(self, env) {
                forage::Bite::Nothing => spec.base_speed_mm / bouts::SEARCH_PACE_DIV,
                _ => spec.base_speed_mm / bouts::GRAZE_PACE_DIV,
            },
            _ => 0,
        };
        if walk > 0 {
            let turn_step = (i32::from(self.steer) * 42) / 1000; // up to ~2.4 rad/s smooth turning
            self.yaw_mrad = (self.yaw_mrad + turn_step).rem_euclid(TAU_MRAD);
            let (sin_y, cos_y) = sincos_mrad(self.yaw_mrad);
            let spd_mm = walk * i32::from(self.phenotype().speed_mul) / 1000;
            let nx = self.x_mm + (cos_y * spd_mm) / 1000;
            let nz = self.z_mm + (sin_y * spd_mm) / 1000;
            if contains_cell(nx.div_euclid(1000), nz.div_euclid(1000)) {
                self.x_mm = nx;
                self.z_mm = nz;
            } else {
                // Smooth bounce turn away from fence without getting stuck.
                self.yaw_mrad = (self.yaw_mrad + 220).rem_euclid(TAU_MRAD);
            }
        }
        res
    }
}

/// Minimum comfortable center-to-center spacing (mm) used by the vision sensor so peers don't crowd in.
#[inline]
fn personal_radius_mm(species: Species, growth_permille: u16) -> i32 {
    let adult_mm = match species {
        Species::Cattle => 1100,
        Species::Sheep => 750,
        Species::Pig => 850,
        Species::Chicken => 450,
    };
    (adult_mm * (550 + i32::from(growth_permille) * 450 / 1000)) / 1000
}

/// Deterministic integer square root.
#[inline]
fn isqrt(n: i32) -> i32 {
    if n <= 0 {
        return 0;
    }
    let mut x = (n as u32).isqrt();
    if x == 0 {
        x = 1;
    }
    x as i32
}
