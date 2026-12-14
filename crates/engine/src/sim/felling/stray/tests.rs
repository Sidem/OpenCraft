use super::*;
use crate::block::{CHERRY_BLOSSOM, GRASS, LEAVES, OAK_TREE_LOG, STONE};
use crate::bytes::{ByteReader, ByteWriter};
use crate::sim::TimerKind;

/// High in the sky, so nothing generated is near.
const Y: i32 = 180;

fn at(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, Y + y, z)
}

/// What a felled oak left in the user's save (two logs of a limb tip, oak leaves and cherry blossom round them, far
/// from any trunk), and beside it a standing tree whose loose limb hangs in its crown, joined by leaves only.
fn with_leftovers() -> (Sim, Vec<IVec3>, IVec3) {
    let mut sim = Sim::new(1337, 2);
    let mut put = |p: IVec3, b| {
        sim.world.set_block_anywhere_later(p, b);
    };
    for z in -12..=12 {
        for x in -12..=12 {
            put(at(x, -1, z), STONE);
            put(at(x, 0, z), GRASS);
        }
    }
    put(at(0, 5, 0), OAK_TREE_LOG);
    put(at(1, 5, 0), OAK_TREE_LOG);
    let leaves = vec![at(0, 6, 0), at(1, 6, 0), at(-1, 5, 0), at(2, 5, 0), at(0, 5, 1), at(1, 5, -1), at(1, 4, -1)];
    for (i, &p) in leaves.iter().enumerate() {
        put(p, if i % 2 == 0 { LEAVES } else { CHERRY_BLOSSOM });
    }
    // The standing tree at (8, 8), its loose limb two blocks off the trunk.
    for y in 1..=6 {
        put(at(8, y, 8), OAK_TREE_LOG);
    }
    let limb = at(10, 6, 8);
    put(limb, OAK_TREE_LOG);
    for p in [at(9, 6, 8), at(10, 7, 8), at(11, 6, 8)] {
        put(p, LEAVES);
    }
    (sim, leaves, limb)
}

/// `sim`'s core read back as a save of format `version` would be.
fn reload(sim: &Sim, version: u32) -> Sim {
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    if version < 121 {
        for p in sim.players.iter().flatten() {
            let mut lead = ByteWriter::default();
            p.inventory.write_state(&mut lead);
            lead.u64(p.key);
            p.crafts.write_state(&mut lead);
            p.helpers.write_state(&mut lead);
            let mut hw = ByteWriter::default();
            p.hunger.write_state(&mut hw);
            let hat = w.bytes.windows(lead.bytes.len()).position(|b| b == lead.bytes.as_slice()).expect("player bytes");
            w.bytes.drain(hat + lead.bytes.len()..hat + lead.bytes.len() + hw.bytes.len());
        }
    }
    if version < 106 {
        for p in sim.players.iter().flatten() {
            let (mut cur, mut old) = (ByteWriter::default(), ByteWriter::default());
            p.inventory.write_state(&mut cur);
            p.inventory.write_state_v104(&mut old);
            let at = w.bytes.windows(cur.bytes.len()).position(|b| b == cur.bytes.as_slice()).expect("inv bytes");
            w.bytes.splice(at..at + cur.bytes.len(), old.bytes);
        }
    }
    let mut r = ByteReader::new(&w.bytes);
    r.version = version;
    let mut back = Sim::new(1337, 2);
    back.read_state(&mut r).expect("reads");
    back
}

#[test]
fn an_older_save_loses_floating_wood_and_its_leaves_decay() {
    let (sim, leaves, limb) = with_leftovers();
    let block = |sim: &mut Sim, p| sim.world.block_anywhere_or_generate(p);
    // A save of this format keeps what it has.
    let mut same = reload(&sim, crate::save::SAVE_VERSION);
    assert_eq!(block(&mut same, at(0, 5, 0)), OAK_TREE_LOG);
    let mut old = reload(&sim, 94);
    assert_eq!((block(&mut old, at(0, 5, 0)), block(&mut old, at(1, 5, 0))), (AIR, AIR));
    assert!(leaves.iter().all(|&p| old.timers.pending(p, TimerKind::LeafDecay)), "every leaf left decays");
    for _ in 0..crate::TICK_RATE * 120 {
        old.step();
    }
    for &p in &leaves {
        assert_eq!(block(&mut old, p), AIR, "the leaf at {p:?}");
    }
    // The standing tree keeps its loose limb and the leaves round it.
    assert_eq!(block(&mut old, limb), OAK_TREE_LOG);
    assert_eq!(block(&mut old, at(10, 7, 8)), LEAVES);
}

#[test]
fn generated_forests_hold_no_strays() {
    // Generated trees grow loose limbs (about one wood cluster in ten floats; some lie 12 blocks from standing wood),
    // all inside a crown joined to their tree: none may be taken for a felled tree's leftover.
    for seed in [7, 2024] {
        let mut sim = Sim::new(seed, 2);
        let wood = |sim: &mut Sim| {
            let mut n = 0;
            for c in sim.world.edited_chunks(HOLDS_LOGS) {
                for i in 0..CHUNK_SIZE.pow(3) {
                    let p = c * CHUNK_SIZE + IVec3::new(i % 32, i / 1024, i / 32 % 32);
                    n += u32::from(is_tree_wood(sim.block(p)));
                }
            }
            n
        };
        // Every chunk of a patch of forest counts as edited: a cell of sky at its top corner turns to stone.
        for cz in -2..2 {
            for cx in -2..2 {
                for cy in 1..4 {
                    let top = IVec3::new(cx, cy, cz) * CHUNK_SIZE + IVec3::new(0, CHUNK_SIZE - 1, 0);
                    if sim.block(top) == AIR {
                        sim.world.set_block_anywhere_later(top, STONE);
                    }
                }
            }
        }
        let before = wood(&mut sim);
        assert!(before > 1000, "seed {seed}: a forest ({before} logs)");
        sim.clear_strays();
        assert_eq!(wood(&mut sim), before, "seed {seed}: standing trees lost wood");
    }
}
