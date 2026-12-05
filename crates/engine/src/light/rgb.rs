//! Coloured 3-channel block light and stained-glass sky tinting (GFX-RGB, render cache only).
//!
//! Fast path: when a 3×3×3 chunk neighbourhood holds neither coloured LEDs nor stained glass (99% of outdoor terrain),
//! `pad_rgb` stays all zeros and no extra flood runs (shader falls back to warm `BLOCK_LIGHT`). When coloured LEDs or
//! stained glass are present, a single BFS propagates RGB colour alongside the scalar reach of `light.rs` so hues never
//! shift with distance, overlapping coloured lights mix cleanly per channel, and stained glass filters both block light
//! and direct sky columns.

use rustc_hash::FxHashMap;

use crate::block::{is_led, is_stained_glass, BlockId, STAINED_GLASS_FIRST};
use crate::chunk::{index, Chunk, CHUNK_SHIFT};
use crate::math::IVec3;
use crate::mesher::{neighbor_index, PAD, PAD_VOLUME};

use super::{columns, split, DIMS, PASSES, SKY_PASSES, SOURCES};

/// Default incandescent lamp/torch hue `(255, 204, 139)` — matches `shaders.ts` `BLOCK_LIGHT` `(1.1, 0.88, 0.6)`.
const WARM_LAMP: [u8; 3] = [255, 204, 139];

/// Light filter RGB (0..=255) for each of the 16 stained glass blocks (`STAINED_GLASS_FIRST + i`, same order as `colour::PALETTE[1..=16]`).
const GLASS_FILTER: [[u8; 3]; 16] = [
    [255, 84, 72],   // 0: Red
    [88, 224, 96],   // 1: Green
    [96, 100, 108],  // 2: Black (neutral dim)
    [245, 245, 240], // 3: White
    [255, 224, 72],  // 4: Yellow
    [76, 136, 255],  // 5: Blue
    [255, 148, 56],  // 6: Orange
    [196, 104, 248], // 7: Purple
    [68, 224, 240],  // 8: Cyan
    [176, 244, 72],  // 9: Lime
    [255, 168, 192], // 10: Pink
    [140, 208, 255], // 11: Sky
    [168, 172, 180], // 12: Grey (neutral)
    [192, 132, 88],  // 13: Brown
    [196, 56, 84],   // 14: Maroon
    [64, 96, 204],   // 15: Navy
];

/// Maps stained glass index `0..16` to 4-bit shader `SKY_TINT[1..=15]` (`0` = untinted clear/white/grey/black).
const SKY_TINT_IDX: [u8; 16] = [1, 2, 0, 0, 3, 4, 5, 6, 7, 8, 9, 10, 0, 11, 12, 13];

/// Scratch buffers for coloured light flooding, allocated lazily only when coloured LEDs or stained glass exist.
#[derive(Default)]
pub(super) struct RgbScratch {
    r: Vec<u8>,
    g: Vec<u8>,
    b: Vec<u8>,
    lvl: Vec<u8>,
    /// Per-cell stained glass index + 1 (`0` = not stained glass) inside the field.
    glass: Vec<u8>,
    sky_tint: Vec<u8>,
    queue: Vec<u32>,
    visited: Vec<u32>,
}

impl RgbScratch {
    fn ensure(&mut self, len: usize) {
        if self.r.len() < len {
            self.r.resize(len, 0);
            self.g.resize(len, 0);
            self.b.resize(len, 0);
            self.lvl.resize(len, 0);
            self.glass.resize(len, 0);
            self.sky_tint.resize(len, 0);
        }
    }
}

/// Computes `pad_rgb` (`r:4 | g:4 | b:4 | sky_tint:4`) when the neighbourhood has coloured LEDs or stained glass;
/// zeroes `pad_rgb` immediately otherwise (zero flood work on normal outdoor chunks).
#[allow(clippy::too_many_arguments)]
pub(super) fn compute_rgb(
    scratch: &mut RgbScratch,
    n: &[&Chunk; 27],
    above: &[&[&Chunk]; 9],
    origin: IVec3,
    leds: &FxHashMap<IVec3, u32>,
    class: &[u8],
    sky: &[u8],
    block: &[u8],
    short: &[u8],
    block_seeds: &[u32],
    short_seeds: &[u32],
    m: usize,
    w: usize,
    pad_rgb: &mut [u16],
) -> bool {
    let r = w - 2;
    let base_x = origin.x - m as i32 - 1;
    let base_y = origin.y - m as i32 - 1;
    let base_z = origin.z - m as i32 - 1;

    // Quick check: any coloured LED within the field or any stained glass in the 27 chunks / columns above?
    let has_led = !leds.is_empty()
        && leds.keys().any(|p| {
            p.x > base_x
                && p.x <= base_x + r as i32
                && p.y > base_y
                && p.y <= base_y + r as i32
                && p.z > base_z
                && p.z <= base_z + r as i32
        });
    let has_glass_in = |c: &Chunk| match c.dense() {
        Some(d) => d.iter().any(|&b| is_stained_glass(b)),
        None => is_stained_glass(c.get(0, 0, 0)),
    };
    let has_glass = n.iter().any(|c| has_glass_in(c)) || above.iter().any(|col| col.iter().any(|c| has_glass_in(c)));
    if !has_led && !has_glass {
        pad_rgb.fill(0);
        return false;
    }

    let vol = w * w * w;
    scratch.ensure(vol);
    scratch.queue.clear();
    scratch.visited.clear();

    // Mark stained glass cells inside the field if any exist.
    if has_glass {
        scratch.glass[..vol].fill(0);
        for wy in 1..=r {
            let (cy, ly) = split(wy, m);
            for wz in 1..=r {
                let (cz, lz) = split(wz, m);
                let row = (wy * w + wz) * w;
                for (cx, x0, lx0, len) in [(0, 1, 32 - m, m), (1, 1 + m, 0, 32), (2, 1 + m + 32, 0, m)] {
                    let chunk = n[neighbor_index(cx - 1, cy as i32 - 1, cz as i32 - 1)];
                    let start = row + x0;
                    match chunk.dense() {
                        Some(d) => {
                            let s = index(lx0, ly, lz);
                            for (k, &b) in d[s..s + len].iter().enumerate() {
                                if is_stained_glass(b) {
                                    scratch.glass[start + k] = (b - STAINED_GLASS_FIRST) as u8 + 1;
                                }
                            }
                        }
                        None => {
                            let b = chunk.get(0, 0, 0);
                            if is_stained_glass(b) {
                                scratch.glass[start..start + len].fill((b - STAINED_GLASS_FIRST) as u8 + 1);
                            }
                        }
                    }
                }
            }
        }
    }

    // Seed all block-light emitters with their RGB colour and scalar reach.
    let block_at = |wx: usize, wy: usize, wz: usize| -> BlockId {
        let (cx, lx) = split(wx, m);
        let (cy, ly) = split(wy, m);
        let (cz, lz) = split(wz, m);
        n[neighbor_index(cx as i32 - 1, cy as i32 - 1, cz as i32 - 1)].get(lx, ly, lz)
    };
    let ww = w * w;
    for &(seeds, loss_bit) in &[(block_seeds, 0u8), (short_seeds, 1u8)] {
        for &idx in seeds {
            let i = idx as usize;
            let (strength, loss) = SOURCES[(class[i] >> 4) as usize % SOURCES.len()];
            if (loss == 2) != (loss_bit == 1) {
                continue;
            }
            let wy = i / ww;
            let rem = i % ww;
            let (wz, wx) = (rem / w, rem % w);
            let b = block_at(wx, wy, wz);
            let col = if is_led(b) {
                let wp = IVec3::new(base_x + wx as i32, base_y + wy as i32, base_z + wz as i32);
                leds.get(&wp).copied().map(norm_rgb).unwrap_or(WARM_LAMP)
            } else {
                WARM_LAMP
            };
            // Encode strength (0..64) in low 7 bits, loss-is-2 flag in bit 7.
            let packed_lvl = strength.min(127) | (loss_bit << 7);
            if scratch.lvl[i] == 0 {
                scratch.visited.push(idx);
            }
            if (packed_lvl & 127) >= (scratch.lvl[i] & 127) {
                scratch.r[i] = col[0];
                scratch.g[i] = col[1];
                scratch.b[i] = col[2];
                scratch.lvl[i] = packed_lvl;
            }
            scratch.queue.push(idx);
        }
    }

    // Propagate RGB colours through passing cells (and filter through stained glass).
    let mut head = 0;
    while head < scratch.queue.len() {
        let i = scratch.queue[head] as usize;
        head += 1;
        let pl = scratch.lvl[i];
        let l = pl & 127;
        let loss = 1 + (pl >> 7);
        if l <= loss {
            continue;
        }
        let (cr, cg, cb) = (scratch.r[i], scratch.g[i], scratch.b[i]);
        for j in [i - 1, i + 1, i - w, i + w, i - ww, i + ww] {
            if class[j] & PASSES == 0 {
                continue;
            }
            let to = l.saturating_sub(loss << ((class[j] & DIMS) / DIMS));
            if to == 0 {
                continue;
            }
            let (mut nr, mut ng, mut nb) = (cr, cg, cb);
            if has_glass {
                let g = scratch.glass[j];
                if g > 0 {
                    let f = GLASS_FILTER[(g - 1) as usize];
                    nr = ((u16::from(nr) * u16::from(f[0]) + 127) / 255) as u8;
                    ng = ((u16::from(ng) * u16::from(f[1]) + 127) / 255) as u8;
                    nb = ((u16::from(nb) * u16::from(f[2]) + 127) / 255) as u8;
                }
            }
            let cur_pl = scratch.lvl[j];
            let cur_l = cur_pl & 127;
            if to > cur_l {
                if cur_l == 0 {
                    scratch.visited.push(j as u32);
                }
                scratch.r[j] = nr;
                scratch.g[j] = ng;
                scratch.b[j] = nb;
                scratch.lvl[j] = to | (pl & 128);
                scratch.queue.push(j as u32);
            } else if to + 3 >= cur_l && cur_l > 0 {
                // Blend overlapping coloured lights by channel-max scaled by relative strength.
                let scale = (u16::from(to) * 255) / u16::from(cur_l);
                let mr = ((u16::from(nr) * scale) / 255).min(255) as u8;
                let mg = ((u16::from(ng) * scale) / 255).min(255) as u8;
                let mb = ((u16::from(nb) * scale) / 255).min(255) as u8;
                if mr > scratch.r[j] || mg > scratch.g[j] || mb > scratch.b[j] {
                    scratch.r[j] = scratch.r[j].max(mr);
                    scratch.g[j] = scratch.g[j].max(mg);
                    scratch.b[j] = scratch.b[j].max(mb);
                    scratch.queue.push(j as u32);
                }
            }
        }
    }

    // Stained-glass sky columns: tint direct skylight descending through stained glass windows/skylights.
    if has_glass {
        scratch.sky_tint[..vol].fill(0);
        // Find tint inherited from stained glass above the field.
        let mut top_tint = vec![0u8; w * w];
        for cz in 0..3 {
            for cx in 0..3 {
                let top = n[neighbor_index(cx as i32 - 1, 1, cz as i32 - 1)];
                let chunks = above[cx + cz * 3].iter().map(|&c| (c, 0)).chain([(top, m)]);
                for (chunk, lowest) in chunks {
                    if !has_glass_in(chunk) {
                        continue;
                    }
                    for wz in columns(cz, m, r) {
                        let lz = split(wz, m).1;
                        for wx in columns(cx, m, r) {
                            let lx = split(wx, m).1;
                            for y in (lowest..32).rev() {
                                let b = chunk.get(lx, y, lz);
                                if is_stained_glass(b) {
                                    let t = SKY_TINT_IDX[(b - STAINED_GLASS_FIRST) as usize];
                                    if t > 0 {
                                        top_tint[wz * w + wx] = t;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        // Trace columns downward through the field.
        for wz in 1..=r {
            for wx in 1..=r {
                let col = wz * w + wx;
                let mut tint = top_tint[col];
                for wy in (1..=r).rev() {
                    let i = wy * ww + col;
                    if class[i] & SKY_PASSES == 0 {
                        break;
                    }
                    let g = scratch.glass[i];
                    if g > 0 {
                        let t = SKY_TINT_IDX[(g - 1) as usize];
                        if t > 0 {
                            tint = t;
                        }
                    } else if tint > 0 && sky[i] > 0 {
                        scratch.sky_tint[i] = tint;
                    }
                }
            }
        }
    }

    // Write padded RGB output (r:4 | g:4 | b:4 | sky_tint:4).
    for py in 0..PAD {
        for pz in 0..PAD {
            let from = ((py + m) * w + pz + m) * w + m;
            let to = (py * PAD + pz) * PAD;
            for px in 0..PAD {
                let idx = from + px;
                let l = block[idx].max(short[idx]);
                let rgb_bits = if l > 0 && scratch.lvl[idx] != 0 {
                    let rq = ((u16::from(scratch.r[idx]) * 15 + 127) / 255).min(15);
                    let gq = ((u16::from(scratch.g[idx]) * 15 + 127) / 255).min(15);
                    let bq = ((u16::from(scratch.b[idx]) * 15 + 127) / 255).min(15);
                    let packed = rq | (gq << 4) | (bq << 8);
                    if packed == 0 {
                        1
                    } else {
                        packed
                    }
                } else {
                    0
                };
                let st = if has_glass { u16::from(scratch.sky_tint[idx]) } else { 0 };
                pad_rgb[to + px] = rgb_bits | (st << 12);
            }
        }
    }

    // Reset only visited RGB cells so standing/subsequent chunks stay O(visited).
    for &i in &scratch.visited {
        let u = i as usize;
        scratch.r[u] = 0;
        scratch.g[u] = 0;
        scratch.b[u] = 0;
        scratch.lvl[u] = 0;
    }
    scratch.visited.clear();
    scratch.queue.clear();
    debug_assert_eq!(pad_rgb.len(), PAD_VOLUME);
    let _ = CHUNK_SHIFT;
    true
}

/// Normalizes a 24-bit `0xRRGGBB` LED colour so its brightest channel is 255 (brightness comes from the LED step).
fn norm_rgb(rgb: u32) -> [u8; 3] {
    let r = ((rgb >> 16) & 255) as u16;
    let g = ((rgb >> 8) & 255) as u16;
    let b = (rgb & 255) as u16;
    let peak = r.max(g).max(b);
    if peak == 0 {
        return WARM_LAMP;
    }
    [((r * 255) / peak) as u8, ((g * 255) / peak) as u8, ((b * 255) / peak) as u8]
}
