// One card of the blueprint library (blueprints.ts): the picture, which takes it in hand, its name, what it takes as
// item chips (red where the pack lacks some) and three small tools: copy as text, folder, delete. The picture is drawn
// when the card first comes into view, so a library of hundreds opens at once.

import type { Game } from '../wasm/engine.js';
import { drawPlan } from './blueprint-plan';
import { button, h } from './dom';

/** The picture's size in CSS pixels: wider than tall, as most layouts are lines. */
const PLAN_PX: [number, number] = [204, 128];
/** Item chips on a card before "+N". */
const MAX_CHIPS = 5;
const ICON_PX = 40;
/** The folder list's entry that asks for a new one. */
const NEW_FOLDER = '\n';

const COPY = 'M5 5V2.5h8.5V11H11M2.5 5H11v8.5H2.5z';
const FOLDER = 'M1.5 13V3h4.8l1.4 1.8h6.8V13z';
const BIN = 'M2.5 4.5h11M6 4V2.2h4V4M4 4.8l.7 9h6.6l.7-9M6.7 7v4.5M9.3 7v4.5';

export interface CardInfo {
  at: number;
  title: string;
  pieces: number;
  /** Named by the player; the others are recent copies, kept until newer ones push them out. */
  named: boolean;
  folder: string;
  folders: string[];
  held: boolean;
}

export interface CardActions {
  take(): void;
  rename(name: string): void;
  /** Copies its text; the promise says whether that worked. */
  copy(): Promise<boolean>;
  /** Into `folder`, or with `null` into one still to be named. */
  move(folder: string | null): void;
  remove(): void;
}

export class BlueprintCards {
  private readonly game: Game;
  private readonly icon: (item: number) => HTMLCanvasElement;
  private readonly plans = new WeakMap<Element, number>();
  private readonly seen: IntersectionObserver;

  constructor(game: Game, icon: (item: number) => HTMLCanvasElement, scroller: HTMLElement) {
    this.game = game;
    this.icon = icon;
    this.seen = new IntersectionObserver((entries) => entries.forEach((e) => e.isIntersecting && this.paint(e.target)), {
      root: scroller,
      rootMargin: '200px',
    });
  }

  private paint(canvas: Element): void {
    this.seen.unobserve(canvas);
    const at = this.plans.get(canvas);
    if (at === undefined) return;
    drawPlan(canvas as HTMLCanvasElement, this.game.blueprint_plan(at), this.game.blueprint_plan_fields(), PLAN_PX, this.icon);
  }

  make(info: CardInfo, act: CardActions): HTMLElement {
    const card = h('article', `bp-card${info.held ? ' held' : ''}${info.named ? '' : ' recent'}`);
    const take = button('bp-take', '', () => act.take());
    take.title = info.held ? 'In hand' : 'Take in hand';
    const plan = h('canvas', 'bp-plan');
    [plan.style.width, plan.style.height] = PLAN_PX.map((n) => `${n}px`);
    this.plans.set(plan, info.at);
    this.seen.observe(plan);
    take.append(plan, h('span', 'bp-count', String(info.pieces)));

    const name = h('input', 'bp-name');
    name.value = info.named ? info.title : '';
    name.placeholder = info.title;
    name.maxLength = 32;
    name.title = info.named ? 'Rename' : 'A recent copy: name it or put it in a folder to keep it';
    name.setAttribute('aria-label', 'Name');
    name.addEventListener('change', () => act.rename(name.value));
    name.addEventListener('keydown', (e) => e.key === 'Enter' && name.blur());

    const copy = button('bp-tool', '', async (b) => {
      const done = await act.copy();
      b.classList.add(done ? 'done' : 'failed');
      setTimeout(() => b.classList.remove('done', 'failed'), 1200);
    });
    copy.title = 'Copy as text, to share or keep in a file (Ctrl + C)';
    copy.append(glyph(COPY));
    const bin = button('bp-tool', '', () => act.remove());
    bin.title = 'Delete';
    bin.append(glyph(BIN));
    const tools = h('div', 'bp-tools');
    tools.append(copy, this.folderTool(info, act), bin);

    const foot = h('div', 'bp-foot');
    foot.append(this.chips(info.at), tools);
    card.append(take, name, foot);
    return card;
  }

  /** A folder picture over a plain list of the folders. */
  private folderTool(info: CardInfo, act: CardActions): HTMLElement {
    const list = h('select', 'bp-folders');
    const add = (value: string, text: string) => list.append(new Option(text, value, false, value === info.folder));
    add('', 'No folder');
    info.folders.forEach((f) => add(f, f));
    add(NEW_FOLDER, 'New folder…');
    list.setAttribute('aria-label', 'Folder');
    list.addEventListener('change', () => act.move(list.value === NEW_FOLDER ? null : list.value));
    const el = h('span', `bp-tool${info.folder ? ' on' : ''}`);
    el.title = info.folder ? `In ${info.folder}` : 'Put in a folder';
    el.append(glyph(FOLDER), list);
    return el;
  }

  private chips(at: number): HTMLElement {
    const needs = this.game.blueprint_needs(at);
    const el = h('div', 'bp-items');
    for (let k = 0; k < needs.length && k < MAX_CHIPS * 3; k += 3) {
      const [item, count, carried] = [needs[k], needs[k + 1], needs[k + 2]];
      const icon = h('canvas', 'bp-icon');
      icon.width = icon.height = ICON_PX;
      icon.getContext('2d')!.drawImage(this.icon(item), 0, 0, ICON_PX, ICON_PX);
      const chip = h('span', carried < count ? 'bp-item lack' : 'bp-item');
      chip.title = `${this.game.item_name(item)}: you carry ${carried} of ${count}`;
      chip.append(icon, String(count));
      el.append(chip);
    }
    const more = needs.length / 3 - MAX_CHIPS;
    if (more > 0) el.append(h('span', 'bp-more', `+${more}`));
    return el;
  }
}

/** A 16 px line drawing. */
export function glyph(path: string): SVGSVGElement {
  const ns = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(ns, 'svg');
  svg.setAttribute('viewBox', '0 0 16 16');
  svg.setAttribute('class', 'bp-glyph');
  const line = document.createElementNS(ns, 'path');
  line.setAttribute('d', path);
  svg.append(line);
  return svg;
}