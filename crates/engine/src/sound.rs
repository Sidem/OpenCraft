//! Gameplay sound events. The engine decides *what* is heard and *where*; the host synthesises and
//! spatialises the audio. Events are read zero-copy from wasm memory once per frame, then cleared.
//! To add a sound kind: a constant here, plus its entry in `EVENT_ACTIONS` (`web/src/audio/sound.ts`)
//! and an action in `web/src/audio/settings.ts`.

use crate::math::Vec3;

/// Event kinds. Must match `EVENT_ACTIONS` in `web/src/audio/sound.ts`.
pub const DIG: u8 = 0;
pub const BREAK: u8 = 1;
pub const PLACE: u8 = 2;
pub const STEP: u8 = 3;
pub const LAND: u8 = 4;
pub const PICKUP: u8 = 5;
pub const DROP: u8 = 6;
pub const SPLASH: u8 = 7;
pub const POWER_DOWN: u8 = 8;
pub const POWER_UP: u8 = 9;
/// A rocket leaving its launch site (heard from far away), a drop pod leaving its launcher and one landing.
pub const LAUNCH: u8 = 10;
pub const POD_UP: u8 = 11;
pub const POD_DOWN: u8 = 12;
/// A placement that cannot happen (the player's body or a taken cell is in the way: `place_refusal.rs`).
pub const DENIED: u8 = 13;
/// Flamethrower burst and fire ignition/collapse crackle (`flame_hands.rs`, `sim/fire/`).
pub const FLAME: u8 = 14;
/// Everything planned in reach stands (`ghost_build.rs`).
pub const ALL_BUILT: u8 = 15;

/// Floats per event: kind, sound material, camera-relative x, y, z, volume (0..1).
pub const EVENT_FLOATS: usize = 6;
/// Safety cap in case the host stops draining (e.g. a background tab).
const MAX_EVENTS: usize = 64;

#[derive(Default)]
pub struct Sounds {
    buf: Vec<f32>,
}

impl Sounds {
    pub fn push(&mut self, kind: u8, material: u8, rel: Vec3, volume: f64) {
        if self.buf.len() >= MAX_EVENTS * EVENT_FLOATS {
            return;
        }
        self.buf.extend_from_slice(&[
            f32::from(kind),
            f32::from(material),
            rel.x as f32,
            rel.y as f32,
            rel.z as f32,
            volume.clamp(0.0, 1.0) as f32,
        ]);
    }

    pub fn clear(&mut self) {
        self.buf.clear();
    }

    pub fn as_ptr(&self) -> *const f32 {
        self.buf.as_ptr()
    }

    pub fn count(&self) -> usize {
        self.buf.len() / EVENT_FLOATS
    }

    #[cfg(test)]
    pub fn kinds(&self) -> Vec<u8> {
        self.buf.chunks(EVENT_FLOATS).map(|e| e[0] as u8).collect()
    }
}
