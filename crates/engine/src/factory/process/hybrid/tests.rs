//! The generated asset registry must fit the packed mesh ID and contain five unique tiers.

use super::*;
use std::collections::BTreeSet;

#[test]
fn authored_tiers_have_unique_valid_ids_and_bounds() {
    let mut ids = BTreeSet::new();
    for family in [
        meshes::SMELTER,
        meshes::ASSEMBLER,
        meshes::CENTER,
        meshes::SHUTTER,
        meshes::SMELTER_DIAL,
        meshes::ASSEMBLER_SCAN,
    ] {
        for mesh in family {
            assert!(mesh.id > 0 && mesh.id < 512 && ids.insert(mesh.id));
            assert!(mesh.centre.iter().all(|v| v.is_finite()));
            assert!(mesh.size.iter().all(|v| v.is_finite() && *v > 0.0));
        }
    }
    assert_eq!(ids.len(), 30);
}
