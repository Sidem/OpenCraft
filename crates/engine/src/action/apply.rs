//! `Sim::apply`: what each action does when its tick comes. Joining and leaving are handled first (they
//! do not need the player to be here yet); everything else goes through `apply_to_player`, one arm per
//! action, which hands the longer ones to `blocks.rs` and `clicks.rs` or to the module that owns the rule.
//! To add an action: its variant in `action.rs`, its arm here and its bytes in `codec.rs`.

use crate::item::BLADERANG;
use crate::research::Unlock;
use crate::sim::{Away, PlayerCore, PlayerId, Sim, SimEvent};
use crate::tools;

use super::Action;

impl Sim {
    pub fn apply(&mut self, player: PlayerId, action: Action) {
        let slot = player.0 as usize;
        match action {
            Action::Join { key } => {
                self.rest.forget(player);
                if self.players.len() <= slot {
                    self.players.resize_with(slot + 1, || None);
                }
                if self.players[slot].is_none() {
                    let back = self.away.iter().position(|a| key != 0 && a.key == key);
                    let (mut inventory, mut hunger) = back
                        .map(|i| {
                            let a = self.away.remove(i);
                            (a.inventory, a.hunger)
                        })
                        .unwrap_or_else(|| (Default::default(), crate::food::Hunger::full()));
                    if self.mode == crate::mode::Mode::Normal && self.starter_grants.active {
                        let id_key = crate::food::identity_key(player, key);
                        for (item, count) in
                            self.starter_grants.grant_on_entry(id_key, &mut inventory, &mut hunger, &mut self.codex)
                        {
                            self.events.push(SimEvent::Gained { player, item, count });
                        }
                        if back.is_none() {
                            inventory.selected = crate::inventory::NO_SLOT;
                        }
                    }
                    self.players[slot] = Some(PlayerCore {
                        inventory,
                        key,
                        crafts: Default::default(),
                        helpers: Default::default(),
                        hunger,
                    });
                }
            }
            Action::Leave { pos } => {
                self.rest.forget(player);
                self.recall_drone(player);
                self.lifter_leave(player, pos);
                let Some(mut core) = self.players.get_mut(slot).and_then(Option::take) else { return };
                core.crafts.cancel_all(&mut core.inventory, player, &mut self.events);
                if core.key != 0 {
                    self.away.retain(|a| a.key != core.key);
                    self.away.push(Away { key: core.key, pos, inventory: core.inventory, hunger: core.hunger });
                }
            }
            _ => self.apply_to_player(player, action),
        }
    }

    /// Everything except joining and leaving, which needs the player to be here.
    fn apply_to_player(&mut self, player: PlayerId, action: Action) {
        let Some(Some(core)) = self.players.get_mut(player.0 as usize) else { return };
        let inv = &mut core.inventory;
        match action {
            Action::Join { .. } | Action::Leave { .. } => {}
            Action::BreakBlock { pos } => self.break_block(player, pos),
            Action::MineWide { pos, face } => self.mine_wide(player, pos, face),
            Action::GrowGrass { pos } => self.check_grass(pos),
            Action::FreezeWater { pos } => self.freeze_water(pos),
            Action::CheckIceMelt { pos } => self.check_ice(pos),
            Action::MeltInventoryIce { pos } => self.melt_inventory_ice(player, pos),
            Action::ChopTree { pos, at, from } => self.chop_tree(player, pos, at, from),
            Action::PlacePass(plan) => self.place_pass(player, plan),
            Action::PlaceBlock { pos, slot, facing, against } => self.place_block(player, pos, slot, facing, against),
            Action::PlaceShaped { pos, slot, shape } => self.place_shaped(player, pos, slot, shape),
            Action::TakeContents { pos } => {
                let from_box = self.factory.box_slots(pos).is_some();
                let events = &mut self.events;
                self.factory.take_contents(pos, |item, n| {
                    let taken = n - inv.add(item, n);
                    if taken > 0 {
                        if from_box {
                            events.push(SimEvent::Taken { player, item, count: taken });
                        } else {
                            events.push(SimEvent::Gained { player, item, count: taken });
                        }
                    }
                    taken
                });
            }
            Action::TakeBeltItem { pos, item, at } => {
                let events = &mut self.events;
                self.factory.take_belt_item(pos, item, at, |item, n| {
                    let taken = n - inv.add(item, n);
                    if taken > 0 {
                        events.push(SimEvent::Gained { player, item, count: taken });
                    }
                    taken
                });
            }
            Action::TakeMachineSlot { pos, slot } => {
                let events = &mut self.events;
                self.factory.take_slot(pos, slot as usize, |item, n| {
                    let taken = n - inv.add(item, n);
                    if taken > 0 {
                        events.push(SimEvent::Gained { player, item, count: taken });
                    }
                    taken
                });
            }
            Action::SetRecipe { pos, recipe } => {
                let recipe = (recipe != u16::MAX).then_some(recipe);
                if recipe.is_some_and(|i| !self.factory.research.has(Unlock::MachineRecipe(i))) {
                    return;
                }
                for s in self.factory.set_recipe(pos, recipe).unwrap_or_default() {
                    let left = inv.add(s.item, s.count);
                    if left > 0 {
                        self.events.push(SimEvent::Thrown { player, item: s.item, count: left });
                    }
                }
            }
            Action::FilterPick { pos, item, out } => self.factory.filter_pick(pos, item, out),
            Action::FilterRest { pos, out } => self.factory.filter_rest(pos, out),
            Action::SetHarbourProduct { pos, item } => {
                let ok = match crate::stock::species_of_pair(item) {
                    Some(sp) => self.starter_pair_eligible(sp, Some(pos)),
                    None => true,
                };
                if ok {
                    self.settlements.set_product(pos, item);
                }
            }
            Action::OpenVault { pos, dials } => self.open_vault(player, pos, dials),
            Action::SetSensor { pos, rule } => self.factory.set_sensor(pos, rule),
            Action::ConfigureSensor { pos, config } => self.factory.configure_sensor(pos, config),
            Action::SetBreaker { pos, channel, closed } => self.factory.set_breaker(pos, channel, closed),
            Action::ConnectSignal { from, to } => self.factory.connect_signal(from, to),
            Action::CutSignal { from, to } => self.factory.cut_signal(from, to),
            Action::FlipSwitch { pos } => self.factory.flip_switch(pos),
            Action::BenchPick { pos, puzzle } => self.factory.pick_puzzle(pos, puzzle),
            Action::BenchRun { pos } => self.factory.run_bench(pos),
            Action::BenchPost { pos, post } => self.factory.flip_post(pos, post),
            Action::Rest(crate::rest::Lying { at, pace }) => self.rest(player, at, pace),
            Action::SetChannel { pos, channel } => self.factory.set_channel(pos, channel),
            Action::LabelBox { pos, label } => self.factory.set_box_label(pos, label),
            Action::LockBoxSlot { pos, slot, on } => self.factory.lock_box_slot(pos, slot as usize, on),
            Action::LessonTaught { bit } => self.taught |= crate::lessons::mask(bit),
            Action::ClearCover { pos } => {
                // The bladerang may be anywhere on the player: a thrown one cuts on after a slot change.
                if inv.count(BLADERANG) > 0 || inv.offhand.item == BLADERANG {
                    self.world.clear_cover(pos);
                }
            }
            Action::HangRope { pos, slot } => self.hang_rope(player, pos, slot),
            Action::CastRod { pos, slot } => self.cast_rod(player, pos, slot),
            Action::ReelRod => self.reel_rod(player),
            Action::PlaceGhost { pos, slot, facing } => self.place_ghost(player, pos, slot, facing),
            Action::PlantGhost { pos, block, facing, tier } => self.plant_ghost(pos, block, facing, tier),
            Action::SetGhost { pos, setup } => self.ghosts.add_setup(pos, setup),
            Action::ExactPlans { on } => self.ghosts.exact = on,
            Action::BuildGhost { pos } => self.build_ghost(player, pos),
            Action::MarkRemoval { pos } => self.mark_removal(pos),
            Action::Jetpack { on } => self.set_thrust(player, on),
            Action::Drone { order, at } => self.drone_order(player, order, at),
            Action::RemoveGhost { pos } => {
                self.ghosts.remove_at(pos);
            }
            Action::SetQuarry { pos, width, depth, paused, mode } => {
                self.factory.set_quarry(pos, width, depth, paused, mode)
            }
            Action::SetGrader { pos, spare_ores, floors, width, depth, offset } => {
                self.factory.set_grader(pos, spare_ores, floors, width, depth, offset)
            }
            Action::Rotate { pos } => {
                let s = self.world.shape_anywhere(pos);
                if crate::shape::is_rotatable(s) {
                    self.world.set_shape_anywhere(pos, crate::shape::rotate_cw(s));
                } else if let Some(rot) = self.factory.rotate_in_world(&mut self.world, pos) {
                    for (c, old) in rot.changed {
                        self.block_changed(c, old);
                    }
                    if rot.old_anchor != rot.new_anchor {
                        self.cargo.relocate_port(rot.old_anchor, rot.new_anchor);
                        self.settlements.relocate_depot(rot.old_anchor, rot.new_anchor);
                        if let Some(e) = &mut self.elevator {
                            if e.pos == rot.old_anchor {
                                e.pos = rot.new_anchor;
                            }
                        }
                    }
                    if self.world.block_anywhere_or_generate(pos) == crate::block::OUTLET {
                        self.water_changed(pos, crate::block::OUTLET);
                    }
                }
            }
            Action::BendBelt { pos, bend } => {
                self.factory.set_bend(pos, bend);
            }
            Action::EditSign { pos, line, text, back, ink } => self.signs.edit(pos, line, &text, back, ink),
            Action::SetLed { pos, step, rgb } => self.set_led(pos, step, rgb),
            Action::SetMachineEnabled { pos, on } => self.factory.set_enabled(pos, on),
            Action::Dispatch(change) => self.factory.change_dispatch(change),
            Action::ToggleDoor { pos } => self.toggle_door(pos),
            Action::Connect { pole, to } => self.connect(pole, to),
            Action::Disconnect { pole, to } => self.factory.disconnect(pole, to),
            Action::PlaceTrain { pos, slot } => self.place_train(player, pos, slot),
            Action::TakeTrain { pos } => self.take_train(player, pos),
            Action::PlaceLifter { pos, slot, facing } => self.place_lifter(player, pos, slot, facing),
            Action::TakeLifter { id } => self.take_lifter(player, id),
            Action::BoardLifter { id } => self.board_lifter(player, id),
            Action::ParkLifter { pos, facing } => self.park_lifter(player, pos, facing),
            Action::LiftBox { box_pos, from } => self.lift_box(player, box_pos, from),
            Action::DropBox { target, from } => self.drop_box(player, target, from),
            Action::TrainStop { node, dock, clear } => {
                self.factory.set_stop(node, dock, clear);
            }
            Action::DropStop { train, index } => {
                self.factory.drop_stop(train, index);
            }
            Action::ToggleSignal { pos, slot } => self.toggle_signal(player, pos, slot),
            Action::SetRoute { from, to, clear } => self.set_route(from, to, clear),
            Action::Hover { on } => self.set_hover(player, on),
            Action::Charge { pole, on } => self.set_charge(player, pole, on),
            Action::MarkSite { a, b, level, job } => {
                self.factory.sites.mark(&mut self.world, a, b, level, job);
            }
            Action::MarkTunnel { from, to, size } => {
                self.factory.sites.mark_tunnel(from, to, size);
            }
            Action::RemoveSite { id } => {
                self.factory.sites.remove(id);
            }
            Action::Upgrade { pos, tier } => {
                // `tier` is the kit's colour (`Step::colour`), the same number as the next tier for most families.
                let Some(step) = self.factory.next_upgrade(pos).filter(|s| s.colour == tier) else { return };
                if !self.factory.research.has(Unlock::Upgrade(step.block, step.tier)) || inv.count(step.kit) < step.kits
                {
                    return;
                }
                inv.remove(step.kit, step.kits);
                self.factory.upgrade(pos);
                self.events.push(SimEvent::BlockPlaced { player, pos, block: step.block });
            }
            Action::UpgradeGear { slot } => {
                let research = &self.factory.research;
                inv.upgrade_worn(usize::from(slot), |next| research.has(Unlock::Recipe(next)));
            }
            Action::SetResearch { tech } => self.factory.research.set_current((tech != u8::MAX).then_some(tech)),
            Action::QueueResearch { tech } => self.factory.research.enqueue(tech),
            Action::UnqueueResearch { tech } => self.factory.research.dequeue(tech),
            Action::Insert { pos, item } => {
                // Bulk cooking into a Camp Stove protects the player's last plantable crop seed by default;
                // dragging onto the stove (`InsertCursor`) remains a deliberate override (`HOME-START`).
                let held = inv.count(item);
                let avail = if self.world.block_anywhere_or_generate(pos) == crate::block::STOVE
                    && crate::farm::crop_of_item(item).is_some()
                {
                    held.saturating_sub(1)
                } else {
                    held
                };
                let put = self.factory.insert(pos, item, avail);
                if put > 0 {
                    inv.remove(item, put);
                }
            }
            Action::InsertCount { pos, item, count } => {
                let avail = inv.count(item).min(count);
                let put = self.factory.insert(pos, item, avail);
                if put > 0 {
                    inv.remove(item, put);
                }
            }
            Action::InsertCursor { pos } => {
                let held = inv.cursor;
                let put = if held.is_empty() { 0 } else { self.factory.insert(pos, held.item, held.count) };
                if put > 0 {
                    inv.take_from_cursor(put);
                }
            }
            Action::Craft { recipe, times } => {
                core.crafts.enqueue(inv, &self.factory.research, self.settlements.gear_works(), recipe, times);
            }
            Action::CancelCraft { order } => core.crafts.cancel(order as usize, inv, player, &mut self.events),
            Action::TakeApart { recipe, times } => {
                crate::take_apart::take_apart(inv, recipe as usize, times as u32, player, &mut self.events)
            }
            Action::ClickGear { .. }
            | Action::Offhand { .. }
            | Action::ClickSlot { .. }
            | Action::ClickBox { .. }
            | Action::StoreSlot { .. }
            | Action::QuickMoveAll { .. }
            | Action::StoreAll { .. }
            | Action::TakeAll { .. }
            | Action::RightClickSlot { .. }
            | Action::RightClickBox { .. }
            | Action::TakeOneSlot { .. }
            | Action::TakeOneBox { .. }
            | Action::ThrowCursor
            | Action::ThrowCursorAll
            | Action::SortInventory
            | Action::SortBox { .. } => self.apply_click(player, action),
            Action::CloseInventory => {
                let left = inv.return_cursor();
                if !left.is_empty() {
                    self.events.push(SimEvent::Thrown { player, item: left.item, count: left.count });
                }
            }
            Action::SelectSlot { slot } => inv.select(slot as usize),
            Action::ScrollSlot { delta } => inv.scroll(delta as i32),
            Action::DropSelected { count } => {
                if inv.selected < crate::inventory::HOTBAR_SLOTS {
                    // A tool's count is its uses, so it goes whole.
                    let whole = tools::tool(inv.selected_stack().item).is_some();
                    if let Some((item, count)) = inv.take_slot(inv.selected, if whole { u32::MAX } else { count }) {
                        self.events.push(SimEvent::Thrown { player, item, count });
                    }
                }
            }
            Action::PickUp { item, count } => {
                let left = inv.add(item, count);
                if left < count {
                    self.events.push(SimEvent::Gained { player, item, count: count - left });
                }
                if left > 0 {
                    self.events.push(SimEvent::Thrown { player, item, count: left });
                }
            }
            Action::Give { item, count } => {
                if item.is_valid() {
                    inv.add(item, count);
                    self.codex.record(item);
                }
            }
            Action::UpgradeDeposits => {
                if player == PlayerId(0) {
                    self.upgrade_deposits();
                }
            }
            Action::Ignite { pos, heat } => {
                self.ignite(pos, heat);
            }
            Action::Flame { origin, dir } => self.flame_cast(player, origin, dir),
            Action::PaintFace { pos, face, colour } => self.paint_face(player, pos, face, colour),
            Action::Till { pos } => {
                if let Some(old) = self.farms.till(&mut self.world, pos) {
                    self.block_changed(pos, old);
                    self.events.push(SimEvent::BlockPlaced { player, pos, block: crate::block::FARMLAND });
                }
            }
            Action::Untill { pos } => {
                if self.farms.untill(&mut self.world, pos) {
                    self.block_changed(pos, crate::block::FARMLAND);
                    self.events.push(SimEvent::BlockPlaced { player, pos, block: crate::block::DIRT });
                }
            }
            Action::Sow { pos, slot } => {
                let stack = inv.slots.get(usize::from(slot)).copied().unwrap_or_default();
                let Some(crop) = crate::farm::crop_of_item(stack.item).filter(|_| !stack.is_empty()) else {
                    return;
                };
                let Some(cost) = self.farms.sow_seed_cost(&mut self.world, pos, crop) else { return };
                let free = self.mode == crate::mode::Mode::Creative;
                if !free && inv.count(stack.item) < cost {
                    return;
                }
                if self.farms.commit_sow(&mut self.world, pos, crop, self.tick) {
                    if !free {
                        inv.remove(stack.item, cost);
                    }
                    self.events.push(SimEvent::BlockPlaced { player, pos, block: crate::block::FARMLAND });
                }
            }
            Action::Harvest { pos } => {
                if let Some((item, main, straw)) =
                    self.farms.harvest(&mut self.world, pos, crate::farm::HAND_RECOVERY_PCT, self.tick)
                {
                    // Counts as made, as a rod's catch does, so towns ask for a crop eaten raw (`settlements::Made`).
                    self.settlements.made.insert(item);
                    for (it, qty) in [(item, main), (crate::farm::STRAW_ITEM, straw)] {
                        if qty == 0 {
                            continue;
                        }
                        let left = inv.add(it, qty);
                        if left < qty {
                            self.codex.record(it);
                            self.events.push(SimEvent::Gained { player, item: it, count: qty - left });
                        }
                        if left > 0 {
                            self.events.push(SimEvent::Thrown { player, item: it, count: left });
                        }
                    }
                    self.events.push(SimEvent::BlockPlaced { player, pos, block: crate::block::FARMLAND });
                }
            }
            Action::Fertilize { pos, slot } => {
                let stack = inv.slots.get(usize::from(slot)).copied().unwrap_or_default();
                if stack.is_empty() || !crate::farm::is_fertiliser(stack.item) {
                    return;
                }
                if self.farms.fertilize(&mut self.world, pos, stack.item, 1, self.tick) {
                    if self.mode != crate::mode::Mode::Creative {
                        inv.remove(stack.item, 1);
                    }
                    self.events.push(SimEvent::Consumed { item: stack.item, count: 1 });
                }
            }
            Action::Gather { pos } => {
                let hut = crate::opening::hut_tree(self.opening);
                if let Some((item, count)) =
                    crate::food::fruit::gather(&mut self.fruit, &mut self.world, inv, pos, self.tick, hut)
                {
                    self.settlements.made.insert(item);
                    self.codex.record(item);
                    self.events.push(SimEvent::Gained { player, item, count });
                }
            }
            Action::ClaimStarter => {
                let id_key = crate::food::identity_key(player, core.key);
                for (item, count) in self.starter_grants.claim(id_key, inv, &mut core.hunger, &mut self.codex) {
                    self.events.push(SimEvent::Gained { player, item, count });
                }
            }
            Action::Eat { slot, allow_waste } => {
                if slot == u16::MAX {
                    let item = core.hunger.reserve.item;
                    if core.hunger.reserve.is_empty() || !crate::food::is_edible(item) {
                        return;
                    }
                    if !allow_waste && core.hunger.manual_waste(item) > 0 {
                        return;
                    }
                    core.hunger.reserve.count -= 1;
                    if core.hunger.reserve.count == 0 {
                        core.hunger.reserve = crate::inventory::Stack::default();
                    }
                    core.hunger.eat_item(item);
                    self.events.push(SimEvent::Consumed { item, count: 1 });
                } else {
                    let s = inv.slots.get(usize::from(slot)).copied().unwrap_or_default();
                    if s.is_empty() || !crate::food::is_edible(s.item) {
                        return;
                    }
                    if !allow_waste && core.hunger.manual_waste(s.item) > 0 {
                        return;
                    }
                    if inv.take_slot(usize::from(slot), 1).is_some() {
                        core.hunger.eat_item(s.item);
                        self.events.push(SimEvent::Consumed { item: s.item, count: 1 });
                    }
                }
            }
            Action::PackMeal { slot, count } => {
                if slot == u16::MAX {
                    core.hunger.unpack_to(inv, count);
                } else if slot == crate::food::hunger::MEAL_SLOT_CLICK {
                    core.hunger.click_cursor(inv);
                } else {
                    core.hunger.pack_from(inv, usize::from(slot), count);
                }
            }
            Action::ToggleAutoEat { on } => {
                core.hunger.auto_eat = on;
            }
            Action::SetHome { bed, meal_box } => {
                if !self.bed_at(bed) || !crate::rest::check_shelter(self, bed).sheltered {
                    return;
                }
                let valid_box = meal_box.filter(|b| crate::rest::adjacent_meal_boxes(self, bed).contains(b));
                if let Some(Some(c)) = self.players.get_mut(player.0 as usize) {
                    c.hunger.home = Some(bed);
                    c.hunger.meal_box = valid_box;
                }
            }
            Action::RefillReserve { bed, box_pos } => {
                crate::rest::refill_reserve_from_box(self, player, bed, box_pos);
            }
            Action::SetWake { target } => {
                if let Some(t) = crate::rest::WakeTarget::from_u8(target) {
                    self.rest.set_wake(player, t);
                }
            }
            Action::Pickup(crate::pickup::PickupChange::Skip { item, skip }) => self.pickup.set(core.key, item, skip),
            Action::Pickup(crate::pickup::PickupChange::Grab { id }) => self.events.push(SimEvent::Grab { player, id }),
        }
    }
}
