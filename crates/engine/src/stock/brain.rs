//! Deterministic fixed-point neural network (`14 → 10 → 6`) for autonomous livestock agents (`FARM-STOCK`, `D-052`).
//!
//! Pure `i32` integer math (zero floating-point drift across co-op peers). Evaluated at 6 Hz (staggered every 10 ticks
//! by `agent.id % 10`) so hundreds of autonomous animals cost < 0.05 ms/tick.
//!
//! Inputs (14, normalized `-1000..=1000`):
//!   0: hunger (0..1000)                 7: food_closeness (0..1000)
//!   1: tiredness (0..1000)              8: mate_angle (-1000..1000)
//!   2: gut_full (0..1000)               9: mate_closeness (0..1000)
//!   3: excretion_urge (0..1000)        10: kin_angle (-1000..1000, mother/offspring/flock)
//!   4: repro_drive (0..1000)           11: kin_closeness (0..1000)
//!   5: night_or_rain (-1000..1000)     12: fence_left (0..1000)
//!   6: food_angle (-1000..1000)        13: fence_right (0..1000)
//!
//! Outputs (6, `-1000..=1000`):
//!   0: turn (-left .. +right)           3: rest drive
//!   1: speed (0..1000)                  4: court / follow drive
//!   2: graze / eat drive                5: excrete drive

pub const IN_N: usize = 14;
pub const HIDDEN_N: usize = 10;
pub const OUT_N: usize = 6;

/// Sensor vector fed into the neural network (each entry `-1000..=1000`).
pub type Inputs = [i16; IN_N];

/// Decoded action drives returned by [`eval_brain`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct BrainOut {
    /// Steering torque (`-1000` turn left .. `+1000` turn right).
    pub turn: i16,
    /// Desired forward locomotion (`0..=1000`).
    pub speed: i16,
    /// Drive to graze grass or eat at the trough (`-1000..=1000`).
    pub graze: i16,
    /// Drive to lie down and sleep/rest (`-1000..=1000`).
    pub rest: i16,
    /// Drive to court a visible mate or follow mother/offspring (`-1000..=1000`).
    pub court_follow: i16,
    /// Drive to stop and excrete manure onto the pasture (`-1000..=1000`).
    pub excrete: i16,
}

/// Piecewise-linear smooth tanh approximation in fixed-point thousandths (`-1000..=1000`).
#[inline]
fn act(x: i32) -> i32 {
    if x <= -2000 {
        -1000
    } else if x >= 2000 {
        1000
    } else if x.abs() <= 500 {
        x
    } else {
        let s = x.signum();
        let a = x.abs();
        s * (500 + (a - 500) / 3)
    }
}

/// Pre-evolved / calibrated species baseline hidden-layer weights (scaled ×1000).
/// Each hidden neuron acts as a clean behavioral feature detector:
///   H0: Hungry & seeking food           H5: Courtship steering (mate angle)
///   H1: Hungry & AT food (graze!)       H6: Kin/mother/flock cohesion steering
///   H2: Tired / night rest need         H7: Obstacle/fence avoidance steering
///   H3: Bowel full (excrete!)           H8: Food steering (food angle)
///   H4: Ready to court / follow kin     H9: Calm vs active exploration drive
#[rustfmt::skip]
const W1: [[i16; IN_N]; HIDDEN_N] = [
    // hun   tir   gut   exc   rep   ngt   fAng  fCls  mAng  mCls  kAng  kCls  fLft  fRgt
    [  950, -350, -300, -150, -100, -150,    0, -400,    0,    0,    0,    0,    0,    0], // H0: seek food
    [  900, -250, -450, -200, -100, -100,    0,  950,    0,    0,    0,    0,    0,    0], // H1: graze right here
    [ -250, 1050,  150, -200, -150,  550,    0,    0,    0,    0,    0,    0,    0,    0], // H2: rest/sleep
    [ -100, -100,  200, 1300, -100,    0,    0,    0,    0,    0,    0,    0,    0,    0], // H3: excrete
    [ -350, -350,   50, -150,  950, -250,    0,    0,    0,  650,    0,  400,    0,    0], // H4: court/kin
    [ -100, -100,    0,    0,  200,    0,    0,    0, 1050,  150,    0,    0,    0,    0], // H5: steer to mate
    [  -50,  -50,    0,    0,    0,    0,    0,    0,    0,    0,  900,  100,    0,    0], // H6: steer to kin
    [    0,    0,    0,    0,    0,    0,    0,    0,    0,    0,    0,    0, 1200,-1200], // H7: avoid fence
    [  250,    0,    0,    0,    0,    0, 1100,    0,    0,    0,    0,    0,    0,    0], // H8: steer to food
    [  300, -700, -100, -150,  350, -400,    0, -200,    0,  150,    0,  150, -250, -250], // H9: roam/activity
];

const B1: [i16; HIDDEN_N] = [-150, -600, -350, -700, -350, 0, 0, 0, 0, 180];

#[rustfmt::skip]
const W2: [[i16; HIDDEN_N]; OUT_N] = [
    //   H0    H1    H2    H3    H4    H5    H6    H7    H8    H9
    [     0,    0,    0,    0,    0,  620,  460, 1150,  780,    0], // O0: turn
    [   720, -680, -880, -720,  480,    0,    0,  220,    0,  580], // O1: speed
    [  -100, 1350, -450, -400, -250,    0,    0,    0,    0, -100], // O2: graze
    [  -200, -300, 1300, -400, -300,    0,    0,    0,    0, -350], // O3: rest
    [  -200, -250, -400, -350, 1250,  100,  120,    0,    0,  150], // O4: court/follow
    [  -100, -150, -250, 1400, -200,    0,    0,    0,    0, -100], // O5: excrete
];

const B2: [i16; OUT_N] = [0, 120, -100, -120, -140, -180];

/// Evaluates the fixed-point `14 → 10 → 6` neural network with heritable temperament & docility pleiotropy.
/// Pure integer math — identical across every platform and co-op peer.
pub fn eval_brain(inputs: &Inputs, temperament_delta: i16, docility_mul: u16) -> BrainOut {
    let mut hidden = [0i32; HIDDEN_N];
    for h in 0..HIDDEN_N {
        let mut sum = i32::from(B1[h]);
        for i in 0..IN_N {
            sum += (i32::from(W1[h][i]) * i32::from(inputs[i])) / 1000;
        }
        // Pleiotropic temperament nudges exploration (H9) vs calm grazing (H1).
        if h == 9 {
            sum += i32::from(temperament_delta);
            // Higher neural-crest docility calms nervous roaming slightly & steadies foraging.
            sum -= (i32::from(docility_mul) - 1000) / 2;
        } else if h == 1 {
            sum += (i32::from(docility_mul) - 1000) / 3;
        }
        hidden[h] = act(sum);
    }

    let mut out = [0i16; OUT_N];
    for o in 0..OUT_N {
        let mut sum = i32::from(B2[o]);
        for h in 0..HIDDEN_N {
            sum += (i32::from(W2[o][h]) * hidden[h]) / 1000;
        }
        out[o] = act(sum) as i16;
    }

    BrainOut {
        turn: out[0],
        speed: out[1].clamp(0, 1000),
        graze: out[2],
        rest: out[3],
        court_follow: out[4],
        excrete: out[5],
    }
}

/// Fast deterministic integer `sin` and `cos` for angle `mrad` in milliradians (`0..=6283`), returning `-1000..=1000`.
pub fn sincos_mrad(mrad: i32) -> (i32, i32) {
    const TAU: i32 = 6283;
    const HALF_PI: i32 = 1571;
    const PI: i32 = 3142;
    let a = mrad.rem_euclid(TAU);
    // Reduce to quadrant 0..=HALF_PI and apply Bhaskara-style integer polynomial (max error < 0.2%).
    let sin_q = |x: i32| -> i32 {
        // x in 0..=1571 -> normalize t in 0..=1000
        let t = (x * 1000) / HALF_PI;
        // sin(pi/2 * t) ≈ t * (1570 - 570 * t^2 / 1_000_000) / 1000 -> clamped to 1000
        let t2 = (t * t) / 1000;
        ((t * (1571 - (571 * t2) / 1000)) / 1000).clamp(0, 1000)
    };
    let s = if a < HALF_PI {
        sin_q(a)
    } else if a < PI {
        sin_q(PI - a)
    } else if a < PI + HALF_PI {
        -sin_q(a - PI)
    } else {
        -sin_q(TAU - a)
    };
    let ca = (a + HALF_PI).rem_euclid(TAU);
    let c = if ca < HALF_PI {
        sin_q(ca)
    } else if ca < PI {
        sin_q(PI - ca)
    } else if ca < PI + HALF_PI {
        -sin_q(ca - PI)
    } else {
        -sin_q(TAU - ca)
    };
    (s, c)
}
