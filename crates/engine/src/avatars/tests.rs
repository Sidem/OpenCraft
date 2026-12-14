use super::*;
use crate::avatars::skeleton::{AVATAR_FLOATS, BIND, FOOT_L, FOOT_R, GRIP_BARE, HAND_R, HEAD, PELVIS};
use crate::factory::INSTANCE_FLOATS;
use crate::item::{IRON_PICKAXE, STEEL_PICKAXE, STONE_PICKAXE};
use crate::player::Player;

/// Transforms bind-pose point `v` by bone `bone` of the first skinned avatar record in `skins`.
fn bone_point(skins: &[f32], bone: usize, v: Vec3) -> Vec3 {
    let o = bone * 12;
    Vec3::new(
        f64::from(skins[o]) * v.x
            + f64::from(skins[o + 1]) * v.y
            + f64::from(skins[o + 2]) * v.z
            + f64::from(skins[o + 3]),
        f64::from(skins[o + 4]) * v.x
            + f64::from(skins[o + 5]) * v.y
            + f64::from(skins[o + 6]) * v.z
            + f64::from(skins[o + 7]),
        f64::from(skins[o + 8]) * v.x
            + f64::from(skins[o + 9]) * v.y
            + f64::from(skins[o + 10]) * v.z
            + f64::from(skins[o + 11]),
    )
}

/// Forward `-Z` direction of bone `bone` of the first skinned avatar record in `skins`.
fn bone_forward(skins: &[f32], bone: usize) -> Vec3 {
    let o = bone * 12;
    Vec3::new(-f64::from(skins[o + 2]), -f64::from(skins[o + 6]), -f64::from(skins[o + 10]))
}

#[test]
fn pickaxe_point_leads_the_downstroke_in_the_arm_swing_plane_for_every_tier() {
    let pose = Motion { mining: 1.0, work_phase: 0.72 * std::f64::consts::TAU, ..Default::default() };
    for held in [STONE_PICKAXE, IRON_PICKAXE, STEEL_PICKAXE] {
        for yaw in [0.0, 0.8] {
            let mut boxes = Vec::new();
            model::push_avatar(&mut boxes, Vec3::new(0.0, 0.0, -4.0), yaw, 0.0, &pose, [held, ItemId::NONE]);
            let tool = &boxes[boxes.len() - 6 * INSTANCE_FLOATS..];
            let socket = &tool[INSTANCE_FLOATS..];
            let point = &tool[5 * INSTANCE_FLOATS..];
            let to =
                Vec3::new((point[0] - socket[0]) as f64, (point[1] - socket[1]) as f64, (point[2] - socket[2]) as f64);
            let (s, c) = yaw.sin_cos();
            assert!(socket[0] as f64 * c + (socket[2] as f64 + 4.0) * s > 0.1, "the pick is in the right hand");
            assert!(to.x * s - to.z * c > 0.1, "the pick's point faces forward into the strike: {to:?}");
            assert!((to.x * c + to.z * s).abs() < 0.001, "the head stays in the arm's swing plane");
            assert!(to.y < 0.0, "the point leads downward, not the flat face");
        }
    }
}

#[test]
fn head_looks_up_and_down_with_the_view_and_at_the_offset_crosshair_surface() {
    let at = Vec3::new(0.0, 0.0, -4.0);
    for pitch in [-0.7, 0.7] {
        let mut boxes = Vec::new();
        let mut skins = Vec::new();
        model::push_avatar_muzzle(
            &mut boxes,
            &mut skins,
            at,
            0.4,
            pitch,
            &Motion::default(),
            &worn::Outfit::bare([ItemId::NONE; 2]),
            0xf0,
            &mut None,
            &mut Vec::new(),
        );
        let fwd = bone_forward(&skins, HEAD);
        let got_pitch = fwd.y.asin();
        assert!((got_pitch - pitch).abs() < 0.05, "head pitch {got_pitch} tracks {pitch}");
    }
    let focus = Vec3::new(2.0, 4.0, -9.0);
    let pose = Motion { focus: Some(focus), ..Default::default() };
    let mut boxes = Vec::new();
    let mut skins = Vec::new();
    model::push_avatar_muzzle(
        &mut boxes,
        &mut skins,
        at,
        0.0,
        0.0,
        &pose,
        &worn::Outfit::bare([ItemId::NONE; 2]),
        0xf0,
        &mut None,
        &mut Vec::new(),
    );
    let fwd = bone_forward(&skins, HEAD);
    let to = focus - (at + Vec3::new(0.0, 1.62, 0.0));
    let want = to * (1.0 / to.length());
    assert!((fwd - want).length() < 0.08, "gaze follows crosshair: {fwd:?} vs {want:?}");
}

#[test]
fn gait_is_driven_by_actual_movement_and_blends_out_when_stopped() {
    let mut body = Player::new(Vec3::ZERO);
    body.on_ground = true;
    let mut pose = Motion::default();
    body.input.forward = 1.0; // Pushing against a wall must not walk in place.
    pose.advance(&body, 0.1);
    assert_eq!(pose.stride, 0.0);
    body.vel.z = -4.3;
    for _ in 0..60 {
        pose.advance(&body, 1.0 / 60.0);
    }
    assert!(pose.stride > 0.95 && pose.phase > 0.0);
    body.vel = Vec3::ZERO;
    let phase = pose.phase;
    for _ in 0..60 {
        pose.advance(&body, 1.0 / 60.0);
    }
    assert!(pose.stride < 0.001);
    assert_eq!(pose.phase, phase);
}

#[test]
fn crouch_folds_the_rig_and_keeps_the_boots_on_the_ground() {
    let mut stand_boxes = Vec::new();
    let mut stand_skins = Vec::new();
    let mut crouch_boxes = Vec::new();
    let mut crouch_skins = Vec::new();
    let at = Vec3::new(0.0, 0.0, -4.0);
    let bare = worn::Outfit::bare([ItemId::NONE; 2]);
    model::push_avatar_muzzle(
        &mut stand_boxes,
        &mut stand_skins,
        at,
        0.0,
        0.0,
        &Motion::default(),
        &bare,
        0xf0,
        &mut None,
        &mut Vec::new(),
    );
    let crouch = Motion { crouch: 1.0, ..Default::default() };
    model::push_avatar_muzzle(
        &mut crouch_boxes,
        &mut crouch_skins,
        at,
        0.0,
        0.0,
        &crouch,
        &bare,
        0xf0,
        &mut None,
        &mut Vec::new(),
    );
    assert_eq!(stand_skins.len(), AVATAR_FLOATS);
    assert_eq!(crouch_skins.len(), AVATAR_FLOATS);
    let stand_head = bone_point(&stand_skins, HEAD, BIND[HEAD]);
    let crouch_head = bone_point(&crouch_skins, HEAD, BIND[HEAD]);
    assert!(stand_head.y - crouch_head.y > 0.25, "crouch drops head height");
    for skins in [&stand_skins, &crouch_skins] {
        assert!(skins.iter().all(|f| f.is_finite()));
        for foot in [FOOT_L, FOOT_R] {
            // Sole rests at bind y = 0.0 under the ankle bone.
            let sole = bone_point(skins, foot, Vec3::new(BIND[foot].x, 0.0, BIND[foot].z));
            assert!(sole.y.abs() < 0.015, "foot sole stays grounded: {sole:?}");
        }
    }
}

#[test]
fn work_gestures_articulate_the_arm_and_the_equipped_tool_follows_it() {
    let at = Vec3::new(0.0, 0.0, -4.0);
    let mut body = Player::new(Vec3::ZERO);
    body.on_ground = true;
    body.gesture = 1;
    let mut pose = Motion::default();
    for _ in 0..30 {
        pose.advance(&body, 1.0 / 60.0);
    }
    let mut first = Vec::new();
    model::push_avatar(&mut first, at, 0.0, 0.0, &pose, [IRON_PICKAXE, ItemId::NONE]);
    for _ in 0..10 {
        pose.advance(&body, 1.0 / 60.0);
    }
    let mut second = Vec::new();
    model::push_avatar(&mut second, at, 0.0, 0.0, &pose, [IRON_PICKAXE, ItemId::NONE]);
    assert_ne!(first, second);
    assert_ne!(&first[first.len() - INSTANCE_FLOATS..], &second[second.len() - INSTANCE_FLOATS..]);
    body.gesture = 2;
    pose.advance(&body, 0.05);
    assert!(pose.using > 0.5);
    body.gesture = 0;
    pose.advance(&body, 0.05);
    assert!(pose.using > 0.2, "a released placement keeps its follow-through");
}

#[test]
fn the_first_person_hand_holds_the_item_low_right_ahead_and_inside_the_body() {
    for (yaw, pitch) in [(0.0, 0.0), (1.1, 0.9), (-2.4, -1.2)] {
        let mut empty = Vec::new();
        let mut empty_skins = Vec::new();
        view_hand::push_view_hands(
            &mut empty,
            &mut empty_skins,
            yaw,
            pitch,
            &Motion::default(),
            ItemId::NONE,
            ItemId::NONE,
            0.0,
            0xf0,
        );
        assert_eq!(empty_skins.len(), AVATAR_FLOATS, "POV emits one skinned arm record");
        let mut boxes = Vec::new();
        let swing = Motion { mining: 1.0, work_phase: PI, ..Default::default() };
        view_hand::push_view_hand(&mut boxes, yaw, pitch, &swing, IRON_PICKAXE);
        assert!(boxes.len() > empty.len(), "the pick is drawn as well as the hand");
        let (s, c) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let ahead = Vec3::new(s * cp, sp, -c * cp);
        let right = Vec3::new(c, 0.0, s);
        let strokes: Vec<Motion> = (0..12)
            .map(|i| i as f64 / 12.0 * std::f64::consts::TAU)
            .flat_map(|a| {
                [
                    Motion { mining: 1.0, work_phase: a, ..Default::default() },
                    Motion { using: 1.0, use_phase: a, ..Default::default() },
                ]
            })
            .chain([Motion::default()])
            .collect();
        for item in (1..crate::item::ITEM_COUNT as u16).map(ItemId) {
            for motion in &strokes {
                boxes.clear();
                view_hand::push_view_hand(&mut boxes, yaw, pitch, motion, item);
                for b in boxes.chunks_exact(INSTANCE_FLOATS) {
                    let at = Vec3::new(b[0] as f64, b[1] as f64, b[2] as f64);
                    let name = crate::item::name(item);
                    let inside = (at.x * at.x + at.z * at.z).sqrt() < crate::player::HALF_WIDTH;
                    let phase = motion.work_phase + motion.use_phase;
                    assert!(
                        inside && at.y < 0.18,
                        "{name} stays inside the body, so never in a wall: {at:?} at {phase}"
                    );
                    assert!(
                        at.x * ahead.x + at.y * ahead.y + at.z * ahead.z > 0.0,
                        "{name} in front of the eye: {at:?}"
                    );
                }
            }
        }
        let hand_p = bone_point(&empty_skins, HAND_R, BIND[HAND_R]);
        assert!(hand_p.x * right.x + hand_p.z * right.z > 0.05, "POV hand on the right of the view: {hand_p:?}");
    }
}

#[test]
fn bare_hand_mining_clenches_into_a_fist_and_drives_forward() {
    let mut idle_b = Vec::new();
    let mut idle_s = Vec::new();
    let mut strike_b = Vec::new();
    let mut strike_s = Vec::new();
    view_hand::push_view_hands(
        &mut idle_b,
        &mut idle_s,
        0.0,
        0.0,
        &Motion::default(),
        ItemId::NONE,
        ItemId::NONE,
        0.0,
        0xf0,
    );
    let punch = Motion { mining: 1.0, work_phase: 0.58 * std::f64::consts::TAU, ..Default::default() };
    view_hand::push_view_hands(&mut strike_b, &mut strike_s, 0.0, 0.0, &punch, ItemId::NONE, ItemId::NONE, 0.0, 0xf0);
    let idle_hand = bone_point(&idle_s, HAND_R, BIND[HAND_R]);
    let strike_hand = bone_point(&strike_s, HAND_R, BIND[HAND_R]);
    assert!(strike_hand.z < idle_hand.z - 0.015, "punch drives the fist forward toward the target");
    // Grip mode is Bare and curl increases to 1.0 (full fist) during punch.
    assert_eq!(strike_s[22 * 12 + 3], GRIP_BARE);
    assert!(strike_s[22 * 12 + 5] > 0.95 && idle_s[22 * 12 + 5] < 0.05, "fingers curl into a fist");
}

#[test]
fn axe_and_pickaxe_have_distinct_mining_animations_in_pov_and_third_person() {
    use crate::item::IRON_AXE;
    let at_phase = |item: ItemId, t: f64| {
        let mut out = Vec::new();
        let m = Motion { mining: 1.0, work_phase: t * std::f64::consts::TAU, ..Default::default() };
        view_hand::push_view_hand(&mut out, 0.0, 0.0, &m, item);
        let p = &out[out.len() - INSTANCE_FLOATS..];
        Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64)
    };
    let axe_dx = (at_phase(IRON_AXE, 0.50).x - at_phase(IRON_AXE, 0.70).x).abs();
    let pick_dx = (at_phase(IRON_PICKAXE, 0.52).x - at_phase(IRON_PICKAXE, 0.72).x).abs();
    assert!(axe_dx > pick_dx * 1.4, "axe sweeps wider horizontally ({axe_dx:.3}) than pickaxe ({pick_dx:.3})");

    let mut avatar_axe_a = Vec::new();
    let mut avatar_axe_b = Vec::new();
    let ma = Motion { mining: 1.0, work_phase: 0.50 * std::f64::consts::TAU, ..Default::default() };
    let mb = Motion { mining: 1.0, work_phase: 0.70 * std::f64::consts::TAU, ..Default::default() };
    model::push_avatar(&mut avatar_axe_a, Vec3::new(0.0, 0.0, -4.0), 0.0, 0.0, &ma, [IRON_AXE, ItemId::NONE]);
    model::push_avatar(&mut avatar_axe_b, Vec3::new(0.0, 0.0, -4.0), 0.0, 0.0, &mb, [IRON_AXE, ItemId::NONE]);
    let ax_a = avatar_axe_a[avatar_axe_a.len() - INSTANCE_FLOATS] as f64;
    let ax_b = avatar_axe_b[avatar_axe_b.len() - INSTANCE_FLOATS] as f64;
    assert!(ax_a - ax_b > 0.15, "3rd-person axe head sweeps right-to-left: {ax_a:.3} -> {ax_b:.3}");
}

#[test]
fn the_first_person_left_hand_holds_its_item_low_left_ahead_and_inside_the_body_and_hides_when_empty() {
    let mut none = Vec::new();
    view_hand::push_view_left_hand(&mut none, 0.0, 0.0, &Motion::default(), ItemId::NONE, 0.0);
    assert!(none.is_empty(), "an empty left hand is not drawn");
    let mut boxes = Vec::new();
    for (yaw, pitch) in [(0.0f64, 0.0f64), (1.1, 0.9), (-2.4, -1.2)] {
        let (s, c) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let ahead = Vec3::new(s * cp, sp, -c * cp);
        let right = Vec3::new(c, 0.0, s);
        for item in (1..crate::item::ITEM_COUNT as u16).map(ItemId) {
            for raise in [0.0, 1.0] {
                boxes.clear();
                view_hand::push_view_left_hand(&mut boxes, yaw, pitch, &Motion::default(), item, raise);
                let name = crate::item::name(item);
                for b in boxes.chunks_exact(INSTANCE_FLOATS) {
                    let at = Vec3::new(b[0] as f64, b[1] as f64, b[2] as f64);
                    let inside = (at.x * at.x + at.z * at.z).sqrt() < crate::player::HALF_WIDTH;
                    assert!(inside && at.y < 0.18, "{name} stays inside the body: {at:?}");
                    assert!(
                        at.x * ahead.x + at.y * ahead.y + at.z * ahead.z > 0.0,
                        "{name} in front of the eye: {at:?}"
                    );
                }
                let item_p = Vec3::new(boxes[0] as f64, boxes[1] as f64, boxes[2] as f64);
                assert!(item_p.x * right.x + item_p.z * right.z < -0.05, "on the left of the view");
            }
        }
    }
}

#[test]
fn left_hand_sits_lower_at_rest_and_keeps_held_lights_compact() {
    let mut right_lamp = Vec::new();
    let mut left_lamp = Vec::new();
    let mut left_raised = Vec::new();
    let lamp = ItemId::block(crate::block::LAMP);
    let m = Motion::default();
    view_hand::push_view_hand(&mut right_lamp, 0.0, 0.0, &m, lamp);
    view_hand::push_view_left_hand(&mut left_lamp, 0.0, 0.0, &m, lamp, 0.0);
    view_hand::push_view_left_hand(&mut left_raised, 0.0, 0.0, &m, lamp, 1.0);
    let last_size = |v: &[f32]| v[v.len() - INSTANCE_FLOATS + 4];
    let last_y = |v: &[f32]| v[v.len() - INSTANCE_FLOATS + 1];
    assert!(last_size(&left_lamp) < last_size(&right_lamp) * 0.6);
    assert!(last_y(&left_lamp) < last_y(&left_raised) - 0.02);
}

#[test]
fn biomechanics_counter_rotates_chest_against_pelvis_during_stride() {
    let at = Vec3::new(0.0, 0.0, -4.0);
    // Heel-strike peak (phase = 0, cos = +1): pelvis twists left-forward, chest counter-rotates right-forward.
    let walk = Motion { stride: 1.0, phase: 0.0, ..Default::default() };
    let mut boxes = Vec::new();
    let mut skins = Vec::new();
    model::push_avatar_muzzle(
        &mut boxes,
        &mut skins,
        at,
        0.0,
        0.0,
        &walk,
        &worn::Outfit::bare([ItemId::NONE; 2]),
        0xf0,
        &mut None,
        &mut Vec::new(),
    );
    let pelvis_fwd = bone_forward(&skins, PELVIS);
    let chest_fwd = bone_forward(&skins, crate::avatars::skeleton::CHEST);
    assert!(
        pelvis_fwd.x * chest_fwd.x < 0.0 || (pelvis_fwd.x.abs() > 0.05 && chest_fwd.x.abs() < pelvis_fwd.x.abs() * 0.5),
        "chest counter-rotates against pelvis during walk: pelvis={pelvis_fwd:?} chest={chest_fwd:?}"
    );
}

#[test]
fn held_torch_in_right_and_left_hands_anchors_independent_moving_flames() {
    use crate::block::TORCH;
    use crate::tests::run_until_ready;
    let torch = ItemId::block(TORCH);
    let m = Motion::default();
    let mut right_boxes = Vec::new();
    let (_, right_flame) = view_hand::push_view_hand(&mut right_boxes, 0.0, 0.0, &m, torch);
    let mut left_boxes = Vec::new();
    let left_flame = view_hand::push_view_left_hand(&mut left_boxes, 0.0, 0.0, &m, torch, 0.0);
    let rf = right_flame.expect("right-hand torch reports a flame anchor");
    let lf = left_flame.expect("left-hand torch reports a flame anchor");
    assert!(rf.tip.x > 0.05 && lf.tip.x < -0.05, "right and left flames sit on their own sides: {rf:?} {lf:?}");
    assert!(rf.width > 0.005 && lf.width > 0.005);

    let mut g = Game::new(2024, 3);
    run_until_ready(&mut g);
    g.give(TORCH, 4);
    g.update(1.0 / 60.0);
    let slot = (0..9).find(|&i| g.slot_item(i) == TORCH).expect("torch in hotbar");
    g.select_slot(slot);
    g.update(1.0 / 60.0);
    assert_eq!(g.avatars.torch_flames.len(), 1, "right hand emits one live torch flame");
    assert!(g.fire_count() >= 1, "right-hand torch writes a fire emitter");

    g.swap_offhand();
    g.give(TORCH, 2);
    g.update(1.0 / 60.0);
    let slot2 = (0..9).find(|&i| g.slot_item(i) == TORCH).expect("second torch in hotbar");
    g.select_slot(slot2);
    g.update(1.0 / 60.0);
    assert_eq!(g.avatars.torch_flames.len(), 2, "dual-wielding emits two live torch flames");
    assert_ne!(g.avatars.torch_flames[0].seed, g.avatars.torch_flames[1].seed);
}

#[test]
fn automatic_grasp_synthesizes_shaft_edge_pinch_and_side_cradle_without_hardcoding() {
    use crate::avatars::grasp::{analyze_item, GraspKind};
    use crate::avatars::skeleton::{GRIP_ITEM, GRIP_PINCH, GRIP_TOOL};
    use crate::block::{BELT, FAST_BELT, LONG_POLE, POLE, STONE, STORAGE};

    for pole in [POLE, LONG_POLE] {
        let g = analyze_item(ItemId::block(pole), grip::VIEW_GROW, 1.0).expect("pole grasp");
        assert_eq!(g.kind, GraspKind::Shaft, "power pole must synthesize a closed cylindrical Shaft grip");
        assert_eq!(g.mode, GRIP_TOOL);
        assert!(g.curl >= 0.55 && g.curl <= 1.0);
    }
    for belt in [BELT, FAST_BELT] {
        let g = analyze_item(ItemId::block(belt), grip::VIEW_GROW, 1.0).expect("belt grasp");
        assert_eq!(g.kind, GraspKind::EdgePinch, "conveyor belt must synthesize an outer-rim EdgePinch");
        assert_eq!(g.mode, GRIP_PINCH);
        assert!(g.contact.x > 0.08, "right-hand pinch grabs the outer-right rim, never hiding behind the belt");
    }
    for block in [STORAGE, STONE] {
        let g = analyze_item(ItemId::block(block), grip::VIEW_GROW, 1.0).expect("block grasp");
        assert_eq!(g.kind, GraspKind::SideCradle, "chunky block must synthesize a flush SideCradle");
        assert_eq!(g.mode, GRIP_ITEM);
        assert!(g.contact.x > 0.10, "right hand presses flush on the outer-right side wall");
    }
    // Every single item in the catalog must yield a finite, valid grasp without panic.
    for id in (1..crate::item::ITEM_COUNT as u16).map(ItemId) {
        if let Some(g) = analyze_item(id, grip::VIEW_GROW, 1.0) {
            assert!(g.contact.x.is_finite() && g.contact.y.is_finite() && g.contact.z.is_finite());
            assert!(g.curl.is_finite());
        }
    }
}
