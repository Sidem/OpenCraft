use super::*;
use crate::Game;

#[test]
fn fruit_is_drawn_round_the_hut_tree_only_while_it_bears() {
    let mut g = Game::new_normal(22, 2);
    let tree = g.sim.opening.unwrap().hut.unwrap().tree;
    let eye = tree.as_vec3() + Vec3::new(3.0, 1.6, 3.0);
    g.stream_around_players();
    let drawn = |g: &mut Game| {
        for _ in 0..=2 * SCAN_RADIUS {
            g.instances.clear();
            g.write_fruit_instances(eye);
        }
        g.instances.len()
    };
    assert!(drawn(&mut g) > 0, "three cherries hang on the hut tree in spring");
    let seen = &g.fruit_view.trees;
    assert_eq!(seen.iter().filter(|t| t.foot == tree).count(), 1, "found once");
    let t = seen.iter().find(|t| t.foot == tree).unwrap();
    for p in t.hang {
        assert!(p.y > tree.y as f64 + 1.0 && (p.x - tree.x as f64).abs() < 4.0, "hangs in the crown: {p:?}");
    }
    for p in t.lie {
        assert!((p.y - tree.y as f64).abs() < 1.5, "lies on the ground: {p:?}");
    }
    g.sim.tick = 3 * crate::daytime::SEASON_TICKS;
    assert_eq!(drawn(&mut g), 0, "winter: nothing");
    assert!(g.fruit_view.trees.is_empty(), "and nothing kept");
}
