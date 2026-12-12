//! Building blocks for item models: `Build` puts parts and shapes together into one const assembly, round bodies are
//! real ones (`cylinder`, `frustum` and `oval` upright, `bar_x`, `cone_x` and `flank` lying along x), things that bulge
//! are a few of them end to end (`egg`, `plump`, `sack`), and heaps come from a fixed set of lumps (`pile`).
//! A band or hoop is a part between two others, drawn in order, never a wider body over a whole one: the icon has no
//! depth test and would show it as a board or a disc. All sizes are fractions of the item cube, y up.

use super::{turned, Axis, Form, Part};
use crate::block::tex;

/// An unused slot while an assembly is filled in.
pub(super) const EMPTY: Part = turned([0.0; 3], [0.0; 3], 0.0, 0);

/// A const assembly of exactly `N` parts, filled in drawing order (back to front for the icon):
/// `Build::new().with(part).all(shape).done()`.
pub(super) struct Build<const N: usize> {
    parts: [Part; N],
    len: usize,
}

impl<const N: usize> Build<N> {
    pub(super) const fn new() -> Self {
        Build { parts: [EMPTY; N], len: 0 }
    }

    pub(super) const fn with(mut self, p: Part) -> Self {
        self.parts[self.len] = p;
        self.len += 1;
        self
    }

    pub(super) const fn all<const M: usize>(mut self, shape: [Part; M]) -> Self {
        let mut i = 0;
        while i < M {
            self.parts[self.len] = shape[i];
            self.len += 1;
            i += 1;
        }
        self
    }

    /// The parts; fails to compile unless all `N` were filled.
    pub(super) const fn done(self) -> [Part; N] {
        assert!(self.len == N, "an item model's part count does not match its parts");
        self.parts
    }
}

/// A box with `top` on its top and bottom and `side` round it (a board's print, a screen's bezel).
pub(super) const fn faced(c: [f32; 3], size: [f32; 3], top: u16, side: u16) -> Part {
    Part { center: c, size, yaw: 0.0, tex: [top, side, top], form: Form::Box }
}

/// A round upright body of diameter `d` and height `h` centred at `c` (a drum, a disc, a coin).
pub(super) const fn cylinder(c: [f32; 3], d: f32, h: f32, layer: u16) -> Part {
    frustum(c, d, h, 1.0, layer)
}

/// An upright cone's frustum `d` across its foot and `top` times that across its top (a nozzle, a nose cone).
pub(super) const fn frustum(c: [f32; 3], d: f32, h: f32, top: f32, layer: u16) -> Part {
    Part { center: c, size: [d, h, d], yaw: 0.0, tex: [layer; 3], form: Form::Round(Axis::Up, top) }
}

/// A round bar of diameter `d` and length `len` lying along x (motors, rods, a boule).
pub(super) const fn bar_x(c: [f32; 3], len: f32, d: f32, layer: u16) -> Part {
    cone_x(c, len, d, 1.0, layer)
}

/// A round body lying along x, `d` across its -x end and `end` times that across its +x end (a boule's shoulder).
pub(super) const fn cone_x(c: [f32; 3], len: f32, d: f32, end: f32, layer: u16) -> Part {
    Part { center: c, size: [len, d, d], yaw: 0.0, tex: [layer; 3], form: Form::Round(Axis::X, end) }
}

/// A round body lying along its own x, turned by `yaw`, its width across (z) and height apart: a fish's flank, a ham.
pub(super) const fn flank(c: [f32; 3], size: [f32; 3], end: f32, yaw: f32, layer: u16) -> Part {
    Part { center: c, size, yaw, tex: [layer; 3], form: Form::Round(Axis::X, end) }
}

/// An upright round body with an oval foot `size[0]` by `size[2]` (a steak, a loaf), `top` times as wide at its top.
pub(super) const fn oval(c: [f32; 3], size: [f32; 3], top: f32, layer: u16) -> Part {
    Part { center: c, size, yaw: 0.0, tex: [layer; 3], form: Form::Round(Axis::Up, top) }
}

/// An egg standing in a cup, `d` across and `h` of it showing above `foot`: a full belly rounding to its narrow end.
pub(super) const fn egg(foot: [f32; 3], d: f32, h: f32, layer: u16) -> [Part; 3] {
    let [x, y, z] = foot;
    [
        frustum([x, y + h * 0.22, z], d, h * 0.44, 0.92, layer),
        frustum([x, y + h * 0.60, z], d * 0.92, h * 0.32, 0.70, layer),
        frustum([x, y + h * 0.88, z], d * 0.644, h * 0.24, 0.35, layer),
    ]
}

/// A plump body lying along its own x, `len` long and `d` across, turned by `yaw` (its cosine and sine in `turn`):
/// rounded towards both ends (a potato, a bean, a bird's breast).
pub(super) const fn plump(c: [f32; 3], len: f32, d: f32, yaw: f32, turn: (f32, f32), layer: u16) -> [Part; 4] {
    let (cos, sin) = turn;
    let [x, y, z] = c;
    let (out, inn) = (len * 0.39, len * 0.14);
    let (end, mid) = ([len * 0.22, d * 0.5, d * 0.5], [len * 0.28, d * 0.86, d * 0.86]);
    [
        flank([x - out * cos, y, z - out * sin], end, 1.72, yaw, layer),
        flank([x - inn * cos, y, z - inn * sin], mid, 1.16, yaw, layer),
        flank([x + inn * cos, y, z + inn * sin], [mid[0], d, d], 0.86, yaw, layer),
        flank([x + out * cos, y, z + out * sin], [end[0], d * 0.86, d * 0.86], 0.58, yaw, layer),
    ]
}

/// A filled cloth sack standing on `foot`, `d` across and `h` high: a full belly with a band printed in `print`, drawn
/// in and tied at the neck, its mouth flaring above the cord.
pub(super) const fn sack(foot: [f32; 3], d: f32, h: f32, cloth: u16, print: u16) -> [Part; 7] {
    let [x, y, z] = foot;
    [
        frustum([x, y + h * 0.07, z], d * 0.84, h * 0.14, 1.16, cloth),
        frustum([x, y + h * 0.21, z], d * 0.97, h * 0.14, 1.03, cloth),
        cylinder([x, y + h * 0.37, z], d * 1.01, h * 0.18, print),
        frustum([x, y + h * 0.53, z], d, h * 0.14, 0.92, cloth),
        frustum([x, y + h * 0.70, z], d * 0.92, h * 0.20, 0.34, cloth),
        cylinder([x, y + h * 0.83, z], d * 0.30, h * 0.06, tex::HANDLE),
        frustum([x, y + h * 0.93, z], d * 0.26, h * 0.14, 1.9, cloth),
    ]
}

/// An open cloth sack standing on `foot`, `d` across and `h` high: a straight body with a band in `fill`, its rim rolled
/// down round a heap of what is in it.
pub(super) const fn open_sack(foot: [f32; 3], d: f32, h: f32, cloth: u16, fill: u16) -> [Part; 6] {
    let [x, y, z] = foot;
    [
        frustum([x, y + h * 0.12, z], d * 0.86, h * 0.24, 1.14, cloth),
        cylinder([x, y + h * 0.36, z], d * 0.98, h * 0.24, fill),
        frustum([x, y + h * 0.60, z], d * 0.98, h * 0.24, 1.0, cloth),
        cylinder([x, y + h * 0.77, z], d * 1.10, h * 0.14, cloth),
        frustum([x, y + h * 0.88, z], d * 0.90, h * 0.12, 0.66, fill),
        frustum([x, y + h * 0.97, z], d * 0.56, h * 0.08, 0.45, fill),
    ]
}

/// Lumps of a heap 0.4 high (centre x, y, z, size x, y, z, turn), back to front and bottom up for the icon.
const LUMPS: [[f32; 7]; 8] = [
    [-0.15, -0.12, -0.14, 0.22, 0.16, 0.2, 0.3],
    [0.12, -0.13, -0.16, 0.2, 0.14, 0.18, 1.1],
    [-0.2, -0.13, 0.08, 0.18, 0.14, 0.2, 0.7],
    [0.0, -0.08, 0.0, 0.26, 0.24, 0.24, 0.5],
    [0.18, -0.13, 0.06, 0.18, 0.14, 0.16, 0.2],
    [-0.04, 0.1, -0.03, 0.18, 0.2, 0.17, 1.3],
    [0.06, -0.14, 0.18, 0.2, 0.12, 0.16, 0.9],
    [-0.12, -0.15, 0.2, 0.14, 0.1, 0.12, 0.4],
];

/// A heap of rough lumps of one material, 0.4 high (crushed and washed ore, sulfur, quicklime).
pub(super) const fn pile(layer: u16) -> [Part; 8] {
    let mut out = [EMPTY; 8];
    let mut i = 0;
    while i < 8 {
        let l = LUMPS[i];
        out[i] = turned([l[0], l[1], l[2]], [l[3], l[4], l[5]], l[6], layer);
        i += 1;
    }
    out
}
