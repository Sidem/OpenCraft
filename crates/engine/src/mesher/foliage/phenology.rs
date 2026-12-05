//! Per-species yearly phenology keyframes (`SPECIES`), split from `season.rs` to stay within the module size budget.
//!
//! Each species owns one cyclic keyframe row over the year (`0.0` spring day 1, `0.25` summer, `0.50` autumn, `0.75`
//! winter), plus optional fallen-litter keyframes for deciduous / dry-season-shedding canopies. Evergreen species keep
//! `cover = 1.0` and `litter = NONE_LITTER` all year.

use super::season::SPECIES_COUNT;

#[derive(Clone, Copy)]
pub(super) struct CrownKey {
    pub t: f32,
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub mix: f32,
    pub cover: f32,
}

#[derive(Clone, Copy)]
pub(super) struct LitterKey {
    pub t: f32,
    /// Target RGB, or `[-1.0, 0.0, 0.0]` to draw the native texture (spring cherry blossom petals).
    pub col: [f32; 3],
    pub cover: f32,
}

pub(super) struct Phenology {
    /// Typical luminance of this species' base leaf texture, used so recolouring keeps natural brightness.
    pub mid_lum: f32,
    pub crown: &'static [CrownKey],
    pub litter: &'static [LitterKey],
}

const NONE_LITTER: &[LitterKey] = &[];
const fn ck(t: f32, a: [f32; 3], b: [f32; 3], mix: f32, cover: f32) -> CrownKey {
    CrownKey { t, a, b, mix, cover }
}
const fn lk(t: f32, col: [f32; 3], cover: f32) -> LitterKey {
    LitterKey { t, col, cover }
}

/// Per-species yearly phenology in `SPECIES_*` order.
pub(super) const SPECIES: [Phenology; SPECIES_COUNT] = [
    // 0: Oak (Quercus) — tender spring buds, deep summer green, late amber/russet/crimson autumn, late drop + light marcescence.
    Phenology {
        mid_lum: 0.34,
        crown: &[
            ck(0.00, [0.42, 0.62, 0.18], [0.34, 0.54, 0.16], 0.56, 0.62),
            ck(0.09, [0.34, 0.56, 0.18], [0.28, 0.50, 0.16], 0.22, 1.00),
            ck(0.22, [0.26, 0.44, 0.18], [0.24, 0.40, 0.17], 0.00, 1.00),
            ck(0.52, [0.26, 0.44, 0.18], [0.24, 0.40, 0.17], 0.00, 1.00),
            ck(0.60, [0.74, 0.46, 0.10], [0.56, 0.22, 0.08], 0.84, 1.00),
            ck(0.68, [0.64, 0.28, 0.09], [0.48, 0.16, 0.08], 0.95, 0.82),
            ck(0.77, [0.44, 0.26, 0.13], [0.36, 0.21, 0.11], 0.95, 0.07),
            ck(0.86, [0.42, 0.25, 0.13], [0.36, 0.21, 0.11], 0.95, 0.00),
            ck(0.95, [0.44, 0.64, 0.18], [0.36, 0.56, 0.16], 0.60, 0.00),
        ],
        litter: &[
            lk(0.00, [0.32, 0.18, 0.09], 0.00),
            lk(0.63, [0.48, 0.25, 0.08], 0.00),
            lk(0.75, [0.44, 0.20, 0.08], 0.95),
            lk(0.86, [0.32, 0.18, 0.09], 0.72),
            lk(0.95, [0.32, 0.18, 0.09], 0.00),
        ],
    },
    // 1: Birch (Betula) — early bright chartreuse buds, airy summer green, luminous golden-yellow autumn, early bare winter.
    Phenology {
        mid_lum: 0.38,
        crown: &[
            ck(0.00, [0.50, 0.72, 0.22], [0.42, 0.64, 0.20], 0.50, 0.72),
            ck(0.06, [0.40, 0.64, 0.22], [0.34, 0.58, 0.20], 0.20, 1.00),
            ck(0.18, [0.32, 0.52, 0.22], [0.28, 0.48, 0.20], 0.00, 1.00),
            ck(0.49, [0.32, 0.52, 0.22], [0.28, 0.48, 0.20], 0.00, 1.00),
            ck(0.56, [0.86, 0.72, 0.14], [0.76, 0.56, 0.10], 0.80, 1.00),
            ck(0.63, [0.90, 0.74, 0.13], [0.80, 0.52, 0.09], 0.96, 0.76),
            ck(0.72, [0.68, 0.48, 0.14], [0.56, 0.36, 0.12], 0.95, 0.00),
            ck(0.94, [0.50, 0.72, 0.22], [0.42, 0.64, 0.20], 0.52, 0.00),
        ],
        litter: &[
            lk(0.00, [0.50, 0.38, 0.10], 0.00),
            lk(0.58, [0.62, 0.48, 0.10], 0.00),
            lk(0.70, [0.58, 0.44, 0.10], 0.95),
            lk(0.84, [0.42, 0.32, 0.12], 0.62),
            lk(0.94, [0.42, 0.32, 0.12], 0.00),
        ],
    },
    // 2: Pine (Pinus) — evergreen conifer; never sheds, slightly fresher in spring, cooler/darker in winter.
    Phenology {
        mid_lum: 0.30,
        crown: &[
            ck(0.08, [0.24, 0.44, 0.22], [0.20, 0.38, 0.20], 0.18, 1.00),
            ck(0.25, [0.20, 0.36, 0.22], [0.18, 0.33, 0.20], 0.00, 1.00),
            ck(0.68, [0.20, 0.36, 0.22], [0.18, 0.33, 0.20], 0.00, 1.00),
            ck(0.84, [0.14, 0.27, 0.21], [0.12, 0.23, 0.18], 0.26, 1.00),
        ],
        litter: NONE_LITTER,
    },
    // 3: Cherry (Prunus serrulata) — spring pink sakura blossoms (native texture), glossy deep green summer,
    // fiery orange-crimson autumn, bare lenticel branches in winter; drops pink petals in late spring & red leaves in autumn.
    Phenology {
        mid_lum: 0.66,
        crown: &[
            ck(0.00, [0.88, 0.64, 0.74], [0.84, 0.56, 0.68], 0.00, 0.92),
            ck(0.03, [0.88, 0.64, 0.74], [0.84, 0.56, 0.68], 0.00, 1.00),
            ck(0.13, [0.88, 0.64, 0.74], [0.84, 0.56, 0.68], 0.00, 1.00),
            ck(0.18, [0.46, 0.35, 0.18], [0.30, 0.44, 0.17], 0.85, 1.00),
            ck(0.24, [0.18, 0.40, 0.15], [0.24, 0.47, 0.18], 1.00, 1.00),
            ck(0.50, [0.18, 0.40, 0.15], [0.24, 0.47, 0.18], 1.00, 1.00),
            ck(0.58, [0.82, 0.44, 0.10], [0.74, 0.24, 0.09], 1.00, 1.00),
            ck(0.65, [0.76, 0.26, 0.09], [0.60, 0.12, 0.10], 1.00, 0.76),
            ck(0.74, [0.56, 0.18, 0.10], [0.46, 0.14, 0.09], 1.00, 0.00),
            ck(0.94, [0.88, 0.64, 0.74], [0.84, 0.56, 0.68], 0.00, 0.00),
        ],
        litter: &[
            lk(0.06, [-1.0, 0.0, 0.0], 0.00),
            lk(0.14, [-1.0, 0.0, 0.0], 0.90),
            lk(0.22, [-1.0, 0.0, 0.0], 0.00),
            lk(0.60, [0.56, 0.18, 0.08], 0.00),
            lk(0.72, [0.52, 0.15, 0.08], 0.92),
            lk(0.85, [0.36, 0.14, 0.08], 0.60),
            lk(0.94, [0.36, 0.14, 0.08], 0.00),
        ],
    },
    // 4: Palm (Cocos) — tropical evergreen; steady glossy fronds all year.
    Phenology {
        mid_lum: 0.36,
        crown: &[
            ck(0.10, [0.36, 0.58, 0.20], [0.32, 0.52, 0.18], 0.10, 1.00),
            ck(0.32, [0.30, 0.48, 0.20], [0.28, 0.44, 0.18], 0.00, 1.00),
            ck(0.62, [0.30, 0.48, 0.20], [0.28, 0.44, 0.18], 0.00, 1.00),
            ck(0.82, [0.26, 0.43, 0.20], [0.24, 0.39, 0.18], 0.10, 1.00),
        ],
        litter: NONE_LITTER,
    },
    // 5: Baobab (Adansonia) — savanna dry-season deciduous; lush wet-season green, turns dry tan and drops bare.
    Phenology {
        mid_lum: 0.36,
        crown: &[
            ck(0.00, [0.38, 0.58, 0.20], [0.34, 0.52, 0.18], 0.34, 0.82),
            ck(0.06, [0.30, 0.48, 0.18], [0.28, 0.44, 0.18], 0.00, 1.00),
            ck(0.40, [0.30, 0.48, 0.18], [0.28, 0.44, 0.18], 0.00, 1.00),
            ck(0.48, [0.70, 0.54, 0.18], [0.58, 0.40, 0.15], 0.84, 0.84),
            ck(0.58, [0.56, 0.42, 0.18], [0.46, 0.34, 0.16], 0.92, 0.00),
            ck(0.92, [0.40, 0.60, 0.22], [0.34, 0.54, 0.20], 0.40, 0.00),
        ],
        litter: &[
            lk(0.00, [0.40, 0.30, 0.14], 0.00),
            lk(0.45, [0.48, 0.36, 0.14], 0.00),
            lk(0.58, [0.42, 0.32, 0.14], 0.86),
            lk(0.78, [0.35, 0.27, 0.14], 0.40),
            lk(0.90, [0.35, 0.27, 0.14], 0.00),
        ],
    },
    // 6: Acacia (Vachellia) — savanna semi-deciduous; full olive-green in wet season, thins to ~42% dusty khaki in dry season.
    Phenology {
        mid_lum: 0.35,
        crown: &[
            ck(0.00, [0.38, 0.56, 0.20], [0.34, 0.50, 0.18], 0.26, 0.88),
            ck(0.07, [0.30, 0.46, 0.18], [0.28, 0.42, 0.18], 0.00, 1.00),
            ck(0.42, [0.30, 0.46, 0.18], [0.28, 0.42, 0.18], 0.00, 1.00),
            ck(0.52, [0.56, 0.48, 0.20], [0.48, 0.40, 0.18], 0.55, 0.72),
            ck(0.64, [0.50, 0.44, 0.20], [0.44, 0.36, 0.18], 0.62, 0.42),
            ck(0.88, [0.50, 0.44, 0.20], [0.44, 0.36, 0.18], 0.62, 0.42),
            ck(0.94, [0.38, 0.56, 0.20], [0.34, 0.50, 0.18], 0.35, 0.58),
        ],
        litter: &[
            lk(0.00, [0.48, 0.40, 0.19], 0.00),
            lk(0.48, [0.52, 0.44, 0.20], 0.00),
            lk(0.62, [0.48, 0.40, 0.19], 0.45),
            lk(0.80, [0.44, 0.36, 0.18], 0.22),
            lk(0.92, [0.44, 0.36, 0.18], 0.00),
        ],
    },
    // 7: Redwood (Sequoia sempervirens) — coastal evergreen conifer; deep green year-round, subtly darker in winter.
    Phenology {
        mid_lum: 0.28,
        crown: &[
            ck(0.10, [0.20, 0.40, 0.20], [0.18, 0.36, 0.18], 0.14, 1.00),
            ck(0.25, [0.18, 0.34, 0.20], [0.16, 0.31, 0.18], 0.00, 1.00),
            ck(0.70, [0.18, 0.34, 0.20], [0.16, 0.31, 0.18], 0.00, 1.00),
            ck(0.85, [0.13, 0.26, 0.19], [0.11, 0.22, 0.17], 0.22, 1.00),
        ],
        litter: NONE_LITTER,
    },
    // 8: Eucalyptus — evergreen broadleaf; silvery blue-green year-round, slightly warmer sage in late summer.
    Phenology {
        mid_lum: 0.38,
        crown: &[
            ck(0.12, [0.30, 0.48, 0.42], [0.28, 0.44, 0.38], 0.10, 1.00),
            ck(0.45, [0.38, 0.48, 0.36], [0.34, 0.44, 0.34], 0.14, 1.00),
            ck(0.84, [0.26, 0.40, 0.38], [0.24, 0.36, 0.34], 0.16, 1.00),
        ],
        litter: NONE_LITTER,
    },
    // 9: Bamboo — evergreen woody grass; fresh emerald spring flush, muted winter olive tinge.
    Phenology {
        mid_lum: 0.38,
        crown: &[
            ck(0.08, [0.38, 0.62, 0.22], [0.34, 0.56, 0.20], 0.22, 1.00),
            ck(0.25, [0.32, 0.52, 0.22], [0.30, 0.48, 0.20], 0.00, 1.00),
            ck(0.62, [0.32, 0.52, 0.22], [0.30, 0.48, 0.20], 0.00, 1.00),
            ck(0.85, [0.32, 0.44, 0.22], [0.38, 0.44, 0.20], 0.22, 1.00),
        ],
        litter: NONE_LITTER,
    },
];
