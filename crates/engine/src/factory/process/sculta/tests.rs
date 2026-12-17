//! The generated registry must fit the packed mesh id, give every entry at least one tier, clamp tiers, and hold
//! motions and anchors the driver can use; the smelter's flue smokes only on the tiers that burn fuel.

use super::*;
use crate::block::{SMELTER, STONE};
use crate::factory::render::MESH_IDS;
use std::collections::BTreeSet;

#[test]
fn every_mesh_has_a_unique_valid_id_and_bounds() {
    let mut ids = BTreeSet::new();
    for &block in meshes::ALL {
        let bodies = meshes::bodies(block);
        assert!(!bodies.is_empty(), "{block} has no body");
        let moving = meshes::parts(block).iter().flat_map(|tiers| tiers.iter().map(|m| m.mesh));
        for mesh in bodies.iter().copied().chain(moving) {
            assert!(mesh.id > 0 && mesh.id < MESH_IDS && ids.insert(mesh.id), "mesh id {}", mesh.id);
            assert!(mesh.centre.iter().all(|v| v.is_finite()));
            assert!(mesh.size.iter().all(|v| v.is_finite() && *v > 0.0));
        }
    }
}

#[test]
fn motions_and_anchors_are_usable() {
    for &block in meshes::ALL {
        for tiers in meshes::parts(block) {
            assert!(!tiers.is_empty(), "{block} has a part with no tiers");
            for m in tiers.iter().map(|m| m.motion) {
                assert!(matches!(m.copies, 1 | 2 | 4), "{block} copies {}", m.copies);
                let numbers = [m.rate, m.amp, m.base, m.rest, m.stagger].into_iter().chain(m.pivot).chain(m.axis);
                assert!(numbers.into_iter().all(f64::is_finite), "{block} {m:?}");
            }
        }
        for a in meshes::anchors(block).iter().flat_map(|t| t.iter()) {
            assert!(a.at.iter().all(|v| v.is_finite()) && a.size > 0.0, "{block} {a:?}");
        }
    }
}

#[test]
fn tiers_past_the_last_use_the_last_and_unknown_blocks_have_none() {
    let last = *meshes::bodies(SMELTER).last().unwrap();
    assert_eq!(body(SMELTER, 200).unwrap().id, last.id);
    assert_eq!(body(SMELTER, 0).unwrap().id, meshes::bodies(SMELTER)[0].id);
    assert!(body(STONE, 0).is_none() && parts(STONE, 0).next().is_none() && anchors(STONE, 0).is_empty());
    assert_eq!(parts(SMELTER, 200).count(), meshes::parts(SMELTER).len());
}

#[test]
fn only_fuel_burning_smelters_have_a_smoking_flue() {
    let smoke = |tier| anchors(SMELTER, tier).iter().filter(|a| a.kind == AnchorKind::Smoke).count();
    assert_eq!([0, 1, 2, 3, 4].map(smoke), [1, 1, 0, 0, 0]);
    assert!(smokes(SMELTER) && !smokes(STONE));
}

#[test]
fn a_working_smelter_smokes_from_its_flue_anchor_turned_with_the_machine() {
    use super::super::{spec, Processor, Status};
    use crate::factory::smoke::SmokeTrack;
    use crate::math::{IVec3, Vec3};
    let sources = |tier, status, dir| {
        let mut p = Processor::new(IVec3::new(3, 70, 4), spec(SMELTER).unwrap(), tier);
        (p.status, p.dir) = (status, dir);
        let mut track = SmokeTrack::default();
        track.begin_frame(0.016, 2.0);
        p.record_smoke(&mut track, Vec3::new(0.0, 0.0, 0.0), 1.0, true);
        track.active()
    };
    let flue = anchors(SMELTER, 0)[0].at;
    for dir in 0..4u8 {
        let found = sources(0, Status::Working, dir);
        assert_eq!(found.len(), 1, "one flue, dir {dir}");
        let p = Processor::new(IVec3::new(3, 70, 4), spec(SMELTER).unwrap(), 0);
        let centre = p.footprint().centre(dir);
        let [x, y, z] = flue;
        let (s, c) = super::super::model::DIR_SC[usize::from(dir)];
        let want = centre + Vec3::new(c * x - s * z, y, s * x + c * z);
        assert!((found[0].1 - want).length() < 1e-6, "dir {dir}: {:?} vs {want:?}", found[0].1);
    }
    assert!(sources(0, Status::NoInput, 0).is_empty(), "idle");
    assert!(sources(2, Status::Working, 0).is_empty(), "electric Mk3 has no flue");
}
