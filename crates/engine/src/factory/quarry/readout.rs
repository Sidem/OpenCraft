//! A quarry's readouts (presentation of core state, read only): its status line and tone, the machine panel, the
//! deposits it uncovered, and the HUD card when aimed at. To show another figure: add it to `card`.

use super::super::describe::{fmt_int, hud_bar, hud_items, hud_stats, hud_status};
use super::super::panel::{Panel, ROLE_OUTPUT};
use super::super::power::{FULL_SPEED, NOT_WIRED};
use super::super::switch::SWITCHED_OFF;
use super::super::Factory;
use super::{Quarry, QuarryMode, QuarryStatus};
use crate::block::{self, QUARRY};
use crate::deposits::DepositKey;
use crate::item::ItemId;

impl Quarry {
    /// The tone of what it is doing, for a status pill: "ok", "warn" (slowed or waiting), "err" (no power) or "off".
    pub fn tone(&self) -> &'static str {
        match self.status {
            QuarryStatus::Paused => "off",
            QuarryStatus::Done => "ok",
            QuarryStatus::OutputFull | QuarryStatus::Flooded => "warn",
            QuarryStatus::NoPower => "err",
            QuarryStatus::Digging if self.speed < FULL_SPEED => "warn",
            QuarryStatus::Digging => "ok",
        }
    }

    /// What it is doing, in a line.
    pub fn status_text(&self, f: &Factory) -> String {
        match self.status {
            QuarryStatus::Digging => "Digging".to_string(),
            QuarryStatus::OutputFull => "Output full: put a belt leading away, or a box, next to it".to_string(),
            QuarryStatus::NoPower => {
                let me = f.quarries.iter().position(|q| q.pos == self.pos);
                let pole = me.and_then(|i| f.power.quarry_pole.get(i).copied()).flatten();
                match pole {
                    Some(_) => f.power.grid_line(pole),
                    None => NOT_WIRED.to_string(),
                }
            }
            QuarryStatus::Flooded => "Flooded: pump the water out of the pit".to_string(),
            QuarryStatus::Paused => "Paused".to_string(),
            QuarryStatus::Done => "Finished: every block it can dig is dug".to_string(),
        }
    }

    /// One line per deposit it uncovered ("Iron vein exposed at y 41").
    pub fn found_lines(&self) -> Vec<String> {
        let label = |k: &DepositKey| format!("{} {}", block::ore_label(k.ore), k.tier.name());
        self.found.iter().map(|(k, y)| format!("{} exposed at y {y}", label(k))).collect()
    }

    /// The panel: status, the dig progress of the current block, and the output buffer.
    pub fn panel(&self, f: &Factory) -> Panel {
        Panel {
            block: QUARRY,
            recipe: None,
            choosable: false,
            progress: self.progress / self.stats().dig_ticks,
            fire: 0,
            slots: self.out.slots.iter().map(|&s| (ROLE_OUTPUT, s)).collect(),
            status: self.status_text(f),
            filter: None,
        }
    }

    /// The HUD card when aimed at: status pill, layer progress bar, stat chips, uncovered ore, and held drops.
    pub(super) fn card(&self) -> String {
        let (layer, layers) = self.layer();
        let dig = self.dig_box();
        let text = match self.status {
            QuarryStatus::Paused => SWITCHED_OFF,
            QuarryStatus::Done => "Finished",
            QuarryStatus::OutputFull => "Output full",
            QuarryStatus::Flooded => "Flooded · pump water out",
            QuarryStatus::NoPower => "No power",
            QuarryStatus::Digging => "Digging",
        };
        let tone = self.tone();
        let mut lines = vec![
            hud_status(tone, text),
            hud_bar("Layer", u64::from(layer), u64::from(layers.max(1)), &format!("{layer} / {layers}"), "accent"),
        ];
        let span = if self.mode == QuarryMode::Hillside {
            format!("{} · {}×{} · to y {}", self.mode.label(), dig.width, dig.width, dig.top)
        } else {
            format!("{} · {}×{} · to y {}", self.mode.label(), dig.width, dig.width, dig.bottom)
        };
        let chips = vec![span, format!("{} kW", self.stats().power), format!("{} dug", fmt_int(self.dug as u64))];
        lines.extend(hud_stats(&chips));
        lines.extend(self.found_lines());
        let held: Vec<(ItemId, u32)> = self.out.contents().iter().map(|s| (s.item, s.count)).collect();
        lines.extend(hud_items("Out", &held));
        lines.push("\tRMB=Open".to_string());
        lines.join("\n")
    }
}
