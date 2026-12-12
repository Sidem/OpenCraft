//! Where an animal finds food (`FARM-STOCK`): the grass block under its muzzle, else the lushest grass it can see
//! nearby, else the pen's feed trough, which it must walk up to before it can eat.
//!
//! Invariants: pure integer reads of the pen's start-of-tick grass (`pasture.rs`); probes run in a fixed order, so
//! ties resolve the same on every peer. To change how far animals look: [`PROBES`].

use super::agent::{Animal, PenEnv};
use super::brain::sincos_mrad;
use super::collide::body_of;
use super::pen::MIN_GRAZE_COVER;

/// Where an animal looks for grass when the block under its muzzle is grazed out: (turn from its heading in mrad,
/// distance in mm). Near and ahead first; the side probes make it turn round toward grass behind it.
const PROBES: [(i32, i32); 9] = [
    (0, 1500),
    (-520, 1500),
    (520, 1500),
    (-1050, 1800),
    (1050, 1800),
    (-1570, 2400),
    (1570, 2400),
    (-350, 3200),
    (350, 3200),
];
/// How close (mm) the muzzle must be to the trough's centre to eat from it.
const TROUGH_REACH_MM: i32 = 1600;

/// The muzzle's point (mm, world x/z): a little past the front of the barrel, where the grazing head reaches down.
pub fn muzzle_mm(a: &Animal) -> (i32, i32) {
    let body = body_of(a);
    let (s, c) = sincos_mrad(a.yaw_mrad);
    (body.front.0 + c * 2 * body.r / 1000, body.front.1 + s * 2 * body.r / 1000)
}

/// The block under the muzzle.
pub fn muzzle_cell(a: &Animal) -> (i32, i32) {
    let (x, z) = muzzle_mm(a);
    (x.div_euclid(1000), z.div_euclid(1000))
}

/// What `a` eats if it takes a bite now: grass at its muzzle, the trough within reach, or nothing.
pub enum Bite {
    Grass(i32, i32),
    Trough,
    Nothing,
}

pub fn bite_now(a: &Animal, env: &PenEnv) -> Bite {
    let (mx, mz) = muzzle_cell(a);
    if a.species.spec().grazes_grass && env.grass.edible(mx, mz) {
        return Bite::Grass(mx, mz);
    }
    let (x, z) = muzzle_mm(a);
    if env.has_trough_feed && dist_mm(env.trough_x_mm - x, env.trough_z_mm - z) <= TROUGH_REACH_MM {
        Bite::Trough
    } else {
        Bite::Nothing
    }
}

/// Food sense for the brain: (direction `-1000..=1000`, right positive; closeness `0..=1000`). Grass under the
/// muzzle reads straight ahead by its quality (`350..=1000`); grass nearby reads toward the best probe, a little
/// weaker; with none, grazers and grain feeders alike head for the trough.
pub fn sense_food(a: &Animal, env: &PenEnv) -> (i16, i16) {
    if a.species.spec().grazes_grass {
        let (mx, mz) = muzzle_cell(a);
        let here = env.grass.at(mx, mz);
        if here > MIN_GRAZE_COVER {
            return (0, quality(here));
        }
        let mut best = (0i32, 0i16);
        for (turn, dist) in PROBES {
            let (s, c) = sincos_mrad(a.yaw_mrad + turn);
            let px = (a.x_mm + c * dist / 1000).div_euclid(1000);
            let pz = (a.z_mm + s * dist / 1000).div_euclid(1000);
            let g = env.grass.at(px, pz);
            if g > MIN_GRAZE_COVER {
                let score = i32::from(quality(g)) * 1000 / (1000 + dist / 4);
                if score > best.0 {
                    best = (score, (sincos_mrad(turn).0).clamp(-1000, 1000) as i16);
                }
            }
        }
        if best.0 > 0 {
            return (best.1, (best.0 * 8 / 10).max(250) as i16);
        }
    }
    if !env.has_trough_feed {
        return (0, 0);
    }
    let (sin_y, cos_y) = sincos_mrad(a.yaw_mrad);
    let dx = env.trough_x_mm - a.x_mm;
    let dz = env.trough_z_mm - a.z_mm;
    let dist = (dist_mm(dx, dz) / 100).max(1); // decimetres
    let right = (-(dx / 10) * sin_y + (dz / 10) * cos_y) / (dist * 10);
    let cls = (1000 - (dist * 1000) / 160).clamp(250, 1000) as i16;
    (right.clamp(-1000, 1000) as i16, cls)
}

/// Length (mm) of the offset (dx, dz) in mm.
fn dist_mm(dx: i32, dz: i32) -> i32 {
    let (x, z) = (i64::from(dx), i64::from(dz));
    ((x * x + z * z) as u64).isqrt() as i32
}

/// Grass quality `350..=1000` for cover above the grazing floor (350 at the floor, 1000 at 5,000 kg/ha).
fn quality(cover: u16) -> i16 {
    (350 + (i32::from(cover) - i32::from(MIN_GRAZE_COVER)) * 650 / 3500).clamp(350, 1000) as i16
}
