//! The local player's hands and feet: targeting, mining progress, right-click, and footstep, landing
//! and splash sounds. Only the local player has hands here; in co-op every peer runs its own and sends actions.
//!
//! Called from `Game::run_tick` (lib.rs), which advances the timers by one `TICK`. The hands only
//! decide *what* to do and queue an `Action` (break, place, take contents), or, for a machine with a
//! panel, set `panel_request` for the host to open it; the core applies actions (`action.rs`). What a placed block does is decided there, in `Sim::place_block`.

use crate::action::Action;
use crate::block;
use crate::factory;
use crate::math::{IVec3, Vec3};
use crate::player;
use crate::raycast::RayHit;
use crate::sound;
use crate::tool_belt;
use crate::Game;

/// How far bare hands reach (`equipment::HAND_REACH`; an exo frame reaches further: `Inventory::reach`).
pub(crate) const REACH: f64 = crate::equipment::HAND_REACH;
pub(crate) const PLACE_REPEAT_SECONDS: f32 = 0.22;
const BREAK_COOLDOWN_SECONDS: f32 = 0.12;
const DIG_SOUND_INTERVAL: f32 = 0.24;
/// Horizontal distance walked between footstep sounds.
const STEP_STRIDE: f64 = 1.7;
/// Touchdowns slower than this (e.g. walking down a slab edge) make no landing sound.
const LAND_SOUND_MIN_SPEED: f64 = 5.0;
/// Entering water slower than this (wading in) makes no splash.
const SPLASH_MIN_SPEED: f64 = 1.5;

mod aim;
mod chop;
mod hold;
#[cfg(test)]
mod tests;
mod till;

pub(crate) use till::TillHold;

impl Game {
    /// Exact crosshair surface for the avatar's head; sky aim follows the distant camera ray.
    pub(crate) fn avatar_focus(&self) -> Vec3 {
        let dir = if self.strategy.active() { self.strategy.cursor_ray() } else { self.body().look_dir() };
        self.target.map_or(self.render_eye + dir * 24.0, |hit| {
            aim::surface(self.render_eye, dir, hit, self.sim.factory.hit_boxes(hit.block).as_ref())
        })
    }

    /// Queues a sound at a world position (stored relative to the local player's eye for the host).
    pub(crate) fn play(&mut self, kind: u8, material: u8, at: Vec3, volume: f64) {
        let eye = self.body().eye();
        self.sounds.push(kind, material, at - eye, volume);
    }

    pub(crate) fn update_movement_sounds(&mut self, feet_before: Vec3) {
        let landing = std::mem::take(&mut self.body_mut().landing_speed);
        let splash = std::mem::take(&mut self.body_mut().splash_speed);
        let carried = std::mem::take(&mut self.body_mut().carried);
        if splash > SPLASH_MIN_SPEED {
            let volume = (splash / 15.0).clamp(0.3, 1.0);
            self.play(sound::SPLASH, 0, self.body().pos, volume);
        }
        // Footsteps are silent in water.
        if self.body().flying || !self.body().on_ground || self.body().in_water {
            return;
        }
        let Some(material) = self.ground_material() else { return };
        let feet = self.body().pos;
        if landing > LAND_SOUND_MIN_SPEED {
            let volume = ((landing - LAND_SOUND_MIN_SPEED) / 15.0).clamp(0.3, 1.0);
            self.play(sound::LAND, material, feet, volume);
            self.step_distance = 0.0;
            return;
        }
        // Steps count what the legs walked, not what a belt carried.
        let (dx, dz) = (feet.x - feet_before.x - carried.x, feet.z - feet_before.z - carried.z);
        self.step_distance += (dx * dx + dz * dz).sqrt();
        if self.step_distance >= STEP_STRIDE {
            self.step_distance = 0.0;
            let inp = self.body().input;
            let volume = if inp.crouch {
                0.3
            } else if inp.sprint {
                0.8
            } else {
                0.6
            };
            self.play(sound::STEP, material, feet, volume);
        }
    }

    pub(crate) fn update_target(&mut self) {
        self.target_item = None;
        self.target_car = None;
        self.target_lifter = None;
        if self.strategy.active() {
            self.strategy_target();
            return;
        }
        let (eye, dir) = (self.body().eye(), self.body().look_dir());
        self.update_target_at(self.third_person.aim_eye(eye, dir));
    }

    pub(crate) fn update_target_at(&mut self, origin: Vec3) {
        self.update_target_ray(origin, self.body().look_dir());
    }

    pub(crate) fn update_target_ray(&mut self, origin: Vec3, dir: Vec3) {
        let eye = self.body().eye();
        let world = &self.sim.world;
        // A ladder or lift the body stands in is see-through to the hands, so one can build from inside it.
        let (feet, head) = (self.body().pos.floor(), eye.floor());
        let inside = |p: IVec3| p.x == feet.x && p.z == feet.z && p.y >= feet.y && p.y <= head.y;
        let factory = &self.sim.factory;
        // The air above a power pole holds the upper half of its post: it is aimed at, and stands for the pole.
        let upper_pole =
            |p: IVec3| world.get_block(p).is_some_and(block::replaceable) && factory.pole_below(p).is_some();
        let slim = |p: IVec3| {
            factory
                .aim_boxes(p)
                .or_else(|| factory.tall_pole_boxes(p))
                .or_else(|| self.shape_hit_boxes(p))
                .or_else(|| world.get_block(p).and_then(crate::fire_view::placed_torch::torch_hit_boxes))
        };
        let reach = self.reach();
        let mut hit = aim::target(
            eye,
            origin,
            dir,
            reach,
            |p| {
                let solid = world.get_block(p).filter(|&b| {
                    !block::replaceable(b) && !(inside(p) && (player::climbable(b) || block::is_leaves(b)))
                });
                solid.or_else(|| upper_pole(p).then_some(block::POLE))
            },
            slim,
        );
        // Aiming through tree leaves targets a trunk behind them so low foliage never blocks felling a tree.
        if hit.is_some_and(|h| block::is_leaves(h.id)) {
            if let Some(trunk_hit) = aim::target(
                eye,
                origin,
                dir,
                reach,
                |p| {
                    let solid = world.get_block(p).filter(|&b| {
                        !block::replaceable(b) && !block::is_leaves(b) && !(inside(p) && player::climbable(b))
                    });
                    solid.or_else(|| upper_pole(p).then_some(block::POLE))
                },
                slim,
            )
            .filter(|h| block::is_log(h.id))
            {
                hit = Some(trunk_hit);
            }
        }
        // A multi-block machine's part cells stand for the machine (its name, panel, breaking time).
        let machine = |h: &RayHit| (h.id == block::MACHINE_PART).then(|| factory.block_at(h.block)).flatten();
        self.target = hit.map(|h| match factory.pole_below(h.block).filter(|_| upper_pole(h.block)) {
            Some(pole) => RayHit { block: pole, ..h },
            None => {
                // For shaped blocks (slabs, stairs, slopes), refine the struck face normal from the exact sub-box
                // so aiming at the top of a slab from the side reports +Y instead of the cell's side face.
                let normal = self
                    .shape_hit_boxes(h.block)
                    .and_then(|b| b.enter_normal(origin - h.block.as_vec3(), dir))
                    .filter(|&(_, n)| n != IVec3::ZERO)
                    .map_or(h.normal, |(_, n)| n);
                RayHit { id: machine(&h).unwrap_or(h.id), normal, ..h }
            }
        });
        // A train car nearer than the block stands in for it (not with a locomotive, wagon or signal in hand, which aim
        // at the rail nodes under a train).
        let block_at = self.target.map_or(f64::MAX, |h| {
            let slim = factory
                .aim_boxes(h.block)
                .or_else(|| self.shape_hit_boxes(h.block))
                .or_else(|| crate::fire_view::placed_torch::torch_hit_boxes(h.id));
            (aim::surface(origin, dir, h, slim.as_ref()) - origin).length()
        });
        let reach = self.reach() + (origin - eye).length();
        self.target_car = factory
            .car_hit(origin, dir, reach)
            .filter(|&(d, _)| d < block_at && self.rolling_stock().is_none())
            .map(|(_, car)| car);
        if self.target_car.is_some() {
            self.target = None;
        }
        // A parked Pallet Jack or Electric Forklift nearer than the block stands in for it (not while operating one).
        if self.target_car.is_none() && !self.operating_lifter() {
            self.target_lifter =
                self.sim.lifters.ray_hit(origin, dir, reach).filter(|&(d, _)| d < block_at).map(|(_, id)| id);
            if self.target_lifter.is_some() {
                self.target = None;
            }
        }
        // An animal nearer than the block stands in front of it: clicks don't reach through it (the HUD names it).
        if self.sim.stock.animal_hit(origin, dir, reach.min(block_at)).is_some() {
            self.target = None;
        }
        self.target_fit = self
            .target
            .and_then(|h| {
                factory
                    .hit_boxes(h.block)
                    .or_else(|| self.shape_hit_boxes(h.block))
                    .or_else(|| crate::fire_view::placed_torch::torch_hit_boxes(h.id))
            })
            .map(|b| b.bounds());
        // Aiming at a belt's item outlines the item instead of the belt.
        self.target_item = self.target.and_then(|h| factory.belt_item_under(h.block, origin, dir));
        if let Some(item) = self.target_item {
            self.target_fit = Some(item.bounds);
        }
    }

    /// Whether `id` at `pos` is a leaf its grown tree holds (read from loaded chunks): it is not mined, the tree is
    /// felled (`sim::leaf_held_by_tree`).
    pub(crate) fn leaf_held(&self, pos: IVec3, id: block::BlockId) -> bool {
        block::is_leaves(id)
            && crate::sim::leaf_held_by_tree(|p| self.sim.world.get_block(p).unwrap_or(block::AIR), pos)
    }

    pub(crate) fn update_mining(&mut self, dt: f32) {
        self.mine_cooldown = (self.mine_cooldown - dt).max(0.0);
        if self.operating_lifter() || self.target_lifter.is_some() {
            self.mine_block = None;
            self.mine_progress = 0.0;
            self.dig_timer = 0.0;
            return;
        }
        if self.ghost_mode {
            return self.update_marking();
        }
        // Looking through a telescope, the left button pins instead of mining (telescope.rs).
        if !self.mining {
            self.release_mine_hold();
        }
        // A held press keeps to the kind of block it started on (interaction/hold.rs).
        let Some(hit) = self.target.filter(|_| self.mining && !self.scope_active()) else {
            self.mine_block = None;
            self.mine_progress = 0.0;
            self.dig_timer = 0.0;
            return;
        };
        if self.mine_cooldown > 0.0 {
            return;
        }
        if !self.hold_allows(&hit) {
            self.mine_block = None;
            self.mine_progress = 0.0;
            return;
        }
        if self.mine_block != Some(hit.block) {
            self.mine_block = Some(hit.block);
            self.mine_progress = 0.0;
            self.dig_timer = 0.0;
        }
        if block::is_tree_wood(hit.id) {
            return self.update_chopping(hit, dt);
        }
        let def = block::def(hit.id);
        let center = hit.block.as_vec3() + Vec3::new(0.5, 0.5, 0.5);
        // Dig ticks play even on unbreakable blocks, so the player hears that they are hitting it.
        self.dig_timer -= dt;
        if self.dig_timer <= 0.0 {
            self.dig_timer = DIG_SOUND_INTERVAL;
            self.play(sound::DIG, def.sound, center, 1.0);
        }
        if def.break_time < 0.0 || self.leaf_held(hit.block, hit.id) {
            return;
        }
        // A crouched swing with a Mk3+ belt takes more blocks and as much longer as the root of their count.
        let wide = self.wide_swing(hit);
        let time = def.break_time * wide.map_or(1.0, |w| (w.1 as f32).sqrt());
        let belt = self.inventory().belt();
        let mut speed = tool_belt::speed(belt, hit.id);
        // Small fed hand-work benefit (+15%) applies only to bare-hand work, never to powered tools (`HUNGER`).
        if belt == crate::item::ItemId::NONE {
            speed *= 1.0 + self.sim.fed_hand_bonus(self.local) as f32 / 1000.0;
        }
        self.mine_progress += if time == 0.0 { 1.0 } else { dt * speed / time };
        if self.mine_progress < 1.0 {
            return;
        }
        self.act(match wide {
            Some((face, _)) => Action::MineWide { pos: hit.block, face },
            None => Action::BreakBlock { pos: hit.block },
        });
        self.dig_timer = 0.0;
        self.mine_block = None;
        self.mine_progress = 0.0;
        self.mine_cooldown = BREAK_COOLDOWN_SECONDS;
    }

    /// Ends this press of the use button: the host reports the button every frame, so a tool that does one thing a
    /// click spends the press, and it counts as up until it is let go (`set_using`).
    pub(crate) fn spend_use(&mut self) {
        self.using = false;
        self.use_spent = true;
    }

    pub(crate) fn update_placing(&mut self, dt: f32) {
        self.refuse_cooldown = (self.refuse_cooldown - dt).max(0.0);
        if self.update_pass_pair() {
            self.till_hold.clear();
            return;
        }
        if self.ghost_mode {
            self.till_hold.clear();
            // With Auto-Routing a held belt drags lines of ghosts (belt_line.rs); anything else plants one ghost.
            let belt = self.inventory().selected_stack().item.places().is_some_and(crate::belt_line::is_belt);
            if belt && self.auto_route_known() && self.update_belt_line() {
                return;
            }
            return self.update_ghosts();
        }
        // Nothing is placed while looking through the telescope (the left hand's: left_hand.rs); a bladerang in hand is
        // thrown (bladerang.rs); with belts it lays lines (belt_line.rs); poles and cables have their
        // own tools (power_tools.rs).
        if self.scope_active()
            || self.update_lifter_hands()
            || self.update_blade()
            || self.update_rope()
            || self.update_rod()
            || self.update_flamethrower(dt)
            || self.update_paint_sprayer(dt)
            || self.update_planner()
            || self.update_belt_line()
            || self.update_rail_tools()
            || self.update_train_tools()
            || self.update_dock_tools()
            || self.update_cargo_tools()
            || self.update_power_tools(dt)
            || self.use_door()
            || self.use_bed()
            || !self.using
        {
            self.till_hold.clear();
            return;
        }
        self.use_cooldown -= dt;
        if self.use_cooldown > 0.0 {
            self.till_hold.clear();
            return;
        }
        // A train car: ask the host for the train panel, on that car (`api/trains.rs`).
        if let Some(car) = self.target_car {
            self.till_hold.clear();
            self.panel_request = Some(factory::car_box(car.train, car.car));
            self.using = false;
            return;
        }
        // A ruin's logbook, a vault's door, a sign or an LED lamp: ask the host to show its page, dials or editor
        // (`api/ruins.rs`, `api/signs.rs`, `api/led.rs`).
        let ruin_block = |id| id == block::LOGBOOK || id == block::VAULT_DOOR || id == block::SIGN || block::is_led(id);
        if let Some(hit) = self.target.filter(|h| !self.body().input.crouch && ruin_block(h.id)) {
            self.till_hold.clear();
            self.panel_request = Some(hit.block);
            self.using = false;
            return;
        }
        // A switch flips, and a logic bench's posts do (power_tools/signals.rs).
        if self.use_signal_block() {
            self.till_hold.clear();
            return;
        }
        // A machine with a panel: ask the host to open it (unless crouching, which places against it).
        if let Some(hit) =
            self.target.filter(|h| !self.body().input.crouch && factory::machine(h.id).is_some_and(|m| m.panel))
        {
            self.till_hold.clear();
            self.panel_request = Some(hit.block);
            self.using = false;
            return;
        }
        match self.right_click_action() {
            Some(Action::Till { pos }) => self.step_tilling(pos, dt),
            Some(action) => {
                self.till_hold.clear();
                self.act(action);
                self.use_cooldown = PLACE_REPEAT_SECONDS;
                // One bed a press, so holding on doesn't lie down on it (`rest/hands.rs`).
                if self.inventory().selected_stack().item == crate::item::BED_ITEM {
                    self.spend_use();
                }
            }
            None => {
                self.till_hold.clear();
                self.refuse_placing();
            }
        }
    }

    /// What right-clicking the target would do: empty a box or miner (unless crouching), or place
    /// the selected block against the targeted face. `None` when it would fail, so holding the
    /// button keeps trying.
    fn right_click_action(&self) -> Option<Action> {
        // A fishing platform goes on the water, which is no target (`net_preview.rs`).
        if let Some(pos) = self.platform_anchor() {
            let (_, _, facing, cells) = self.footprint_ghost()?;
            let (slot, against) = (self.inventory().selected as u8, pos - IVec3::new(0, 1, 0));
            return cells.iter().all(|c| !c.1).then_some(Action::PlaceBlock { pos, slot, facing, against });
        }
        let hit = self.target?;
        let body = self.body();
        if !body.input.crouch && factory::machine(hit.id).is_some_and(|m| m.slots > 0) {
            return Some(Action::TakeContents { pos: hit.block });
        }
        let inv = self.inventory();
        let held = inv.selected_stack();
        // Picking up the fruit fallen under a fruit tree, empty-handed or holding its fruit (`food/fruit.rs`).
        if !body.input.crouch
            && self
                .fruit_crop(hit.block)
                .is_some_and(|t| t.crop.ground > 0 && (held.is_empty() || held.item == t.tree.fruit))
        {
            return Some(Action::Gather { pos: hit.block });
        }
        // Farmland hand interactions: crouch + empty-hand RMB on fallow farmland reverts it to dirt;
        // otherwise RMB harvests ripe/frosted crops, sows fallow plots with held seed, or spreads fertiliser.
        if hit.id == block::FARMLAND {
            if body.input.crouch
                && held.is_empty()
                && hit.normal.y > 0
                && !self.sim.farms.has_standing_crop(&self.sim.world, hit.block)
            {
                return Some(Action::Untill { pos: hit.block });
            }
            if !body.input.crouch {
                if let Some(f) = self.sim.farms.field_at(hit.block) {
                    if matches!(f.status, crate::farm::FieldStatus::Ripe | crate::farm::FieldStatus::Frosted) {
                        return Some(Action::Harvest { pos: hit.block });
                    }
                } else if self.sim.world.generator().wild_crop_at(hit.block).is_some() {
                    return Some(Action::Harvest { pos: hit.block });
                }
                if !held.is_empty() && crate::farm::crop_of_item(held.item).is_some() {
                    return Some(Action::Sow { pos: hit.block, slot: inv.selected as u8 });
                }
                if !held.is_empty() && crate::farm::is_fertiliser(held.item) {
                    return Some(Action::Fertilize { pos: hit.block, slot: inv.selected as u8 });
                }
            }
        }
        if hit.normal.y > 0 && crate::farm::Farms::tillable_ground(hit.id) {
            let holding_seed = !held.is_empty() && crate::farm::crop_of_item(held.item).is_some();
            if holding_seed || (body.input.crouch && held.is_empty()) {
                return Some(Action::Till { pos: hit.block });
            }
        }
        if hit.normal == IVec3::ZERO {
            return None;
        }
        if self.held_footprint().is_some() {
            let (block, pos, facing, cells) = self.footprint_ghost()?;
            let free = cells.iter().all(|c| !c.1);
            let facing =
                if block == block::LONG_POLE && body.input.crouch { facing | factory::POLE_UNLINKED } else { facing };
            return free.then_some(Action::PlaceBlock { pos, slot: inv.selected as u8, facing, against: hit.block });
        }
        if self.held_shape_mode != crate::shape::MODE_CUBE && self.held_shapeable().is_some() {
            let (_, pos, shape, blocked) = self.shape_placement()?;
            return (!blocked).then_some(Action::PlaceShaped { pos, slot: inv.selected as u8, shape });
        }
        let stack = inv.selected_stack();
        let placed = stack.item.places().filter(|_| !stack.is_empty())?;
        let pos = hit.block + hit.normal;
        if !self.sim.world.get_block(pos).is_some_and(|b| factory::cell_free_for(placed, b)) {
            return None;
        }
        // The body is the authority's to check: don't place a solid block where the player stands.
        if self.body_blocks(placed, pos) {
            return None;
        }
        if block::is_closed_door(placed) {
            let top = pos + IVec3::new(0, 1, 0);
            if !self.sim.world.get_block(top).is_some_and(block::replaceable) || self.body_blocks(placed, top) {
                return None;
            }
        }
        if placed == block::FORESTER && self.forester_refused().is_some() {
            return None;
        }
        let facing = if placed == block::OUTLET {
            self.outlet_facing(hit.normal)
        } else if matches!(placed, block::QUARRY | block::FORESTER) {
            self.placing_facing()
        } else {
            factory::dir_from_yaw(body.yaw)
        };
        Some(Action::PlaceBlock { pos, slot: inv.selected as u8, facing, against: hit.block })
    }

    /// Sound material of the block the player is standing on (checks the footprint corners so
    /// standing on an edge still finds the supporting block).
    fn ground_material(&self) -> Option<u8> {
        let p = self.body().pos;
        let y = (p.y - 0.05).floor() as i32;
        let hw = player::HALF_WIDTH;
        for (dx, dz) in [(0.0, 0.0), (-hw, -hw), (hw, -hw), (hw, hw), (-hw, hw)] {
            let b = self.sim.world.get_block(IVec3::new((p.x + dx).floor() as i32, y, (p.z + dz).floor() as i32))?;
            if block::SOLID[b as usize] {
                return Some(block::def(b).sound);
            }
        }
        None
    }
}
