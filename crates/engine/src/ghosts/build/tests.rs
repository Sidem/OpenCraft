//! A shared blueprint can plan any machine with any settings; none of it may break the world it is built in.

use crate::action::Action;
use crate::block::STONE;
use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::Setup;
use crate::ghosts::Ghost;
use crate::item::{ItemId, ITEM_COUNT};
use crate::math::{IVec3, Rng};
use crate::sim::{PlayerId, Sim};

const P: PlayerId = PlayerId(0);
const FLOOR: i32 = 200;

/// Worlds tried; `OC_ROUNDS` for a long run.
fn rounds() -> u32 {
    std::env::var("OC_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(12)
}

#[test]
fn any_plan_with_any_settings_can_be_built_run_and_saved() {
    let placed: Vec<ItemId> =
        (0..ITEM_COUNT as u16).map(ItemId).filter(|i| i.places().is_some() && i.is_valid()).collect();
    let (mut built, mut set) = (0, 0);
    for round in 0..rounds() {
        let mut rng = Rng::new(900 + u64::from(round));
        let mut sim = Sim::new(7, 2);
        sim.factory.research.complete_all();
        for (x, z) in (0..28).flat_map(|x| (0..28).map(move |z| (x, z))) {
            sim.world.set_block_anywhere_later(IVec3::new(x, FLOOR - 1, z), STONE);
        }
        for _ in 0..70 {
            let item = placed[rng.below(placed.len() as u32) as usize];
            let mut cell = |n| rng.below(n) as i32;
            let pos = IVec3::new(cell(28), FLOOR + cell(5), cell(28));
            let (facing, tier) = (rng.next_u32() as u8, rng.below(7) as u8);
            sim.apply(P, Action::PlantGhost { pos, block: item.places().unwrap(), facing, tier });
            for _ in 0..rng.below(5) {
                let mut bytes: Vec<u8> = (0..24).map(|_| rng.next_u32() as u8).collect();
                (bytes[0], bytes[2]) = (rng.below(16) as u8, rng.below(3) as u8);
                if let Some(setup) = Setup::read(&mut ByteReader::new(&bytes)) {
                    sim.apply(P, Action::SetGhost { pos, setup });
                    set += 1;
                }
            }
        }
        // Twice: what hangs on a wall waits for it.
        for _ in 0..2 {
            let plans: Vec<Ghost> = sim.ghosts.iter().copied().collect();
            for g in plans {
                sim.players[0].as_mut().unwrap().inventory.slots.iter_mut().for_each(|s| *s = Default::default());
                sim.apply(P, Action::Give { item: g.item(), count: 1 });
                sim.apply(P, Action::BuildGhost { pos: g.pos });
                built += u32::from(sim.ghosts.at(g.pos, g.block).is_none());
            }
        }
        for _ in 0..90 {
            sim.step();
            sim.events.clear();
        }
        let mut w = ByteWriter::default();
        sim.write_state(&mut w);
        let mut back = Sim::new(7, 2);
        assert!(back.read_state(&mut ByteReader::new(&w.bytes)).is_some(), "round {round} loads again");
        let mut again = ByteWriter::default();
        back.write_state(&mut again);
        assert!(w.bytes == again.bytes, "round {round} loads as it was");
    }
    assert!(built > 10 * rounds() && set > 60 * rounds(), "{built} built, {set} settings");
}
