//! The generated registry must fit the packed mesh id, give every entry at least one tier, and clamp tiers.

use super::*;
use crate::block::{SMELTER, STONE};
use crate::factory::render::MESH_IDS;
use std::collections::BTreeSet;

#[test]
fn every_mesh_has_a_unique_valid_id_and_bounds() {
    let mut ids = BTreeSet::new();
    for &(block, part) in meshes::ALL {
        let tiers = meshes::tiers(block, part);
        assert!(!tiers.is_empty(), "{block} {part:?} has no tiers");
        for mesh in tiers {
            assert!(mesh.id > 0 && mesh.id < MESH_IDS && ids.insert(mesh.id), "mesh id {}", mesh.id);
            assert!(mesh.centre.iter().all(|v| v.is_finite()));
            assert!(mesh.size.iter().all(|v| v.is_finite() && *v > 0.0));
        }
    }
}

#[test]
fn tiers_past_the_last_use_the_last_and_unknown_blocks_have_none() {
    let last = *meshes::tiers(SMELTER, Part::Body).last().unwrap();
    assert_eq!(mesh(SMELTER, Part::Body, 200).unwrap().id, last.id);
    assert_eq!(mesh(SMELTER, Part::Body, 0).unwrap().id, meshes::tiers(SMELTER, Part::Body)[0].id);
    assert!(mesh(STONE, Part::Body, 0).is_none());
}
