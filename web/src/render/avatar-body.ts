// Heroic explorer body mesh (`avatars.ts`): continuous sculpted teal Champion-style tunic with flared hem & gold trim,
// linen under-collar, diagonal leather baldric & hip satchel, draped burnt-orange scarf with dynamic flowing tail,
// continuous seamless legs in fitted indigo trousers, cuffed leather adventurer boots, and continuous rolled sleeves.

import {
  addLoft, addRibbon, addTube, BIND, BONE, MAT, PART_BIT,
  type BoneWeight, type LoftRing, type RibbonPoint, type SkinBuilder, type TubeFrame,
} from './avatar-geo.ts';

/** Builds torso, tunic, belt, baldric, scarf, legs, boots, and upper/lower sleeves into `b`. */
export function buildAvatarBody(b: SkinBuilder): void {
  buildTunicAndTorso(b);
  buildBeltAndBaldric(b);
  buildScarf(b);
  for (const side of [-1, 1] as const) {
    buildLegAndBoot(b, side);
    buildSleeveAndForearm(b, side);
  }
}

/**
 * Continuous sculpted explorer tunic from flared lower hem (y = 0.67) up through fitted athletic waist (0.98),
 * sculpted chest & back (1.26), smooth sloping shoulders/trapezius (1.40) and V-cut neckline (1.44).
 */
function buildTunicAndTorso(b: SkinBuilder): void {
  // Subtle front & side tunic hem curve (graceful split drape over thighs, like Link's Champion's Tunic).
  const hemShape = (lift: number) => (a: number): readonly [number, number, number] => {
    const front = Math.max(0, Math.sin(a)); // a = PI/2 is -Z front
    const back = Math.max(0, -Math.sin(a));
    const sideSplit = Math.pow(Math.abs(Math.cos(a)), 3);
    const dy = lift * (0.045 * sideSplit + 0.025 * Math.pow(front, 4) - 0.02 * back);
    return [1 + 0.04 * back, 1 + 0.06 * back, dy];
  };
  // Athletic chest cross-section: gently flattened back with subtle shoulder-blade contour, full chest in front.
  const chestShape = (chestFull: number) => (a: number): readonly [number, number, number] => {
    const s = Math.sin(a);
    const front = s > 0 ? 1 + chestFull * Math.pow(s, 1.5) : 1 - 0.06 * Math.pow(-s, 2);
    return [1, front, 0];
  };
  // Lower tunic hem weights blend pelvis + skirtBack on the back and slight thigh follow on left/right sides.
  const hemWeights = (pelvisW: number, skirtW: number, legW: number) => (a: number): readonly BoneWeight[] => {
    const ca = Math.cos(a), sa = Math.sin(a);
    const back = Math.max(0, -sa);
    const left = Math.max(0, -ca), right = Math.max(0, ca);
    const bw: BoneWeight[] = [[BONE.pelvis, pelvisW]];
    if (back > 0.05) bw.push([BONE.skirtBack, skirtW * back]);
    if (left > 0.15 && legW > 0) bw.push([BONE.thighL, legW * left]);
    if (right > 0.15 && legW > 0) bw.push([BONE.thighR, legW * right]);
    return bw;
  };

  const rings: LoftRing[] = [
    // Flared tunic bottom hem (v = 0.0..0.10 gets subtle gold embroidery trim in shader!)
    { cx: 0, cy: 0.675, cz: 0.014, rx: 0.232, rz: 0.168, v: 0.00, ao: 0.72, bw: [[BONE.pelvis, 1]], bwAt: hemWeights(0.45, 0.45, 0.28), shape: hemShape(1.0) },
    { cx: 0, cy: 0.730, cz: 0.011, rx: 0.218, rz: 0.158, v: 0.09, ao: 0.84, bw: [[BONE.pelvis, 1]], bwAt: hemWeights(0.55, 0.35, 0.22), shape: hemShape(0.6) },
    { cx: 0, cy: 0.815, cz: 0.008, rx: 0.200, rz: 0.144, v: 0.20, ao: 0.90, bw: [[BONE.pelvis, 1]], bwAt: hemWeights(0.75, 0.20, 0.10) },
    { cx: 0, cy: 0.905, cz: 0.004, rx: 0.168, rz: 0.122, v: 0.32, ao: 0.82, bw: [[BONE.pelvis, 0.85], [BONE.spine, 0.15]] },
    // Fitted waist tucked cleanly under the leather belt (AO darkened right at the belt crease!)
    { cx: 0, cy: 0.975, cz: 0.002, rx: 0.144, rz: 0.108, v: 0.41, ao: 0.72, bw: [[BONE.pelvis, 0.45], [BONE.spine, 0.55]] },
    { cx: 0, cy: 1.055, cz: 0.000, rx: 0.152, rz: 0.112, v: 0.51, ao: 0.90, bw: [[BONE.spine, 0.85], [BONE.chest, 0.15]] },
    // Expanding athletic ribcage & V-tapered chest
    { cx: 0, cy: 1.150, cz: -0.004, rx: 0.176, rz: 0.122, v: 0.63, ao: 0.96, bw: [[BONE.spine, 0.35], [BONE.chest, 0.65]], shape: chestShape(0.08) },
    { cx: 0, cy: 1.255, cz: -0.006, rx: 0.202, rz: 0.130, v: 0.76, ao: 1.00, bw: [[BONE.chest, 1]], shape: chestShape(0.11) },
    { cx: 0, cy: 1.345, cz: -0.002, rx: 0.208, rz: 0.122, v: 0.86, ao: 0.98, bw: [[BONE.chest, 0.92], [BONE.neck, 0.08]], shape: chestShape(0.06) },
    // Smooth sloping shoulders & trapezius flowing organically into the neckline (NO square top!)
    { cx: 0, cy: 1.412, cz: 0.004, rx: 0.168, rz: 0.102, v: 0.93, ao: 0.92, bw: [[BONE.chest, 0.72], [BONE.neck, 0.28]] },
    { cx: 0, cy: 1.454, cz: 0.005, rx: 0.088, rz: 0.082, v: 1.00, ao: 0.80, bw: [[BONE.chest, 0.35], [BONE.neck, 0.65]] },
  ];
  addLoft(b, rings, 18, MAT.tunic, PART_BIT.body, false, true);

  // Subtle cream linen undershirt collar peeking above the teal tunic neckline.
  addLoft(b, [
    { cx: 0, cy: 1.434, cz: 0.004, rx: 0.088, rz: 0.084, v: 0.0, ao: 0.82, bw: [[BONE.chest, 0.4], [BONE.neck, 0.6]] },
    { cx: 0, cy: 1.468, cz: 0.003, rx: 0.076, rz: 0.076, v: 0.6, ao: 0.95, bw: [[BONE.chest, 0.2], [BONE.neck, 0.8]] },
    { cx: 0, cy: 1.484, cz: 0.003, rx: 0.066, rz: 0.066, v: 1.0, ao: 0.85, bw: [[BONE.neck, 1]] },
  ], 14, MAT.undershirt, PART_BIT.body, false, false);

  // Inner hip/pelvis trousers core under the flared tunic skirt so looking up from below never sees hollow space.
  addLoft(b, [
    { cx: 0, cy: 0.840, cz: 0.004, rx: 0.156, rz: 0.114, v: 0.0, ao: 0.65, bw: [[BONE.pelvis, 1]] },
    { cx: 0, cy: 0.945, cz: 0.004, rx: 0.148, rz: 0.108, v: 1.0, ao: 0.70, bw: [[BONE.pelvis, 1]] },
  ], 12, MAT.trousers, PART_BIT.body, true, true);
}

/** Contoured leather waist belt, brass buckle, diagonal adventurer baldric cross-strap, and sculpted hip pouch. */
function buildBeltAndBaldric(b: SkinBuilder): void {
  // Fitted waist belt with crisp top & bottom edges hugging the nipped waist.
  addLoft(b, [
    { cx: 0, cy: 0.946, cz: 0.002, rx: 0.154, rz: 0.118, v: 0.0, ao: 0.80, bw: [[BONE.pelvis, 0.55], [BONE.spine, 0.45]] },
    { cx: 0, cy: 0.952, cz: 0.002, rx: 0.160, rz: 0.122, v: 0.2, ao: 0.95, bw: [[BONE.pelvis, 0.50], [BONE.spine, 0.50]] },
    { cx: 0, cy: 0.996, cz: 0.002, rx: 0.158, rz: 0.120, v: 0.8, ao: 0.98, bw: [[BONE.pelvis, 0.45], [BONE.spine, 0.55]] },
    { cx: 0, cy: 1.002, cz: 0.002, rx: 0.150, rz: 0.115, v: 1.0, ao: 0.82, bw: [[BONE.pelvis, 0.45], [BONE.spine, 0.55]] },
  ], 16, MAT.leather, PART_BIT.body, false, false);

  // Sculpted brass belt buckle seated cleanly at center front.
  addLoft(b, [
    { cx: 0, cy: 0.948, cz: -0.124, rx: 0.032, rz: 0.012, v: 0.0, ao: 0.90, bw: [[BONE.pelvis, 0.5], [BONE.spine, 0.5]] },
    { cx: 0, cy: 0.974, cz: -0.127, rx: 0.038, rz: 0.014, v: 0.5, ao: 1.00, bw: [[BONE.pelvis, 0.5], [BONE.spine, 0.5]] },
    { cx: 0, cy: 1.000, cz: -0.124, rx: 0.032, rz: 0.012, v: 1.0, ao: 0.92, bw: [[BONE.pelvis, 0.5], [BONE.spine, 0.5]] },
  ], 10, MAT.brass, PART_BIT.body, true, true);

  // Diagonal leather baldric strap wrapping continuously over the right shoulder, hugging chest & back cleanly.
  const baldric: RibbonPoint[] = [
    { p: [-0.150, 0.975, -0.025], out: [-0.9, 0.0, -0.3], halfW: 0.024, thick: 0.010, v: 0.00, ao: 0.90, bw: [[BONE.pelvis, 0.6], [BONE.spine, 0.4]] },
    { p: [-0.078, 1.065, -0.116], out: [-0.3, 0.0, -0.9], halfW: 0.024, thick: 0.010, v: 0.14, ao: 0.95, bw: [[BONE.spine, 0.8], [BONE.pelvis, 0.2]] },
    { p: [0.010, 1.180, -0.136], out: [0.0, 0.0, -1.0], halfW: 0.025, thick: 0.010, v: 0.28, ao: 1.00, bw: [[BONE.chest, 0.7], [BONE.spine, 0.3]] },
    { p: [0.090, 1.295, -0.136], out: [0.2, 0.1, -1.0], halfW: 0.025, thick: 0.010, v: 0.40, ao: 1.00, bw: [[BONE.chest, 1]] },
    { p: [0.128, 1.385, -0.095], out: [0.2, 0.5, -0.8], halfW: 0.025, thick: 0.010, v: 0.48, ao: 0.98, bw: [[BONE.chest, 1]] },
    { p: [0.132, 1.425,  0.002], out: [0.2, 1.0,  0.0], halfW: 0.025, thick: 0.010, v: 0.54, ao: 0.98, bw: [[BONE.chest, 1]] },
    { p: [0.124, 1.385,  0.092], out: [0.2, 0.5,  0.8], halfW: 0.025, thick: 0.010, v: 0.62, ao: 0.96, bw: [[BONE.chest, 1]] },
    { p: [0.092, 1.295,  0.118], out: [0.2, 0.1,  0.9], halfW: 0.025, thick: 0.010, v: 0.72, ao: 0.96, bw: [[BONE.chest, 1]] },
    { p: [0.014, 1.195,  0.122], out: [0.0, 0.0,  1.0], halfW: 0.025, thick: 0.010, v: 0.84, ao: 0.94, bw: [[BONE.chest, 0.8], [BONE.spine, 0.2]] },
    { p: [-0.078, 1.080, 0.110], out: [-0.3, 0.0, 0.9], halfW: 0.024, thick: 0.010, v: 0.93, ao: 0.92, bw: [[BONE.spine, 0.8], [BONE.chest, 0.2]] },
    { p: [-0.150, 0.975, 0.025], out: [-0.9, 0.0, 0.3], halfW: 0.024, thick: 0.010, v: 1.00, ao: 0.88, bw: [[BONE.pelvis, 0.6], [BONE.spine, 0.4]] },
  ];
  addRibbon(b, baldric, MAT.leather, PART_BIT.body, false, false);

  // Brass chest clasp on the baldric.
  addLoft(b, [
    { cx: 0.072, cy: 1.258, cz: -0.143, rx: 0.022, rz: 0.009, v: 0, ao: 0.95, bw: [[BONE.chest, 1]] },
    { cx: 0.072, cy: 1.280, cz: -0.145, rx: 0.026, rz: 0.011, v: 0.5, ao: 1.0, bw: [[BONE.chest, 1]] },
    { cx: 0.072, cy: 1.302, cz: -0.143, rx: 0.022, rz: 0.009, v: 1, ao: 0.95, bw: [[BONE.chest, 1]] },
  ], 8, MAT.brass, PART_BIT.body, true, true);

  // Sculpted leather explorer's hip satchel on the left hip.
  addLoft(b, [
    { cx: -0.184, cy: 0.840, cz: 0.012, rx: 0.024, rz: 0.052, v: 0.0, ao: 0.76, bw: [[BONE.pelvis, 0.85], [BONE.thighL, 0.15]] },
    { cx: -0.192, cy: 0.885, cz: 0.012, rx: 0.032, rz: 0.064, v: 0.4, ao: 0.94, bw: [[BONE.pelvis, 0.90], [BONE.thighL, 0.10]] },
    { cx: -0.186, cy: 0.945, cz: 0.012, rx: 0.030, rz: 0.062, v: 0.85, ao: 0.98, bw: [[BONE.pelvis, 0.95], [BONE.spine, 0.05]] },
    { cx: -0.176, cy: 0.962, cz: 0.012, rx: 0.020, rz: 0.052, v: 1.0, ao: 0.88, bw: [[BONE.pelvis, 1]] },
  ], 10, MAT.leatherDark, PART_BIT.body, true, true);
}

/** Draped burnt-orange explorer scarf wrapping the collar, plus a flowing ribbon tail driven by `BONE.scarfTail`. */
function buildScarf(b: SkinBuilder): void {
  const scarfShape = (a: number): readonly [number, number, number] => {
    const front = Math.max(0, Math.sin(a));
    // Scarf drapes slightly lower in a soft V over the chest in front.
    return [1 + 0.06 * Math.abs(Math.cos(a)), 1 + 0.14 * front, -0.032 * Math.pow(front, 1.8)];
  };
  addLoft(b, [
    { cx: 0, cy: 1.382, cz: 0.002, rx: 0.132, rz: 0.114, v: 0.0, ao: 0.78, bw: [[BONE.chest, 0.90], [BONE.neck, 0.10]], shape: scarfShape },
    { cx: 0, cy: 1.422, cz: 0.002, rx: 0.135, rz: 0.120, v: 0.45, ao: 1.00, bw: [[BONE.chest, 0.75], [BONE.neck, 0.25]], shape: scarfShape },
    { cx: 0, cy: 1.458, cz: 0.004, rx: 0.110, rz: 0.104, v: 0.85, ao: 0.96, bw: [[BONE.chest, 0.50], [BONE.neck, 0.50]], shape: scarfShape },
    { cx: 0, cy: 1.468, cz: 0.004, rx: 0.086, rz: 0.084, v: 1.0, ao: 0.80, bw: [[BONE.chest, 0.35], [BONE.neck, 0.65]] },
  ], 16, MAT.scarf, PART_BIT.body, false, false);

  // Flowing asymmetric scarf tail draping down the left-back shoulder, weighted smoothly onto `BONE.scarfTail`!
  const tail: RibbonPoint[] = [
    { p: [-0.045, 1.400, 0.105], out: [-0.15, 0.2, 0.95], halfW: 0.046, thick: 0.015, v: 0.00, ao: 0.85, bw: [[BONE.chest, 0.75], [BONE.scarfTail, 0.25]] },
    { p: [-0.062, 1.310, 0.138], out: [-0.18, 0.1, 0.96], halfW: 0.052, thick: 0.013, v: 0.28, ao: 0.96, bw: [[BONE.chest, 0.25], [BONE.scarfTail, 0.75]] },
    { p: [-0.075, 1.195, 0.156], out: [-0.15, 0.0, 0.98], halfW: 0.058, thick: 0.011, v: 0.62, ao: 1.00, bw: [[BONE.scarfTail, 1]] },
    { p: [-0.086, 1.065, 0.168], out: [-0.10, -0.1, 0.98], halfW: 0.048, thick: 0.008, v: 0.88, ao: 0.98, bw: [[BONE.scarfTail, 1]] },
    { p: [-0.092, 0.985, 0.174], out: [-0.08, -0.1, 0.98], halfW: 0.018, thick: 0.005, v: 1.00, ao: 0.94, bw: [[BONE.scarfTail, 1]] },
  ];
  addRibbon(b, tail, MAT.scarf, PART_BIT.body, false, true);
}

/**
 * Continuous sculpted leg (fitted indigo trousers from hip -> muscular thigh -> knee -> calf -> ankle) and
 * Hylian-inspired cuffed leather adventurer boot with sculpted sole, heel, arch and bending toe box.
 */
function buildLegAndBoot(b: SkinBuilder, side: -1 | 1): void {
  const thigh = side < 0 ? BONE.thighL : BONE.thighR;
  const shin = side < 0 ? BONE.shinL : BONE.shinR;
  const foot = side < 0 ? BONE.footL : BONE.footR;
  const toe = side < 0 ? BONE.toeL : BONE.toeR;
  const hx = BIND[thigh]![0], kx = BIND[shin]![0];

  // Continuous fitted trouser leg smoothly weighted across Pelvis -> Thigh -> Shin (zero knee pinching!).
  const legRings: LoftRing[] = [
    { cx: kx, cy: 0.340, cz: 0.004, rx: 0.055, rz: 0.060, v: 0.00, ao: 0.72, bw: [[shin, 1]] },
    { cx: kx, cy: 0.420, cz: 0.006, rx: 0.062, rz: 0.068, v: 0.15, ao: 0.92, bw: [[shin, 0.92], [thigh, 0.08]] },
    { cx: kx, cy: 0.495, cz: -0.006, rx: 0.063, rz: 0.068, v: 0.30, ao: 0.96, bw: [[thigh, 0.50], [shin, 0.50]] },
    { cx: kx, cy: 0.575, cz: -0.004, rx: 0.072, rz: 0.078, v: 0.46, ao: 0.98, bw: [[thigh, 0.90], [shin, 0.10]] },
    { cx: (hx + kx) * 0.5, cy: 0.700, cz: 0.004, rx: 0.076, rz: 0.082, v: 0.68, ao: 0.96, bw: [[thigh, 1]] },
    { cx: hx * 0.94, cy: 0.835, cz: 0.006, rx: 0.078, rz: 0.082, v: 0.86, ao: 0.84, bw: [[thigh, 0.78], [BONE.pelvis, 0.22]] },
    { cx: hx * 0.84, cy: 0.930, cz: 0.006, rx: 0.076, rz: 0.080, v: 1.00, ao: 0.72, bw: [[BONE.pelvis, 0.72], [thigh, 0.28]] },
  ];
  addLoft(b, legRings, 14, MAT.trousers, PART_BIT.body, false, true);

  // Sculpted cuffed leather adventurer boot shaft (mid-calf down to ankle).
  const bootShaft: LoftRing[] = [
    { cx: kx, cy: 0.088, cz: 0.006, rx: 0.050, rz: 0.056, v: 0.00, ao: 0.85, bw: [[foot, 0.75], [shin, 0.25]] },
    { cx: kx, cy: 0.165, cz: 0.008, rx: 0.053, rz: 0.060, v: 0.28, ao: 0.95, bw: [[shin, 0.85], [foot, 0.15]] },
    { cx: kx, cy: 0.265, cz: 0.010, rx: 0.062, rz: 0.068, v: 0.62, ao: 0.98, bw: [[shin, 1]] },
    { cx: kx, cy: 0.345, cz: 0.006, rx: 0.066, rz: 0.072, v: 0.88, ao: 1.00, bw: [[shin, 1]] },
    // Folded-over leather boot cuff lip!
    { cx: kx, cy: 0.362, cz: 0.005, rx: 0.072, rz: 0.077, v: 0.96, ao: 0.96, bw: [[shin, 1]] },
    { cx: kx, cy: 0.348, cz: 0.005, rx: 0.058, rz: 0.064, v: 1.00, ao: 0.75, bw: [[shin, 1]] },
  ];
  addLoft(b, bootShaft, 14, MAT.leather, PART_BIT.body, false, false);

  // Sculpted boot foot (swept horizontally from heel +0.066 to tapered toe -0.192, flat sole at y = 0.000!).
  const footFrames: TubeFrame[] = [
    { p: [kx, 0.058, 0.064], ru: 0.044, rw: 0.040, v: 0.00, ao: 0.82, bw: [[foot, 1]] },
    { p: [kx, 0.062, 0.025], ru: 0.052, rw: 0.050, v: 0.22, ao: 0.95, bw: [[foot, 1]] },
    { p: [kx, 0.056, -0.035], ru: 0.055, rw: 0.046, v: 0.48, ao: 1.00, bw: [[foot, 0.88], [toe, 0.12]] },
    { p: [kx, 0.046, -0.098], ru: 0.057, rw: 0.036, v: 0.72, ao: 0.98, bw: [[foot, 0.42], [toe, 0.58]] },
    { p: [kx, 0.038, -0.155], ru: 0.048, rw: 0.026, v: 0.90, ao: 0.94, bw: [[toe, 1]] },
    { p: [kx, 0.034, -0.188], ru: 0.028, rw: 0.017, v: 1.00, ao: 0.88, bw: [[toe, 1]] },
  ];
  addTube(b, footFrames, 12, [1, 0, 0], MAT.leather, PART_BIT.body, true, true);

  // Grounded dark treaded sole & heel (bottom touches y = 0.000 cleanly!).
  const soleFrames: TubeFrame[] = [
    { p: [kx, 0.016, 0.066], ru: 0.047, rw: 0.016, v: 0.00, ao: 0.74, bw: [[foot, 1]] },
    { p: [kx, 0.016, 0.015], ru: 0.054, rw: 0.016, v: 0.26, ao: 0.78, bw: [[foot, 1]] },
    { p: [kx, 0.018, -0.040], ru: 0.052, rw: 0.014, v: 0.52, ao: 0.76, bw: [[foot, 0.85], [toe, 0.15]] },
    { p: [kx, 0.015, -0.102], ru: 0.059, rw: 0.015, v: 0.76, ao: 0.80, bw: [[foot, 0.35], [toe, 0.65]] },
    { p: [kx, 0.015, -0.162], ru: 0.050, rw: 0.014, v: 0.93, ao: 0.80, bw: [[toe, 1]] },
    { p: [kx, 0.018, -0.194], ru: 0.028, rw: 0.011, v: 1.00, ao: 0.82, bw: [[toe, 1]] },
  ];
  addTube(b, soleFrames, 10, [1, 0, 0], MAT.bootSole, PART_BIT.body, true, true);
}

/**
 * Continuous seamless arm: fitted teal tunic sleeve (shoulder deltoid -> bicep -> rolled forearm cuff with gold edge)
 * flowing into an athletic bare skin forearm and leather wrist bracer! Tagged with `armL` / `armR` so POV uses the same mesh.
 */
function buildSleeveAndForearm(b: SkinBuilder, side: -1 | 1): void {
  const ua = side < 0 ? BONE.upperArmL : BONE.upperArmR;
  const fa = side < 0 ? BONE.forearmL : BONE.forearmR;
  const ha = side < 0 ? BONE.handL : BONE.handR;
  const partBit = side < 0 ? PART_BIT.armL : PART_BIT.armR;
  const [sx, sy, sz] = BIND[ua]!;
  const [ex, ey, ez] = BIND[fa]!;
  const [wx, wy, wz] = BIND[ha]!;

  // Upper tunic sleeve (shoulder deltoid -> elbow): tagged `PART_BIT.body` so 1st-person POV never draws shoulder caps!
  const upperSleeve: TubeFrame[] = [
    { p: [sx - side * 0.016, sy + 0.026, sz], ru: 0.016, rw: 0.020, v: 0.16, ao: 0.92, bw: [[BONE.chest, 0.75], [ua, 0.25]] },
    { p: [sx - side * 0.006, sy + 0.016, sz], ru: 0.044, rw: 0.048, v: 0.22, ao: 0.98, bw: [[BONE.chest, 0.50], [ua, 0.50]] },
    { p: [sx + side * 0.004, sy - 0.006, sz + 0.002], ru: 0.058, rw: 0.062, v: 0.30, ao: 1.00, bw: [[BONE.chest, 0.22], [ua, 0.78]] },
    { p: [sx + side * 0.010, sy - 0.062, sz + 0.004], ru: 0.056, rw: 0.060, v: 0.42, ao: 0.98, bw: [[ua, 1]] },
    { p: [(sx + ex) * 0.5, (sy + ey) * 0.5, (sz + ez) * 0.5], ru: 0.052, rw: 0.055, v: 0.56, ao: 0.96, bw: [[ua, 0.95], [fa, 0.05]] },
    { p: [ex, ey, ez], ru: 0.049, rw: 0.052, v: 0.72, ao: 0.92, bw: [[ua, 0.45], [fa, 0.55]] },
  ];
  addTube(b, upperSleeve, 14, [side, 0, 0], MAT.tunic, PART_BIT.body, true, false);

  // Rolled forearm sleeve cuff (`PART_BIT.armL/armR` so it appears cleanly in both 3rd-person and 1st-person POV!).
  const lowerSleeve: TubeFrame[] = [
    { p: [ex, ey, ez], ru: 0.049, rw: 0.052, v: 0.72, ao: 0.92, bw: [[ua, 0.45], [fa, 0.55]] },
    { p: [ex + (wx - ex) * 0.24, ey + (wy - ey) * 0.24, ez + (wz - ez) * 0.24], ru: 0.051, rw: 0.053, v: 0.80, ao: 0.96, bw: [[fa, 1]] },
    { p: [ex + (wx - ex) * 0.30, ey + (wy - ey) * 0.30, ez + (wz - ez) * 0.30], ru: 0.055, rw: 0.057, v: 0.85, ao: 1.00, bw: [[fa, 1]] },
    { p: [ex + (wx - ex) * 0.31, ey + (wy - ey) * 0.31, ez + (wz - ez) * 0.31], ru: 0.042, rw: 0.044, v: 0.88, ao: 0.70, bw: [[fa, 1]] },
  ];
  addTube(b, lowerSleeve, 14, [side, 0, 0], MAT.tunic, partBit, false, false);

  // Subtle gold/amber trim band right at the rolled cuff edge.
  addTube(b, [
    { p: [ex + (wx - ex) * 0.25, ey + (wy - ey) * 0.25, ez + (wz - ez) * 0.25], ru: 0.058, rw: 0.060, v: 0, ao: 0.95, bw: [[fa, 1]] },
    { p: [ex + (wx - ex) * 0.30, ey + (wy - ey) * 0.30, ez + (wz - ez) * 0.30], ru: 0.059, rw: 0.061, v: 1, ao: 1.00, bw: [[fa, 1]] },
  ], 14, [side, 0, 0], MAT.scarf, partBit, false, false);

  // Sleek anatomical bare forearm emerging from the rolled sleeve down into the wrist & leather bracer!
  const lerp = (t: number): readonly [number, number, number] => [
    ex + (wx - ex) * t, ey + (wy - ey) * t, ez + (wz - ez) * t,
  ];
  const forearmFrames: TubeFrame[] = [
    { p: lerp(0.24), ru: 0.044, rw: 0.046, v: 0.00, ao: 0.70, bw: [[fa, 1]] },
    { p: lerp(0.36), ru: 0.043, rw: 0.045, v: 0.20, ao: 0.96, bw: [[fa, 1]] },
    { p: lerp(0.56), ru: 0.038, rw: 0.041, v: 0.50, ao: 1.00, bw: [[fa, 1]] },
    { p: lerp(0.76), ru: 0.033, rw: 0.037, v: 0.76, ao: 0.94, bw: [[fa, 0.88], [ha, 0.12]] },
    { p: lerp(0.94), ru: 0.029, rw: 0.035, v: 0.94, ao: 0.88, bw: [[fa, 0.40], [ha, 0.60]] },
    { p: lerp(1.00), ru: 0.027, rw: 0.035, v: 1.00, ao: 0.90, bw: [[ha, 1]] },
  ];
  addTube(b, forearmFrames, 14, [side, 0, 0], MAT.skin, partBit, false, false);

  // Fitted Hylian-style leather wrist bracer / gauntlet hugging the lower forearm cleanly (NOT a bulky sphere!).
  const bracerFrames: TubeFrame[] = [
    { p: lerp(0.68), ru: 0.037, rw: 0.041, v: 0.00, ao: 0.85, bw: [[fa, 0.95], [ha, 0.05]] },
    { p: lerp(0.73), ru: 0.039, rw: 0.043, v: 0.18, ao: 0.98, bw: [[fa, 0.90], [ha, 0.10]] },
    { p: lerp(0.86), ru: 0.035, rw: 0.040, v: 0.65, ao: 1.00, bw: [[fa, 0.65], [ha, 0.35]] },
    { p: lerp(0.96), ru: 0.033, rw: 0.039, v: 0.95, ao: 0.94, bw: [[fa, 0.30], [ha, 0.70]] },
    { p: lerp(0.98), ru: 0.029, rw: 0.035, v: 1.00, ao: 0.82, bw: [[fa, 0.20], [ha, 0.80]] },
  ];
  addTube(b, bracerFrames, 14, [side, 0, 0], MAT.leather, partBit, false, false);

  // Subtle brass clasp stud on the outer side of the wrist bracer.
  const bPos = lerp(0.82);
  addTube(b, [
    { p: [bPos[0] + side * 0.036, bPos[1] + 0.012, bPos[2]], ru: 0.006, rw: 0.011, v: 0, ao: 0.95, bw: [[fa, 0.7], [ha, 0.3]] },
    { p: [bPos[0] + side * 0.037, bPos[1] - 0.012, bPos[2]], ru: 0.006, rw: 0.011, v: 1, ao: 1.00, bw: [[fa, 0.7], [ha, 0.3]] },
  ], 8, [side, 0, 0], MAT.brass, partBit, true, true);
}
