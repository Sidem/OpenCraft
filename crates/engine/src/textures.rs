//! Procedural block and item textures, generated at startup so the game ships with zero art assets: painted 16×16 and
//! repeated to `TEX_SIZE`, except the plants, which `hires.rs` paints at the full size with the `brush.rs` shapes.
//! Every pattern tiles seamlessly (noise lattices wrap at the texture edge). `generate` writes one
//! RGBA layer per `block::tex` constant; to add a texture, add the constant there and its pattern
//! arm in `pixel`. An alternate layer draws its base's pattern with another `alt` (`tex::look`).
//! Terrain lives in `nature.rs` (with the surface hints) and `ores.rs`, province rocks in
//! `geology.rs`, shared painting helpers in `paint.rs`, machines in `machines.rs`, items in `items.rs`,
//! planks, ladders and sticks in `wood.rs`, tier stripes in `stripes.rs`, bricks and quicklime in
//! `masonry.rs`, the assembler, ports, concrete and the motor in `assembly.rs`, steelmaking in `steel.rs`, steam, crushing and silos in `heavy.rs`,
//! the arc furnace, silicon, circuits and the violet pack in `electronics.rs`, solar panels and accumulators in `solar.rs`, the drone chain's parts in `robotics.rs`, water and steam pipes in `piping.rs`, worn gear in `gear.rs`, aluminium in `aluminium.rs`, trains in `transport.rs`, barrels and the pumpjack in `chemistry.rs`, washed ore, tailings and the washer in `washing.rs`, the hoist shaft and winch in `hoist.rs`, the fuel cell, centrifuge and reactor in `nuclear.rs`, the coin and the recycler in `recycling.rs`, compute's parts and the chip fab in `compute.rs`, smoke puffs in `smoke.rs`, the plants (ground cover, indicators, saplings) in `hires.rs`, the other trees in `forest.rs`, the ruins in `ruins.rs`, the decor set in `decor.rs`, clay and ceramics in `clay.rs`, the LED lamp in `led.rs`, the item models' plain materials in `materials.rs`, the rocket's and drop pod's hulls and their exhaust in `flight.rs`.

use crate::block::tex;
use crate::math::{hash3, unit};

mod aluminium;
mod assembly;
mod avatar;
mod brush;
mod chemistry;
mod clay;
mod compute;
mod decor;
mod electronics;
mod farm;
mod fire;
mod flight;
mod forest;
mod gas;
mod gear;
mod geology;
mod grader;
mod grid;
mod heavy;
mod hires;
mod hoist;
mod house;
mod hub;
mod items;
mod kiln;
mod laser;
mod led;
mod logic;
mod machines;
mod masonry;
mod materials;
mod nature;
mod nuclear;
mod orbit;
mod ores;
mod paint;
mod piping;
mod plants;
mod recycling;
mod robotics;
mod ruins;
mod smoke;
mod solar;
mod steel;
mod stripes;
mod thumper;
mod tools;
mod transport;
mod trees;
mod washing;
mod wood;
mod woods;

use machines::{
    belt_side, belt_top, constructor, crate_wood, drill, generator, ingot, lab, lamp, miner_side, miner_top, plate,
    pole, router_top, smelter, wire,
};

/// Texels along a layer's side. All art is painted on a `BASE` grid and repeated `TEX_SIZE / BASE` times along each side
/// (so blocks keep their pixel look), except the layers `hires::covers` says are painted at the full size.
pub const TEX_SIZE: usize = 64;
const BASE: usize = 16;

/// The atlas a new `Game` holds: `generate()`, made once per process in tests, which build thousands of games.
#[cfg(not(test))]
pub fn atlas() -> Vec<u8> {
    generate()
}

#[cfg(test)]
pub fn atlas() -> Vec<u8> {
    static ATLAS: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    ATLAS.get_or_init(generate).clone()
}

pub fn generate() -> Vec<u8> {
    let mut out = vec![0u8; tex::COUNT * TEX_SIZE * TEX_SIZE * 4];
    let scale = TEX_SIZE / BASE;
    for layer in 0..tex::COUNT {
        let at = |x: usize, y: usize| ((layer * TEX_SIZE + y) * TEX_SIZE + x) * 4;
        if hires::covers(layer as u16) {
            for y in 0..TEX_SIZE {
                for x in 0..TEX_SIZE {
                    out[at(x, y)..at(x, y) + 4].copy_from_slice(&hires::pixel(layer as u16, x as i32, y as i32));
                }
            }
            continue;
        }
        for y in 0..BASE {
            for x in 0..BASE {
                let px = pixel(layer as u16, x as i32, y as i32);
                for (dy, dx) in (0..scale).flat_map(|dy| (0..scale).map(move |dx| (dy, dx))) {
                    let i = at(x * scale + dx, y * scale + dy);
                    out[i..i + 4].copy_from_slice(&px);
                }
            }
        }
    }
    out
}

/// Per-pixel white noise in [0, 1).
fn n(seed: u32, x: i32, y: i32) -> f64 {
    unit(hash3(seed, x.rem_euclid(16), y.rem_euclid(16), 0))
}

/// Tileable value noise on a `cells`×`cells` lattice.
fn smooth(seed: u32, x: i32, y: i32, cells: i32) -> f64 {
    let s = 16.0 / cells as f64;
    let (fx, fy) = (x as f64 / s, y as f64 / s);
    let (x0, y0) = (fx.floor() as i32, fy.floor() as i32);
    let (tx, ty) = (fx - x0 as f64, fy - y0 as f64);
    let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let v = |ix: i32, iy: i32| unit(hash3(seed, ix.rem_euclid(cells), iy.rem_euclid(cells), 1));
    let a = v(x0, y0) + (v(x0 + 1, y0) - v(x0, y0)) * tx;
    let b = v(x0, y0 + 1) + (v(x0 + 1, y0 + 1) - v(x0, y0 + 1)) * tx;
    a + (b - a) * ty
}

fn rgb(c: [f64; 3], k: f64) -> [u8; 4] {
    let ch = |v: f64| (v * k).round().clamp(0.0, 255.0) as u8;
    [ch(c[0]), ch(c[1]), ch(c[2]), 255]
}

/// Brushed steel with a dark rim and corner rivets.
fn frame(x: i32, y: i32) -> [u8; 4] {
    let edge = x == 0 || y == 0 || x == 15 || y == 15;
    let rivet = (x == 2 || x == 13) && (y == 2 || y == 13);
    let k = 0.9 + 0.1 * n(45, x, y / 4);
    if rivet {
        rgb([182.0, 188.0, 196.0], 1.0)
    } else if edge {
        rgb([78.0, 82.0, 90.0], k)
    } else {
        rgb([120.0, 126.0, 134.0], k)
    }
}

fn pixel(layer: u16, x: i32, y: i32) -> [u8; 4] {
    let (layer, alt) = tex::look(layer);
    let alt = u32::from(alt);
    match layer {
        tex::STONE..=tex::LEAVES
        | tex::BEDROCK
        | tex::SPENT_ROCK
        | tex::RUSTY_SOIL..=tex::PALE_SOIL
        | tex::RUSTY_GRASS_TOP..=tex::PALE_SAND => nature::pixel(layer, alt, x, y),
        tex::COAL_ORE => ores::coal(x, y, alt),
        tex::IRON_ORE => ores::iron(x, y, alt),
        tex::COPPER_ORE => ores::copper(x, y, alt),
        tex::LIMESTONE => ores::limestone(x, y, alt),
        tex::QUARTZ_ORE => ores::quartz(x, y, alt),
        tex::BAUXITE_ORE => ores::bauxite(x, y, alt),
        tex::OIL_SAND => ores::oil_sand(x, y, alt),
        tex::URANIUM_ORE => ores::uranium(x, y, alt),
        tex::BELT_TOP => {
            let c = stripes::MK1_BELT;
            belt_top(x, y, [(c >> 16) as f64, (c >> 8 & 0xff) as f64, (c & 0xff) as f64])
        }
        tex::BELT_RAIL_1 => stripes::belt_rail(x, y),
        tex::FAST_BELT_TOP => belt_top(x, y, [76.0, 175.0, 80.0]),
        tex::FRAME => frame(x, y),
        tex::MINER_SIDE => miner_side(x, y, [196.0, 117.0, 69.0]),
        tex::MINER_MK2_SIDE => miner_side(x, y, [76.0, 175.0, 80.0]),
        tex::BELT_MK3_TOP => belt_top(x, y, [86.0, 140.0, 222.0]),
        tex::MINER_MK3_SIDE => miner_side(x, y, [86.0, 140.0, 222.0]),
        tex::BELT_MK4_TOP => belt_top(x, y, [154.0, 91.0, 214.0]),
        tex::MINER_MK4_SIDE => miner_side(x, y, [154.0, 91.0, 214.0]),
        tex::MINER_MK5_SIDE => miner_side(x, y, [224.0, 176.0, 47.0]),
        tex::GOLD_PACK => electronics::gold_pack(x, y),
        tex::MINER_TOP => miner_top(x, y),
        tex::DRILL => drill(x, y),
        tex::BOX_SIDE => crate_wood(x, y, false),
        tex::BOX_TOP => crate_wood(x, y, true),
        tex::LAMP_GREEN => lamp(x, y, [96.0, 214.0, 112.0]),
        tex::LAMP_YELLOW => lamp(x, y, [236.0, 190.0, 64.0]),
        tex::LAMP_RED => lamp(x, y, [226.0, 72.0, 60.0]),
        tex::LAMP_BLUE => lamp(x, y, [74.0, 150.0, 236.0]),
        tex::IRON_INGOT => ingot(x, y, [162.0, 150.0, 138.0]),
        tex::COPPER_INGOT => ingot(x, y, [206.0, 118.0, 70.0]),
        tex::SMELTER_SIDE => smelter(x, y, true),
        tex::SMELTER_TOP => smelter(x, y, false),
        tex::IRON_PLATE => plate(x, y),
        tex::COPPER_WIRE | tex::COIL => wire(x, y),
        tex::CONSTRUCTOR_SIDE => constructor(x, y, true),
        tex::CONSTRUCTOR_TOP => constructor(x, y, false),
        tex::SPLITTER_TOP => router_top(x, y, 0),
        tex::FILTER_TOP => router_top(x, y, 1),
        tex::MERGER_TOP => router_top(x, y, 2),
        tex::RAMP_UP_SIDE..=tex::UNDERPASS_OUT_SIDE => belt_side(x, y, (layer - tex::RAMP_UP_SIDE) as u8),
        tex::GENERATOR_SIDE => generator(x, y, false),
        tex::GENERATOR_TOP => generator(x, y, true),
        tex::POLE_SIDE => pole(x, y),
        tex::LAB_SIDE => lab(x, y, false),
        tex::LAB_TOP => lab(x, y, true),
        tex::RED_PACK | tex::GREEN_PACK | tex::IRON_ROD..=tex::FLASK_GLASS | tex::HANDLE | tex::STEEL | tex::GEAR => {
            items::pixel(layer, x, y)
        }
        tex::AVATAR_SUIT..=tex::AVATAR_IRIS | tex::AVATAR_JOINT..=tex::AVATAR_PACK | tex::HAIR..=tex::DENIM => {
            avatar::pixel(layer, x, y)
        }
        tex::STRATEGY_FOG => [56, 68, 79, 255],
        tex::STONE_PICKAXE..=tex::IRON_SHOVEL => {
            let i = layer - tex::STONE_PICKAXE;
            tools::tool(x, y, i % 3, if i >= 3 { tools::IRON_HEAD } else { tools::STONE_HEAD })
        }
        tex::TORCH => plants::torch(x, y),
        tex::ROPE => plants::rope(x, y),
        tex::GRANITE => geology::granite(x, y),
        tex::SANDSTONE => geology::sandstone(x, y),
        tex::BASALT => geology::basalt(x, y),
        tex::GLASS => geology::glass(x, y),
        tex::LAMP => geology::lamp(x, y),
        tex::WATER => geology::water(x, y),
        tex::ICE => geology::ice(x, y),
        tex::SPRING => geology::spring(x, y),
        tex::SCANNER => tools::scanner(x, y),
        tex::SCANNER_MK2 => tools::scanner_mk2(x, y),
        tex::CORE_DRILL => tools::core_drill(x, y),
        tex::PLANKS => wood::planks(x, y),
        tex::LADDER => wood::ladder(x, y),
        tex::LADDER_TOP => wood::ladder_top(x, y),
        tex::STICK => wood::stick(x, y),
        tex::STRIPE_1..=tex::STRIPE_5 => stripes::stripe(x, y, (layer - tex::STRIPE_1) as u8),
        tex::TIER_PAINT_1..=tex::TIER_PAINT_5 => stripes::paint(x, y, (layer - tex::TIER_PAINT_1) as u8),
        tex::SIGN => machines::sign(x, y),
        tex::EJECTOR_SIDE => machines::ejector_side(x, y),
        tex::EJECTOR_TOP => machines::ejector_top(x, y),
        tex::QUARRY_SIDE => machines::quarry_side(x, y),
        tex::QUARRY_TOP => machines::quarry_top(x, y),
        tex::QUARRY_TRUSS => machines::quarry_truss(x, y),
        tex::SIGN_FACE..=tex::SIGN_FACE_LAST => [230, 211, 163, 255],
        tex::ROCKET_STEEL..=tex::PLUME_DIAMOND => flight::pixel(layer, x, y),
        tex::STONE_BRICKS => masonry::stone_bricks(x, y),
        tex::QUICKLIME => masonry::quicklime(x, y),
        tex::ASSEMBLER_SIDE..=tex::MOTOR => assembly::pixel(layer, x, y),
        tex::BLAST_SIDE..=tex::SLAG | tex::STEEL_INGOT..=tex::STEEL_BEAM | tex::STEEL_HEAD | tex::BLUE_PACK => {
            steel::pixel(layer, x, y)
        }
        tex::BOILER_SIDE..=tex::CRUSHED_COPPER => heavy::pixel(layer, x, y),
        tex::ARC_SIDE..=tex::VIOLET_PACK => electronics::pixel(layer, x, y),
        tex::SOLAR_TOP..=tex::ACCUMULATOR_SIDE => solar::pixel(layer, x, y),
        tex::PROCESSOR..=tex::PLANNER | tex::DRONE_SHELL | tex::DRONE_CARBON => robotics::pixel(layer, x, y),
        tex::PIPE_WATER..=tex::PIPE_STEAM | tex::PUMP_SIDE..=tex::OUTLET_SIDE => piping::pixel(layer, x, y),
        tex::HAULER_PACK..=tex::MINING_RIG
        | tex::HAULER_PACK_MK3..=tex::HAULER_PACK_MK5
        | tex::CRAFT_GLOVES
        | tex::XRAY_GOGGLES
        | tex::WORK_GLOVES..=tex::WORK_GLOVES_MK4
        | tex::TOOL_BELT..=tex::TOOL_BELT_MK5 => gear::pixel(layer, x, y),
        tex::CRUSHED_BAUXITE..=tex::CELL_TOP | tex::HOVER_PACK | tex::CARGO_DRONE => aluminium::pixel(layer, x, y),
        tex::RAIL..=tex::SIGNAL => transport::pixel(layer, x, y),
        tex::EMPTY_BARREL..=tex::ELECTROLYSER_TOP => chemistry::pixel(layer, x, y),
        tex::WASHED_IRON..=tex::WASHER_TOP => washing::pixel(layer, x, y),
        tex::HOIST..=tex::WINCH_SIDE => hoist::pixel(layer, x, y),
        tex::FUEL_CELL..=tex::REACTOR_TOP => nuclear::pixel(layer, x, y),
        tex::COIN..=tex::RECYCLER_TOP => recycling::pixel(layer, x, y),
        tex::PURE_WATER_BARREL..=tex::FAB_TOP => compute::pixel(layer, x, y),
        tex::GRID_FIRST..=tex::GRID_LAST => grid::pixel(layer, x, y),
        l if l >= tex::CABLE_FIRST => grid::cable(layer, x, y),
        tex::NODE_SIDE..=tex::OPT_TOP | tex::CENTER_SIDE..=tex::CENTER_TOP | tex::CENTER_DOME => {
            compute::pixel(layer, x, y)
        }
        tex::EMIT_SIDE..=tex::BEAM | tex::MIRROR..=tex::DATA_TOP => laser::pixel(layer, x, y),
        tex::HUB_SIDE..=tex::HUB_TOP => hub::pixel(layer, x, y),
        tex::LAUNCH_SIDE..=tex::POD_PAD_TOP => orbit::pixel(layer, x, y),
        tex::BIRCH_SIDE..=tex::DEAD_SIDE => forest::pixel(layer, x, y),
        tex::RUST_PLATE..=tex::VAULT_DOOR => ruins::pixel(layer, x, y),
        tex::PINE_SIDE..=tex::BAMBOO_SHOOT => trees::pixel(layer, x, y),
        tex::KIT_PAINT_2..=tex::KIT_PAINT_5 => stripes::kit(x, y, (layer - tex::KIT_PAINT_2) as u8 + 1),
        tex::LED_PANEL => led::panel(x, y),
        tex::PIGMENT_RED..=tex::PIGMENT_YELLOW => decor::pigment(x, y, (layer - tex::PIGMENT_RED) as usize),
        tex::TINT_FIRST..=tex::TINT_LAST => decor::tint(x, y, (layer - tex::TINT_FIRST) as usize),
        tex::STAINED_GLASS_FIRST..=tex::STAINED_GLASS_LAST => {
            decor::stained_glass(x, y, (layer - tex::STAINED_GLASS_FIRST) as usize)
        }
        tex::GAS_SHALE..=tex::REFORMER_TOP => gas::pixel(layer, x, y),
        tex::CHARCOAL..=tex::FLAMETHROWER_CHROME | tex::TORCH_WOOD..=tex::TORCH_EMBER => fire::pixel(layer, x, y),
        tex::THUMPER_SIDE..=tex::THUMPER_PISTON => thumper::pixel(layer, x, y),
        tex::GRADER_YELLOW..=tex::GRADER_BUCKET => grader::pixel(layer, x, y),
        tex::KILN_SIDE..=tex::PAINT_SPRAYER => kiln::pixel(layer, x, y),
        tex::CLAY..=tex::AMBER_TILES => clay::pixel(layer, x, y),
        tex::FARMLAND_TOP..=tex::ANIMAL_FAT | tex::FISH_FILLET..=tex::FISHMEAL => farm::pixel(layer, x, y),
        tex::LYE_BARREL => chemistry::pixel(layer, x, y),
        tex::LOGIC_FIRST..=tex::POST_LAST => logic::pixel(x, y, usize::from(layer - tex::LOGIC_FIRST)),
        l if l >= tex::planks_layer(0) => woods::pixel(layer, x, y),
        tex::RED_CONCRETE..=tex::PANEL_LIGHT => decor::pixel(layer, x, y),
        tex::WOOD_DOOR..=tex::PLASTER => house::pixel(layer, x, y),
        tex::MAT_METAL..=tex::MAT_AETHER => materials::pixel(layer, x, y),
        tex::SMOKE..=tex::SMOKE_THIN | tex::SOOT => smoke::pixel(layer, x, y),
        tex::LOCO_BODY | tex::WHEEL | tex::CAB_GLASS => transport::pixel(layer, x, y),
        tex::STEEL_PICKAXE..=tex::STEEL_SHOVEL => tools::tool(x, y, layer - tex::STEEL_PICKAXE, tools::STEEL_HEAD),
        _ => [255, 0, 255, 255],
    }
}

#[cfg(test)]
mod tests;
