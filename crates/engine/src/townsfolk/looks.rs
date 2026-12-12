//! How a townsperson looks (`townsfolk/mod.rs`), as data: skin and hair by person, clothes by town kind, so a harbour's
//! people tell apart from a forge's at a glance. To restyle a kind: its [`Style`] row. The packing in [`Look::flags`]
//! is read by `web/src/render/townsfolk-shaders.ts`.

use super::day::Resident;
use crate::math::mix32;
use crate::settlements::KINDS;

/// One town kind's clothes, as `0xRRGGBB`.
struct Style {
    coats: [u32; 4],
    legs: [u32; 3],
    accents: [u32; 3],
    /// 1 a straw hat, 2 a knitted cap.
    hat: u32,
    /// In a hundred: who wears the hat, and who a work apron.
    hats: u32,
    aprons: u32,
    stripes: bool,
}

const STYLES: [Style; KINDS.len()] = [
    // Harbour: navy, sea green and cream knits with stripes, knitted caps.
    Style {
        coats: [0x2f4a6b, 0x3f7480, 0xd9cfb8, 0x8c3b34],
        legs: [0x3b4250, 0x5a4a3a, 0x2c3440],
        accents: [0xe8e0cc, 0xc8563c, 0xd9a441],
        hat: 2,
        hats: 55,
        aprons: 10,
        stripes: true,
    },
    // River town: clay reds, ochre and reed green under straw hats.
    Style {
        coats: [0xa8553a, 0xc08a3e, 0x6f8050, 0xc9b48a],
        legs: [0x5c4632, 0x6b5a40, 0x4a4436],
        accents: [0xe9dcc0, 0x4f6d7a, 0x7a3b2e],
        hat: 1,
        hats: 60,
        aprons: 20,
        stripes: false,
    },
    // Highland workshop: heather, moss and slate wool with warm caps.
    Style {
        coats: [0x6a5878, 0x55694c, 0x5d6b78, 0xb7a988],
        legs: [0x44423f, 0x55493d, 0x3a4048],
        accents: [0xd9b65c, 0xc9d3d6, 0xa64b3c],
        hat: 2,
        hats: 50,
        aprons: 30,
        stripes: false,
    },
    // Basalt forge: soot, rust and ember under leather aprons.
    Style {
        coats: [0x4a4644, 0x8a4a2c, 0x6e6660, 0xb06a34],
        legs: [0x2e2c2c, 0x3f3631, 0x4b4038],
        accents: [0xe08a3a, 0xd9cdb8, 0x7a2f22],
        hat: 2,
        hats: 15,
        aprons: 65,
        stripes: false,
    },
];

/// What one person wears and looks like.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Look {
    pub coat: u32,
    pub legs: u32,
    pub accent: u32,
    /// Skin tone (bits 0-2), hair colour (3-5), hair style (6-7: short, long, bun, bald), hat (8-9), beard (10),
    /// apron (11), long skirt (12), stripes (13).
    pub flags: u32,
}

pub fn look(kind: u8, who: &Resident) -> Look {
    let style = &STYLES[kind as usize % STYLES.len()];
    let roll = |salt: u32, n: u32| mix32(who.seed ^ salt.wrapping_mul(0x9E37_79B1)) % n;
    let grown = !who.child;
    let hair = match roll(5, 12) {
        11 if grown => 3,
        k => k % 3,
    };
    let beard = grown && hair != 1 && hair != 2 && roll(6, 100) < 45;
    let skirt = !beard && hair != 3 && roll(7, 100) < 45;
    let hat = if hair != 2 && roll(8, 100) < style.hats { style.hat } else { 0 };
    let flags = roll(3, 6)
        | (roll(4, if grown { 6 } else { 5 }) << 3) // no grey children
        | (hair << 6)
        | (hat << 8)
        | (u32::from(beard) << 10)
        | (u32::from(grown && roll(9, 100) < style.aprons) << 11)
        | (u32::from(skirt) << 12)
        | (u32::from(style.stripes && roll(10, 2) == 0) << 13);
    Look {
        coat: style.coats[roll(0, 4) as usize],
        legs: style.legs[roll(1, 3) as usize],
        accent: style.accents[roll(2, 3) as usize],
        flags,
    }
}
