//! JavaScript-facing getters and actions for player food, starter supplies, hunger, reserve, and home shelter
//! (`MEAL-STOVE`, `HOME-START`, `HUNGER`, `HOME-REST`).

use wasm_bindgen::prelude::*;

use crate::action::Action;
use crate::food::MAX_SATIETY;
use crate::ghost_mode::push_box;
use crate::item::ItemId;
use crate::math::IVec3;
use crate::rest::{
    adjacent_meal_boxes, nearest_food_hint, preview_box_refill, shelter::check_shelter_loaded, wake_preview, WakeTarget,
};
use crate::Game;

/// Amber highlight colour for missing shelter roof/wall preview cells.
const SHELTER_AMBER: i32 = 0xf59e0b;

#[wasm_bindgen]
impl Game {
    /// Whether `item_id` is an explicitly whitelisted ready-to-eat player food (`MEAL-STOVE`).
    pub fn is_player_food(&self, item_id: u16) -> bool {
        crate::food::is_edible(ItemId(item_id))
    }

    /// Satiety ticks restored by eating one `item_id` (`0` if not edible).
    pub fn player_food_ticks(&self, item_id: u16) -> u32 {
        crate::food::satiety_ticks(ItemId(item_id))
    }

    /// Whether `item_id` is a plantable crop whose last 1 item in the local player's inventory is sprout-marked
    /// (protected from bulk stove insertion by default).
    pub fn is_last_seed(&self, item_id: u16) -> bool {
        let item = ItemId(item_id);
        crate::farm::crop_of_item(item).is_some() && self.inventory().count(item) == 1
    }

    /// Count of unclaimed first-entry food supplies waiting for the local player (`HOME-START`, full-inventory overflow).
    pub fn pending_starter_count(&self) -> u32 {
        let Some(core) = self.sim.player(self.local) else { return 0 };
        let id_key = crate::food::identity_key(self.local, core.key);
        self.sim.starter_grants.pending_count(id_key)
    }

    /// Queues claiming any pending first-entry food supplies that now fit in the local player's inventory.
    pub fn claim_starter(&mut self) {
        self.act(Action::ClaimStarter);
    }

    /// Local player hunger state:
    /// `[satiety, max_satiety, reserve_item, reserve_count, auto_eat, draining, low_warn, projected_minutes, fed_bonus_pct, hungry_minutes]`.
    pub fn hunger_state(&self) -> Vec<u32> {
        let Some(core) = self.sim.player(self.local) else {
            return vec![MAX_SATIETY, MAX_SATIETY, 0, 0, 1, 0, 0, MAX_SATIETY / 3_600, 0, 0];
        };
        let h = &core.hunger;
        let draining = self.sim.hunger_draining();
        let low_warn = draining && h.is_low_warning();
        let proj_min = (h.projected_ticks() / 3_600) as u32;
        let fed_pct = self.sim.fed_hand_bonus(self.local) / 10;
        let hungry_min = (h.hungry_ticks / 3_600) as u32;
        vec![
            h.satiety,
            MAX_SATIETY,
            if h.reserve.is_empty() { 0 } else { u32::from(h.reserve.item.0) },
            h.reserve.count,
            u32::from(h.auto_eat),
            u32::from(draining),
            u32::from(low_warn),
            proj_min,
            fed_pct,
            hungry_min,
        ]
    }

    /// Quiet nearest available food source hint when hungry or low on satiety.
    pub fn nearest_food_hint(&self) -> String {
        let from = self.body().pos.floor();
        nearest_food_hint(&self.sim, self.local, from)
    }

    /// Ticks of satiety that would be wasted if manually eating from inventory `slot` (`u16::MAX` = reserve).
    pub fn eat_waste_ticks(&self, slot: u16) -> u32 {
        let Some(core) = self.sim.player(self.local) else { return 0 };
        let item = if slot == u16::MAX {
            core.hunger.reserve.item
        } else {
            core.inventory.slots.get(usize::from(slot)).map_or(ItemId::NONE, |s| s.item)
        };
        core.hunger.manual_waste(item)
    }

    /// Queues eating one meal from inventory `slot` (`u16::MAX` = reserve).
    pub fn eat_meal(&mut self, slot: u16, allow_waste: bool) {
        self.act(Action::Eat { slot, allow_waste });
    }

    /// Queues packing `count` meals from `slot` into reserve (or unpacking from reserve when `slot == u16::MAX`).
    pub fn pack_meal(&mut self, slot: u16, count: u32) {
        self.act(Action::PackMeal { slot, count });
    }

    /// Inventory-screen click on the meal slot (`FOOD-RETUNE`): puts a ready-to-eat cursor stack in, or picks the
    /// reserve up onto an empty cursor (next tick).
    pub fn click_meal_slot(&mut self) {
        self.act(Action::PackMeal { slot: crate::food::hunger::MEAL_SLOT_CLICK, count: 0 });
    }

    /// Queues toggling automatic eating from the packed-meal reserve.
    pub fn toggle_auto_eat(&mut self, on: bool) {
        self.act(Action::ToggleAutoEat { on });
    }

    /// Shelter state of the bed at `(x, y, z)`: `[sheltered, in_town, has_roof, windbreaks, adjacent_box_count, is_home]`.
    pub fn bed_shelter_state(&self, x: i32, y: i32, z: i32) -> Vec<u32> {
        let pos = IVec3::new(x, y, z);
        let st = check_shelter_loaded(&self.sim, pos);
        let boxes = adjacent_meal_boxes(&self.sim, pos);
        let is_home = self.sim.player(self.local).is_some_and(|c| c.hunger.home == Some(pos));
        vec![
            u32::from(st.sheltered),
            u32::from(st.in_town),
            u32::from(st.has_roof),
            u32::from(st.windbreaks),
            boxes.len() as u32,
            u32::from(is_home),
        ]
    }

    /// Sets the sheltered bed at `(bx, by, bz)` as home, optionally binding an adjacent meal box `(mx, my, mz)`.
    #[allow(clippy::too_many_arguments)]
    pub fn set_home_bed(&mut self, bx: i32, by: i32, bz: i32, has_box: bool, mx: i32, my: i32, mz: i32) {
        self.act(Action::SetHome { bed: IVec3::new(bx, by, bz), meal_box: has_box.then_some(IVec3::new(mx, my, mz)) });
    }

    /// Refills the local player's meal reserve from the designated adjacent box `(mx, my, mz)` beside `(bx, by, bz)`.
    pub fn refill_reserve(&mut self, bx: i32, by: i32, bz: i32, mx: i32, my: i32, mz: i32) {
        self.act(Action::RefillReserve { bed: IVec3::new(bx, by, bz), box_pos: IVec3::new(mx, my, mz) });
    }

    /// Selects an optional wake target (`0=Manual, 1=Dawn, 2=Noon, 3=NextHarvest`).
    pub fn set_wake_target(&mut self, target: u8) {
        self.act(Action::SetWake { target });
    }

    /// Wake preview for `target`: `[ticks_to_wake, reserve_after, satiety_after, capped_by_hunger]`.
    pub fn wake_preview_state(&self, target: u8) -> Vec<u32> {
        let t = WakeTarget::from_u8(target).unwrap_or(WakeTarget::None);
        let p = wake_preview(&self.sim, self.local, t);
        vec![
            p.ticks_to_wake.min(u64::from(u32::MAX)) as u32,
            p.reserve_after,
            p.satiety_after,
            u32::from(p.capped_by_hunger),
        ]
    }

    /// Home bed coordinates `[x, y, z]`, or empty if no home is set.
    pub fn home_bed(&self) -> Vec<i32> {
        self.sim.player(self.local).and_then(|c| c.hunger.home).map_or_else(Vec::new, |p| vec![p.x, p.y, p.z])
    }

    /// Water channel preview for a dry farmland tile (`FARM-SCALE`): `[existing_water, cx, cy, cz, wx0, wy0, wz0, ...]`.
    pub fn water_channel_preview(&mut self, x: i32, y: i32, z: i32) -> Vec<i32> {
        let Some(p) = crate::farm::preview_water_channel(&mut self.sim.world, IVec3::new(x, y, z)) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(4 + p.wetted_cells.len() * 3);
        out.extend_from_slice(&[i32::from(p.existing_water), p.channel.x, p.channel.y, p.channel.z]);
        for c in p.wetted_cells {
            out.extend_from_slice(&[c.x, c.y, c.z]);
        }
        out
    }

    /// Sprinkler dry-field coverage preview (`FARM-SCALE`): flat `[x0, y0, z0, ...]` of dry cells in `radius`.
    pub fn sprinkler_preview(&self, x: i32, y: i32, z: i32, radius: i32) -> Vec<i32> {
        let cells = crate::farm::preview_sprinkler_coverage(IVec3::new(x, y, z), radius, &self.sim.farms.fields);
        let mut out = Vec::with_capacity(cells.len() * 3);
        for c in cells {
            out.extend_from_slice(&[c.x, c.y, c.z]);
        }
        out
    }

    /// Currently active contextual food lesson (`0..11`), or `-1` when none is actionable (`FOOD-LESSONS`).
    pub fn food_lesson_now(&self, dismissed_mask: u32) -> i32 {
        crate::hints::next_food_lesson(&self.sim, self.local, dismissed_mask).map_or(-1, |(id, _)| i32::from(id as u8))
    }

    /// Live contextual text for the active food lesson, or guide-recoverable text for `id` (`0..11`).
    pub fn food_lesson_text(&self, id: u32, dismissed_mask: u32) -> String {
        if let Some((cur, text)) = crate::hints::next_food_lesson(&self.sim, self.local, dismissed_mask) {
            if u32::from(cur as u8) == id {
                return text.to_string();
            }
        }
        crate::hints::FoodLessonId::from_u8(id as u8).map_or_else(String::new, |l| l.guide_text().to_string())
    }

    /// Total count of contextual food lessons available in the guide.
    pub fn food_lesson_count(&self) -> u32 {
        crate::hints::FOOD_LESSON_COUNT as u32
    }

    /// District food stock summary (`FARM-SCALE`):
    /// `[players, meals_per_person, seed_reserved, feed_reserved, winter_days_or_u32_max_if_surplus, surplus_items]`.
    pub fn district_food_summary(&self) -> Vec<u32> {
        let s = crate::farm::district_stock_summary(&self.sim);
        vec![
            s.players,
            s.meals_per_person,
            s.seed_reserved_items,
            s.feed_reserved_items,
            s.winter_days_covered.unwrap_or(u32::MAX),
            s.surplus_items,
        ]
    }

    /// Site Grader level soil pad preview (`FARM-SCALE`, up to 16×16):
    /// `[workable_cells, total_cells, dirt_needed, dirt_cut, net_dirt, skipped_count]`.
    pub fn soil_pad_preview(&mut self, x: i32, y: i32, z: i32, width: u8, depth: u8, spare_ores: bool) -> Vec<u32> {
        let p = crate::farm::preview_soil_pad(&mut self.sim.world, IVec3::new(x, y, z), width, depth, spare_ores);
        vec![p.workable_cells, p.total_cells, p.dirt_needed, p.dirt_cut, p.net_dirt, p.skipped.len() as u32]
    }

    /// Requests the local player's personal drone to fetch meals from their designated home `meal_box` up to `target`.
    pub fn request_meal_fetch(&mut self, target: u32, explicit: bool) -> bool {
        let at = self.body().pos.floor();
        self.sim.request_meal_drone_fetch(self.local, at, target, explicit)
    }
}

impl Game {
    /// Highlights the missing roof cell or open windbreak cell when aiming at an unsheltered bed (`HOME-REST`).
    pub(crate) fn shelter_boxes(&self) -> Vec<i32> {
        let mut out = Vec::new();
        let Some(hit) = self.target.filter(|h| h.id == crate::block::BED) else { return out };
        let st = check_shelter_loaded(&self.sim, hit.block);
        if st.sheltered {
            return out;
        }
        if let Some(cell) = st.missing_roof {
            push_box(&mut out, &[cell], SHELTER_AMBER);
        } else if let Some(cell) = st.open_side_cell {
            push_box(&mut out, &[cell], SHELTER_AMBER);
        }
        out
    }

    /// Formats the target HUD card lines for an aimed bed (shelter status, home marker, and adjacent box refill).
    pub(crate) fn bed_target_card(&self, pos: IVec3) -> String {
        let st = check_shelter_loaded(&self.sim, pos);
        let core = self.sim.player(self.local);
        let is_home = core.is_some_and(|c| c.hunger.home == Some(pos));
        let mut lines = Vec::new();
        if st.sheltered {
            let label = if is_home {
                "Sheltered home"
            } else if st.in_town {
                "Town shelter"
            } else {
                "Sheltered bed"
            };
            lines.push(crate::factory::hud_status("ok", label));
            let boxes = adjacent_meal_boxes(&self.sim, pos);
            if let Some(bx) =
                core.and_then(|c| c.hunger.meal_box).filter(|b| boxes.contains(b)).or_else(|| boxes.first().copied())
            {
                let reserve = core.map_or_else(Default::default, |c| c.hunger.reserve);
                let note = match preview_box_refill(&self.sim, bx, reserve) {
                    Some((it, n)) => format!("Meal box ready: +{n} {}", crate::item::name(it)),
                    None => "Meal box empty or reserve full".to_string(),
                };
                lines.push(crate::factory::hud_stats(&[note]).unwrap_or_default());
            }
        } else {
            let why = if !st.headroom_ok {
                "Outdoor bed · needs 2-block headroom"
            } else if !st.has_roof {
                "Outdoor bed · patch roof overhead"
            } else {
                "Outdoor bed · add walls on 2 sides"
            };
            lines.push(crate::factory::hud_status("info", why));
        }
        if !crate::daytime::is_dark(self.sim.tick) {
            lines.push(crate::factory::hud_status("info", "Wait until dark to rest"));
        }
        lines.join("\n")
    }
}
