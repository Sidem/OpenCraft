//! A field's card (`FARM-FACE`, the shape is `food/card.rs`): the crop and its stage, one Fertility bar (the scarcest of
//! nitrogen, phosphorus and potassium, the nutrient that caps the yield: Liebig), the harvest it is heading for, and
//! N, P, K, moisture, light and shelter as the detail. Untouched wild cells beside a ruin read as a ripe wild crop.
//!
//! Invariants: reads only. To show another field fact: a chip in `detail`.

use super::{Farms, FieldStatus, Limiting};
use crate::food::card::SourceCard;
use crate::item::STRAW;
use crate::math::IVec3;
use crate::world::World;

impl Farms {
    /// The card for a targeted `FARMLAND` block at `pos`, including untouched wild ruin cells.
    pub fn card_at(&self, world: &World, pos: IVec3, tick: u64) -> SourceCard {
        let fallow = || SourceCard {
            state: "Fallow".to_string(),
            tone: "off",
            health: "Fertility",
            pct: None,
            yields: Vec::new(),
            detail: Vec::new(),
            action: Some("Sow a crop"),
        };
        let Some(f) = self.field_at(pos) else {
            if self.is_warm_starter_ready(pos) {
                return SourceCard {
                    detail: vec!["Warm starter bed · first replanting ~10 min".to_string()],
                    ..fallow()
                };
            }
            let Some(crop) = world.generator().wild_crop_at(pos) else { return fallow() };
            let (seed, straw) = super::wild_yield(crop);
            let mut yields = vec![(crop.spec().item, seed)];
            yields.extend((straw > 0).then_some((STRAW, straw)));
            return SourceCard {
                state: format!("Wild {} · Ripe", crop.spec().name),
                tone: "ok",
                health: "Fertility",
                pct: Some(100),
                yields,
                detail: Vec::new(),
                action: Some("Harvest"),
            };
        };
        let (n, p, k, limit) = f.soil_bars();
        let fertility = u32::from(n.min(p).min(k));
        let mut detail = vec![format!("N {n}%"), format!("P {p}%"), format!("K {k}%")];
        let short = match limit {
            Limiting::Nitrogen => Some("N"),
            Limiting::Phosphorus => Some("P"),
            Limiting::Potassium => Some("K"),
            Limiting::Climate | Limiting::Legume => None,
        };
        detail.extend(short.map(|s| format!("Short of {s}")));
        detail.push(format!("Moisture {}%", f.moisture / 10));
        detail.push(format!("Light {}%{}", f.effective_light() / 10, if f.grow_lit { " LED" } else { "" }));
        if f.enclosed {
            let kind = if f.glass_permille > 0 { "Greenhouse" } else { "Indoor" };
            detail.push(format!("{kind} +{}°C", f.temp_boost_tenths() / 10));
        } else if f.heat_tenths > 0 {
            detail.push(format!("Heated +{}°C", f.heat_tenths / 10));
        }
        if f.starter_warm {
            detail.push("Warm starter bed".to_string());
        } else if f.crop.is_none() && self.is_warm_starter_ready(pos) {
            detail.push("Warm starter bed · first replanting ~10 min".to_string());
        }
        if matches!(f.status, FieldStatus::Waiting | FieldStatus::Growing) && f.ripe_tick > tick {
            let rem = f.ripe_tick - tick;
            let mins = rem.div_ceil(3_600).max(1);
            let label = if rem >= crate::daytime::DAY_TICKS {
                format!("~{}d left", rem.div_ceil(crate::daytime::DAY_TICKS))
            } else {
                format!("~{mins} min left")
            };
            detail.push(label);
        }
        detail.push(format!("{} {}", f.cells, if f.cells == 1 { "cell" } else { "cells" }));
        let Some(crop) = f.crop else {
            return SourceCard { pct: Some(fertility), detail, ..fallow() };
        };
        let name = crop.spec().name;
        let (state, tone) = match f.status {
            FieldStatus::Waiting if f.active_start_tick == 0 => (format!("{name} · Too cold or shaded"), "warn"),
            FieldStatus::Waiting => (format!("{name} · Waiting for spring"), "info"),
            FieldStatus::Growing => {
                let pct = (f.growth_progress(tick) * 100.0) as u32;
                let frost = f.frost_tick > 0;
                (
                    format!("{name} · {pct}%{}", if frost { " · Frost risk" } else { "" }),
                    if frost { "warn" } else { "ok" },
                )
            }
            FieldStatus::Ripe => (format!("{name} · Ripe"), "ok"),
            FieldStatus::Frosted => (format!("{name} · Frosted"), "err"),
            FieldStatus::Fallow => ("Fallow".to_string(), "off"),
        };
        let mut yields = Vec::new();
        if let Some((_, main, straw)) = f.expected_yield() {
            yields.push((crop.spec().item, main));
            yields.extend((straw > 0).then_some((STRAW, straw)));
        }
        let action = match f.status {
            FieldStatus::Ripe => Some("Harvest"),
            FieldStatus::Frosted => Some("Clear"),
            _ => None,
        };
        SourceCard { state, tone, health: "Fertility", pct: Some(fertility), yields, detail, action }
    }
}
