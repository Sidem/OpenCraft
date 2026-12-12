//! The models of the recipe machines and heavy processors as data: each spec's `parts` (`specs.rs`) are boxes
//! with a `Look` (`model.rs`). To give a processor a model: a `*_PARTS` const here.

use crate::block::tex;

use super::instruments::Drive;
use super::model::{leaned, part, round, round_x, tapered, Look, Part};
const BRICK: [u16; 3] = [tex::SMELTER_TOP, tex::SMELTER_SIDE, tex::FRAME];
const IVORY: [u16; 3] = [tex::CONSTRUCTOR_TOP, tex::CONSTRUCTOR_SIDE, tex::FRAME];
const FRAME: Look = Look::Tex([tex::FRAME; 3]);
const SOOT: Look = Look::Tex([tex::SOOT; 3]);

/// The product display of a one-cell machine (`display.rs`): a slot this size, standing on a roof.
pub(super) const SMALL_DISPLAY: [f32; 3] = [0.36, 0.44, 0.36];
/// The product display of a bigger machine.
pub(super) const DISPLAY: [f32; 3] = [0.6, 0.6, 0.6];

/// A reinforced firebrick smelter: cast-iron hearth plinth, refractory brick chamber bound by four forged steel corner
/// buckstays, open front smelting archway with forged grate bars, protruding cast-iron ingot-mold casting bench, sloped
/// ore-charge hopper hood, forced-draft flank blower duct, stepped iron crown mantel, tapered round cast-iron
/// smokestack, 360° status beacon, roof product display, and live smelting/pouring animation (`Look::Smelter`).
pub(super) const SMELTER_PARTS: [Part; 29] = [
    part([0.0, -0.42, 0.0], [0.94, 0.16, 0.94], Look::Band(tex::FRAME)),
    // Main refractory firebrick furnace chamber (x: ±0.39, y: -0.34..+0.24, z: -0.44..+0.24).
    part([0.0, -0.05, -0.10], [0.78, 0.58, 0.68], Look::Tex(BRICK)),
    // Four forged cast-iron corner buckstay piers reinforcing the brickwork.
    part([-0.375, -0.05, -0.425], [0.09, 0.56, 0.09], JOINT),
    part([0.375, -0.05, -0.425], [0.09, 0.56, 0.09], JOINT),
    part([-0.375, -0.05, 0.225], [0.09, 0.56, 0.09], JOINT),
    part([0.375, -0.05, 0.225], [0.09, 0.56, 0.09], JOINT),
    // Open front smelting archway: protruding casting bench, side pilasters, arch lintel, grate bars & ore-charge hood.
    part([0.0, -0.30, 0.355], [0.64, 0.08, 0.23], FRAME),
    part([-0.24, -0.07, 0.30], [0.12, 0.38, 0.12], JOINT),
    part([0.24, -0.07, 0.30], [0.12, 0.38, 0.12], JOINT),
    part([0.0, 0.17, 0.305], [0.62, 0.10, 0.13], JOINT),
    leaned([0.0, 0.20, 0.38], [0.42, 0.14, 0.10], SOOT, 0.0, 0.36),
    part([-0.09, -0.07, 0.34], [0.024, 0.36, 0.024], JOINT),
    part([0.0, -0.07, 0.34], [0.024, 0.36, 0.024], JOINT),
    part([0.09, -0.07, 0.34], [0.024, 0.36, 0.024], JOINT),
    // Rectangular cast-iron ingot casting mold resting on the front casting bench below the tap spout.
    part([-0.13, -0.2375, 0.41], [0.04, 0.045, 0.11], JOINT),
    part([0.13, -0.2375, 0.41], [0.04, 0.045, 0.11], JOINT),
    part([0.0, -0.2375, 0.3675], [0.22, 0.045, 0.025], JOINT),
    part([0.0, -0.2375, 0.4525], [0.22, 0.045, 0.025], JOINT),
    // Right flank forced-draft blower housing (dynamic spinning brass fan sits on its outer face).
    round_x([0.415, -0.06, -0.10], [0.05, 0.22, 0.22], JOINT),
    // Stepped cast-iron crown mantel (y: +0.24..+0.31) and upper refractory deck (y: +0.31..+0.37).
    part([0.0, 0.275, -0.10], [0.86, 0.07, 0.74], FRAME),
    part([0.0, 0.34, -0.12], [0.74, 0.06, 0.60], Look::Tex(BRICK)),
    // Rear-left brick flue collar, tapered round cast-iron smokestack, flared crown ring and smoke vent.
    part([-0.26, 0.42, -0.28], [0.18, 0.10, 0.18], Look::Tex(BRICK)),
    tapered([-0.26, 0.62, -0.28], [0.16, 0.30, 0.16], SOOT, 0.78),
    round([-0.26, 0.795, -0.28], [0.18, 0.05, 0.18], JOINT),
    part([-0.26, 0.84, -0.28], [0.5, 0.0, 0.0], Look::Smoke),
    // 360° raised cylindrical status beacon on the front-right mantel shelf, and roof product display.
    round([0.34, 0.33, 0.225], [0.09, 0.04, 0.09], FRAME),
    tapered([0.34, 0.38, 0.225], [0.08, 0.06, 0.08], Look::Lamp, 0.85),
    part([0.13, 0.59, -0.02], SMALL_DISPLAY, Look::Product),
    // Live hearth flames, spinning air blower, molten pour, cast ingot, sparks and electric coils (`furnace_view.rs`).
    part([0.0, 0.0, 0.0], [0.0; 3], Look::Smelter),
];

/// A clean 2-post open-portal hydraulic stamping press: tier-banded plinth, satin-ivory machine bed with a straight
/// front-to-back dark conveyor track, steel guide rails and flush central steel anvil die, open left/right press
/// columns leaving both ends fully visible, overhead press crown with central cylindrical hydraulic actuator and brass
/// cap, balanced brass accumulator and 360° status beacon, centered roof product display, and smooth pressing animation
/// (`Look::Constructor`).
pub(super) const CONSTRUCTOR_PARTS: [Part; 17] = [
    part([0.0, -0.42, 0.0], [0.94, 0.16, 0.94], Look::Band(tex::FRAME)),
    part([0.0, -0.28, 0.0], [0.84, 0.12, 0.84], Look::Tex(IVORY)),
    // Straight flat through-track: rear feed belt, central machined steel anvil die, front exit belt, and steel rails.
    part([0.0, -0.20, -0.305], [0.38, 0.04, 0.29], Look::Tex([tex::MAT_RUBBER, tex::FRAME, tex::FRAME])),
    part([0.0, -0.20, 0.0], [0.38, 0.04, 0.32], STEEL),
    part([0.0, -0.20, 0.305], [0.38, 0.04, 0.29], Look::Tex([tex::MAT_RUBBER, tex::FRAME, tex::FRAME])),
    part([-0.21, -0.195, 0.0], [0.04, 0.05, 0.88], STEEL),
    part([0.21, -0.195, 0.0], [0.04, 0.05, 0.88], STEEL),
    // Open 2-post portal gantry: sleek left & right columns with wide-open front/back sightlines and overhead crown.
    part([-0.335, 0.02, 0.0], [0.15, 0.48, 0.28], Look::Tex(IVORY)),
    part([0.335, 0.02, 0.0], [0.15, 0.48, 0.28], Look::Tex(IVORY)),
    part([0.0, 0.31, 0.0], [0.86, 0.10, 0.34], Look::Tex(IVORY)),
    // Central cylindrical hydraulic actuator + brass pressure cap, left brass accumulator, and right 360° status lamp.
    round([0.0, 0.3925, 0.0], [0.22, 0.065, 0.22], JOINT),
    round([0.0, 0.44, 0.0], [0.16, 0.03, 0.16], Look::Tex([tex::MAT_BRASS; 3])),
    round([-0.34, 0.385, 0.0], [0.10, 0.05, 0.10], Look::Tex([tex::MAT_BRASS; 3])),
    round([0.34, 0.38, 0.0], [0.10, 0.04, 0.10], FRAME),
    tapered([0.34, 0.43, 0.0], [0.08, 0.06, 0.08], Look::Lamp, 0.85),
    part([0.0, 0.675, 0.0], SMALL_DISPLAY, Look::Product),
    part([0.0, 0.0, 0.0], [0.0; 3], Look::Constructor),
];

const TEAL: [u16; 3] = [tex::ASSEMBLER_TOP, tex::ASSEMBLER_SIDE, tex::FRAME];
const CABINET: Look = Look::Tex([tex::FRAME, tex::ASSEMBLER_SIDE, tex::FRAME]);
const STEEL: Look = Look::Tex([tex::STEEL; 3]);
const JOINT: Look = Look::Tex([tex::MAT_GUNMETAL; 3]);

/// A robot cell: a cabinet bed on a banded plinth (the port hatches on it come from the footprint) under a work table
/// with a conveyor from the back inlet to the front outlet and a fixture at its middle. The two orange arms that carry
/// each batch's inputs to the fixture, and the hammer that hangs from the gantry, move (`Look::Work`); a guarded frame
/// carries the gantry, whose carriage holds the product display at the top centre; a drive cabinet at the back and a
/// stack light on a roof corner.
pub(super) const ASSEMBLER_PARTS: [Part; 24] = [
    part([0.0, -0.9, 0.0], [1.96, 0.2, 1.96], Look::Band(tex::FRAME)),
    part([0.0, -0.47, 0.0], [1.8, 0.66, 1.8], CABINET),
    part([0.0, -0.1, 0.0], [1.88, 0.08, 1.88], Look::Tex([tex::ASSEMBLER_TOP, tex::FRAME, tex::FRAME])),
    part([0.0, -0.03, 0.0], [0.42, 0.06, 1.92], Look::Tex([tex::MAT_RUBBER, tex::FRAME, tex::FRAME])),
    part([0.0, 0.04, 0.0], [0.3, 0.08, 0.3], STEEL),
    // The frame: corner posts, a roof ring, a guard rail round the back and sides (the front stays open).
    part([-0.86, 0.43, -0.86], [0.1, 0.98, 0.1], FRAME),
    part([0.86, 0.43, -0.86], [0.1, 0.98, 0.1], FRAME),
    part([-0.86, 0.43, 0.86], [0.1, 0.98, 0.1], FRAME),
    part([0.86, 0.43, 0.86], [0.1, 0.98, 0.1], FRAME),
    part([0.0, 0.96, -0.86], [1.82, 0.08, 0.1], FRAME),
    part([0.0, 0.96, 0.86], [1.82, 0.08, 0.1], FRAME),
    part([-0.86, 0.96, 0.0], [0.1, 0.08, 1.62], FRAME),
    part([0.86, 0.96, 0.0], [0.1, 0.08, 1.62], FRAME),
    part([0.0, 0.5, -0.86], [1.62, 0.05, 0.04], Look::Tex([tex::MAT_AETHER; 3])),
    part([-0.86, 0.5, 0.0], [0.04, 0.05, 1.62], Look::Tex([tex::MAT_AETHER; 3])),
    part([0.86, 0.5, 0.0], [0.04, 0.05, 1.62], Look::Tex([tex::MAT_AETHER; 3])),
    part([0.0, 0.885, 0.86], [1.32, 0.052, 0.065], Look::Tex([tex::MAT_EMBER; 3])),
    part([-0.58, 0.18, -0.70], [0.38, 0.36, 0.16], Look::Tex([tex::FRAME, tex::LAB_SIDE, tex::FRAME])),
    // The arms, the inputs they carry, the work cloud, the gantry's hammer and the product (`assembly_view.rs`).
    part([0.0, 0.08, 0.0], [0.0; 3], Look::Work),
    // The overhead gantry: its beam and the carriage.
    part([0.0, 0.96, 0.0], [1.62, 0.1, 0.16], STEEL),
    part([0.0, 0.97, 0.0], [0.42, 0.22, 0.36], Look::Tex(TEAL)),
    part([0.6, 0.2, -0.66], [0.3, 0.52, 0.24], Look::Tex(TEAL)),
    part([0.86, 1.06, 0.86], [0.12, 0.12, 0.12], Look::Lamp),
    part([0.0, 1.38, 0.0], DISPLAY, Look::Product),
];

const FIREBRICK: [u16; 3] = [tex::BLAST_TOP, tex::BLAST_SIDE, tex::FRAME];

/// A blast furnace: on a cast-house floor over a banded plinth, a round hearth girt by the bustle main, tuyere stocks
/// dropping from it, a tapering stack up to a deck with the charging bell (the product display on it, at the top
/// centre) and two uptakes whose bleeders smoke while it works. A skip bridge climbs to the deck from the front, a
/// hot-blast stove with a dome stands at the back, the tap hole and its runner glow while it works, a status lamp.
pub(super) const BLAST_PARTS: [Part; 22] = [
    part([0.0, -1.4, 0.0], [1.96, 0.2, 1.96], Look::Band(tex::FRAME)),
    part([0.0, -1.05, 0.0], [1.8, 0.5, 1.8], Look::Tex([tex::SOOT, tex::BLAST_SIDE, tex::FRAME])),
    round([0.0, -0.55, 0.0], [1.5, 0.5, 1.5], Look::Tex(FIREBRICK)),
    round([0.0, -0.22, 0.0], [1.64, 0.16, 1.64], JOINT),
    part([-0.55, -0.43, -0.55], [0.07, 0.3, 0.07], STEEL),
    part([0.55, -0.43, -0.55], [0.07, 0.3, 0.07], STEEL),
    part([-0.55, -0.43, 0.55], [0.07, 0.3, 0.07], STEEL),
    part([0.55, -0.43, 0.55], [0.07, 0.3, 0.07], STEEL),
    tapered([0.0, 0.43, 0.0], [1.46, 1.14, 1.46], Look::Tex(FIREBRICK), 0.62),
    part([0.0, 1.05, 0.0], [1.24, 0.1, 1.24], FRAME),
    round([0.0, 1.21, 0.0], [0.46, 0.22, 0.46], Look::Tex([tex::SOOT, tex::STEEL, tex::FRAME])),
    round([-0.42, 1.3, -0.42], [0.14, 0.4, 0.14], STEEL),
    round([0.42, 1.3, -0.42], [0.14, 0.4, 0.14], STEEL),
    part([-0.42, 1.53, -0.42], [0.2, 0.06, 0.2], SOOT),
    part([0.42, 1.53, -0.42], [0.2, 0.06, 0.2], SOOT),
    part([0.42, 1.6, -0.42], [0.5, 0.0, 0.0], Look::Smoke),
    leaned([-0.55, 0.15, 0.565], [0.22, 2.0, 0.08], FRAME, 0.0, -0.32),
    part([0.0, 0.0, 0.0], [0.0; 3], Look::BlastFurnace),
    round([-0.75, 0.005, -0.75], [0.4, 1.59, 0.4], Look::Tex(FIREBRICK)),
    tapered([-0.75, 0.94, -0.75], [0.4, 0.28, 0.4], JOINT, 0.3),
    part([0.84, -0.74, 0.84], [0.14, 0.12, 0.14], Look::Lamp),
    part([0.0, 1.62, 0.0], DISPLAY, Look::Product),
];

const BLUE_TANK: [u16; 3] = [tex::BOILER_TOP, tex::BOILER_SIDE, tex::FRAME];

/// A banded plinth, a low brick firebox whose door glows while it burns, the riveted drum lying on it (two crossed
/// parts; the water gauge on its front and the pipe fittings are `steam_view.rs`'s), a steam dome, a smoking stack
/// and a status lamp.
pub(super) const BOILER_PARTS: [Part; 8] = [
    part([0.0, -0.9, 0.0], [1.96, 0.2, 1.96], Look::Band(tex::FRAME)),
    part([0.0, -0.45, 0.0], [1.8, 0.7, 1.8], Look::Tex(FIREBRICK)),
    part([0.0, -0.45, 0.91], [0.8, 0.4, 0.06], Look::Fire(tex::SOOT)),
    round_x([0.0, 0.35, -0.1], [1.7, 1.3, 1.3], Look::Tex(BLUE_TANK)),
    part([0.3, 1.05, 0.0], [0.4, 0.2, 0.4], STEEL),
    part([-0.55, 1.25, -0.2], [0.26, 0.6, 0.26], SOOT),
    part([-0.55, 1.58, -0.2], [0.8, 0.0, 0.0], Look::Smoke),
    part([0.85, -0.72, 0.92], [0.14, 0.1, 0.14], Look::Lamp),
];

const CASING: [u16; 3] = [tex::TURBINE_TOP, tex::TURBINE_SIDE, tex::FRAME];

/// A multistage 3×2×2 steam turbine-generator set: banded bedplate with cast-iron bearing pedestals, right-end HP
/// steam admission chest with twin governor throttle valves and crossover pipe, stepped cylindrical HP and LP turbine
/// casings with an overhead exhaust steam hood (`Look::Smoke`), left-end cylindrical electrical alternator with top
/// switchgear terminal box and ceramic insulators, and a status lamp; `steam_view::draw_turbine_dynamic` adds the
/// exposed spinning rotor shaft, bladed coupling flywheel, and load-scaled alternator excitation glow.
pub(super) const TURBINE_PARTS: [Part; 15] = [
    part([0.0, -0.90, 0.0], [2.96, 0.20, 1.96], Look::Band(tex::FRAME)),
    part([1.12, -0.45, 0.0], [0.46, 0.70, 1.44], Look::Tex([tex::STEEL, tex::FRAME, tex::FRAME])),
    part([0.28, -0.58, 0.0], [1.10, 0.44, 1.32], Look::Tex([tex::STEEL, tex::FRAME, tex::FRAME])),
    part([-0.98, -0.56, 0.0], [0.90, 0.48, 1.36], Look::Tex([tex::STEEL, tex::FRAME, tex::FRAME])),
    round([1.14, 0.14, -0.34], [0.34, 0.56, 0.34], Look::Tex([tex::MAT_BRASS, tex::PIPE_STEAM, tex::STEEL])),
    round([1.14, 0.14, 0.34], [0.34, 0.56, 0.34], Look::Tex([tex::MAT_BRASS, tex::PIPE_STEAM, tex::STEEL])),
    round_x([0.92, 0.50, 0.0], [0.46, 0.22, 0.22], Look::Tex([tex::STEEL, tex::PIPE_STEAM, tex::STEEL])),
    round_x([0.62, 0.06, 0.0], [0.52, 0.92, 0.92], Look::Tex(CASING)),
    round_x([0.02, 0.10, 0.0], [0.64, 1.28, 1.28], Look::Tex(CASING)),
    part([0.02, 0.80, 0.0], [0.48, 0.24, 0.74], Look::Tex([tex::SOOT, tex::STEEL, tex::FRAME])),
    part([0.02, 0.94, 0.0], [0.42, 0.0, 0.0], Look::Smoke),
    round_x(
        [-0.98, 0.06, 0.0],
        [0.84, 1.12, 1.12],
        Look::Tex([tex::TURBINE_TOP, tex::GENERATOR_SIDE, tex::TURBINE_TOP]),
    ),
    part([-0.98, 0.72, 0.0], [0.48, 0.26, 0.56], Look::Tex([tex::FRAME, tex::MOTOR, tex::FRAME])),
    round([-1.08, 0.92, -0.14], [0.12, 0.18, 0.12], Look::Tex([tex::MAT_BRASS, tex::FLASK_GLASS, tex::STEEL])),
    part([1.22, 0.50, 0.66], [0.14, 0.12, 0.14], Look::Lamp),
];

const HAZARD: [u16; 3] = [tex::CRUSHER_TOP, tex::CRUSHER_SIDE, tex::FRAME];

/// A jaw crusher: a hazard-marked frame on a base, a flared hopper over a dark mouth with a fixed jaw and one that
/// pounds while crushing, an eccentric shaft through a bearing housing at the back with a flywheel on each end, a
/// motor at the front foot belted up to one flywheel, a discharge chute, a lamp and the product display on the
/// bearing housing.
pub(super) const CRUSHER_PARTS: [Part; 19] = [
    part([0.0, -0.42, 0.0], [0.94, 0.16, 0.94], Look::Band(tex::FRAME)),
    part([0.0, -0.05, 0.0], [0.56, 0.58, 0.8], Look::Tex(HAZARD)),
    part([0.0, 0.245, 0.16], [0.42, 0.01, 0.3], SOOT),
    leaned([0.0, 0.37, 0.35], [0.5, 0.28, 0.04], STEEL, 0.0, 0.37),
    leaned([0.0, 0.37, -0.01], [0.5, 0.28, 0.04], STEEL, 0.0, -0.2),
    leaned([-0.24, 0.37, 0.16], [0.36, 0.28, 0.04], STEEL, 1.0, 0.227),
    leaned([0.24, 0.37, 0.16], [0.36, 0.28, 0.04], STEEL, 1.0, -0.227),
    part([0.0, 0.33, 0.25], [0.36, 0.16, 0.04], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.0, 0.36, 0.08], [0.36, 0.2, 0.05], Look::Instrument(Drive::Jaw)),
    round_x([0.0, 0.28, -0.16], [0.8, 0.07, 0.07], STEEL),
    round_x([-0.36, 0.28, -0.16], [0.07, 0.54, 0.54], FLYWHEEL),
    round_x([0.36, 0.28, -0.16], [0.07, 0.54, 0.54], FLYWHEEL),
    part([0.0, 0.28, -0.16], [0.3, 0.24, 0.26], Look::Tex(HAZARD)),
    part([0.37, -0.22, 0.27], [0.2, 0.2, 0.24], Look::Tex([tex::FRAME, tex::MOTOR, tex::FRAME])),
    leaned([0.43, 0.03, 0.06], [0.03, 0.7, 0.06], Look::Tex([tex::MAT_RUBBER; 3]), 0.0, -0.721),
    part([0.0, -0.26, 0.45], [0.32, 0.08, 0.1], STEEL),
    part([0.0, -0.15, 0.404], [0.34, 0.14, 0.018], SOOT),
    part([-0.17, 0.0, 0.415], [0.1, 0.08, 0.03], Look::Lamp),
    part([0.0, 0.62, -0.26], SMALL_DISPLAY, Look::Product),
];

/// A flywheel's faces show its spokes; its rim is dark steel.
const FLYWHEEL: Look = Look::Tex([tex::WHEEL, tex::MAT_GUNMETAL, tex::WHEEL]);

const COOLED: [u16; 3] = [tex::ARC_TOP, tex::ARC_SIDE, tex::FRAME];
const ROOF: [u16; 3] = [tex::ARC_TOP; 3];

/// An electric arc furnace: a round water-cooled vessel on a tilting platform over a banded plinth, a rim and a domed
/// roof, a rear electrode mast, `Look::ArcFurnace` (three independently regulating graphite electrodes on copper bus
/// arms, crackling plasma arcs, sparks, and pulsing molten glow at the slag door and tap spout), a status lamp and the
/// product display on the mast's head.
pub(super) const ARC_PARTS: [Part; 11] = [
    part([0.0, -0.9, 0.0], [1.96, 0.2, 1.96], Look::Band(tex::FRAME)),
    part([0.0, -0.58, 0.0], [1.8, 0.44, 1.8], Look::Tex([tex::FRAME, tex::STEEL, tex::FRAME])),
    round([0.0, -0.08, 0.0], [1.5, 0.56, 1.5], Look::Tex(COOLED)),
    round([0.0, 0.24, 0.0], [1.58, 0.08, 1.58], JOINT),
    tapered([0.0, 0.43, 0.0], [1.5, 0.3, 1.5], Look::Tex(ROOF), 0.55),
    part([0.0, 0.48, -0.82], [0.4, 1.66, 0.2], STEEL),
    part([0.0, 1.35, -0.74], [0.62, 0.08, 0.5], FRAME),
    round([0.0, -0.30, 0.0], [1.56, 0.068, 1.56], Look::Tex([tex::MAT_BRASS; 3])),
    part([0.0, 0.0, 0.0], [0.0; 3], Look::ArcFurnace),
    part([0.84, -0.3, 0.84], [0.14, 0.12, 0.14], Look::Lamp),
    part([0.0, 1.69, -0.7], DISPLAY, Look::Product),
];

const HOOD: Look = Look::Tex([tex::FRAME, tex::CELL_TOP, tex::FRAME]);
const ANODE: Look = Look::Press(0.3, [tex::MAT_METAL; 3]);

/// A reduction pot: a long steel shell on a banded plinth girt by stiffener ribs (between the port hatches), the bath
/// on it glowing at the seams while it works, sloped hood covers along both sides up to a ridge, a copper anode beam
/// on two end posts with six anode rods hanging into the pot (they settle while it works), a status lamp on one post
/// and the product display on the beam at the top centre.
pub(super) const CELL_PARTS: [Part; 20] = [
    part([0.0, -0.9, 0.0], [2.96, 0.2, 1.96], Look::Band(tex::FRAME)),
    part([0.0, -0.43, 0.0], [2.8, 0.74, 1.8], Look::Tex([tex::FRAME, tex::CELL_SIDE, tex::FRAME])),
    part([-0.5, -0.41, 0.0], [0.1, 0.76, 1.92], STEEL),
    part([0.5, -0.41, 0.0], [0.1, 0.76, 1.92], STEEL),
    part([0.0, -0.4, 0.0], [2.92, 0.76, 0.1], STEEL),
    part([0.0, -0.03, 0.0], [2.6, 0.06, 1.6], Look::Fire(tex::SOOT)),
    leaned([0.0, 0.2, 0.575], [2.6, 0.62, 0.05], HOOD, 0.0, -0.848),
    leaned([0.0, 0.2, -0.575], [2.6, 0.62, 0.05], HOOD, 0.0, 0.848),
    part([0.0, 0.42, 0.0], [2.64, 0.06, 0.74], FRAME),
    part([-1.32, 0.47, 0.0], [0.12, 0.94, 0.3], STEEL),
    part([1.32, 0.47, 0.0], [0.12, 0.94, 0.3], STEEL),
    part([0.0, 0.8, 0.0], [2.72, 0.16, 0.36], Look::Tex([tex::COPPER_INGOT; 3])),
    part([-1.0, 0.605, 0.0], [0.08, 0.31, 0.08], ANODE),
    part([-0.6, 0.605, 0.0], [0.08, 0.31, 0.08], ANODE),
    part([-0.2, 0.605, 0.0], [0.08, 0.31, 0.08], ANODE),
    part([0.2, 0.605, 0.0], [0.08, 0.31, 0.08], ANODE),
    part([0.6, 0.605, 0.0], [0.08, 0.31, 0.08], ANODE),
    part([1.0, 0.605, 0.0], [0.08, 0.31, 0.08], ANODE),
    part([1.32, 1.0, 0.0], [0.12, 0.12, 0.12], Look::Lamp),
    part([0.0, 1.18, 0.0], DISPLAY, Look::Product),
];

const CONCRETE_RINGS: [u16; 3] = [tex::SILO_TOP, tex::SILO_SIDE, tex::FRAME];

/// A tall round concrete drum (two crossed parts) on a banded plinth with two steel rings, a low round roof with a
/// hatch, and a status lamp on its front.
pub(super) const SILO_PARTS: [Part; 10] = [
    part([0.0, -1.4, 0.0], [1.96, 0.2, 1.96], Look::Band(tex::FRAME)),
    round([0.0, -0.05, 0.0], [1.8, 2.6, 1.8], Look::Tex(CONCRETE_RINGS)),
    round([0.0, 0.5, 0.0], [1.9, 0.1, 1.9], FRAME),
    round([0.0, -0.6, 0.0], [1.9, 0.1, 1.9], FRAME),
    round([0.0, 1.32, 0.0], [1.3, 0.14, 1.3], Look::Tex([tex::SILO_TOP, tex::FRAME, tex::FRAME])),
    part([0.0, -1.1, 0.92], [0.14, 0.1, 0.06], Look::Lamp),
    tapered([0.0, 1.30, 0.0], [1.81, 0.15, 1.81], STEEL, 0.71),
    round([0.0, 1.43, 0.0], [0.46, 0.08, 0.46], Look::Tex([tex::SILO_TOP, tex::MAT_BRASS, tex::FRAME])),
    part([0.48, 0.0, 0.79], [0.32, 2.52, 0.045], Look::Tex([tex::LADDER; 3])),
    part([0.0, -0.93, 0.874], [0.62, 0.64, 0.09], JOINT),
];
