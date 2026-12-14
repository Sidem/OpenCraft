//! Materials shared by hands and full avatars. Only canvas and leather have seams.
use super::rgb;
use crate::block::tex;

pub(super) fn pixel(layer: u16, x: i32, y: i32) -> [u8; 4] {
    let edge = x == 0 || x == 15 || y == 0 || y == 15;
    let weave = ((x * 7 + y * 13 + x * y * 3) % 9) as f64 * 0.006;
    let color = match layer {
        tex::AVATAR_SKIN => return rgb([218., 149., 101.], 0.98 + weave * 0.6),
        tex::AVATAR_IRIS => return rgb([31., 24., 23.], 1.),
        tex::LIP => return rgb([140., 69., 54.], 1.),
        tex::HAIR => return rgb([66., 39., 31.], 0.93 + weave * 2.),
        tex::LINEN => return rgb([255., 244., 218.], 0.97 + weave),
        tex::AVATAR_SUIT => [41., 124., 122.],
        tex::AVATAR_HELMET => [218., 103., 40.],
        tex::AVATAR_JOINT => [46., 41., 39.],
        tex::AVATAR_TRIM => return rgb([255., 197., 91.], 1.),
        tex::LEATHER => [125., 70., 42.],
        tex::DENIM => [45., 65., 82.],
        _ => [98., 58., 40.],
    };
    rgb(color, if edge { 0.87 } else { 0.96 + weave })
}
