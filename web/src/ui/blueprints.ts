// Blueprint library (L): every blueprint the player has copied or been sent, in all their worlds, as picture cards
// (blueprint-card.ts) with the newest used first. One click takes a blueprint in hand. Search, folders, copy and paste as
// text (blueprint-filter.ts; Ctrl+C copies the card under the mouse, Ctrl+V adds what was copied), and the world's
// switch between any Mk and the exact one. A deleted blueprint can be taken back from the bar below. The engine holds
// the list while playing; what it looks like between sessions and the player's notes on it are the store's
// (save/blueprint-store.ts). The frame is the dialogs' (base.css).

import './blueprints.css';
import { blueprintRows, type BlueprintLibrary, type BlueprintRow } from '../save/blueprint-store';
import type { Game } from '../wasm/engine.js';
import { BlueprintCards, type CardActions } from './blueprint-card';
import { shareText, shown, type Found } from './blueprint-filter';
import { button, h } from './dom';
import { keyLabels } from './keyboard-layout';

type Entry = Found & BlueprintRow;

/** Milliseconds the bar below stays. */
const SAY_MS = 8000;

export class BlueprintPanel {
  /** Called after the screen closes. `resume` is true when play should continue. */
  onClose: (resume: boolean) => void = () => {};

  private readonly backdrop = h('div', 'mp-backdrop hidden');
  private readonly dialog = h('div', 'mp bp');
  private readonly search = h('input', 'bp-search');
  private readonly mk = h('div', 'bp-mk');
  private readonly tabs = h('div', 'bp-tabs');
  private readonly grid = h('div', 'bp-grid');
  /** What research still locks ghost mode and blueprints behind (hidden once researched). */
  private readonly lock = h('p', 'bp-lock hidden');
  private readonly bar = h('div', 'bp-bar hidden');
  private readonly cards: BlueprintCards;
  private all: Entry[] = [];
  private made = new Map<string, HTMLElement>();
  private folder = '';
  /** Blueprints waiting for the name of their new folder. */
  private naming: string[] | null = null;
  private barTimer = 0;
  /** The card under the mouse, which Ctrl+C copies. */
  private hovered: Entry | null = null;

  constructor(
    private readonly game: Game,
    private readonly library: BlueprintLibrary,
    icon: (item: number) => HTMLCanvasElement,
  ) {
    this.dialog.setAttribute('role', 'dialog');
    this.dialog.setAttribute('aria-modal', 'true');
    this.dialog.setAttribute('aria-label', 'Blueprints');
    this.dialog.tabIndex = -1;
    this.search.type = 'search';
    this.search.placeholder = 'Search';
    this.search.addEventListener('input', () => this.draw());
    const paste = button('secondary-btn', 'Paste', () => void this.pasteClipboard());
    paste.title = 'Add blueprints from copied text (Ctrl + V)';
    const close = button('close-btn', '×', () => this.close(true));
    close.setAttribute('aria-label', 'Close');
    const head = h('div', 'mp-head');
    head.append(h('h2', '', 'Blueprints'), this.search, this.mk, paste, close);
    const body = h('div', 'mp-body');
    body.append(this.lock, this.tabs, this.grid);
    this.cards = new BlueprintCards(game, icon, body);
    this.dialog.append(head, body, this.bar);
    this.backdrop.append(this.dialog);
    this.backdrop.addEventListener('pointerdown', (e) => {
      if (e.target === this.backdrop) this.close(true);
    });
    this.backdrop.addEventListener('contextmenu', (e) => e.preventDefault());
    window.addEventListener('keydown', (e) => this.key(e));
    window.addEventListener('paste', (e) => {
      const text = e.clipboardData?.getData('text') ?? '';
      const typing = e.target instanceof HTMLInputElement;
      if (this.isOpen && (!typing || text.length > 60) && this.add(text)) e.preventDefault();
    });
    window.addEventListener('copy', (e) => {
      const b = this.hovered;
      if (!this.isOpen || !b || e.target instanceof HTMLInputElement) return;
      e.preventDefault();
      e.clipboardData?.setData('text/plain', this.text([b]));
      this.say(`${b.title}: copied as text`);
    });
    document.body.append(this.backdrop);
  }

  get isOpen(): boolean {
    return !this.backdrop.classList.contains('hidden');
  }

  open(): void {
    this.backdrop.classList.remove('hidden');
    this.bar.classList.add('hidden');
    this.search.value = '';
    this.refresh();
    this.dialog.focus();
  }

  close(resume: boolean): void {
    if (!this.isOpen) return;
    this.naming = null;
    this.backdrop.classList.add('hidden');
    this.onClose(resume);
  }

  private key(e: KeyboardEvent): void {
    if (!this.isOpen || e.repeat) return;
    const typing = e.target instanceof HTMLInputElement;
    if (!typing && (e.code === 'KeyL' || e.code === 'KeyE')) {
      e.preventDefault();
      this.close(true);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      this.close(false);
    } else if (e.key === 'Enter' && e.target === this.search) {
      const [first] = this.found();
      if (first) this.take(first);
    } else if (e.ctrlKey && e.code === 'KeyF') {
      e.preventDefault();
      this.search.focus();
    }
  }

  /** Reads the list again, after anything in it changed. */
  private refresh(): void {
    const g = this.game;
    this.made.clear();
    this.hovered = null;
    this.all = blueprintRows(g).map((row) => {
      const needs = g.blueprint_needs(row.at);
      const contents = Array.from({ length: needs.length / 3 }, (_, k) => g.item_name(needs[3 * k])).join(' ');
      return { ...row, ...this.library.note(row.id), contents };
    });
    const folders = this.library.folders();
    if (!folders.includes(this.folder)) this.folder = '';
    const locked = g.ghost_mode_lock();
    this.lock.textContent = locked ? `${locked}: until then blueprints can only be looked at.` : '';
    this.lock.classList.toggle('hidden', !locked);
    this.drawMk(g.plans_exact());
    this.drawTabs(folders);
    this.draw();
  }

  private drawMk(exact: boolean): void {
    const choice = (on: boolean, text: string, tip: string) => {
      const b = button(`secondary-btn${exact === on ? ' active' : ''}`, text, () => {
        this.game.set_plans_exact(on);
        this.drawMk(on);
      });
      b.title = tip;
      b.setAttribute('aria-pressed', String(exact === on));
      return b;
    };
    this.mk.replaceChildren(
      choice(false, 'Any Mk', 'Plans take whatever Mk you have, the closest first'),
      choice(true, 'Exact Mk', 'Plans take only the Mk they were copied with'),
    );
  }

  private drawTabs(folders: string[]): void {
    const tab = (folder: string, text: string) => {
      const n = folder ? this.all.filter((b) => b.folder === folder).length : this.all.length;
      const b = button(`bp-tab${folder === this.folder ? ' active' : ''}`, text, () => {
        this.folder = folder;
        this.drawTabs(folders);
        this.draw();
      });
      b.append(h('span', 'bp-more', String(n)));
      if (folder) {
        b.title = 'Double-click to rename';
        b.addEventListener('dblclick', () => {
          this.naming = this.all.filter((e) => e.folder === folder).map((e) => e.id);
          this.drawTabs(folders.filter((f) => f !== folder));
        });
      }
      return b;
    };
    this.tabs.replaceChildren(tab('', 'All'), ...folders.map((f) => tab(f, f)));
    if (this.naming) this.tabs.append(this.folderName());
    const share = button('bp-tab bp-share', 'Copy these', () => {
      const found = this.found();
      void this.copy(found).then((done) => this.say(done ? `${found.length} copied as text` : 'The browser refused to copy'));
    });
    share.title = 'Copy every blueprint shown as one text, to share or keep';
    if (this.all.length > 1) this.tabs.append(share);
  }

  /** The name of a new folder (or a new name), typed where its tab will be. */
  private folderName(): HTMLElement {
    const input = h('input', 'bp-search bp-new');
    input.placeholder = 'Folder name';
    input.maxLength = 24;
    const done = (keep: boolean) => {
      const ids = this.naming;
      this.naming = null;
      const name = input.value.trim();
      if (keep && name && ids) ids.forEach((id) => this.move(id, name));
      if (ids) this.refresh();
    };
    input.addEventListener('keydown', (e) => {
      if (e.key !== 'Enter' && e.key !== 'Escape') return;
      e.stopPropagation();
      done(e.key === 'Enter');
    });
    input.addEventListener('blur', () => done(true));
    queueMicrotask(() => input.focus());
    return input;
  }

  private found(): Entry[] {
    return shown(this.all, this.folder, this.search.value);
  }

  private draw(): void {
    const found = this.found();
    this.grid.replaceChildren(...found.map((b) => this.card(b)));
    if (found.length) return;
    this.grid.append(this.all.length ? h('p', 'bp-empty', 'Nothing found') : this.firstSteps());
  }

  private card(b: Entry): HTMLElement {
    const old = this.made.get(b.id);
    if (old) return old;
    const g = this.game;
    const actions: CardActions = {
      take: () => this.take(b),
      rename: (name) => {
        g.blueprint_rename(b.at, name);
        this.refresh();
      },
      copy: () => this.copy([b]),
      move: (folder) => {
        if (folder === null) this.naming = [b.id];
        else this.move(b.id, folder);
        this.refresh();
      },
      remove: () => this.remove(b),
    };
    const card = this.cards.make({ ...b, folders: this.library.folders(), held: g.blueprint_held() === b.at }, actions);
    card.addEventListener('pointerenter', () => (this.hovered = b));
    card.addEventListener('pointerleave', () => this.hovered === b && (this.hovered = null));
    this.made.set(b.id, card);
    return card;
  }

  private take(b: Entry): void {
    this.library.setNote(b.id, { used: Date.now() });
    this.game.blueprint_hold(b.at);
    if (this.game.blueprint_held() === b.at) this.close(true);
  }

  /** Into `folder`, which also names a recent copy, so that newer ones do not push it out. */
  private move(id: string, folder: string): void {
    const row = blueprintRows(this.game).find((r) => r.id === id);
    if (row && !row.named && folder) this.game.blueprint_rename(row.at, row.title);
    this.library.setNote(id, { folder });
  }

  private remove(b: Entry): void {
    const code = this.game.blueprint_code(b.at);
    const note = this.library.note(b.id);
    this.game.blueprint_delete(b.at);
    this.refresh();
    this.say(`Deleted ${b.title}`, () => {
      this.game.blueprint_paste(code, false);
      this.library.setNote(b.id, note);
      this.bar.classList.add('hidden');
      this.refresh();
    });
  }

  private text(list: Entry[]): string {
    return shareText(list.map((b) => ({ title: b.title, pieces: b.pieces, code: this.game.blueprint_code(b.at) })));
  }

  private async copy(list: Entry[]): Promise<boolean> {
    const text = this.text(list);
    return navigator.clipboard?.writeText(text).then(() => true, () => copyOld(text, this.dialog)) ?? copyOld(text, this.dialog);
  }

  private async pasteClipboard(): Promise<void> {
    const text = await navigator.clipboard?.readText?.().catch(() => null);
    if (typeof text === 'string') this.add(text);
    else this.say('Press Ctrl + V to paste');
  }

  /** Adds the blueprints in `text` to the folder shown. False when there are none. */
  private add(text: string): boolean {
    const g = this.game;
    const before = new Set(this.all.map((b) => b.id));
    const at = g.blueprint_paste(text, true);
    if (!/^\d+$/.test(at)) {
      this.say(at);
      return false;
    }
    const rows = blueprintRows(g);
    const added = rows.filter((r) => !before.has(r.id));
    const here = added.length ? added : [rows[Number(at)]];
    for (const r of here) this.library.setNote(r.id, { used: Date.now(), folder: this.folder || this.library.note(r.id).folder });
    this.search.value = '';
    this.refresh();
    for (const r of here) this.made.get(r.id)?.classList.add('fresh');
    this.made.get(here[0].id)?.scrollIntoView({ block: 'nearest' });
    this.say(added.length ? `${added.length === 1 ? added[0].title : added.length} added` : 'You have that one already');
    return true;
  }

  /** The bar below: what happened, and a way back. */
  private say(text: string, undo?: () => void): void {
    this.bar.replaceChildren(h('span', '', text));
    if (undo) this.bar.append(button('secondary-btn', 'Undo', undo));
    this.bar.classList.remove('hidden');
    clearTimeout(this.barTimer);
    this.barTimer = window.setTimeout(() => this.bar.classList.add('hidden'), SAY_MS);
  }

  /** An empty library shows how to fill it, in keys. */
  private firstSteps(): HTMLElement {
    const el = h('div', 'bp-first');
    const steps: [string, string][] = [['KeyB', 'Ghost mode'], ['KeyZ', 'Hold on a machine'], ['', 'Plan it anywhere'], ['KeyX', 'Hold to build']];
    for (const [code, text] of steps) {
      const step = h('span', 'bp-step');
      step.append(h('span', 'ghost-cap', code ? keyLabels.label(code) : 'Right mouse'), text);
      el.append(step);
    }
    return el;
  }
}

/** Copying where the clipboard API is refused (the game in a frame of another site). */
function copyOld(text: string, parent: HTMLElement): boolean {
  const area = h('textarea', 'bp-copy');
  area.value = text;
  parent.append(area);
  area.select();
  const done = document.execCommand('copy');
  area.remove();
  return done;
}