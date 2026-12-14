//! Worn gear shows on the surveyor where it is worn, in its tier's colours, and a bare surveyor carries nothing.

use super::*;
use crate::avatars::model::push_avatar_muzzle;
use crate::factory::INSTANCE_FLOATS;
use crate::item::{
    CRAFT_GLOVES, EXO_FRAME, HAULER_PACK_MK3, SERVO_BOOTS, TOOL_BELT_MK2, WORK_GLOVES_MK4, XRAY_GOGGLES,
};

const AT: Vec3 = Vec3::new(0.0, 0.0, -4.0);

fn draw_pitch(worn: [ItemId; SLOTS], pitch: f64, m: &Motion) -> Vec<f32> {
    let mut out = Vec::new();
    let mut skins = Vec::new();
    push_avatar_muzzle(
        &mut out,
        &mut skins,
        AT,
        0.0,
        pitch,
        m,
        &Outfit { hands: [ItemId::NONE; 2], worn },
        0xf0,
        &mut None,
        &mut Vec::new(),
    );
    out
}

fn draw(worn: [ItemId; SLOTS], m: &Motion) -> Vec<f32> {
    draw_pitch(worn, 0.0, m)
}

/// Boxes drawn with `layer` on any face.
fn with_layer(boxes: &[f32], layer: u16) -> Vec<&[f32]> {
    boxes.chunks_exact(INSTANCE_FLOATS).filter(|b| b[8..11].contains(&f32::from(layer))).collect()
}

fn dressed() -> [ItemId; SLOTS] {
    let mut worn = [ItemId::NONE; SLOTS];
    (worn[BACK], worn[BOOTS], worn[TORSO], worn[equipment::BELT]) =
        (HAULER_PACK_MK3, SPRING_BOOTS, EXO_FRAME, TOOL_BELT_MK2);
    (worn[JET], worn[GLOVES], worn[HEAD_SLOT]) = (JETPACK, WORK_GLOVES_MK4, XRAY_GOGGLES);
    worn
}

#[test]
fn every_worn_item_is_drawn_on_the_body_and_a_bare_surveyor_carries_no_pack() {
    let still = Motion::default();
    let bare = draw([ItemId::NONE; SLOTS], &still);
    let full = draw(dressed(), &still);
    assert!(
        with_layer(&bare, tex::AVATAR_PACK).len() <= 2,
        "only the hip pouches: the field pack belongs to a worn pack"
    );
    for slot in 0..SLOTS {
        let mut one = [ItemId::NONE; SLOTS];
        one[slot] = dressed()[slot];
        let more = draw(one, &still).len() - bare.len();
        assert!(more >= INSTANCE_FLOATS, "{} shows", equipment::SLOT_NAMES[slot]);
    }
    for b in full.chunks_exact(INSTANCE_FLOATS) {
        let (x, y, z) = (f64::from(b[0]) - AT.x, f64::from(b[1]) - AT.y, f64::from(b[2]) - AT.z);
        assert!(x.hypot(z) < 0.75 && (-0.05..2.2).contains(&y), "a part strays from the body: {x:.2} {y:.2} {z:.2}");
    }
    for tier in [2, 1, 3] {
        assert!(!with_layer(&full, tex::stripe(tier)).is_empty(), "the Mk{} stripe shows", tier + 1);
    }
}

#[test]
fn packs_sit_on_the_back_the_belt_in_front_and_a_thrusting_jetpack_flames_from_its_nozzles() {
    let still = Motion::default();
    let full = draw(dressed(), &still);
    let mean_z = |layer: u16| {
        let parts = with_layer(&full, layer);
        parts.iter().map(|b| f64::from(b[2]) - AT.z).sum::<f64>() / parts.len() as f64
    };
    assert!(mean_z(tex::stripe(2)) > 0.1, "the hauler's band is on the back (+z)");
    assert!(mean_z(tex::stripe(1)) < -0.1, "the tool belt's band is in front (-z)");
    let flying = Motion { thrust: 1.0, ..Default::default() };
    assert!(!with_layer(&draw(dressed(), &flying), tex::LAMP_YELLOW).is_empty(), "the jetpack flames");
    let mut no_flight = dressed();
    no_flight[JET] = ItemId::NONE;
    assert!(with_layer(&draw(no_flight, &flying), tex::LAMP_YELLOW).is_empty(), "no pack, no flame");
}

#[test]
fn backpack_and_hoverpack_integrate_at_chest_height_with_outboard_fans() {
    let still = Motion::default();
    let mut combo = [ItemId::NONE; SLOTS];
    combo[BACK] = HAULER_PACK_MK3;
    combo[JET] = HOVER_PACK;
    let boxes = draw(combo, &still);

    let pack_band = with_layer(&boxes, tex::stripe(2));
    assert!(!pack_band.is_empty(), "hauler pack tier band shows alongside hover pack");
    let pack_y = f64::from(pack_band[0][1]) - AT.y;
    assert!(
        pack_y > 1.15 && pack_y < 1.32,
        "hauler pack stays on the upper back, not dropped below waist: {pack_y:.3}"
    );

    // Hover pack white core docks flush onto the rear of the pack at the same back height.
    let cores = with_layer(&boxes, tex::PLASTIC);
    assert_eq!(cores.len(), 1, "hover pack power core shows");
    let core_y = f64::from(cores[0][1]) - AT.y;
    let core_z = f64::from(cores[0][2]) - AT.z;
    assert!(
        (core_y - pack_y).abs() < 0.12,
        "hover core aligns vertically with pack: core={core_y:.3} pack={pack_y:.3}"
    );
    assert!(core_z > 0.25 && core_z < 0.36, "hover core docks flush onto the pack back: z={core_z:.3}");

    // Twin ducted lift fans flank cleanly outside the backpack at upper-back height.
    let blue = with_layer(&boxes, tex::LAMP_BLUE);
    let fans: Vec<_> = blue.iter().filter(|b| (f64::from(b[0]) - AT.x).abs() > 0.22).collect();
    assert_eq!(fans.len(), 2, "two outboard hover fan rims flank the backpack");
    for f in &fans {
        let fy = f64::from(f[1]) - AT.y;
        assert!(
            (fy - pack_y).abs() < 0.14,
            "hover fan sits alongside pack, not above it: fan={fy:.3} pack={pack_y:.3}"
        );
    }

    let hovering = Motion { thrust: 1.0, ..Default::default() };
    assert!(with_layer(&draw(combo, &hovering), tex::LAMP_BLUE).len() > blue.len(), "hover fans emit blue lift plumes");
}

#[test]
fn backpack_and_jetpack_share_the_upper_back_with_side_mounted_tanks() {
    let still = Motion::default();
    let mut combo = [ItemId::NONE; SLOTS];
    combo[BACK] = HAULER_PACK_MK3;
    combo[JET] = JETPACK;
    let boxes = draw(combo, &still);

    let pack_band = with_layer(&boxes, tex::stripe(2));
    let pack_y = f64::from(pack_band[0][1]) - AT.y;
    assert!(pack_y > 1.15, "hauler pack stays on the upper back with a jetpack: {pack_y:.3}");

    let ember_rings = with_layer(&boxes, tex::MAT_EMBER);
    assert_eq!(ember_rings.len(), 2, "twin side-mounted jetpack tanks flank the pack");
    for r in &ember_rings {
        let rx = (f64::from(r[0]) - AT.x).abs();
        let ry = f64::from(r[1]) - AT.y;
        assert!(rx > 0.17 && rx < 0.25, "jetpack tank sits cleanly outboard of the pack frame: x={rx:.3}");
        assert!((ry - pack_y).abs() < 0.15, "jetpack tank aligns with the pack: ry={ry:.3} pack={pack_y:.3}");
    }
}

#[test]
fn headlamp_mounts_on_the_hard_hat_and_xray_goggles_sit_under_the_brim_over_the_eyes() {
    let still = Motion::default();
    let mut lamp_worn = [ItemId::NONE; SLOTS];
    lamp_worn[HEAD_SLOT] = HEADLAMP;
    let lamp_boxes = draw(lamp_worn, &still);
    let lamp_lens = with_layer(&lamp_boxes, tex::LAMP);
    assert_eq!(lamp_lens.len(), 1, "headlamp warm lens shows");
    let lamp_y = f64::from(lamp_lens[0][1]) - AT.y;
    let lamp_z = f64::from(lamp_lens[0][2]) - AT.z;
    assert!(lamp_y > 1.69 && lamp_y < 1.78, "headlamp mounts above the hard hat brim: y={lamp_y:.3}");
    assert!(lamp_z < -0.14 && lamp_z > -0.19, "headlamp sits flush on the hard hat front: z={lamp_z:.3}");

    let mut gog_worn = [ItemId::NONE; SLOTS];
    gog_worn[HEAD_SLOT] = XRAY_GOGGLES;
    let gog_boxes = draw(gog_worn, &still);
    let gog_lenses = with_layer(&gog_boxes, tex::LAMP_BLUE);
    assert_eq!(gog_lenses.len(), 2, "x-ray goggles show both cyan lenses");
    let gog_y = f64::from(gog_lenses[0][1]) - AT.y;
    let gog_z = f64::from(gog_lenses[0][2]) - AT.z;
    assert!(gog_y > 1.60 && gog_y < 1.68, "goggles sit at eye level under the hard hat brim: y={gog_y:.3}");
    assert!(gog_z < -0.11 && gog_z > -0.15, "goggles sit flush on the brow: z={gog_z:.3}");

    // Looking up tilts the headlamp backward and upward with the head bone.
    let up_boxes = draw_pitch(lamp_worn, 0.5, &still);
    let up_z = f64::from(with_layer(&up_boxes, tex::LAMP)[0][2]) - AT.z;
    assert!(up_z > lamp_z + 0.04, "headlamp pitches with the head bone: {lamp_z:.3} -> {up_z:.3}");
}

#[test]
fn servo_boots_craft_gloves_and_exo_frame_show_their_signature_details() {
    let still = Motion::default();
    let mut worn = [ItemId::NONE; SLOTS];
    worn[BOOTS] = SERVO_BOOTS;
    worn[GLOVES] = CRAFT_GLOVES;
    worn[TORSO] = EXO_FRAME;
    let boxes = draw(worn, &still);
    // Servo boots (2 ankle lights) + Mk5 craft gloves (2 dorsal nodes) + exo frame (1 power bar) = 5 blue lights.
    assert_eq!(with_layer(&boxes, tex::LAMP_BLUE).len(), 5, "servo boots, craft gloves and exo frame lights all show");
    // Teal knee servos on thighs + teal boot cuffs on shins = 4 aether parts.
    assert_eq!(with_layer(&boxes, tex::MAT_AETHER).len(), 4, "exo knee servos and servo boot cuffs all show");
}
