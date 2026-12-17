use super::*;

#[test]
fn the_ray_enters_a_cell_where_its_slabs_overlap() {
    let x = Vec3::new(1.0, 0.0, 0.0);
    let eye = Vec3::new(0.5, 0.5, 0.5);
    assert_eq!(cell_entry(eye, x, IVec3::new(3, 0, 0)), Some(2.5));
    assert_eq!(cell_entry(eye, x, IVec3::new(0, 0, 0)), Some(0.0), "inside: at once");
    assert_eq!(cell_entry(eye, x, IVec3::new(3, 1, 0)), None, "a cell above the ray");
    assert_eq!(cell_entry(eye, x, IVec3::new(-3, 0, 0)), None, "behind");
}
