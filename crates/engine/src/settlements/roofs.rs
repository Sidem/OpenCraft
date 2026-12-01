//! Roof builders for town buildings (`settlements/plans.rs`): 45° pitched gables with triangular
//! end walls, auto-connected 4-sided hip roofs, glazed clerestory monitor roofs, and crenellated
//! watchtower battlements.

use crate::block::{BlockId, AIR};
use crate::shape::{self, Kind};

use super::plans::{inset, Role, Shape};

/// 45° pitched gable roof running along the longer axis (or X if square), with gable walls and ridge slabs.
pub(super) fn build_gable(
    s: &Shape,
    ceiling: i32,
    roof: BlockId,
    gable: BlockId,
    trim: BlockId,
    put: &mut impl FnMut(i32, i32, i32, BlockId, u8, Role),
) {
    let m = inset(s);
    let ridge_x = s.w >= s.d;
    let minor = if ridge_x { s.d } else { s.w };
    let half = minor / 2;
    let major = if ridge_x { s.w } else { s.d };
    for k in 0..half {
        let y = ceiling + k;
        let (a, b) = (k, minor - 1 - k);
        let (dir_a, dir_b) = if ridge_x { (2u8, 0u8) } else { (1u8, 3u8) };
        let slope_a = shape::encode(Kind::Slope { dir: dir_a, inverted: false });
        let slope_b = shape::encode(Kind::Slope { dir: dir_b, inverted: false });
        for u in 0..major {
            if ridge_x {
                put(u, y, a, roof, slope_a, Role::Roof);
                put(u, y, b, roof, slope_b, Role::Roof);
            } else {
                put(a, y, u, roof, slope_a, Role::Roof);
                put(b, y, u, roof, slope_b, Role::Roof);
            }
        }
        // Triangular gable end walls closing the roof cleanly above the wall ends.
        if k > 0 {
            for v in a + 1..b {
                for u in [m, major - 1 - m] {
                    if ridge_x {
                        put(u, y, v, gable, shape::FULL, Role::Wall);
                    } else {
                        put(v, y, u, gable, shape::FULL, Role::Wall);
                    }
                }
            }
        }
    }
    // Half-slab ridge cap along the peak.
    let peak_y = ceiling + half;
    for u in 0..major {
        let block = if u == 0 || u == major - 1 { trim } else { roof };
        if ridge_x {
            put(u, peak_y, half, block, shape::SLAB_B2, Role::Roof);
        } else {
            put(half, peak_y, u, block, shape::SLAB_B2, Role::Roof);
        }
    }
}

/// 45° pitched 4-sided hip roof with auto-connecting hip pyramid corners and a half-slab ridge cap.
pub(super) fn build_hip(
    s: &Shape,
    ceiling: i32,
    roof: BlockId,
    put: &mut impl FnMut(i32, i32, i32, BlockId, u8, Role),
) {
    let half = s.w.min(s.d) / 2;
    for k in 0..half {
        let y = ceiling + k;
        let (x0, x1, z0, z1) = (k, s.w - 1 - k, k, s.d - 1 - k);
        for z in z0..=z1 {
            for x in x0..=x1 {
                if x != x0 && x != x1 && z != z0 && z != z1 {
                    continue;
                }
                // North/South edges take priority on corners so `shape::corner_of` connects outer hip pyramids.
                let dir = if z == z0 {
                    2 // rises +Z
                } else if z == z1 {
                    0 // rises -Z
                } else if x == x0 {
                    1 // rises +X
                } else {
                    3 // rises -X
                };
                put(x, y, z, roof, shape::encode(Kind::Slope { dir, inverted: false }), Role::Roof);
            }
        }
    }
    let peak_y = ceiling + half;
    for z in half..=s.d - 1 - half {
        for x in half..=s.w - 1 - half {
            put(x, peak_y, z, roof, shape::SLAB_B2, Role::Roof);
        }
    }
}

/// Industrial workshop / storehouse roof: 45° eaves skirt around the outer perimeter, flat trim deck,
/// and a raised glazed clerestory monitor crowned with sloped tiles.
pub(super) fn build_monitor(
    s: &Shape,
    ceiling: i32,
    roof: BlockId,
    window: BlockId,
    trim: BlockId,
    put: &mut impl FnMut(i32, i32, i32, BlockId, u8, Role),
) {
    for z in 0..s.d {
        for x in 0..s.w {
            if x == 0 || x == s.w - 1 || z == 0 || z == s.d - 1 {
                let dir = if z == 0 {
                    2
                } else if z == s.d - 1 {
                    0
                } else if x == 0 {
                    1
                } else {
                    3
                };
                put(x, ceiling, z, roof, shape::encode(Kind::Slope { dir, inverted: false }), Role::Roof);
            }
        }
    }
    let (mx0, mx1, mz0, mz1) = (2, s.w - 3, 2, s.d - 3);
    for z in mz0..=mz1 {
        for x in mx0..=mx1 {
            let edge = x == mx0 || x == mx1 || z == mz0 || z == mz1;
            let corner = (x == mx0 || x == mx1) && (z == mz0 || z == mz1);
            if corner {
                put(x, ceiling + 1, z, trim, shape::FULL, Role::Trim);
            } else if edge {
                put(x, ceiling + 1, z, window, shape::FULL, Role::Window);
            } else {
                put(x, ceiling + 1, z, AIR, shape::FULL, Role::Clear);
            }
            put(x, ceiling + 2, z, roof, shape::SLAB_B2, Role::Roof);
        }
    }
}

/// Watchtower crenellated rooftop lookout with alternating slab/full battlements and a corner beacon.
pub(super) fn build_crenel(
    s: &Shape,
    ceiling: i32,
    stone: BlockId,
    trim: BlockId,
    lamp: BlockId,
    put: &mut impl FnMut(i32, i32, i32, BlockId, u8, Role),
) {
    let m = inset(s);
    let (x0, x1, z0, z1) = (m, s.w - 1 - m, m, s.d - 1 - m);
    for z in z0..=z1 {
        for x in x0..=x1 {
            let edge = x == x0 || x == x1 || z == z0 || z == z1;
            let corner = (x == x0 || x == x1) && (z == z0 || z == z1);
            if !edge {
                continue;
            }
            if corner {
                put(x, ceiling + 1, z, stone, shape::FULL, Role::Trim);
            } else if (x + z) % 2 == 0 {
                put(x, ceiling + 1, z, trim, shape::SLAB_B2, Role::Trim);
            } else {
                put(x, ceiling + 1, z, stone, shape::FULL, Role::Trim);
            }
        }
    }
    if m == 1 {
        for z in 0..s.d {
            for x in 0..s.w {
                if x == 0 || x == s.w - 1 || z == 0 || z == s.d - 1 {
                    let dir = if z == 0 {
                        2
                    } else if z == s.d - 1 {
                        0
                    } else if x == 0 {
                        1
                    } else {
                        3
                    };
                    put(x, ceiling, z, trim, shape::encode(Kind::Stair { dir, inverted: true }), Role::Trim);
                }
            }
        }
    }
    put(x1, ceiling + 2, z1, lamp, shape::FULL, Role::Lamp);
}
