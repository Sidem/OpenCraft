//! Creative inspection walk. Generate with cargo test works_gallery -- --ignored --nocapture.
//! The rear field is open for the tractor. Power and fuel sit below the floor, out of the sight lines.

use super::building_gallery::{fp_size, place_direct_machine};
use super::run_until_ready;
use crate::block::*;
use crate::factory::{
    footprint::{ported, Role},
    DIRS, POLE_UNLINKED,
};
use crate::item::{self, ItemId};
use crate::math::IVec3;
use crate::recipes::{Category, MACHINE_RECIPES};
use crate::Game;

const Y: i32 = 141;
const BAYS: [[BlockId; 6]; 7] = [
    [TOWN_DEPOT, SILO, CRUSHER, ASSEMBLER, ARC_FURNACE, BELT_EJECTOR],
    [WEATHER_STATION, CHIP_FAB, RESEARCH_CENTER, AI_LAB, DATACENTER, ACCUMULATOR],
    [GAS_PLANT, REFINERY, CRACKER, CHEMICAL_PLANT, ELECTROLYSER, CENTRIFUGE],
    [REACTOR, POLE, POLE, POLE, POLE, LONG_POLE],
    [SPLITTER, MERGER, LOGIC_BENCH, SENSOR, POWER_BREAKER, STORAGE],
    [FISHING_PLATFORM, FISH_HOUSE, DAIRY, ABATTOIR, MILL, GRAIN_SILO],
    [PASTURE_GATE, GROW_LIGHT, HEATER, FARM_DEPOT, SPRINKLER, WOOD_FENCE],
];

fn label(g: &mut Game, x: i32, z: i32, name: &str) {
    g.place_at(x, Y, z, SIGN, 0);
    g.edit_sign(x, Y, z, &name.replace(' ', "\n"), 0x142632, 0xffdb91);
    g.run_ticks(1);
    assert!(!g.sign_text(x, Y, z).is_empty(), "{name}");
}

fn supply(g: &mut Game, b: BlockId, pos: IVec3) {
    let stock = match b {
        CRUSHER => ItemId::block(IRON_ORE),
        BELT_EJECTOR => item::IRON_INGOT,
        MILL | GRAIN_SILO | FARM_DEPOT => item::WHEAT,
        DAIRY => item::MILK,
        ABATTOIR => item::CATTLE_CRATE,
        FISH_HOUSE => item::WHITE_FISH,
        REACTOR => item::FUEL_CELL,
        ASSEMBLER | ARC_FURNACE | GAS_PLANT | REFINERY | CRACKER | CHEMICAL_PLANT | ELECTROLYSER | CENTRIFUGE
        | CHIP_FAB => {
            let category = match b {
                ASSEMBLER => Category::Assembly,
                ARC_FURNACE => Category::Arc,
                REFINERY => Category::Distilling,
                CRACKER => Category::Cracking,
                GAS_PLANT => Category::GasProcessing,
                CHEMICAL_PLANT => Category::Chemistry,
                ELECTROLYSER => Category::Splitting,
                CENTRIFUGE => Category::Enrichment,
                _ => Category::Fabrication,
            };
            let (i, r) = MACHINE_RECIPES.iter().enumerate().find(|(_, r)| r.category == category).unwrap();
            g.sim.factory.set_recipe(pos, Some(i as u16));
            for &(id, _) in r.inputs {
                g.sim.factory.insert(pos, id, 100);
            }
            return;
        }
        PASTURE_GATE => {
            g.stock_at(pos.x, pos.y, pos.z, item::CATTLE_CRATE.0, 1);
            item::WHEAT
        }
        STORAGE => {
            for id in item::WHEAT.0..item::ITEM_COUNT as u16 {
                if ItemId(id).places().is_none() {
                    assert_eq!(g.stock_at(pos.x, pos.y, pos.z, id, 1), 1, "sample {id}");
                }
            }
            return;
        }
        _ => return,
    };
    g.stock_at(pos.x, pos.y, pos.z, stock.0, if b == BELT_EJECTOR { 8 } else { 100 });
}

#[test]
#[ignore]
fn works_gallery() {
    let mut g = Game::new_creative(42, 6);
    // Match normal play. The test harness otherwise wires every pole within range at each relink.
    g.sim.factory.by_hand = true;
    run_until_ready(&mut g);
    g.skip_time(((0.45 - g.time_of_day() + 1.0) % 1.0) * g.day_seconds());
    let navy = BLUE_CONCRETE + 10;
    g.fill_blocks(-23, Y - 1, -65, 23, Y - 1, 8, CONCRETE);
    g.fill_blocks(-7, Y - 1, -79, 14, Y - 1, -62, GRASS);
    for x in [-22, 22] {
        g.fill_blocks(x, Y - 1, -65, x, Y - 1, 8, navy);
    }
    // Give the display battery a few minutes of real solar surplus before bringing the plant online.
    place_direct_machine(&mut g, IVec3::new(17, Y, -10), ACCUMULATOR, 0, 0);
    place_direct_machine(&mut g, IVec3::new(17, Y, -14), SOLAR_PANEL, 0, 0);
    place_direct_machine(&mut g, IVec3::new(19, Y, -13), POLE, POLE_UNLINKED, 0);
    g.connect_at(19, Y, -13, 17, Y, -10);
    g.connect_at(19, Y, -13, 17, Y, -14);
    g.run_ticks(2);
    let mut events = Vec::new();
    for tick in 0..crate::daytime::DAY_TICKS / 3 {
        g.sim.factory.update(&mut g.sim.world, tick, &mut events);
        events.clear();
    }
    // A clean supply under every aisle keeps smoke off the displays. The reactor joins after its pump starts.
    let utility_y = Y - 8;
    for row in 0..7 {
        let z = -10 * row;
        // Offset the turbine's three-block footprint from the distribution poles at x=3.
        g.fill_blocks(-1, utility_y - 1, z - 5, 5, utility_y - 1, z + 1, navy);
        place_direct_machine(&mut g, IVec3::new(0, utility_y, z), POLE, POLE_UNLINKED, 2);
        if row > 0 {
            g.connect_at(0, utility_y, z, 0, utility_y, z + 10);
        }
        place_direct_machine(&mut g, IVec3::new(2, utility_y, z - 3), GAS_TURBINE, 0, 0);
        g.stock_at(2, utility_y, z - 3, item::METHANE_BARREL.0, 100);
        g.connect_at(0, utility_y, z, 2, utility_y, z - 3);
    }
    let mut exhibits = Vec::new();
    for (row, bays) in BAYS.iter().enumerate() {
        let z = -(row as i32) * 10;
        let hue = BLUE_CONCRETE + [1, 3, 7, 2, 6, 8, 4][row];
        g.fill_blocks(-21, Y - 1, z + 4, 21, Y - 1, z + 4, hue);
        for (col, &b) in bays.iter().enumerate() {
            let x = col as i32 * 7 - 18;
            let [w, _, _] = fp_size(b);
            let pos = IVec3::new(x - (w - 1) / 2, Y, z);
            let tier = if b == POLE {
                col as u8 - 1
            } else if b == STORAGE {
                1
            } else {
                0
            };
            g.fill_blocks(x - 2, Y - 1, z - 4, x + 2, Y - 1, z, navy);
            g.fill_blocks(x - 2, Y - 1, z + 1, x + 2, Y - 1, z + 1, hue);
            if b == FISHING_PLATFORM {
                g.fill_blocks(x - 3, Y - 2, z - 5, x + 3, Y - 2, z + 1, navy);
                g.fill_blocks(x - 2, Y - 1, z - 4, x + 2, Y - 1, z, WATER);
            }
            if b == PASTURE_GATE {
                g.fill_blocks(x - 3, Y - 1, z - 6, x + 3, Y - 1, z, GRASS);
                for dx in [-3, 3] {
                    g.fill_blocks(x + dx, Y, z - 6, x + dx, Y, z, WOOD_FENCE);
                }
                for dz in [-6, 0] {
                    g.fill_blocks(x - 3, Y, z + dz, x + 3, Y, z + dz, WOOD_FENCE);
                }
                g.fill_blocks(x, Y, z, x, Y, z, AIR);
            }
            if b == WOOD_FENCE {
                g.fill_blocks(x - 2, Y, z, x + 2, Y, z, WOOD_FENCE);
            } else if b != ACCUMULATOR {
                place_direct_machine(
                    &mut g,
                    pos,
                    b,
                    match b {
                        BELT_EJECTOR => 2,
                        POLE | LONG_POLE | POWER_BREAKER => POLE_UNLINKED,
                        _ => 0,
                    },
                    tier,
                );
            }
            let name = if b == POLE {
                format!("Pole Mk{}", tier + 1)
            } else if b == STORAGE {
                "Item samples".into()
            } else {
                def(b).name.to_string()
            };
            label(&mut g, x - 2, z + 2, &name);
            if row == 2
                || matches!(
                    b,
                    CRUSHER
                        | ASSEMBLER
                        | ARC_FURNACE
                        | WEATHER_STATION
                        | GROW_LIGHT
                        | HEATER
                        | DAIRY
                        | MILL
                        | FISH_HOUSE
                        | ABATTOIR
                        | FARM_DEPOT
                        | REACTOR
                        | CHIP_FAB
                        | SPRINKLER
                        | DATACENTER
                        | AI_LAB
                        | RESEARCH_CENTER
                )
            {
                let pole = IVec3::new(x, utility_y, z);
                place_direct_machine(&mut g, pole, POLE, POLE_UNLINKED, 2);
                g.fill_blocks(x - 1, utility_y - 1, z - 1, x + 1, utility_y - 1, z + 1, navy);
                g.connect_at(x, utility_y, z, 0, utility_y, z);
                g.connect_at(x, pole.y, z, pos.x, Y, pos.z);
                if let Some((cell, face)) = ported(b).and_then(|fp| fp.faces(pos, 0, Role::Water).into_iter().next()) {
                    let tap = cell + DIRS[face as usize];
                    let (u, v) = (tap.x, tap.z);
                    g.fill_blocks(u - 2, Y - 4, v - 3, u + 2, Y - 2, v + 3, navy);
                    g.fill_blocks(u - 1, Y - 3, v - 2, u + 1, Y - 3, v + 2, WATER);
                    for dy in [0, -1, -2] {
                        place_direct_machine(
                            &mut g,
                            IVec3::new(u, Y + dy, v),
                            if dy == -2 { PUMP } else { PIPE },
                            0,
                            0,
                        );
                    }
                    g.connect_at(x, pole.y, z, u, Y - 2, v);
                }
            }
            supply(&mut g, b, pos);
            exhibits.push((pos, b));
        }
        for x in [-21, 21] {
            g.fill_blocks(x, Y - 1, z + 4, x, Y - 1, z + 4, LAMP);
        }
    }
    for x in [-11, -4, 3] {
        g.connect_at(x, Y, -30, x + 7, Y, -30);
    }
    // A wired AND lesson and a row of all nine sensor faces.
    let bench = IVec3::new(-6, Y, -40);
    g.sim.factory.pick_puzzle(bench, 2);
    let and = IVec3::new(-4, Y, -38);
    for (i, op) in crate::factory::LogicOp::ALL.into_iter().enumerate() {
        let pos = if op == crate::factory::LogicOp::And { and } else { IVec3::new(1 + i as i32, Y, -43) };
        place_direct_machine(&mut g, pos, SENSOR, 0, 0);
        let config = crate::factory::SensorConfig {
            op,
            on_at: 1,
            off_at: 1,
            ..crate::factory::SensorConfig::from_legacy_rule(0)
        };
        g.act(crate::action::Action::ConfigureSensor { pos, config });
    }
    for (from, to) in [(bench, and), (bench + IVec3::new(1, 0, 0), and), (and, bench + IVec3::new(3, 0, 0))] {
        g.act(crate::action::Action::ConnectSignal { from, to });
    }
    g.sim.factory.flip_post(bench, 0);
    g.sim.factory.flip_post(bench, 1);
    for id in
        [item::IRON_PICKAXE, item::FISHING_ROD, ItemId::block(TORCH), ItemId::block(SENSOR), ItemId::block(LOGIC_BENCH)]
    {
        g.give(id.0, 1);
    }
    g.run_ticks(1);
    g.select_slot(8);
    g.toggle_fly();
    g.teleport(0.0, Y as f64 + 2.2, 6.6);
    g.set_look(0.0, -0.36);
    g.run_ticks(65);
    g.stock_at(17, Y, 0, item::IRON_INGOT.0, 4);
    g.stock_at(-11, Y, -50, item::OILY_FISH.0, 100);
    let bytes = g.save();
    let mut back = Game::load(&bytes, 6).expect("gallery round trip");
    back.sim.factory.by_hand = true;
    assert!(back.is_creative());
    back.run_ticks(60);
    back.sim.factory.for_each_wire(crate::math::Vec3::ZERO, f64::INFINITY, |a, b, _, poles| {
        if poles {
            assert!((a.y - b.y).abs() < 0.1, "pole span across deck");
        }
    });
    for (pos, b) in exhibits {
        assert_eq!(back.sim.world.block_anywhere_or_generate(pos), b);
        if let Some(p) = back.sim.factory.panel(pos) {
            println!("{}: {}", def(b).name, p.status);
            assert!(!p.status.contains("low power"), "{}", def(b).name);
        }
    }
    assert_eq!(back.sim.stock.pen_at(IVec3::new(-18, Y, -60)).unwrap().animals.len(), 2);
    assert_eq!(back.sim.factory.signals_at(and), (2, 1));
    back.sim.factory.run_bench(bench);
    back.run_ticks(250);
    assert_eq!(back.sim.factory.bench_at(bench).unwrap().progress(), 1000);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Works.raw"), bytes).unwrap();
}
