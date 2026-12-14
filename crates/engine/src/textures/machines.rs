//! Machine and item textures (belts, machines, routers, power, ingots and parts): one pixel function
//! per pattern, called from `textures::pixel`. To add one: a function here and its arm there.

use super::{n, rgb, smooth};

/// Rubber belt with `chevron`-coloured chevrons pointing towards texture row 0, which the belt model maps to its
/// travel direction; the pattern repeats every 8 rows so scrolling the texture loops seamlessly.
pub(super) fn belt_top(x: i32, y: i32, chevron_color: [f64; 3]) -> [u8; 4] {
    if x == 0 || x == 15 {
        return rgb([26.0, 26.0, 30.0], 1.0);
    }
    let dx = (x as f64 - 7.5).abs();
    // Tips towards row 0, which the renderer maps to the belt's front edge.
    let chevron = ((y as f64 - dx * 0.75).floor() as i32).rem_euclid(8) < 2 && dx < 6.0;
    let k = 0.9 + 0.12 * n(46, x, y);
    if chevron {
        rgb(chevron_color, k)
    } else if y % 4 == 3 {
        rgb([34.0, 34.0, 38.0], k)
    } else {
        rgb([52.0, 52.0, 58.0], k)
    }
}

/// Industrial drill-rig housing: louvered intake vent, brass hydraulic gauge, tier stripe and safety hazard chevrons.
pub(super) fn miner_side(x: i32, y: i32, stripe: [f64; 3]) -> [u8; 4] {
    let edge = x == 0 || y == 0 || x == 15 || y == 15;
    let k = 0.88 + 0.12 * n(47, x, y);
    if edge {
        rgb([54.0, 60.0, 66.0], k)
    } else if (12..=14).contains(&y) {
        if (x + y).rem_euclid(4) < 2 {
            rgb([222.0, 174.0, 42.0], k)
        } else {
            rgb([36.0, 38.0, 42.0], k)
        }
    } else if (9..=11).contains(&y) {
        rgb(stripe, k)
    } else if (2..=9).contains(&x) && (2..=7).contains(&y) && y % 2 == 0 {
        rgb([34.0, 38.0, 44.0], 1.0)
    } else if (11..=13).contains(&x) && (3..=5).contains(&y) {
        if x == 12 && y == 4 {
            rgb([224.0, 118.0, 44.0], 1.0)
        } else {
            rgb([178.0, 138.0, 68.0], k)
        }
    } else if (x == 1 || x == 14) && (y == 1 || y == 8) {
        rgb([182.0, 146.0, 78.0], 1.0)
    } else {
        rgb([142.0, 150.0, 156.0], k)
    }
}

/// Drill-rig roof deck: bolted steel plate with a circular recessed fan intake well and protective crossbars.
pub(super) fn miner_top(x: i32, y: i32) -> [u8; 4] {
    let edge = x == 0 || y == 0 || x == 15 || y == 15;
    let dx = x as f64 - 7.5;
    let dy = y as f64 - 7.5;
    let r2 = dx * dx + dy * dy;
    let k = 0.88 + 0.12 * n(48, x, y);
    if edge {
        rgb([54.0, 60.0, 66.0], k)
    } else if r2 < 3.0 {
        rgb([178.0, 140.0, 72.0], k)
    } else if r2 < 28.0 {
        if x == 7 || x == 8 || y == 7 || y == 8 {
            rgb([116.0, 124.0, 132.0], k)
        } else {
            rgb([26.0, 30.0, 36.0], k)
        }
    } else if (x == 2 || x == 13) && (y == 2 || y == 13) {
        rgb([182.0, 146.0, 78.0], 1.0)
    } else {
        rgb([138.0, 146.0, 152.0], k)
    }
}

/// Hardened rotary drill steel with high-contrast helical fluting and a warm carbide cutting lip.
pub(super) fn drill(x: i32, y: i32) -> [u8; 4] {
    let k = 0.92 + 0.08 * n(49, x, y);
    match (x + y).rem_euclid(4) {
        0 => rgb([46.0, 50.0, 58.0], k),
        1 => rgb([188.0, 148.0, 78.0], k),
        2 => rgb([210.0, 214.0, 222.0], k),
        _ => rgb([138.0, 144.0, 154.0], k),
    }
}

/// Reinforced oak supply chest: plank boards with grain, recessed grooves, iron top/bottom strapping and bronze rivets.
pub(super) fn crate_wood(x: i32, y: i32, top: bool) -> [u8; 4] {
    let grain = 0.86 + 0.12 * n(50, x / 4, y) + 0.06 * smooth(51, x, y, 4);
    if top {
        let rim = x == 0 || y == 0 || x == 15 || y == 15;
        let corner = (x <= 2 || x >= 13) && (y <= 2 || y >= 13);
        let rivet = (x == 1 || x == 14) && (y == 1 || y == 14);
        let seam = y == 5 || y == 10;
        if rivet {
            return rgb([196.0, 152.0, 74.0], 1.05);
        }
        if rim || corner {
            return rgb([54.0, 62.0, 76.0], 0.9 + 0.1 * n(52, x, y));
        }
        if seam {
            return rgb([72.0, 48.0, 32.0], 0.9);
        }
        let plank = 0.94 + 0.12 * n(53, 0, y / 5);
        return rgb([154.0, 114.0, 74.0], grain * plank);
    }
    let strap = y <= 2 || y >= 13;
    let rivet = (y == 1 || y == 14) && (x == 2 || x == 7 || x == 8 || x == 13);
    let edge = x == 0 || x == 15;
    let groove = y == 6 || y == 10;
    if rivet {
        rgb([196.0, 152.0, 74.0], 1.05)
    } else if strap || edge {
        rgb([52.0, 60.0, 74.0], 0.88 + 0.12 * n(52, x, y))
    } else if groove {
        rgb([68.0, 46.0, 30.0], 0.92)
    } else {
        let plank = 0.93 + 0.14 * n(53, 0, y / 4);
        rgb([150.0, 110.0, 72.0], grain * plank)
    }
}

/// Status lamp: a flat colour with a highlight, bright enough to read as lit.
pub(super) fn lamp(x: i32, y: i32, c: [f64; 3]) -> [u8; 4] {
    let (dx, dy) = (x as f64 - 6.0, y as f64 - 6.0);
    let glow = 1.25 - (dx * dx + dy * dy).sqrt() * 0.04;
    rgb(c, glow)
}

/// Cast metal: a bright bevelled rim around a slightly mottled face.
pub(super) fn ingot(x: i32, y: i32, c: [f64; 3]) -> [u8; 4] {
    let k = 0.9 + 0.08 * n(53, x, y) + 0.06 * smooth(54, x, y, 4);
    if x == 0 || y == 0 {
        rgb(c, 1.2)
    } else if x == 15 || y == 15 {
        rgb(c, 0.7)
    } else {
        rgb(c, k)
    }
}

/// Kiln-fired refractory firebrick courses bound by riveted dark-iron tension bands (`SMELTER_SIDE` / `SMELTER_TOP`).
pub(super) fn smelter(x: i32, y: i32, side: bool) -> [u8; 4] {
    if !side {
        let edge = x == 0 || y == 0 || x == 15 || y == 15;
        let corner = (x == 1 || x == 14) && (y == 1 || y == 14);
        let ring = ((x as f64 - 7.5).powi(2) + (y as f64 - 7.5).powi(2)).sqrt();
        if corner {
            return rgb([196.0, 152.0, 74.0], 1.0);
        }
        if edge || (3.2..=4.8).contains(&ring) {
            return rgb([54.0, 62.0, 76.0], 0.9 + 0.1 * n(57, x, y));
        }
        if ring < 3.2 {
            return rgb([76.0, 82.0, 92.0], 0.85 + 0.15 * n(58, x, y));
        }
    } else if y == 2 || y == 13 {
        let rivet = x % 4 == 1;
        return if rivet { rgb([196.0, 152.0, 74.0], 1.0) } else { rgb([52.0, 60.0, 74.0], 0.9 + 0.1 * n(57, x, y)) };
    } else if (5..=10).contains(&x) && (5..=10).contains(&y) {
        if x == 5 || x == 10 || y == 5 || y == 10 || x == 7 {
            return rgb([46.0, 52.0, 62.0], 1.0);
        }
        return rgb([242.0, 126.0, 34.0], 0.92 + 0.12 * n(58, x, y));
    }
    let row = y / 4;
    let shift = if row % 2 == 0 { 0 } else { 4 };
    let mortar = y % 4 == 3 || (x + shift) % 8 == 7;
    let k = 0.84 + 0.14 * n(55, x, y) + 0.12 * n(56, (x + shift) / 8, row);
    if mortar {
        rgb([76.0, 68.0, 66.0], 0.9 + 0.1 * n(58, x, y))
    } else {
        rgb([152.0, 88.0, 64.0], k)
    }
}

/// Rolled warm cast iron: subtle horizontal mill streaks, a bevelled edge and four forged corner rivets.
pub(super) fn plate(x: i32, y: i32) -> [u8; 4] {
    let hole = (x == 2 || x == 13) && (y == 2 || y == 13);
    let k = 0.9 + 0.1 * n(59, x / 6, y) + 0.04 * n(60, x, y);
    if hole {
        rgb([58.0, 50.0, 46.0], 1.0)
    } else if x == 0 || y == 0 || x == 15 || y == 15 {
        rgb([138.0, 126.0, 116.0], 0.85)
    } else {
        rgb([168.0, 156.0, 144.0], k)
    }
}

/// Coiled copper wire: bright turns with dark gaps between them.
pub(super) fn wire(x: i32, y: i32) -> [u8; 4] {
    let turn = (y + x / 8).rem_euclid(3);
    let k = 0.9 + 0.12 * n(61, x, y);
    match turn {
        0 => rgb([120.0, 62.0, 34.0], k),
        1 => rgb([230.0, 146.0, 86.0], k),
        _ => rgb([200.0, 112.0, 60.0], k),
    }
}

/// Clean satin-ivory press casing with a subtle cyan upper trim band and dark kick plate (sides) or brushed steel
/// T-slot deck inside an ivory rim (top).
pub(super) fn constructor(x: i32, y: i32, side: bool) -> [u8; 4] {
    let edge = x == 0 || y == 0 || x == 15 || y == 15;
    let k = 0.92 + 0.08 * n(62, x, y);
    if edge {
        rgb([54.0, 64.0, 76.0], k)
    } else if side && y == 2 {
        rgb([68.0, 192.0, 202.0], k)
    } else if side && (12..=14).contains(&y) {
        rgb(if y == 13 && (3..=12).contains(&x) { [38.0, 44.0, 54.0] } else { [66.0, 76.0, 90.0] }, k)
    } else if !side && (3..=12).contains(&x) && (3..=12).contains(&y) {
        rgb(if y % 3 == 1 { [54.0, 62.0, 74.0] } else { [120.0, 130.0, 144.0] }, k)
    } else {
        rgb([198.0, 206.0, 214.0], k)
    }
}

/// Router top (`kind`: 0 splitter, 1 filter, 2 merger): dark steel with an arrow pointing towards row 0 (the router's
/// front, like the belt) and bars to both sides; the filter's front arrow is amber, the merger's teal with arrowheads
/// on its side bars pointing in.
pub(super) fn router_top(x: i32, y: i32, kind: u8) -> [u8; 4] {
    let (fx, fy) = (x as f64 - 7.5, y as f64 - 7.5);
    // Arrowhead: a triangle with its tip at row 0.
    let front = (-7.0..-1.0).contains(&fy) && fx.abs() <= (fy + 7.0) * 0.7;
    let inward = kind == 2 && (2.0..5.0).contains(&fx.abs()) && fy.abs() <= (fx.abs() - 2.0) * 0.8;
    let side = fy.abs() < 1.2 && fx.abs() > 2.0 && fx.abs() < 7.0;
    let stem = fx.abs() < 1.0 && (0.0..6.0).contains(&fy);
    let k = 0.9 + 0.1 * n(64, x, y);
    if x == 0 || y == 0 || x == 15 || y == 15 {
        rgb([34.0, 36.0, 42.0], k)
    } else if front || inward {
        let colour = [[200.0, 204.0, 212.0], [236.0, 170.0, 60.0], [70.0, 200.0, 190.0]][kind as usize];
        rgb(colour, k)
    } else if side || stem {
        rgb([150.0, 156.0, 166.0], k)
    } else {
        rgb([62.0, 66.0, 76.0], k)
    }
}

/// Icon sides of the belts that climb and cross: a steel panel with the belt's path in rubber
/// (`kind`: 0 ramp up, 1 ramp down, 2 lift, 3 underpass entry, 4 underpass exit). An underpass has an
/// amber hood over the end where items go under or come back up.
pub(super) fn belt_side(x: i32, y: i32, kind: u8) -> [u8; 4] {
    let (fx, fy) = (x as f64, 15.0 - y as f64);
    let path = match kind {
        0 => (fy - fx).abs() < 2.5,
        1 => (fy + fx - 15.0).abs() < 2.5,
        2 => (fx - 7.5).abs() < 3.0,
        _ => (1.0..5.0).contains(&fy),
    };
    let stripe = (y as f64 + (fx - 7.5).abs() * 0.8) as i32 % 5 == 0;
    let (hx, hy) = (fx - if kind == 3 { 11.5 } else { 3.5 }, fy - 2.0);
    let hood = kind >= 3 && hy >= 0.0 && (4.5..7.0).contains(&(hx * hx + hy * hy).sqrt());
    let k = 0.9 + 0.1 * n(65, x, y);
    if x == 0 || y == 0 || x == 15 || y == 15 {
        rgb([34.0, 36.0, 42.0], k)
    } else if hood {
        rgb([236.0, 170.0, 60.0], k)
    } else if path && kind == 2 && stripe {
        rgb([176.0, 150.0, 92.0], k)
    } else if path {
        rgb([40.0, 40.0, 46.0], k)
    } else {
        rgb([120.0, 126.0, 134.0], k)
    }
}

/// Generator: dark steel with vents and a hazard stripe on the side; a round fan grille on top.
pub(super) fn generator(x: i32, y: i32, top: bool) -> [u8; 4] {
    let k = 0.9 + 0.1 * n(66, x, y);
    let edge = x == 0 || y == 0 || x == 15 || y == 15;
    if edge {
        return rgb([34.0, 36.0, 42.0], k);
    }
    if top {
        let r = ((x as f64 - 7.5).powi(2) + (y as f64 - 7.5).powi(2)).sqrt();
        return match r {
            r if r < 1.5 => rgb([236.0, 190.0, 64.0], k),
            r if r < 6.0 && (x + y) % 3 == 0 => rgb([40.0, 42.0, 48.0], k),
            r if r < 6.5 => rgb([88.0, 92.0, 100.0], k),
            _ => rgb([70.0, 74.0, 82.0], k),
        };
    }
    if (11..=13).contains(&y) {
        let stripe = (x + y) % 6 < 3;
        rgb(if stripe { [236.0, 190.0, 64.0] } else { [30.0, 30.0, 34.0] }, k)
    } else if (3..=8).contains(&y) && y % 2 == 1 && (2..=13).contains(&x) {
        rgb([40.0, 42.0, 48.0], k)
    } else {
        rgb([88.0, 92.0, 100.0], k)
    }
}

/// Power pole icon: a steel post with a crossarm and copper insulators, on a clear background.
pub(super) fn pole(x: i32, y: i32) -> [u8; 4] {
    let k = 0.9 + 0.1 * n(67, x, y);
    let post = (7..=8).contains(&x) && y >= 2;
    let arm = (3..=4).contains(&y) && (2..=13).contains(&x);
    let insulator = (1..=2).contains(&y) && (x == 3 || x == 12);
    if insulator {
        rgb([206.0, 118.0, 70.0], k)
    } else if post || arm {
        rgb([120.0, 126.0, 134.0], k)
    } else {
        [0, 0, 0, 0]
    }
}

/// Research lab: white panels with a blue band and a window of glowing flasks on the side; a glass
/// dome ring on top.
pub(super) fn lab(x: i32, y: i32, top: bool) -> [u8; 4] {
    let k = 0.9 + 0.1 * n(68, x, y);
    if x == 0 || y == 0 || x == 15 || y == 15 {
        return rgb([60.0, 70.0, 88.0], k);
    }
    if top {
        let r = ((x as f64 - 7.5).powi(2) + (y as f64 - 7.5).powi(2)).sqrt();
        return match r {
            r if r < 4.5 => rgb([120.0, 190.0, 236.0], 0.9 + 0.3 * n(69, x, y)),
            r if r < 5.5 => rgb([60.0, 70.0, 88.0], k),
            _ => rgb([214.0, 220.0, 228.0], k),
        };
    }
    if (4..=9).contains(&y) && (3..=12).contains(&x) {
        let flask = [[220.0, 70.0, 64.0], [80.0, 196.0, 96.0]][((x - 3) / 5) as usize];
        return if y >= 6 && (x - 3) % 5 != 4 { rgb(flask, k) } else { rgb([30.0, 36.0, 48.0], 1.0) };
    }
    if (11..=12).contains(&y) {
        rgb([70.0, 118.0, 200.0], k)
    } else {
        rgb([214.0, 220.0, 228.0], k)
    }
}

/// The product display's plate (`factory/process/display.rs`): a light blue-grey panel in a dark rim, so dark products (a
/// gear, screws) and light ones both stand out; it was soot, and dark items vanished on it.
pub(super) fn sign(x: i32, y: i32) -> [u8; 4] {
    if x == 0 || y == 0 || x == 15 || y == 15 {
        return rgb([44.0, 48.0, 56.0], 1.0);
    }
    rgb([188.0, 198.0, 208.0], 0.96 + 0.05 * n(261, x, y) - 0.004 * y as f64)
}

/// Belt ejector side housing: dark riveted steel with a gold-amber hazard band and throw-direction chevrons.
pub(super) fn ejector_side(x: i32, y: i32) -> [u8; 4] {
    if x == 0 || y == 0 || x == 15 || y == 15 {
        return rgb([44.0, 52.0, 66.0], 0.95);
    }
    if y <= 2 {
        let band = (x + y).rem_euclid(4) < 2;
        return rgb(if band { [224.0, 172.0, 46.0] } else { [26.0, 30.0, 38.0] }, 0.96);
    }
    let dx = (x - 8).abs();
    if (4..=12).contains(&y) && ((y - dx).rem_euclid(5) <= 1) && dx <= 4 {
        return rgb([232.0, 148.0, 48.0], 0.98);
    }
    rgb([74.0, 86.0, 106.0], 0.92 + 0.14 * n(262, x, y))
}

/// Belt ejector deck / muzzle rim: brushed steel with bronze flange bolts and a dark guide seam.
pub(super) fn ejector_top(x: i32, y: i32) -> [u8; 4] {
    if x == 0 || y == 0 || x == 15 || y == 15 {
        return rgb([162.0, 118.0, 52.0], 0.96);
    }
    if (x == 2 || x == 13) && (y == 2 || y == 13) {
        return rgb([216.0, 168.0, 76.0], 1.0);
    }
    rgb([90.0, 104.0, 124.0], 0.92 + 0.12 * n(263, x, y))
}

/// Quarry control/hydraulic unit side: weathered ochre-yellow industrial casing with hazard skirt and gauge console.
pub(super) fn quarry_side(x: i32, y: i32) -> [u8; 4] {
    if x == 0 || y == 0 || x == 15 || y == 15 {
        return rgb([40.0, 46.0, 58.0], 0.95);
    }
    if y >= 13 {
        let stripe = (x + y).rem_euclid(4) < 2;
        return rgb(if stripe { [226.0, 174.0, 42.0] } else { [24.0, 28.0, 36.0] }, 0.96);
    }
    if (3..=7).contains(&x) && (3..=7).contains(&y) {
        return rgb([54.0, 186.0, 162.0], 0.96);
    }
    if (9..=13).contains(&x) && (4..=10).contains(&y) && y % 2 == 0 {
        return rgb([34.0, 40.0, 50.0], 0.92);
    }
    rgb([182.0, 138.0, 48.0], 0.90 + 0.14 * n(264, x, y))
}

/// Quarry service deck: dark steel tread plate with yellow perimeter trim and central cooling vent.
pub(super) fn quarry_top(x: i32, y: i32) -> [u8; 4] {
    if x <= 1 || y <= 1 || x >= 14 || y >= 14 {
        return rgb([206.0, 158.0, 46.0], 0.94);
    }
    if (x - 8).abs() <= 3 && (y - 8).abs() <= 3 {
        let spoke = x == 8 || y == 8;
        return rgb(if spoke { [112.0, 124.0, 140.0] } else { [32.0, 38.0, 48.0] }, 0.94);
    }
    let diamond = (x + y) % 4 == 0;
    rgb(if diamond { [102.0, 114.0, 132.0] } else { [74.0, 84.0, 100.0] }, 0.92 + 0.12 * n(265, x, y))
}

/// Quarry structural gantry truss: riveted dark-steel girder flanges with yellow-trimmed cross bracing (tiling).
pub(super) fn quarry_truss(x: i32, y: i32) -> [u8; 4] {
    if x <= 2 || x >= 13 {
        return rgb([68.0, 78.0, 96.0], 0.92 + 0.12 * n(266, x, y));
    }
    if (x - y).rem_euclid(16) <= 1 || (x + y).rem_euclid(16) <= 1 {
        return rgb([194.0, 148.0, 46.0], 0.95);
    }
    rgb([32.0, 38.0, 48.0], 0.90 + 0.10 * n(267, x, y))
}
