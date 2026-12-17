// Inventory and build screen (E): 9 hotbar + 45-slot backpack pages (5×9, up to 279 with a Mk5 hauler pack),
// equipment slots, unified search (Enter or Space focuses it; filters backpack, hotbar, box, build & creative menus),
// rich hover tooltips (`item-tooltip.ts`), storage box / machine panels (`Beside`), controls bar (`slot-controls.ts`),
// personal drone orders (`drone-slots.ts`), items left on the ground (`pickup-list.ts`), and box slot locks (`box-locks.ts`).

import './inventory.css';
import type { Game } from '../wasm/engine.js';
import { BuildMenu } from './crafting';
import { hasWord, relatedWords } from './craft-terms';
import { CreativeMenu, withCreativeTabs } from './creative';
import { DragThrow } from './drag-throw';
import { BoxLabel } from './box-label';
import { BoxLocks } from './box-locks';
import { MachineUpgrade } from './machine-upgrade';
import { button, h } from './dom';
import { GearFigure } from './gear-figure';
import { GearUpgrades } from './gear-upgrade';
import { ItemTooltip } from './item-tooltip';
import { Pager } from './pager';
import { type SlotContext, SlotControls } from './slot-controls';
import { drawSlot, ICON_PX, type SlotView } from './slot-view';
import { DroneSlots } from './drone-slots';
import { PickupList } from './pickup-list';
import { MealReserveBar } from './meal-reserve';
import { bindInventoryKeys } from './inventory-keys';
import type { TodoList } from './todo';

/** Backpack slots on a page: five rows of nine (45 slots per page). */
const PAGE_SLOTS = 45;

/** A panel shown beside the inventory in place of the build menu (a machine's: `machine.ts`). */
export interface Beside {
  readonly el: HTMLElement;
  readonly title: string;
  /** Redraws what changed; false once what it shows is gone (the screen then closes). Called every frame. */
  update(): boolean;
  /** Shift-click on inventory slot `slot`: true if it took the stack. */
  shiftSlot(slot: number): boolean;
  /** Whether Shift-click would put `item` in (for the controls bar). */
  wants(item: number): boolean;
  /** The screen closed. */
  closed(): void;
}

export class InventoryPanel {
  /** Called after the panel closes. `resume` is true when play should continue (E, or a click outside). */
  onClose: (resume: boolean) => void = () => {};
  /** Called after something was crafted. */
  onCraft: () => void = () => {};

  private readonly backdrop = h('div', 'inv-backdrop hidden');
  private readonly dialog = h('div', 'inv');
  private readonly slots: SlotView[] = [];
  private readonly gear: SlotView[] = [];
  /** The left hand's slot (`offhand.ts` shows the same stack in the HUD). */
  private readonly offhand: SlotView;
  private readonly gearUpgrades: GearUpgrades;
  private readonly figure: GearFigure;
  private readonly packPager = new Pager();
  private readonly cursor: SlotView;
  private version = -1;
  private readonly title = h('h2', '', 'Inventory & build');
  private readonly search = h('input', 'inv-search') as HTMLInputElement;
  private readonly packMatch = h('span', 'inv-match-note hidden');
  private readonly menu: BuildMenu;
  private readonly creative: CreativeMenu | null;
  private readonly tooltip: ItemTooltip;
  private readonly wordCache = new Map<number, string>();
  private boxTotals: Map<number, number> | null = null;
  /** The column beside the backpack: the build menu, with the item picker's tabs in a creative world. */
  private readonly right: HTMLElement;
  private readonly boxSection = h('section', 'inv-box hidden');
  private readonly boxGrid = h('div', 'inv-grid inv-box-grid');
  private readonly boxSlots: SlotView[] = [];
  private readonly boxLabel: BoxLabel;
  private readonly boxLocks: BoxLocks;
  private readonly boxUpgrade: MachineUpgrade;
  /** How many of `boxSlots` are showing. */
  private boxShown = 0;
  /** The open box's position, or null for the plain inventory screen. */
  private box: [number, number, number] | null = null;
  /** The panel shown beside the inventory, if any. */
  private beside: Beside | null = null;
  private readonly body = h('div', 'inv-body');
  /** Whether Shift was held for the slot click being handled. */
  private shift = false;
  private readonly controls = new SlotControls();
  /** The pointer's last position, to find the slot under it (`showControls`). */
  private pointer: [number, number] = [-1, -1];
  private boxKey = '';
  /** Dragging a stack out of the panel throws it. */
  private readonly drag: DragThrow;
  private readonly meals: MealReserveBar;
  private readonly pickup: PickupList;

  constructor(
    private readonly game: Game,
    private readonly icon: (item: number) => HTMLCanvasElement,
    todo?: TodoList,
  ) {
    this.drag = new DragThrow(this.backdrop, game, () => this.isOpen);
    this.dialog.setAttribute('role', 'dialog');
    this.dialog.setAttribute('aria-modal', 'true');
    this.dialog.setAttribute('aria-labelledby', 'inv-title');
    this.dialog.tabIndex = -1;

    const head = h('div', 'inv-head');
    const title = this.title;
    title.id = 'inv-title';
    this.search.type = 'search';
    this.search.placeholder = 'Search inventory & build (Enter / Space)';
    this.search.setAttribute('aria-label', 'Search inventory and build');
    this.search.addEventListener('input', () => this.applySearch());
    this.search.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && this.search.value) {
        e.preventDefault();
        this.search.value = '';
        this.applySearch();
      } else if (!this.box && !this.beside) {
        this.menu.handleSearchKey(e);
      }
    });
    const close = h('button', 'close-btn', '×');
    close.type = 'button';
    close.setAttribute('aria-label', 'Close inventory');
    close.addEventListener('click', () => this.close(true));
    head.append(title, this.search, close);

    // Backpack (slots 9..35) above the hotbar (0..8), as in the HUD.
    const size = game.inventory_max_size(), hotbar = game.hotbar_size();
    for (let i = 0; i < size; i++) {
      const slot = this.makeSlot(
        () => {
          if (this.shift && this.beside?.shiftSlot(i)) return;
          if (this.box && this.shift) game.store_slot(...this.box, i);
          else game.click_slot(i, this.shift);
        },
        (shift) => {
          if (shift && !this.holding()) this.box ? game.store_all(...this.box, i) : game.quick_move_all(i);
          else game.right_click_slot(i, shift);
        },
        { takeOne: () => game.take_one_slot(i), putOne: () => game.right_click_slot(i, true) },
      );
      if (i < hotbar) slot.root.append(h('span', 'key', String(i + 1)));
      slot.root.dataset.slot = i < hotbar ? 'hotbar' : 'pack';
      this.slots.push(slot);
    }
    const pack = h('div', 'inv-grid inv-pack');
    pack.append(...this.slots.slice(hotbar).map((s) => s.root));
    const bar = h('div', 'inv-grid inv-hotbar');
    bar.append(...this.slots.slice(0, hotbar).map((s) => s.root));
    for (let i = 0; i < game.gear_slots(); i++) {
      const slot = this.makeSlot(
        () => game.click_gear(i, this.shift),
        (shift) => shift && game.click_gear(i, true),
      );
      slot.root.dataset.slot = 'gear';
      this.gear.push(slot);
    }
    // The left hand sits with the gear: a click puts the cursor stack in or takes it out (J swaps it with the hotbar).
    this.offhand = this.makeSlot(() => game.click_offhand(), () => {});
    this.offhand.root.dataset.slot = 'hand';
    this.offhand.root.append(h('span', 'key', 'J'));
    const gearSlots = [...this.gear, this.offhand];
    const examples = gearSlots.map((_, i) => game.gear_slot_example(i));
    this.figure = new GearFigure(gearSlots.map((s) => s.root), examples, icon);
    const items = h('section', 'inv-items');
    const boxHead = h('div', 'inv-box-head');
    const takeAll = button('secondary-btn', 'Take all', () => this.box && game.take_machine_output(...this.box));
    const sortBox = button('secondary-btn', 'Sort', () => this.box && game.sort_box(...this.box));
    sortBox.title = `Merge stacks and order them by kind: ${game.sort_kinds()}`;
    this.boxLabel = new BoxLabel(game, icon);
    this.boxLocks = new BoxLocks(game, icon, () => this.boxSlots.slice(0, this.boxShown).map((s) => s.root));
    boxHead.append(h('h3', '', 'Storage box'), this.boxLabel.el, this.boxLocks.chip, sortBox, takeAll);
    this.boxUpgrade = new MachineUpgrade(game, icon);
    this.boxSection.append(boxHead, this.boxUpgrade.el, this.boxGrid);
    const sortPack = button('secondary-btn', 'Sort', () => game.sort_inventory());
    sortPack.title = `Merge stacks and order the backpack by kind: ${game.sort_kinds()} (the hotbar stays as you set it)`;
    const packHead = h('div', 'inv-box-head');
    const drone = new DroneSlots(game, icon, this.slots.map((s) => s.root));
    this.pickup = new PickupList(game, icon);
    packHead.append(h('h3', '', 'Backpack'), this.packMatch, this.packPager.el, this.pickup.button, drone.button, sortPack);
    this.packPager.onChange = () => this.showPackPage();
    this.packPager.wheel(pack);
    this.gearUpgrades = new GearUpgrades(game, icon);
    const gearRow = h('div', 'inv-gear-row');
    gearRow.append(this.figure.el, this.gearUpgrades.el);
    this.meals = new MealReserveBar(game, icon);
    const hotRow = h('div', 'inv-hotbar-row');
    hotRow.append(bar, this.meals.el);
    items.append(h('h3', '', 'Equipment'), gearRow, packHead, pack, h('h3', '', 'Hotbar'), hotRow, drone.bar, this.pickup.bar);

    this.menu = new BuildMenu(game, icon, todo);
    this.menu.onCraft = () => this.onCraft();
    this.creative = game.is_creative() ? new CreativeMenu(game, icon) : null;
    // A creative world adds an "All items" tab beside the build menu.
    this.right = this.creative ? withCreativeTabs(this.menu.el, this.creative) : this.menu.el;
    this.tooltip = new ItemTooltip(game, icon);
    this.tooltip.setBoxTotals(() => this.boxTotals);

    this.body.append(items, this.right, this.boxSection);
    this.dialog.append(head, this.body, this.controls.el);
    this.backdrop.append(this.dialog);

    const cur = h('div', 'slot inv-cursor hidden');
    const curIcon = h('canvas');
    curIcon.width = curIcon.height = ICON_PX;
    const curCount = h('span', 'count');
    cur.append(curIcon, curCount);
    this.cursor = { root: cur, icon: curIcon, count: curCount, item: -1, n: -1 };
    this.backdrop.append(cur);

    this.backdrop.addEventListener('pointerdown', (e) => {
      if (e.target !== this.backdrop) return;
      // Shift-right-click outside, holding a stack: throw one item out and stay.
      if (e.button === 2 && e.shiftKey && this.holding()) game.throw_cursor();
      else this.close(true);
    });
    this.backdrop.addEventListener('pointermove', (e) => this.moveCursor(e.clientX, e.clientY));
    this.backdrop.addEventListener('contextmenu', (e) => e.preventDefault());
    bindInventoryKeys({
      isOpen: () => this.isOpen,
      close: (resume) => this.close(resume),
      focusSearch: () => (this.search.focus(), this.search.select()),
    });
    document.body.append(this.backdrop);
  }

  get isOpen(): boolean {
    return !this.backdrop.classList.contains('hidden');
  }

  /** Opens the Inventory & Build screen directly to `item`'s recipe guide. */
  openRecipe(item: number): void {
    this.open(null, null);
    this.menu.openRecipe(item);
  }

  /** Opens the screen, on the box at `box` if given, or with `beside` in place of the build menu. */
  open(box: [number, number, number] | null = null, beside: Beside | null = null): void {
    if (this.beside !== beside) {
      this.beside?.el.remove();
      this.beside?.closed();
      if (beside) this.body.append(beside.el);
    }
    this.beside = beside;
    this.box = box;
    this.boxLabel.open(box);
    this.showBoxSlots(box ? this.game.box_slots(...box).length / 2 : 0);
    this.boxLocks.open(box);
    this.boxSection.classList.toggle('hidden', !box);
    this.right.classList.toggle('hidden', !!box || !!beside);
    this.dialog.classList.toggle('inv-with-box', !!box || !!beside);
    this.title.textContent = beside ? beside.title : box ? 'Storage box' : 'Inventory & build';
    this.search.placeholder = box
      ? 'Search inventory & box (Enter / Space)'
      : beside
        ? 'Search inventory (Enter / Space)'
        : 'Search inventory & build (Enter / Space)';
    this.search.value = '';
    this.menu.setSearch('');
    this.creative?.setSearch('');
    this.backdrop.classList.remove('hidden');
    this.version = -1;
    this.boxKey = '';
    this.update();
    this.dialog.focus();
  }

  /** Makes the box grid `n` slots long. Slots are kept between boxes; a smaller box hides the extras, and an upgraded
   * box has more (called again from `update` when the open box's slot count changes). */
  private showBoxSlots(n: number): void {
    this.boxShown = n;
    while (this.boxSlots.length < n) {
      const i = this.boxSlots.length;
      const slot = this.makeSlot(
        () => this.box && this.game.click_box(...this.box, i, this.shift),
        (shift) => {
          if (!this.box) return;
          if (shift && !this.holding()) this.game.take_all(...this.box, i);
          else this.game.right_click_box(...this.box, i, shift);
        },
        {
          takeOne: () => this.box && this.game.take_one_box(...this.box, i),
          putOne: () => this.box && this.game.right_click_box(...this.box, i, true),
        },
      );
      slot.root.dataset.slot = 'box';
      this.boxSlots.push(slot);
      this.boxGrid.append(slot.root);
    }
    this.boxSlots.forEach((s, i) => s.root.classList.toggle('hidden', i >= n));
  }

  close(resume: boolean): void {
    if (!this.isOpen) return;
    this.backdrop.classList.add('hidden');
    this.tooltip.hide();
    this.menu.close();
    this.beside?.el.remove();
    this.beside?.closed();
    this.beside = null;
    this.onClose(resume);
  }

  /** Redraws whatever changed since the last call. Cheap when nothing did; call every frame. */
  update(): void {
    if (!this.isOpen) return;
    if (this.beside && !this.beside.update()) {
      this.close(true); // the machine is gone
      return;
    }
    if (this.beside) this.title.textContent = this.beside.title;
    const g = this.game;
    this.boxLabel.update();
    if (this.box) this.boxUpgrade.update(this.box);
    const v = g.inventory_version();
    const boxData = this.box ? g.box_slots(...this.box) : null;
    if (boxData && boxData.length === 0) {
      this.close(false); // the box is gone
      return;
    }
    if (boxData && boxData.length / 2 !== this.boxShown) this.showBoxSlots(boxData.length / 2); // upgraded: more slots
    this.boxLocks.update();
    this.meals.update();
    this.pickup.update();
    const boxKey = boxData ? boxData.join(',') : '';
    if (v === this.version && boxKey === this.boxKey) return this.showControls();
    this.version = v;
    this.boxKey = boxKey;
    if (boxData) {
      this.boxTotals = new Map();
      for (let i = 0; i < boxData.length / 2; i++) {
        const item = boxData[i * 2], n = boxData[i * 2 + 1];
        this.drawSlot(this.boxSlots[i], item, n);
        if (n > 0) {
          const add = g.tool_uses(item) > 0 ? 1 : n;
          this.boxTotals.set(item, (this.boxTotals.get(item) ?? 0) + add);
        }
      }
    } else {
      this.boxTotals = null;
    }

    const selected = g.selected_slot(), hotbar = g.hotbar_size();
    this.slots.forEach((s, i) => {
      this.drawSlot(s, g.slot_item(i), g.slot_count(i));
      s.root.classList.toggle('selected', i < hotbar && i === selected);
    });
    this.gear.forEach((s, i) => {
      const item = g.worn_item(i);
      this.drawSlot(s, item, item ? 1 : 0);
      if (!item) s.root.title = `${g.gear_slot_name(i)}: nothing worn (Shift-click gear in your pack to wear it)`;
    });
    this.drawSlot(this.offhand, g.offhand_item(), g.offhand_count());
    if (!g.offhand_count()) this.offhand.root.title = 'Left hand: tools (scanner, drill, telescope, line hook) or lights · J swaps';
    this.showPackPage();
    this.figure.update([...this.gear.map((_, i) => g.worn_item(i) !== 0), g.offhand_count() > 0]);
    this.gearUpgrades.update();
    this.drawSlot(this.cursor, g.cursor_item(), g.cursor_count());
    this.cursor.root.classList.toggle('hidden', g.cursor_count() === 0);

    if (!this.box && !this.beside) this.menu.update();
    this.showControls();
    this.tooltip.refresh();
  }

  /** The controls bar for the slot under the pointer (looked up every frame: machine slots are rebuilt as they change)
   * and the held stack. */
  private showControls(): void {
    const el = document.elementFromPoint(...this.pointer)?.closest<HTMLElement>('[data-slot]');
    const kind = (el?.dataset.slot ?? null) as SlotContext['kind'];
    const item = Number(el?.dataset.item || 0);
    const held = this.holding() ? this.game.cursor_item() : 0;
    const handOk = !held || this.game.offhand_allowed(held);
    this.controls.show({ kind, item, held, shift: kind ? this.shiftLabel(kind, item) : '', handOk });
  }

  /** What Shift-click does with the stack in a slot of `kind`, in the controls bar's words. */
  private shiftLabel(kind: string, item: number): string {
    if (kind === 'box') return 'Move to inventory';
    if (this.box) return 'Move to the box';
    if (this.beside?.wants(item)) return `Put in the ${this.beside.title}`;
    if (this.game.gear_blurb(item)) return 'Wear it';
    if (this.game.is_player_food(item)) return 'Pack in the meal slot';
    return kind === 'hotbar' ? 'Move to backpack' : 'Move to hotbar';
  }

  private applySearch(): void {
    const q = this.search.value;
    this.packPager.page = 0;
    this.showPackPage();
    this.menu.setSearch(q);
    this.creative?.setSearch(q);
  }

  private matchesItem(item: number, words: string[]): boolean {
    if (!item) return false;
    let text = this.wordCache.get(item);
    if (text === undefined) {
      const name = this.game.item_name(item);
      text = `${name} ${this.game.item_kind_name(item)} ${this.game.gear_blurb(item)} ${relatedWords(name)}`.toLowerCase();
      this.wordCache.set(item, text);
    }
    return words.every((w) => hasWord(text!, w));
  }

  /** Shows the backpack slots of the current page, or all matching backpack slots across every page while searching. */
  private showPackPage(): void {
    const hotbar = this.game.hotbar_size(), open = this.game.inventory_size();
    const words = this.search.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const filtering = words.length > 0;
    const mark = (s: SlotView) => {
      const hit = filtering && s.n > 0 && this.matchesItem(s.item, words);
      s.root.classList.toggle('inv-match', hit);
      s.root.classList.toggle('inv-dim', filtering && !hit);
    };
    for (let i = 0; i < hotbar; i++) mark(this.slots[i]);
    for (const s of this.gear) mark(s);
    mark(this.offhand);
    for (let i = 0; i < this.boxShown; i++) mark(this.boxSlots[i]);

    if (filtering) {
      const hits: number[] = [];
      for (let i = hotbar; i < open; i++) {
        if (this.slots[i].n > 0 && this.matchesItem(this.slots[i].item, words)) hits.push(i);
      }
      const pages = Math.max(1, Math.ceil(hits.length / PAGE_SLOTS));
      this.packPager.set(Array.from({ length: pages }, (_, i) => ({ title: `Matches page ${i + 1} of ${pages}` })));
      const pageHits = new Set(hits.slice(this.packPager.page * PAGE_SLOTS, (this.packPager.page + 1) * PAGE_SLOTS));
      this.slots.forEach((s, i) => {
        if (i < hotbar) return;
        const show = pageHits.has(i);
        s.root.classList.toggle('hidden', !show);
        s.root.classList.toggle('inv-match', show);
        s.root.classList.remove('inv-dim');
      });
      this.packMatch.textContent = hits.length === 0 ? 'No matches' : hits.length === 1 ? '1 match' : `${hits.length} matches`;
      this.packMatch.classList.remove('hidden');
      return;
    }

    this.packMatch.classList.add('hidden');
    const pages = Math.max(1, Math.ceil((open - hotbar) / PAGE_SLOTS));
    this.packPager.set(Array.from({ length: pages }, (_, i) => ({ title: `Backpack page ${i + 1} of ${pages}` })));
    const first = hotbar + this.packPager.page * PAGE_SLOTS;
    this.slots.forEach((s, i) => {
      if (i < hotbar) return;
      s.root.classList.toggle('hidden', i >= open || i < first || i >= first + PAGE_SLOTS);
      s.root.classList.remove('inv-match', 'inv-dim');
    });
  }

  /** Whether the cursor holds a stack. */
  private holding(): boolean {
    return this.game.cursor_count() > 0;
  }

  /** A slot that calls `click` on a left click (`this.shift` tells whether Shift was held) and `rightClick`
   * on a right click, with whether Shift was held. With Ctrl (or Cmd) held instead, `ctrl` takes over: a left click
   * takes one item onto the cursor, a right click puts one down (nothing when the hand is empty). */
  private makeSlot(
    click: () => void,
    rightClick: (shift: boolean) => void,
    ctrl?: { takeOne: () => void; putOne: () => void },
  ): SlotView {
    const root = h('div', 'slot inv-slot');
    const icon = h('canvas');
    icon.width = icon.height = ICON_PX;
    const count = h('span', 'count');
    root.append(icon, count);
    root.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 && e.button !== 2) return;
      e.preventDefault();
      this.drag.press(e, !this.holding() && !!root.dataset.item);
      this.shift = e.shiftKey;
      if (ctrl && !e.shiftKey && (e.ctrlKey || e.metaKey)) {
        if (e.button === 0) ctrl.takeOne();
        else if (this.holding()) ctrl.putOne();
      } else if (e.button === 2) rightClick(e.shiftKey);
      else click();
      this.moveCursor(e.clientX, e.clientY);
      this.update();
    });
    return { root, icon, count, item: -1, n: -1 };
  }

  private drawSlot(s: SlotView, item: number, n: number): void {
    drawSlot(this.game, this.icon, s, item, n);
  }

  /** Follows the pointer (on moves and clicks): the held stack, and where `showControls` looks. */
  private moveCursor(x: number, y: number): void {
    this.pointer = [x, y];
    this.cursor.root.style.transform = `translate(${x}px, ${y}px) translate(-50%, -50%)`;
  }
}
