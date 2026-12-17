//! HUD readouts: player state, the targeted block with its mining progress and detail text, a belt
//! line being dragged, the onboarding hints, and the stats overlay counters.

use wasm_bindgen::prelude::*;

use crate::block::{self, BlockId, AIR, SPENT_ROCK};
use crate::deposits::{owner_of, DepositState};
use crate::factory::{self, Kind, MINER_TIERS};
use crate::hints::{self, HINTS};
use crate::math::IVec3;
use crate::ore_guide;
use crate::research::{self, Unlock};
use crate::upgrade_aim::BLOCKED_RED;
use crate::Game;

/// What the readout says on a grown tree: how felling works, and when the swing is too high to count.
const CHOP_HOW: &str = "Strike the mark near the ground for 2× speed\n\tLMB=Chop tree";
const CHOP_LOWER: &str = "Too high up · aim near the ground";
const LEAF_HELD: &str = "Part of its tree · fell the trunk to take it";

#[wasm_bindgen]
impl Game {
    pub fn flying(&self) -> bool {
        self.body().flying
    }

    pub fn on_ground(&self) -> bool {
        self.body().on_ground
    }

    /// The belt line being dragged out (belt_line.rs): 4 numbers per cell (x, y, z, 1 if it will be
    /// built, 0 past the belts in hand); empty when there is none.
    pub fn line_cells(&self) -> Vec<i32> {
        self.planned_cells()
    }

    /// Boxes to outline while placing, 7 numbers each: lowest and highest cells, then a colour (0xRRGGBB;
    /// 0 for amber). The box a held quarry would dig, or a held multi-block machine's footprint with a
    /// red box on each cell in the way, or the machine a held upgrade kit would upgrade; empty otherwise.
    pub fn placement_box(&self) -> Vec<i32> {
        let mut boxes = self.held_boxes();
        boxes.extend(self.ghost_cell_box());
        boxes.extend(self.ghost_boxes());
        boxes.extend(self.opening_boxes());
        boxes.extend(self.shelter_boxes());
        boxes.extend(self.blueprint_boxes());
        boxes.extend(self.site_boxes());
        boxes.extend(self.crowded_box());
        boxes
    }

    fn held_boxes(&self) -> Vec<i32> {
        let lifters = self.lifter_boxes();
        if !lifters.is_empty() {
            return lifters;
        }
        let upgrade = self.aim_box();
        if !upgrade.is_empty() {
            return upgrade;
        }
        if let Some(d) = self.quarry_preview() {
            let (lo, hi) = d.bounds();
            return vec![lo.x, lo.y, lo.z, hi.x, hi.y, hi.z, 0];
        }
        let forester = self.forester_boxes();
        if !forester.is_empty() {
            return forester;
        }
        let power = self.power_boxes();
        if !power.is_empty() {
            return power;
        }
        let rails = self.rail_boxes();
        if !rails.is_empty() {
            return rails;
        }
        let trains = self.train_boxes();
        if !trains.is_empty() {
            return trains;
        }
        let docks = self.dock_boxes();
        if !docks.is_empty() {
            return docks;
        }
        let cargo = self.cargo_boxes();
        if !cargo.is_empty() {
            return cargo;
        }
        let Some((_, _, _, cells)) = self.footprint_ghost() else { return Vec::new() };
        let lo = cells.iter().fold(cells[0].0, |m, c| IVec3::new(m.x.min(c.0.x), m.y.min(c.0.y), m.z.min(c.0.z)));
        let hi = cells.iter().fold(cells[0].0, |m, c| IVec3::new(m.x.max(c.0.x), m.y.max(c.0.y), m.z.max(c.0.z)));
        let outline = match self.long_pole_outline() {
            0 => self.depot_outline(),
            colour => colour,
        };
        let mut out = vec![lo.x, lo.y, lo.z, hi.x, hi.y, hi.z, outline];
        out.extend(self.long_pole_boxes());
        for &(c, _) in cells.iter().filter(|c| c.1) {
            out.extend([c.x, c.y, c.z, c.x, c.y, c.z, BLOCKED_RED]);
        }
        out
    }

    /// What the HUD says while a belt line is dragged out or a quarry or multi-block machine is about to
    /// be placed: a title line, then the details ("" otherwise).
    pub fn line_label(&self) -> String {
        if let Some(label) = self.pass_label() {
            return label;
        }
        let n = self.line.cells.len();
        if n == 0 {
            if self.line.route == crate::belt_line::Route::Blocked {
                return "Auto-route\nNo route to that machine: walls too long to go round, or too far".to_string();
            }
            if self.ghost_mode {
                return self.ghost_label();
            }
            let tools = [
                self.lifter_label(),
                self.left_hand_label(),
                self.planner_label(),
                self.blade_label(),
                self.rope_label(),
                self.rod_label(),
                self.flamethrower_label(),
                self.paint_sprayer_label(),
            ]
            .into_iter()
            .flatten()
            .next();
            if let Some(label) = tools.or_else(|| self.bend_label()).or_else(|| self.shape_label()) {
                return label;
            }
            if !self.line.aim.label.is_empty() {
                return self.line.aim.label.clone();
            }
            let quarry = self.quarry_label();
            let quarry = if quarry.is_empty() { self.forester_label() } else { quarry };
            let quarry = if quarry.is_empty() { self.outlet_label() } else { quarry };
            let quarry = if quarry.is_empty() { self.crowded_label() } else { quarry };
            let footprint = if quarry.is_empty() { self.footprint_label() } else { quarry };
            if !footprint.is_empty() {
                return footprint;
            }
            let power = self.power_label();
            let power = if power.is_empty() { self.rail_label() } else { power };
            let power = if power.is_empty() { self.train_label() } else { power };
            let power = if power.is_empty() { self.dock_label() } else { power };
            return if power.is_empty() { self.cargo_label() } else { power };
        }
        let held = self.inventory().selected_stack().item;
        if let Some(tier) = factory::upgrades::kit_tier(held) {
            let kits = self.sim.factory.upgrade_kits(self.line.cells.iter().map(|c| c.pos));
            let have = self.inventory().count(held);
            let short = if have < kits { format!(" (you have {have})") } else { String::new() };
            if let Some(t) = self.sim.factory.research.locked_by(Unlock::Upgrade(block::BELT, tier)) {
                return format!("Belt upgrade to Mk{}\nResearch {} first", tier + 1, research::TECHS[t as usize].name);
            }
            let belts = if n == 1 { "belt" } else { "belts" };
            let keys = factory::hud_keys(&[("Release RMB", "Upgrade"), ("LMB", "Cancel")]);
            return format!("Belt upgrade to Mk{}\n{n} {belts} · {kits} kits{short}\n{keys}", tier + 1);
        }
        self.belt_line_label()
    }

    /// Whether a block, train car, parked lifter, or autonomous animal is aimed at.
    pub fn has_target(&self) -> bool {
        self.target.is_some()
            || self.target_car.is_some()
            || self.target_lifter.is_some()
            || self.aimed_animal().is_some()
    }

    pub fn target_x(&self) -> i32 {
        self.target_cell().x
    }

    pub fn target_y(&self) -> i32 {
        self.target_cell().y
    }

    pub fn target_z(&self) -> i32 {
        self.target_cell().z
    }

    pub fn target_block(&self) -> BlockId {
        self.target.map_or(AIR, |t| t.id)
    }

    /// The target's name: a tiered machine's with its Mk ("Miner Mk3"), else its block's; empty without a target.
    pub fn target_name(&self) -> String {
        if let Some(name) = self.lifter_target_name() {
            return name;
        }
        if let Some(car) = self.target_car {
            return self.sim.factory.car_name(car);
        }
        if let Some((title, _)) = self.aimed_animal() {
            return title;
        }
        let Some(t) = self.target else { return String::new() };
        let f = &self.sim.factory;
        let base: String = f
            .tiered_at(t.block)
            .and_then(|_| f.name_at(t.block))
            .unwrap_or_else(|| crate::block::def(t.id).name.into());
        let s = self.sim.world.get_shape(t.block);
        let paint =
            crate::colour::face_of_normal(t.normal).map_or(0, |face| self.sim.world.get_face_paint(t.block, face));
        let label = crate::shape::shape_label(s);
        match (!label.is_empty(), paint != 0) {
            (true, true) => format!("{base} · {label} ({})", crate::colour::NAMES[paint as usize]),
            (true, false) => format!("{base} · {label}"),
            (false, true) => format!("{base} ({})", crate::colour::NAMES[paint as usize]),
            (false, false) => base,
        }
    }

    /// Where the target's model sits in its cell as 6 numbers (lowest corner, then size), for the outline of
    /// a pole or a belt; empty when the whole cell is the target.
    pub fn target_fit(&self) -> Vec<f32> {
        if let Some((_, fit)) = self.lifter_target_fit() {
            return fit.to_vec();
        }
        if let Some(car) = self.target_car {
            return self.car_fit(car).map_or_else(Vec::new, |(_, fit)| fit.to_vec());
        }
        self.target_fit.map_or_else(Vec::new, |fit| fit.to_vec())
    }

    /// 0..1 while the targeted block is being mined, drilled for a core sample, or tilled by hand.
    pub fn mine_progress(&mut self) -> f32 {
        if let Some(p) = self.prospect.drill_progress() {
            p
        } else if let Some(p) = self.chop_progress() {
            p
        } else if self.mine_block.is_some() {
            self.mine_progress
        } else {
            self.till_hold.progress().unwrap_or(0.0)
        }
    }

    /// The name of the belt item shown (the one the crosshair is on, else the selected one), or empty: the readout's
    /// title then.
    /// A loose item on the ground in the crosshair counts too (I picks it up).
    pub fn target_item_name(&self) -> String {
        let item = self.shown_item().map(|aim| aim.item).or_else(|| self.aimed_loose_item().map(|(_, item, _)| item));
        item.map_or_else(String::new, |item| crate::item::name(item).to_string())
    }

    /// What the pick-up key does with the shown belt item: 0 no item, 1 pointed at, 2 selected, 3 selected but out of
    /// reach, 4 selected but inside a splitter or filter, 5 a loose item on the ground pointed at.
    pub fn target_item_state(&self) -> u8 {
        match self.item_state() as u8 {
            0 if self.aimed_loose_item().is_some() => 5,
            state => state,
        }
    }

    /// Picks up the shown belt item (the host's pick-up key); nothing when there is none or it cannot be taken.
    pub fn take_target_item(&mut self) {
        if self.shown_item().is_none() && self.grab_aimed_item() {
            return;
        }
        self.take_shown_item();
    }

    /// The selected belt item's box in the world (lowest corner, then size), or empty.
    pub fn selected_item_box(&self) -> Vec<f32> {
        self.selected_box()
    }

    /// Extra lines for the target readout: deposit details for ore, status for machines, what lies
    /// under stained soil, how long a belt item has ridden and where it came from.
    /// Lines are separated by `\n`; empty when there is nothing to add. Leaves the core unchanged:
    /// a deposit nobody has touched is surveyed into `self.surveyed`, not tracked.
    pub fn target_detail(&mut self) -> String {
        if let Some(aim) = self.shown_item() {
            return self.sim.factory.belt_item_report(&aim).1;
        }
        if let Some(detail) = self.lifter_target_detail() {
            return detail;
        }
        if let Some(car) = self.target_car {
            return self.sim.factory.car_report(car);
        }
        if let Some((_, detail)) = self.aimed_animal() {
            return detail;
        }
        let Some(hit) = self.target else { return String::new() };
        if block::is_tree_wood(hit.id) {
            return if self.chop_too_high() { CHOP_LOWER } else { CHOP_HOW }.to_string();
        }
        if self.leaf_held(hit.block, hit.id) {
            return LEAF_HELD.to_string();
        }
        if let Some(text) = self.sim.factory.describe(hit.block) {
            let text = match self.town_line(hit.block) {
                Some(town) => format!("{town}\n{text}"),
                None => text,
            };
            let pen = self.sim.stock.pen_at(hit.block).filter(|_| hit.id == block::PASTURE_GATE);
            let pen = pen.map(|p| p.card().render(self.body().input.crouch));
            let mut lines = match pen.or_else(|| self.platform_card(hit.block)) {
                // A food source's card says how its machine is doing: of the machine's own lines only its keys stay.
                Some(card) => {
                    let keys = text.lines().filter(|l| l.starts_with('\t')).map(str::to_string);
                    [card].into_iter().chain(keys).collect()
                }
                None => vec![text, self.efficiency_line(hit.block)],
            };
            lines.extend(self.stuck_lines(hit.block));
            if self.sim.factory.can_rotate_machine(hit.block) && !lines.iter().any(|l| l.contains("\tR=")) {
                lines.push("\tR=Turn".to_string());
            }
            lines.retain(|l| !l.is_empty());
            return lines.join("\n");
        }
        let mut keys = block_controls(hit.id);
        if crate::shape::is_rotatable(self.sim.world.get_shape(hit.block)) && !keys.contains("\tR=") {
            keys.push_str("\tR=Turn");
        }
        let with_keys = |text: String| if keys.is_empty() { text } else { format!("{text}\n{keys}") };
        if let Some(text) = ore_guide::stain_reading(self.sim.world.generator(), hit.block, hit.id) {
            return with_keys(text);
        }
        if hit.id == block::BED {
            return with_keys(self.bed_target_card(hit.block));
        }
        if hit.id == block::FARMLAND {
            let card = self.sim.farms.card_at(&self.sim.world, hit.block, self.sim.tick);
            return with_keys(card.render(self.body().input.crouch));
        }
        if let Some(t) = self.fruit_crop(hit.block) {
            return with_keys(crate::fruit_view::card(&t, self.sim.tick).render(self.body().input.crouch));
        }
        if !block::is_ore(hit.id) && hit.id != SPENT_ROCK {
            return keys;
        }
        let Some(d) = owner_of(&mut self.sim.world, hit.block) else { return keys };
        let untracked = self.sim.factory.deposits.get(&d.key).is_none();
        if untracked && self.surveyed.as_ref().is_none_or(|s| s.deposit.key != d.key) {
            self.surveyed = Some(DepositState::survey(&mut self.sim.world, d));
        }
        let Some(st) = self.sim.factory.deposits.get(&d.key).or(self.surveyed.as_ref()) else { return keys };
        let int = |n: u64| factory::fmt_int(n);
        let right = format!(
            "{} / {} blocks · {} units",
            int(st.remaining_blocks as u64),
            int(st.initial_blocks as u64),
            int(st.remaining_units() as u64)
        );
        let bar = factory::hud_bar(
            &st.deposit.name(),
            st.remaining_blocks as u64,
            st.initial_blocks.max(1) as u64,
            &right,
            if hit.id == SPENT_ROCK { "warn" } else { "ok" },
        );
        if hit.id == SPENT_ROCK {
            return with_keys(format!("{}\n{bar}", factory::hud_status("warn", "Worked-out rock")));
        }
        let grade = st.grade();
        let hand_kept = crate::tool_belt::ore_yield(self.inventory().belt()).min(grade);
        let burner_kept = ((grade as f64) * factory::COAL_STATS.recovery).round() as u32;
        let mk1_kept = ((grade as f64) * MINER_TIERS[0].recovery).round() as u32;
        let mk2_kept = ((grade as f64) * MINER_TIERS[1].recovery).round() as u32;
        let chips = vec![
            format!("{} / block", int(grade as u64)),
            format!("Hand {} / block", int(hand_kept as u64)),
            format!("Burner {} / block", int(burner_kept as u64)),
            format!("Mk1 {} / block", int(mk1_kept as u64)),
            format!("Mk2 {} / block", int(mk2_kept as u64)),
        ];
        let holding_miner = matches!(
            self.inventory().selected_stack().item.places(),
            Some(block::MINER | block::COAL_MINER | block::MINER_MK2)
        );
        let has_miner_here = self.sim.factory.has_miner_on_deposit(&d.key);
        let stats = factory::hud_stats(&chips).unwrap_or_default();
        if !self.is_creative() && !holding_miner && !has_miner_here && grade > hand_kept {
            let warn = factory::hud_status(
                "warn",
                &format!(
                    "Hand mining keeps {} of {} / block (Burner keeps {}, Mk1 keeps {})",
                    int(hand_kept as u64),
                    int(grade as u64),
                    int(burner_kept as u64),
                    int(mk1_kept as u64)
                ),
            );
            return with_keys(format!("{bar}\n{warn}\n{stats}"));
        }
        with_keys(format!("{bar}\n{stats}"))
    }

    pub fn hint_count(&self) -> u32 {
        HINTS.len() as u32
    }

    /// Tip `i`'s text: a main tip below `hint_count`, a side tip from `hint_side`'s numbers. Go electric also says
    /// which way the copper patch lies while it sends the player there (`first_steps.rs`), and the food tip names the
    /// harbour where no wild field grows.
    pub fn hint_text(&self, i: u32) -> String {
        if i as usize == hints::SIDE_BASE + hints::FOOD_SIDE {
            let has_wild = self.sim.world.generator().has_wild_fields();
            return hints::food_side_text(has_wild, self.sim.opening.and_then(|o| o.hut).is_some()).to_string();
        }
        if i as usize == hints::DRONES {
            return hints::drones_text(&self.sim.factory.research);
        }
        let mut text = hints::text(i as usize).to_string();
        if i as usize == hints::GO_ELECTRIC {
            if let Some(cell) = self.copper_goal() {
                text += &self.bearing(cell);
            }
        }
        text
    }

    /// The side tips open now (`hints::SIDE_HINTS`: researched, not done yet), and the fishing tip once the player came
    /// near circling sea birds, tech or not.
    pub fn hint_side(&self) -> Vec<u32> {
        let mut open = hints::side(&self.sim.factory, &self.sim.settlements, self.sim.taught);
        let fish = (hints::SIDE_BASE + hints::FISH_SIDE) as u32;
        if self.need.birds && !self.fish_known() && !open.contains(&fish) {
            open.push(fish);
        }
        open
    }

    /// The first hint not done yet (`hint_count` when all are): the further of the local player's live
    /// progress and the world's (`Sim::hints_reached`), so a tip done once stays done.
    pub fn hint_progress(&self) -> u32 {
        hints::progress_in(self.inventory(), &self.sim.factory, self.sim.opening).max(self.sim.hints_reached as usize)
            as u32
    }

    pub fn chunks_loaded(&self) -> u32 {
        self.sim.world.loaded_count() as u32
    }

    pub fn chunks_pending(&self) -> u32 {
        self.sim.world.pending_count() as u32
    }

    pub fn chunks_dirty(&self) -> u32 {
        self.sim.world.dirty_count() as u32
    }

    pub fn item_entities(&self) -> u32 {
        self.items.list.len() as u32
    }

    pub fn belts(&self) -> u32 {
        self.sim.factory.count(Kind::Belt) as u32
    }

    pub fn miners(&self) -> u32 {
        self.sim.factory.count(Kind::Miner) as u32
    }

    pub fn boxes(&self) -> u32 {
        self.sim.factory.count(Kind::Storage) as u32
    }

    pub fn deposits_tracked(&self) -> u32 {
        self.sim.factory.deposits.tracked() as u32
    }
}

impl Game {
    /// The aimed-at block's cell, or the cell at the lowest corner of the aimed-at car or parked lifter.
    fn target_cell(&self) -> IVec3 {
        if let Some((cell, _)) = self.lifter_target_fit() {
            return cell;
        }
        match (self.target, self.target_car.and_then(|car| self.car_fit(car))) {
            (Some(t), _) => t.block,
            (None, Some((cell, _))) => cell,
            _ => IVec3::ZERO,
        }
    }

    /// The cell at the lowest corner of a car's box, and the box within it (lowest corner, size), for its outline.
    fn car_fit(&self, car: factory::CarAim) -> Option<(IVec3, [f32; 6])> {
        let b = self.sim.factory.car_bounds(car)?;
        let cell = IVec3::new(b[0].floor() as i32, b[1].floor() as i32, b[2].floor() as i32);
        let low = cell.as_vec3();
        let rel = [(b[0] - low.x) as f32, (b[1] - low.y) as f32, (b[2] - low.z) as f32];
        Some((cell, [rel[0], rel[1], rel[2], b[3] as f32, b[4] as f32, b[5] as f32]))
    }
}

/// Action chips for a non-machine, non-tree block: the fitting left-click verb when breakable, plus any right-click
/// interaction on doors, signs, LED lamps, logbooks and vault doors.
pub(crate) fn block_controls(id: BlockId) -> String {
    let def = block::def(id);
    let lmb = (def.break_time >= 0.0).then(|| match id {
        _ if block::is_rusted(id) => "Salvage",
        b if block::is_glass(b) || b == block::FRAMED_GLASS || b == block::THATCH => "Break",
        b if block::is_placed_log(b) => "Chop",
        _ => match def.sound {
            block::sound::STONE => "Mine",
            block::sound::DIRT | block::sound::GRASS | block::sound::SAND => "Dig",
            block::sound::LEAVES => "Cut",
            _ => "Break",
        },
    });
    let rmb = match id {
        block::LOGBOOK => Some("Read"),
        block::VAULT_DOOR => Some("Unlock"),
        block::SIGN => Some("Edit"),
        block::BED => Some("Lie down (at night)"),
        _ if block::is_led(id) => Some("Adjust"),
        _ if block::toggled(id).is_some() => Some(if block::is_open_door(id) { "Close" } else { "Open" }),
        _ => None,
    };
    match (lmb, rmb) {
        (Some(l), Some(r)) => factory::hud_keys(&[("LMB", l), ("RMB", r)]),
        (Some(l), None) => factory::hud_keys(&[("LMB", l)]),
        (None, Some(r)) => factory::hud_keys(&[("RMB", r)]),
        (None, None) => String::new(),
    }
}

impl Game {
    /// Inspects an autonomous animal under the crosshair (up to 16 blocks away, closer than any targeted block).
    fn aimed_animal(&self) -> Option<(String, String)> {
        if self.sim.stock.pens.is_empty() {
            return None;
        }
        let dir = if self.strategy.active() { self.strategy.cursor_ray() } else { self.body().look_dir() };
        let max_d = self.target.map_or(16.0, |t| (t.block.as_vec3() - self.render_eye).length().min(16.0));
        self.sim.stock.describe_animal_near(self.render_eye, dir, max_d)
    }
}

#[cfg(test)]
mod tests;
