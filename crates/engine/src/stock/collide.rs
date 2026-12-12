//! Deterministic integer hard body-collision & push-apart solver for pasture livestock (`FARM-STOCK`).
//!
//! Each torso is a capsule along the animal's heading (`SpeciesSpec::body_*`, the sculpted mesh's barrel), so herd
//! mates stand flank to flank or nose to rump like real cattle instead of keeping a round "force field". Heads and
//! tails are left out, so a head may rest over a neighbour's back. Runs 4 pairwise relaxation passes per tick over
//! all animals in a pen (at most 32 agents, pure `i32`/`i64` math), keeps bodies clear of fence edges, and turns a
//! walking animal slightly away from whoever it bumps.

use super::agent::{Animal, AnimalAction, TAU_MRAD};
use super::brain::sincos_mrad;

/// Overall size (permille of the adult mesh) by age, IGF-1 build and sex; the same scale the renderer applies to the
/// mesh (`web/src/render/animals.ts`: `mix(0.5, 1, age) * bodyScale * (male ? 1.08 : 1)`).
#[inline]
pub fn size_permille(a: &Animal) -> i32 {
    let age = 500 + i32::from(a.growth_permille()) / 2;
    let build = i32::from(a.phenotype().body_scale_pct);
    let sex = if a.male { 1080 } else { 1000 };
    ((i64::from(age) * i64::from(build) / 100 * i64::from(sex) / 1000) as i32).max(200)
}

/// Torso radius (mm): half the barrel's width at this animal's size.
#[inline]
pub fn body_radius_mm(a: &Animal) -> i32 {
    (a.species.spec().body_radius_mm * size_permille(a) / 1000).max(60)
}

/// The torso capsule: rear and front ends of its core segment (mm, world x/z) and its radius.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub rear: (i32, i32),
    pub front: (i32, i32),
    pub r: i32,
}

/// The torso capsule of `a` where it stands now.
pub fn body_of(a: &Animal) -> Body {
    let spec = a.species.spec();
    let size = size_permille(a);
    let centre = spec.body_center_mm * size / 1000;
    let half = spec.body_half_mm * size / 1000;
    let (s, c) = sincos_mrad(a.yaw_mrad);
    let at = |along: i32| (a.x_mm + c * along / 1000, a.z_mm + s * along / 1000);
    Body { rear: at(centre - half), front: at(centre + half), r: body_radius_mm(a) }
}

/// Gap between two torsos' surfaces (mm; negative while they overlap) and the closest points on each core segment.
pub fn body_gap(p: &Body, q: &Body) -> (i32, (i32, i32), (i32, i32)) {
    // In 2D the closest pair of two segments that don't cross always has an endpoint of one of them.
    let candidates = [
        (p.rear, closest_on(q.rear, q.front, p.rear)),
        (p.front, closest_on(q.rear, q.front, p.front)),
        (closest_on(p.rear, p.front, q.rear), q.rear),
        (closest_on(p.rear, p.front, q.front), q.front),
    ];
    let mut best = (i64::MAX, candidates[0].0, candidates[0].1);
    for (a, b) in candidates {
        let dx = i64::from(b.0 - a.0);
        let dz = i64::from(b.1 - a.1);
        let d2 = dx * dx + dz * dz;
        if d2 < best.0 {
            best = (d2, a, b);
        }
    }
    let d = (best.0 as u64).isqrt() as i32;
    if crosses(p, q) {
        // Crossed barrels: the nearest endpoint must travel through the other core and out past both coats, so the
        // returned pair is swapped to point the push the way that endpoint has to go.
        return (-(d + p.r + q.r), best.2, best.1);
    }
    (d - p.r - q.r, best.1, best.2)
}

/// Whether the core segments of `p` and `q` properly cross.
fn crosses(p: &Body, q: &Body) -> bool {
    let side = |a: (i32, i32), b: (i32, i32), c: (i32, i32)| {
        let v = i64::from(b.0 - a.0) * i64::from(c.1 - a.1) - i64::from(b.1 - a.1) * i64::from(c.0 - a.0);
        v.signum()
    };
    side(p.rear, p.front, q.rear) * side(p.rear, p.front, q.front) < 0
        && side(q.rear, q.front, p.rear) * side(q.rear, q.front, p.front) < 0
}

/// Gap between the torsos of two animals (mm; negative while they overlap).
pub fn gap_mm(a: &Animal, b: &Animal) -> i32 {
    body_gap(&body_of(a), &body_of(b)).0
}

/// The point of segment `a..b` closest to `p`.
fn closest_on(a: (i32, i32), b: (i32, i32), p: (i32, i32)) -> (i32, i32) {
    let abx = i64::from(b.0 - a.0);
    let abz = i64::from(b.1 - a.1);
    let len2 = abx * abx + abz * abz;
    if len2 == 0 {
        return a;
    }
    let t = ((i64::from(p.0 - a.0) * abx + i64::from(p.1 - a.1) * abz) * 1024 / len2).clamp(0, 1024);
    (a.0 + (abx * t / 1024) as i32, a.1 + (abz * t / 1024) as i32)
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
    let mut reach = [0i32; 32];
    for (idx, a) in animals.iter().enumerate().take(32) {
        radii[idx] = body_radius_mm(a);
        let spec = a.species.spec();
        reach[idx] = (spec.body_center_mm.abs() + spec.body_half_mm) * size_permille(a) / 1000 + radii[idx];
    }

    for pass in 0..4 {
        for i in 0..n.min(32) {
            for j in (i + 1)..n.min(32) {
                // Cheap reject: centres farther apart than both torsos can reach.
                let far = reach[i] + reach[j];
                let dx = animals[j].x_mm - animals[i].x_mm;
                let dz = animals[j].z_mm - animals[i].z_mm;
                if dx.abs() >= far || dz.abs() >= far {
                    continue;
                }
                let (gap, on_i, on_j) = body_gap(&body_of(&animals[i]), &body_of(&animals[j]));
                if gap >= 0 {
                    continue;
                }
                let overlap = -gap;

                // Unit separation vector (nx, nz) in milliscale (-1000..=1000) from i -> j, between the torsos'
                // closest points (centres when those coincide, a fixed hashed angle when both do).
                let (sx, sz) = (on_j.0 - on_i.0, on_j.1 - on_i.1);
                let (sx, sz) = if sx == 0 && sz == 0 { (dx, dz) } else { (sx, sz) };
                let d2 = i64::from(sx) * i64::from(sx) + i64::from(sz) * i64::from(sz);
                let (nx, nz) = if d2 == 0 {
                    let ang = (((animals[i].id ^ (animals[j].id << 3)) as i32) * 1973).rem_euclid(TAU_MRAD);
                    let (s, c) = sincos_mrad(ang);
                    (c, s)
                } else {
                    let d = (d2 as u64).isqrt().max(1) as i64;
                    ((i64::from(sx) * 1000 / d) as i32, (i64::from(sz) * 1000 / d) as i32)
                };

                // A 4 mm buffer so rendering never shows touching coats intersecting.
                let push = overlap + 4;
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

                // On the first pass, a walking animal turns a little away from whoever it bumped, so it walks past
                // instead of pushing; standing, grazing and resting animals just lean on each other.
                if pass == 0 && overlap > 40 {
                    turn_away(&mut animals[i], nx, nz);
                    turn_away(&mut animals[j], -nx, -nz);
                }
            }
        }
        for (idx, a) in animals.iter_mut().enumerate().take(32) {
            clamp_inside_fences(a, radii[idx].min(380), &contains_cell);
        }
    }
}

/// Turns a walking animal 30 mrad away from a neighbour lying along `(nx, nz)` (milliscale) from it.
fn turn_away(a: &mut Animal, nx: i32, nz: i32) {
    if !matches!(a.action, AnimalAction::Walk | AnimalAction::Court) {
        return;
    }
    let (s, c) = sincos_mrad(a.yaw_mrad);
    // Component of the neighbour's direction along increasing yaw (the agent's "right" sensor convention).
    let side = -nx * s + nz * c;
    let turn = if side > 0 { -30 } else { 30 };
    a.yaw_mrad = (a.yaw_mrad + turn).rem_euclid(TAU_MRAD);
}
