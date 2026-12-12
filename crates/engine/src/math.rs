//! Small vector types (`Vec3` f64, `IVec3` i32), integer hashing (`hash2`, `hash3`, `unit`), a
//! deterministic RNG (`Rng`), a small-list sort (`sort_small_by_key`) and the animation trig of presentation code
//! (`anim_sin`, `anim_cos`, `anim_angle`). Kept dependency-free on purpose. Hashes and the RNG feed world
//! generation and the core simulation, so their output must never change for the same input.

use std::ops::{Add, AddAssign, Mul, Sub};

/// Sine of an animation phase such as `time * rate`, which grows without bound in a long-played world. The phase is
/// wrapped to one turn in f64 first: plain `sin` of a huge argument falls into libm's slow `rem_pio2_large`, and an f32
/// cast of it moves in steps (a spinner at 12 rad/s jerks by 0.125 rad after a day of play). Presentation only.
#[inline]
pub fn anim_sin(x: f64) -> f64 {
    f64::from(((x * (0.5 * std::f64::consts::FRAC_1_PI)).fract() as f32 * std::f32::consts::TAU).sin())
}

/// Cosine of an animation phase: see [`anim_sin`].
#[inline]
pub fn anim_cos(x: f64) -> f64 {
    f64::from(((x * (0.5 * std::f64::consts::FRAC_1_PI)).fract() as f32 * std::f32::consts::TAU).cos())
}

/// An animation phase as an angle within one turn, for a spinning part's yaw or pitch: see [`anim_sin`].
#[inline]
pub fn anim_angle(x: f64) -> f32 {
    x.rem_euclid(std::f64::consts::TAU) as f32
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct IVec3 {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl IVec3 {
    pub const ZERO: IVec3 = IVec3::new(0, 0, 0);

    #[inline]
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub fn as_vec3(self) -> Vec3 {
        Vec3::new(self.x as f64, self.y as f64, self.z as f64)
    }
}

impl Add for IVec3 {
    type Output = IVec3;
    #[inline]
    fn add(self, o: IVec3) -> IVec3 {
        IVec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for IVec3 {
    type Output = IVec3;
    #[inline]
    fn sub(self, o: IVec3) -> IVec3 {
        IVec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<i32> for IVec3 {
    type Output = IVec3;
    #[inline]
    fn mul(self, k: i32) -> IVec3 {
        IVec3::new(self.x * k, self.y * k, self.z * k)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3::new(0.0, 0.0, 0.0);

    #[inline]
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub fn get(self, axis: usize) -> f64 {
        match axis {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }

    #[inline]
    pub fn set(&mut self, axis: usize, v: f64) {
        match axis {
            0 => self.x = v,
            1 => self.y = v,
            _ => self.z = v,
        }
    }

    #[inline]
    pub fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    #[inline]
    pub fn floor(self) -> IVec3 {
        IVec3::new(self.x.floor() as i32, self.y.floor() as i32, self.z.floor() as i32)
    }

    #[inline]
    pub fn dot(self, o: Vec3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    #[inline]
    fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl AddAssign for Vec3 {
    #[inline]
    fn add_assign(&mut self, o: Vec3) {
        self.x += o.x;
        self.y += o.y;
        self.z += o.z;
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    #[inline]
    fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Vec3;
    #[inline]
    fn mul(self, k: f64) -> Vec3 {
        Vec3::new(self.x * k, self.y * k, self.z * k)
    }
}

/// 32-bit integer finalizer (lowbias32). Good avalanche, very cheap.
#[inline]
pub fn mix32(mut h: u32) -> u32 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    h
}

#[inline]
pub fn hash2(seed: u32, x: i32, z: i32) -> u32 {
    mix32(seed ^ mix32((x as u32).wrapping_mul(0x9E37_79B1) ^ mix32((z as u32).wrapping_mul(0x85EB_CA77))))
}

#[inline]
pub fn hash3(seed: u32, x: i32, y: i32, z: i32) -> u32 {
    mix32(hash2(seed, x, z) ^ (y as u32).wrapping_mul(0xC2B2_AE3D))
}

/// Maps a hash to [0, 1).
#[inline]
pub fn unit(h: u32) -> f64 {
    (h >> 8) as f64 * (1.0 / 16_777_216.0)
}

#[inline]
pub fn lerp(t: f64, a: f64, b: f64) -> f64 {
    a + t * (b - a)
}

#[inline]
pub fn smoothstep(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Stable sort by `key` for short lists. An insertion sort keeps more instantiations of the
/// general-purpose std sort (5–9 KB each) out of the wasm.
pub fn sort_small_by_key<T, K: Ord>(v: &mut [T], key: impl Fn(&T) -> K) {
    for i in 1..v.len() {
        let mut j = i;
        while j > 0 && key(&v[j - 1]) > key(&v[j]) {
            v.swap(j - 1, j);
            j -= 1;
        }
    }
}

/// SplitMix64: tiny, fast, statistically solid for gameplay randomness.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    /// The whole generator state (for the state hash and saves).
    pub fn state(&self) -> u64 {
        self.0
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// Uniform in [0, n).
    #[inline]
    pub fn below(&mut self, n: u32) -> u32 {
        ((self.next_u32() as u64 * n as u64) >> 32) as u32
    }

    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    #[inline]
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next_f64()
    }
}
