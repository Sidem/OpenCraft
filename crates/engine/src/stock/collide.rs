//! Deterministic integer hard body-collision & push-apart solver for pasture livestock (`FARM-STOCK`).
//!
//! Runs 4 pairwise relaxation passes per tick over all animals in a pen (at most 32 agents, pure `i32`/`i64` math)
//! so animals physically push each other aside instead of overlapping, stay clear of fence edges, and smoothly
//! turn aside when bumping into another herd member.

use super::agent::{Animal, TAU_MRAD};
use super::brain::sincos_mrad;
use super::species::Species;

/// Solid horizontal body radius (mm) matching each sculpted species mesh, scaled by age, sex & IGF-1 build.
#[inline]
pub fn body_radius_mm(a: &Animal) -> i32 {
    let base = match a.species {
        Species::Cattle => 780,
        Species::Sheep => 560,
        Species::Pig => 560,
        Species::Chicken => 360,
    };
    let age_mul = 520 + (i32::from(a.growth_permille()) * 480) / 1000;
    let build_mul = i32::from(a.phenotype().body_scale_pct);
    let sex_mul = if a.male { 1060 } else { 1000 };
    let r = (i64::from(base) * i64::from(age_mul) / 1000) * i64::from(build_mul) / 100 * i64::from(sex_mul) / 1000;
    (r as i32).max(200)
}

/// True if `(x_mm, z_mm)` stays inside the pen with a small margin from fence walls so snouts don't clip rails.
#[inline]
pub fn in_pen_with_margin(x_mm: i32, z_mm: i32, margin_mm: i32, contains_cell: &impl Fn(i32, i32) -> bool) -> bool {
    let cx = x_mm.div_euclid(1000);
    let cz = z_mm.div_euclid(1000);
    if !contains_cell(cx, cz) {
        return false;
    }
    let m = margin_mm.clamp(120, 420);
    let fx = x_mm.rem_euclid(1000);
    let fz = z_mm.rem_euclid(1000);
    if fx < m && !contains_cell(cx - 1, cz) {
        return false;
    }
    if fx > 1000 - m && !contains_cell(cx + 1, cz) {
        return false;
    }
    if fz < m && !contains_cell(cx, cz - 1) {
        return false;
    }
    if fz > 1000 - m && !contains_cell(cx, cz + 1) {
        return false;
    }
    true
}

/// Pushes an animal slightly inward from any adjacent fence cell so its body stays inside the thin rails.
fn clamp_inside_fences(a: &mut Animal, margin: i32, contains_cell: &impl Fn(i32, i32) -> bool) {
    let m = margin.clamp(120, 420);
    let cx = a.x_mm.div_euclid(1000);
    let cz = a.z_mm.div_euclid(1000);
    let fx = a.x_mm.rem_euclid(1000);
    let fz = a.z_mm.rem_euclid(1000);
    if fx < m && !contains_cell(cx - 1, cz) {
        a.x_mm = cx * 1000 + m;
    } else if fx > 1000 - m && !contains_cell(cx + 1, cz) {
        a.x_mm = cx * 1000 + (1000 - m);
    }
    if fz < m && !contains_cell(cx, cz - 1) {
        a.z_mm = cz * 1000 + m;
    } else if fz > 1000 - m && !contains_cell(cx, cz + 1) {
        a.z_mm = cz * 1000 + (1000 - m);
    }
}

/// Runs 4 deterministic pairwise push-apart iterations over `animals` so overlapping animals physically shove
/// each other aside and never clip through one another (even when crowding near a gate, mate, or fence corner).
pub fn resolve_pen_collisions(animals: &mut [Animal], contains_cell: impl Fn(i32, i32) -> bool) {
    let n = animals.len();
    if n == 0 {
        return;
    }
    let mut radii = [0i32; 32];
    for (idx, a) in animals.iter().enumerate().take(32) {
        radii[idx] = body_radius_mm(a);
    }

    for pass in 0..4 {
        for i in 0..n {
            for j in (i + 1)..n {
                let min_d = radii[i] + radii[j];
                let dx = animals[j].x_mm - animals[i].x_mm;
                let dz = animals[j].z_mm - animals[i].z_mm;
                if dx.abs() >= min_d || dz.abs() >= min_d {
                    continue;
                }
                let d2 = i64::from(dx) * i64::from(dx) + i64::from(dz) * i64::from(dz);
                let min_d2 = i64::from(min_d) * i64::from(min_d);
                if d2 >= min_d2 {
                    continue;
                }

                // Unit separation vector (nx, nz) in milliscale (-1000..=1000) from i -> j:
                let (nx, nz, overlap) = if d2 == 0 {
                    let ang = (((animals[i].id ^ (animals[j].id << 3)) as i32) * 1973).rem_euclid(TAU_MRAD);
                    let (s, c) = sincos_mrad(ang);
                    (c, s, min_d)
                } else {
                    let d = (d2 as u64).isqrt().max(1) as i32;
                    let nx = (i64::from(dx) * 1000 / i64::from(d)) as i32;
                    let nz = (i64::from(dz) * 1000 / i64::from(d)) as i32;
                    (nx, nz, min_d - d)
                };

                // Add a 10 mm buffer so floating-point rendering never shows grazing edges intersecting.
                let push = overlap + 10;
                let half = (push + 1) / 2;
                let px_half = (nx * half) / 1000;
                let pz_half = (nz * half) / 1000;
                let px_full = (nx * push) / 1000;
                let pz_full = (nz * push) / 1000;

                let mi = radii[i].min(380);
                let mj = radii[j].min(380);
                let i_can_half =
                    in_pen_with_margin(animals[i].x_mm - px_half, animals[i].z_mm - pz_half, mi, &contains_cell);
                let j_can_half =
                    in_pen_with_margin(animals[j].x_mm + px_half, animals[j].z_mm + pz_half, mj, &contains_cell);

                if i_can_half && j_can_half {
                    animals[i].x_mm -= px_half;
                    animals[i].z_mm -= pz_half;
                    animals[j].x_mm += px_half;
                    animals[j].z_mm += pz_half;
                } else if j_can_half
                    && in_pen_with_margin(animals[j].x_mm + px_full, animals[j].z_mm + pz_full, mj, &contains_cell)
                {
                    // Animal i is pinned against a fence -> shove j cleanly away by full overlap!
                    animals[j].x_mm += px_full;
                    animals[j].z_mm += pz_full;
                } else if i_can_half
                    && in_pen_with_margin(animals[i].x_mm - px_full, animals[i].z_mm - pz_full, mi, &contains_cell)
                {
                    // Animal j is pinned against a fence -> shove i cleanly away by full overlap!
                    animals[i].x_mm -= px_full;
                    animals[i].z_mm -= pz_full;
                } else {
                    // Tight corner: try axis-aligned slides inside pen cells so neither stays stuck overlapping.
                    if contains_cell((animals[i].x_mm - px_half).div_euclid(1000), animals[i].z_mm.div_euclid(1000)) {
                        animals[i].x_mm -= px_half;
                    }
                    if contains_cell(animals[i].x_mm.div_euclid(1000), (animals[i].z_mm - pz_half).div_euclid(1000)) {
                        animals[i].z_mm -= pz_half;
                    }
                    if contains_cell((animals[j].x_mm + px_half).div_euclid(1000), animals[j].z_mm.div_euclid(1000)) {
                        animals[j].x_mm += px_half;
                    }
                    if contains_cell(animals[j].x_mm.div_euclid(1000), (animals[j].z_mm + pz_half).div_euclid(1000)) {
                        animals[j].z_mm += pz_half;
                    }
                }

                // On first collision pass, gently turn bumping animals slightly aside so they walk past each other.
                if pass == 0 && overlap > 40 {
                    animals[i].yaw_mrad = (animals[i].yaw_mrad + 90).rem_euclid(TAU_MRAD);
                    animals[j].yaw_mrad = (animals[j].yaw_mrad - 90).rem_euclid(TAU_MRAD);
                }
            }
        }
        for (idx, a) in animals.iter_mut().enumerate().take(32) {
            clamp_inside_fences(a, radii[idx].min(380), &contains_cell);
        }
    }
}
