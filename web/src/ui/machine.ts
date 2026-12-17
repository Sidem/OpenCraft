// Machine panel: opens when the player right-clicks a smelter, constructor or filter (the engine asks with
// `take_panel_request`). It shows inside the inventory screen in place of the build menu (`InventoryPanel.open`'s
// `beside`), so items move between the two like a chest: click a slot with a stack held to put it in, click a filled
// slot to take it, Shift-click an inventory stack to put it in. Shows what the machine is doing, its buffers, the
// recipe choice for machines where the player picks it, where a filter sends what (ui/filter-panel.ts), one-click put-in buttons, a
// take-output button (a quarry's console is ui/quarry.ts; its Buffers button opens this), a pod launcher's or pad's channel
// (ui/pod-channel.ts), a generator's priority (ui/power-order.ts), and a depot's town (ui/town.ts) or an elevator anchor's climb (ui/elevator.ts) on top. Sections a machine doesn't use are hidden.
// Everything shown is read from the engine each frame (`machine_panel`); buttons queue engine actions. What it takes and
// makes a minute and a second is the table of `rate-table.ts`.
// A new machine with a panel needs no change here unless it adds a buffer role (`ROLE_LABELS`).

import './machine.css';
import type { Game } from '../wasm/engine.js';
import { button, h } from './dom';
import { ElevatorSection } from './elevator';
import { FilterSection } from './filter-panel';
import type { Beside, InventoryPanel } from './inventory';
import { MachineUpgrade } from './machine-upgrade';
import { RecipePicker } from './machine-recipes';
import { ChannelSection } from './pod-channel';
import { PowerPriority } from './power-order';
import { RateTable } from './rate-table';
import { TownSection } from './town';

const ICON_PX = 64;

export class MachinePanel implements Beside {
  readonly el = h('section', 'mp-panel');
  title = '';
  private readonly status = h('p', 'mp-status');
  private readonly powerBtn: HTMLButtonElement;
  private readonly powerDot = h('span', 'mp-switch-dot');
  private readonly powerText = h('span', 'mp-switch-label', 'On');
  private readonly rates: RateTable;
  private readonly efficiency = h('p', 'mp-efficiency');
  private readonly bar = h('div', 'mp-bar-fill');
  private readonly fire = h('span', 'mp-fire');
  private readonly slots = h('div', 'mp-slots');
  private readonly recipeHead = h('h3', '', 'Recipe');
  private readonly recipes: RecipePicker;
  private readonly inserts = h('div', 'mp-inserts');
  private readonly put = h('section', 'mp-put');
  private readonly progress = h('div', 'mp-bar');
  private readonly filter: FilterSection;
  private readonly take: HTMLButtonElement;
  private readonly channel: ChannelSection;
  private readonly town: TownSection;
  private readonly elevator: ElevatorSection;
  private readonly upgrade: MachineUpgrade;
  private readonly priority: PowerPriority;
  private readonly roleLabels: Map<number, string>;
  private pos: [number, number, number] = [0, 0, 0];
  private block = -1;
  private drawn = '';
  private shown = false;

  constructor(
    private readonly game: Game,
    private readonly icon: (item: number) => HTMLCanvasElement,
    private readonly inventory: InventoryPanel,
  ) {
    this.roleLabels = new Map([
      [game.panel_role_input(), 'In'],
      [game.panel_role_fuel(), 'Fuel'],
      [game.panel_role_output(), 'Out'],
      [game.panel_role_store(), 'Store'],
    ]);
    this.progress.append(this.bar);
    this.take = button('secondary-btn mp-take', 'Take output', () => {
      this.game.take_machine_output(...this.pos);
    });
    this.powerBtn = button('secondary-btn mp-switch hidden', '', () => {
      this.game.set_machine_enabled(...this.pos, !this.game.machine_enabled(...this.pos));
    });
    this.powerBtn.title = 'Turn off to stop this machine using electricity or fuel';
    this.powerBtn.append(this.powerDot, this.powerText);
    const top = h('div', 'mp-status-row');
    top.append(this.status, this.powerBtn);
    this.upgrade = new MachineUpgrade(game, icon);
    this.rates = new RateTable(game, icon);
    this.priority = new PowerPriority(game);
    const state = h('section', 'mp-state');
    state.append(this.upgrade.el, top, this.priority.el, this.rates.el, this.efficiency, this.progress, this.fire, this.slots, this.take);

    this.put.append(h('h3', '', 'Put in from your inventory'), this.inserts);
    this.filter = new FilterSection(game, icon);
    this.channel = new ChannelSection(game);
    this.town = new TownSection(game, icon);
    this.elevator = new ElevatorSection(game, icon);
    this.recipes = new RecipePicker(game, icon, (id) => {
      const current = this.game.machine_panel(...this.pos)[1];
      this.game.set_machine_recipe(...this.pos, current === id ? -1 : id);
    });
    this.el.append(this.town.el, this.elevator.el, state, this.channel.el, this.filter.el, this.recipeHead, this.recipes.el, this.put);
  }

  get isOpen(): boolean {
    return this.shown;
  }

  /** Opens the inventory screen with the panel of the machine at a position (does nothing if it has none). */
  open(x: number, y: number, z: number): void {
    const data = this.game.machine_panel(x, y, z);
    if (data.length === 0) return;
    this.pos = [x, y, z];
    if (data[0] !== this.block) {
      this.block = data[0];
      this.recipes.build(data[0]);
    }
    this.recipes.reveal();
    this.title = this.game.machine_name(x, y, z) || this.game.block_name(data[0]);
    this.drawn = '';
    this.shown = true;
    this.inventory.open(null, this);
  }


  closed(): void {
    this.shown = false;
  }

  /** Shift-click on inventory slot `slot`: puts that item in if the machine takes it (a filter with its item picker
   * open: adds the item to the way the picker is for). */
  shiftSlot(slot: number): boolean {
    const g = this.game;
    if (g.slot_count(slot) > 0 && this.filter.shiftItem(g.slot_item(slot))) return true;
    if (g.slot_count(slot) === 0 || !g.machine_wants(...this.pos, g.slot_item(slot))) return false;
    g.insert_into_machine(...this.pos, g.slot_item(slot));
    return true;
  }

  wants(item: number): boolean {
    return this.game.machine_wants(...this.pos, item);
  }

  /** Redraws whatever changed; cheap when nothing did. Called every frame by the inventory screen; false once the
   * machine is gone. */
  update(): boolean {
    const g = this.game;
    const data = g.machine_panel(...this.pos);
    if (data.length === 0) return false;
    const [, recipe, progress, fire, choosable, count] = data;
    this.bar.style.transform = `scaleX(${progress / 1000})`;
    this.upgrade.update(this.pos);
    this.priority.update(this.pos);
    this.title = g.machine_name(...this.pos) || this.title; // an upgrade changes the Mk in the heading
    this.town.update(this.pos);
    this.elevator.update(this.pos);
    const channel = this.channel.update(this.pos);
    // The running average moves a little every frame, so it is outside the redraw key below.
    const efficiency = g.machine_efficiency(...this.pos);
    if (this.efficiency.textContent !== efficiency) this.efficiency.textContent = efficiency;
    const percent = g.machine_efficiency_percent(...this.pos);
    this.efficiency.dataset.level = percent < 0 ? 'idle' : percent >= 98 ? 'full' : percent >= 60 ? 'ok' : 'low';
    // The status line carries live numbers (a generator's kJ lit), so it follows every frame too.
    const status = g.machine_status(...this.pos);
    if (this.status.textContent !== status) this.status.textContent = status;
    const switchable = g.machine_switchable(...this.pos);
    const enabled = switchable && g.machine_enabled(...this.pos);
    this.powerBtn.classList.toggle('hidden', !switchable);
    if (switchable) {
      this.powerBtn.dataset.on = enabled ? 'true' : 'false';
      this.powerBtn.setAttribute('aria-pressed', enabled ? 'true' : 'false');
      this.powerText.textContent = enabled ? 'On' : 'Off';
    }
    // The rates follow the machine's Mk (an upgrade) and research's bonus, so they are read every frame too.
    this.rates.update(this.pos);
    // Everything else changes rarely: redraw it only when the rest of the data or the inventory does. The recipe cards'
    // times depend on the Mk, which is in the title.
    data[2] = 0;
    const filter = g.machine_filter(...this.pos);
    const key = `${data.join(',')}|${g.inventory_version()}|${channel}|${filter}|${this.title}|${enabled ? 1 : 0}`;
    if (key === this.drawn) return true;
    this.drawn = key;

    this.fire.textContent = fire > 0 ? `Fire: ${fire} s left` : '';
    this.slots.replaceChildren();
    let output = -1;
    let held = 0;
    let intake = false; // an electric miner has only an output: nothing to put in
    // A silo has 144 slots: show only the ones that hold something.
    const many = count > 12;
    for (let i = 0; i < count; i++) {
      const role = data[6 + i * 3], item = data[7 + i * 3], n = data[8 + i * 3];
      if (role === g.panel_role_output()) output = Math.max(output, 0) + n;
      else {
        intake = true;
        if (n > 0) held = item;
      }
      if (many && n === 0) continue;
      this.slots.append(this.slotView(this.roleLabels.get(role) ?? '', item, n, i));
    }
    this.take.disabled = output <= 0;
    this.take.classList.toggle('hidden', output < 0);

    const filtering = filter.length > 0;
    this.filter.el.classList.toggle('hidden', !filtering);
    this.put.classList.toggle('hidden', filtering || !intake);
    this.progress.classList.toggle('hidden', filtering);
    // The filter's cards say the same as its status line.
    this.status.classList.toggle('hidden', filtering);
    if (filtering) this.filter.update(this.pos, filter, held, this.inventoryTotals());
    this.recipeHead.classList.toggle('hidden', this.recipes.isEmpty);
    this.recipes.el.classList.toggle('hidden', this.recipes.isEmpty);
    this.recipes.update(recipe === 0xffffffff ? -1 : recipe, choosable === 1, this.pos);
    this.recipeHead.textContent = choosable ? 'Choose what it makes' : 'It makes (from what it gets)';
    if (!filtering && intake) this.drawInserts();
    return true;
  }

  /** Each item in the inventory with how many there are. */
  private inventoryTotals(): Map<number, number> {
    const g = this.game;
    const totals = new Map<number, number>();
    for (let s = 0; s < g.inventory_size(); s++) {
      const n = g.slot_count(s);
      if (n > 0) totals.set(g.slot_item(s), (totals.get(g.slot_item(s)) ?? 0) + n);
    }
    return totals;
  }

  /** One button per item in the inventory that the machine would take now. */
  private drawInserts(): void {
    const g = this.game;
    const selfFuels = g.machine_self_fuels(...this.pos);
    const buttons: HTMLElement[] = [];
    for (const [item, n] of this.inventoryTotals()) {
      if (!g.machine_wants(...this.pos, item)) continue;
      if (selfFuels && n > 1) {
        const one = button('secondary-btn mp-insert mp-insert-one', '', () =>
          g.insert_into_machine_count(...this.pos, item, 1),
        );
        one.dataset.item = String(item);
        one.dataset.count = '1';
        one.title = 'This miner fuels itself from the coal it digs — 1 is enough to start';
        one.append(this.iconCanvas(item, 'mp-chip-icon'), `Start with 1 ${g.item_name(item)}`);
        buttons.push(one);
      }
      const b = button('secondary-btn mp-insert', '', () => g.insert_into_machine(...this.pos, item));
      b.dataset.item = String(item);
      b.dataset.count = String(n);
      b.append(this.iconCanvas(item, 'mp-chip-icon'), `${g.item_name(item)} ×${n}`);
      buttons.push(b);
    }
    if (buttons.length === 0) buttons.push(h('p', 'mp-note', 'Nothing in your inventory goes in here right now.'));
    this.inserts.replaceChildren(...buttons);
  }

  /** A slot of the panel: with a stack held, a click puts it in (as far as the machine takes it); otherwise a click
   * on a filled slot takes its stack into the inventory (a stuck input too). */
  private slotView(label: string, item: number, n: number, index: number): HTMLElement {
    const box = h('div', 'mp-slot');
    const slot = h('div', 'slot mp-takeable');
    slot.dataset.slot = 'machine'; // for the inventory screen's controls bar
    slot.dataset.item = n > 0 ? String(item) : '';
    slot.dataset.count = n > 0 ? String(n) : '';
    if (n > 0) {
      slot.append(this.iconCanvas(item, ''), h('span', 'count', n > 1 ? String(n) : ''));
    }
    slot.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      if (this.game.cursor_count() > 0) this.game.insert_cursor_into_machine(...this.pos);
      else if (n > 0) this.game.take_machine_slot(...this.pos, index);
    });
    box.append(slot, h('span', 'mp-slot-label', label));
    return box;
  }

  private iconCanvas(item: number, className: string): HTMLCanvasElement {
    const c = h('canvas', className);
    c.width = c.height = ICON_PX;
    c.getContext('2d')!.drawImage(this.icon(item), 0, 0);
    return c;
  }
}
