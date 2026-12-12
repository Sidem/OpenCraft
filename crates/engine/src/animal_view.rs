//! Livestock as drawn (presentation only, `FARM-STOCK`): packs the animals near the camera for
//! `web/src/render/animals.ts` and eases how they move, so the 60 Hz core's steps never show.
//!
//! - Position and heading follow the core with short exponential easing (hides tick steps, collision nudges and
//!   the brain's sudden turns).
//! - Pose is four blend weights (walk, graze, rest, court) eased over a third of a second, so legs, head and body
//!   glide between behaviours instead of snapping.
//! - Leg phase advances by distance actually walked over the step length, so hooves plant on the ground instead of
//!   sliding: a full stride (`SpeciesSpec::stride_cm`) at walking pace, shorter and slower steps when ambling. The
//!   packed walk weight is the swing's size (eased weight × step share), which the shader turns into hip angle.
//!
//! Invariants: never read by the core; entries live only while their animal is visible. Instance layout
//! (`ANIMAL_FLOATS` per animal): `[x, y, z, yawRad, species + male*4, pose, ageFrac, stride_cm + phase, bodyScale,
//! pheno0, pheno1, lightByte]`, where `pose = walk + graze*64 + rest*4096 + court*262144` (each weight 0..63).

use rustc_hash::FxHashMap;

use crate::math::{IVec3, Vec3};
use crate::stock::collide::size_permille;
use crate::stock::{Animal, AnimalAction, Stock};
use crate::world::World;

#[cfg(test)]
mod tests;

/// Floats per visible animal (`web/src/render/animals.ts` reads it through `Game::animal_floats`).
pub const ANIMAL_FLOATS: usize = 12;
/// Horizontal reach (blocks) for streaming sculpted animal instances to the GPU renderer.
pub const ANIMAL_DRAW_RADIUS: f64 = 72.0;
/// Seconds for the drawn position, heading and pose to close most of the gap to the core.
const POS_TAU: f64 = 0.07;
const YAW_TAU: f64 = 0.16;
const POSE_TAU: f64 = 0.35;
/// Ground speed (m/s) at which the walk cycle reaches full stride; slower ambling takes shorter steps, down to
/// `MIN_STEP` of a stride, so a planted foot always travels with the ground.
const FULL_WALK_MPS: f64 = 0.45;
const MIN_STEP: f64 = 0.4;
/// Below this ground speed (m/s) the legs settle to standing.
const STILL_MPS: f64 = 0.03;
/// A drawn animal this far (blocks) from its core position jumps there (spawned, loaded, or time sped up).
const SNAP: f64 = 2.0;

/// One animal as last drawn.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    x: f64,
    y: f64,
    z: f64,
    yaw: f64,
    /// Leg cycle position, `0..1`.
    phase: f64,
    speed: f64,
    /// Step length as a share of a full stride (`MIN_STEP..1`).
    step: f64,
    pose: [f64; 4],
    seen: u32,
}

/// The drawn state of every visible animal, by pen and animal id.
#[derive(Default)]
pub(crate) struct AnimalView {
    drawn: FxHashMap<u64, Drawn>,
    last_time: Option<f64>,
    frame: u32,
}

impl AnimalView {
    /// Eases every animal within `ANIMAL_DRAW_RADIUS` of `eye` toward its core state at render time `time`
    /// (seconds) and packs them (`ANIMAL_FLOATS` each).
    pub(crate) fn pack(&mut self, stock: &Stock, world: &mut World, eye: Vec3, time: f64) -> Vec<f32> {
        let dt = self.last_time.map_or(0.0, |t| (time - t).clamp(0.0, 0.25));
        self.last_time = Some(time);
        self.frame = self.frame.wrapping_add(1);
        let mut out = Vec::new();
        let r2 = ANIMAL_DRAW_RADIUS * ANIMAL_DRAW_RADIUS;
        for p in &stock.pens {
            if !p.enclosed || p.animals.is_empty() {
                continue;
            }
            let cx = f64::from(p.min_x) + f64::from(p.width) * 0.5 - eye.x;
            let cz = f64::from(p.min_z) + f64::from(p.depth) * 0.5 - eye.z;
            let reach = ANIMAL_DRAW_RADIUS + 36.0;
            if cx * cx + cz * cz > reach * reach {
                continue;
            }
            for a in &p.animals {
                let (ax, az) = (f64::from(a.x_mm) * 0.001, f64::from(a.z_mm) * 0.001);
                if (ax - eye.x).powi(2) + (az - eye.z).powi(2) > r2 {
                    continue;
                }
                let key = (u64::from(p.id) << 32) | u64::from(a.id);
                let d = self.ease(key, a, dt);
                let cell = IVec3::new(a.x_mm.div_euclid(1000), a.y_mm.div_euclid(1000), a.z_mm.div_euclid(1000));
                out.extend_from_slice(&instance(a, &d, world.light_at(cell)));
            }
        }
        let frame = self.frame;
        self.drawn.retain(|_, d| d.seen == frame);
        out
    }

    /// Moves the drawn state of animal `key` toward `a` over `dt` seconds and returns it.
    fn ease(&mut self, key: u64, a: &Animal, dt: f64) -> Drawn {
        let (x, y, z) = (f64::from(a.x_mm) * 0.001, f64::from(a.y_mm) * 0.001, f64::from(a.z_mm) * 0.001);
        let yaw = f64::from(a.yaw_mrad) * 0.001;
        let target = pose_target(a.action);
        let frame = self.frame;
        let d = self.drawn.entry(key).or_insert(Drawn {
            x,
            y,
            z,
            yaw,
            phase: f64::from(a.id % 97) / 97.0,
            speed: 0.0,
            step: MIN_STEP,
            pose: target,
            seen: frame,
        });
        d.seen = frame;
        if (d.x - x).abs() > SNAP || (d.z - z).abs() > SNAP || (d.y - y).abs() > SNAP {
            (d.x, d.y, d.z, d.yaw, d.pose) = (x, y, z, yaw, target);
            return *d;
        }
        let (px, pz) = (d.x, d.z);
        let k = blend(dt, POS_TAU);
        d.x += (x - d.x) * k;
        d.y += (y - d.y) * k;
        d.z += (z - d.z) * k;
        d.yaw = wrap_pi(d.yaw + wrap_pi(yaw - d.yaw) * blend(dt, YAW_TAU));
        let moved = ((d.x - px).powi(2) + (d.z - pz).powi(2)).sqrt();
        if dt > 0.0 {
            d.speed += (moved / dt - d.speed) * blend(dt, POS_TAU * 2.0);
        }
        let stride = f64::from(a.species.spec().stride_cm) * 0.01 * f64::from(size_permille(a)) * 0.001;
        d.step = (d.speed / FULL_WALK_MPS).clamp(MIN_STEP, 1.0);
        d.phase = (d.phase + moved / (stride * d.step).max(0.02)).fract();
        let mut want = target;
        // Walking is what the legs do while the body really travels, whatever the brain called it.
        want[0] = if d.speed > STILL_MPS { 1.0 } else { 0.0 };
        let kp = blend(dt, POSE_TAU);
        for (w, t) in d.pose.iter_mut().zip(want) {
            *w += (t - *w) * kp;
        }
        *d
    }
}

/// Pose weights (walk, graze, rest, court) an action settles into.
fn pose_target(action: AnimalAction) -> [f64; 4] {
    match action {
        AnimalAction::Walk => [1.0, 0.0, 0.0, 0.0],
        AnimalAction::Graze => [0.0, 1.0, 0.0, 0.0],
        AnimalAction::Rest => [0.0, 0.0, 1.0, 0.0],
        AnimalAction::Court => [1.0, 0.0, 0.0, 1.0],
        AnimalAction::Idle | AnimalAction::Excrete => [0.0; 4],
    }
}

/// The instance floats for animal `a` drawn as `d`.
fn instance(a: &Animal, d: &Drawn, light: u8) -> [f32; ANIMAL_FLOATS] {
    let ph = a.phenotype();
    // 3 bytes per float stay exact in f32 (integers up to 2^24).
    let p0 = u32::from(ph.coat_tone) | (u32::from(ph.spot_amount) << 8) | (u32::from(ph.fleece_thickness) << 16);
    let p1 = u32::from(ph.horn_size) | (u32::from(ph.ear_droop) << 8) | (u32::from(ph.pattern_seed) << 16);
    let w = |v: f64| (v.clamp(0.0, 1.0) * 63.0).round();
    // The walk weight is the leg swing's size: eased in and out, times this step's share of a full stride.
    let pose = w(d.pose[0] * d.step) + w(d.pose[1]) * 64.0 + w(d.pose[2]) * 4096.0 + w(d.pose[3]) * 262_144.0;
    let male = if a.male { 4.0 } else { 0.0 };
    [
        d.x as f32,
        d.y as f32,
        d.z as f32,
        d.yaw as f32,
        f32::from(a.species as u8) + male,
        pose as f32,
        f32::from(a.growth_permille()) * 0.001,
        (f64::from(a.species.spec().stride_cm) + d.phase.min(0.999)) as f32,
        f32::from(ph.body_scale_pct) * 0.01,
        p0 as f32,
        p1 as f32,
        f32::from(light),
    ]
}

/// Share of the remaining gap closed in `dt` seconds by easing with time constant `tau`.
fn blend(dt: f64, tau: f64) -> f64 {
    1.0 - (-dt / tau).exp()
}

/// `a` wrapped into `-π..π`.
fn wrap_pi(a: f64) -> f64 {
    let tau = std::f64::consts::TAU;
    (a + std::f64::consts::PI).rem_euclid(tau) - std::f64::consts::PI
}
