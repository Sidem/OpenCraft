// Live compact HUD Quest Tracker (`ui/quest-hud.css`): sits in `#hud-left` as the single primary guidance card after
// the opening, showing one clear next action, optional contextual hint, destination bearing, compact material chips
// (full multi-stage breakdown lives in Shift+H), and an optional non-intrusive side-quest offer strip.
// Keeps the engine (`set_tracked_quest`), map destination, and Home resume card synced to the same quest.

import './quest-hud.css';
import type { Game } from '../wasm/engine.js';
import { button, h } from './dom';
import { parseChapterMeta, parseQuestSnapshot, pipelineSegments, type QuestChapter } from './quest-model';
import { richText } from './tip-text';

const KEY_VISIBLE = 'opencraft.quests.hud';
const KEY_PIN_PREFIX = 'opencraft.quests.pin.';
const KEY_PREV_PREFIX = 'opencraft.quests.prev.';
const ICON_PX = 64;

export class QuestHud {
  /** Called when the player clicks the HUD card while pointer lock is off. */
  onOpenJournal: (questId: number) => void = () => {};
  /** Called when a quest finishes during play (used for the celebratory chime). */
  onComplete: () => void = () => {};

  readonly el = h('section', 'qh-card hidden');
  private readonly head = h('div', 'qh-head');
  private readonly chBadge = h('span', 'qh-ch');
  private readonly countBadge = h('span', 'qh-total');
  private readonly keyHint = h('span', 'qh-key');
  private readonly hero = h('div', 'qh-hero');
  private readonly actionEl = h('div', 'qh-action');
  private readonly contextEl = h('div', 'qh-context hidden');
  private readonly chipsEl = h('div', 'qh-chips hidden');
  private readonly objectives = h('div', 'qh-objs hidden');
  private readonly sideBar = h('div', 'qh-side hidden');
  private readonly toast = h('div', 'qh-toast hidden');

  private readonly chapters: QuestChapter[] = [];
  private readonly sideChapter: number;
  private readonly totalQuests: number;
  private readonly creative: boolean;
  private readonly worldKey: string;
  private visible: boolean;
  private pinnedId: number | null;
  private savedPinId: number | null;
  private shownId = -1;
  private lastTracked = -2;
  private version = -1;
  private completedSeen: Set<number> | null = null;
  private toastTimer = 0;

  constructor(
    private readonly game: Game,
    private readonly icon: (item: number) => HTMLCanvasElement,
    worldId = 'default',
  ) {
    this.creative = game.is_creative();
    this.worldKey = worldId || 'default';
    this.totalQuests = game.quest_count();
    const chCount = game.quest_chapter_count();
    for (let i = 0; i < chCount; i++) {
      this.chapters.push(parseChapterMeta(i, game.quest_chapter_meta(i)));
    }
    this.sideChapter = Math.max(0, chCount - 1);
    this.visible = loadVisible();
    this.pinnedId = loadNumber(KEY_PIN_PREFIX + this.worldKey);
    this.savedPinId = loadNumber(KEY_PREV_PREFIX + this.worldKey);

    richText(this.keyHint, '[Shift+H]');
    const right = h('span', 'qh-head-r');
    right.append(this.countBadge, this.keyHint);
    this.head.append(this.chBadge, right);
    this.el.append(this.head, this.hero, this.actionEl, this.contextEl, this.chipsEl, this.objectives, this.sideBar);
    this.el.title = 'Click or press Shift+H for the full Quest Journal & materials breakdown';
    this.el.addEventListener('click', (e) => {
      if ((e.target as HTMLElement | null)?.closest('button')) return;
      if (this.shownId >= 0) this.onOpenJournal(this.shownId);
    });
    this.el.addEventListener('animationend', () => this.el.classList.remove('qh-cheer', 'qh-enter'));
    document.getElementById('hud-left')!.append(this.el);

    this.toast.addEventListener('click', () => {
      this.toast.classList.add('hidden');
      this.onOpenJournal(this.shownId >= 0 ? this.shownId : 0);
    });
    document.getElementById('hud')!.append(this.toast);

    // Sync initial tracked quest into engine immediately so Home resume & minimap agree on frame 0.
    this.syncTracked(this.pickTrackedId());
  }

  get isVisible(): boolean {
    return this.visible;
  }

  /** True when the compact Quest HUD is currently showing an active quest (so conflicting tips step back). */
  get isActive(): boolean {
    return this.shownId >= 0 && !this.el.classList.contains('hidden');
  }

  /** Currently tracked or pinned quest id (`-1` when none). Shared by HUD, map destination, and Home resume card. */
  get trackedQuestId(): number {
    return this.pickTrackedId();
  }

  setVisible(on: boolean): void {
    this.visible = on;
    saveVisible(on);
    this.version = -1;
    this.update();
  }

  get pinned(): number | null {
    return this.pinnedId;
  }

  setPinned(id: number | null): void {
    this.pinnedId = id;
    if (id === null) {
      this.savedPinId = null;
      saveNumber(KEY_PREV_PREFIX + this.worldKey, null);
    }
    saveNumber(KEY_PIN_PREFIX + this.worldKey, id);
    this.syncTracked(this.pickTrackedId());
    this.version = -1;
    this.update();
  }

  /** Accepts/pins a side quest without losing the player's previous pinned or tracked destination. */
  acceptSideQuest(sideId: number): void {
    const prev = this.pinnedId ?? this.game.quest_recommended();
    if (prev >= 0 && prev !== sideId) {
      this.savedPinId = prev;
      saveNumber(KEY_PREV_PREFIX + this.worldKey, prev);
    }
    this.pinnedId = sideId;
    saveNumber(KEY_PIN_PREFIX + this.worldKey, sideId);
    if (!this.visible) {
      this.visible = true;
      saveVisible(true);
    }
    this.syncTracked(this.pickTrackedId());
    this.version = -1;
    this.update();
  }

  /** Restores the previous pinned destination after finishing or leaving a side quest. */
  restorePrevious(): void {
    const prev = this.savedPinId;
    this.savedPinId = null;
    saveNumber(KEY_PREV_PREFIX + this.worldKey, null);
    this.pinnedId = prev !== null && !this.game.quest_is_done(prev) ? prev : null;
    saveNumber(KEY_PIN_PREFIX + this.worldKey, this.pinnedId);
    this.syncTracked(this.pickTrackedId());
    this.version = -1;
    this.update();
  }

  /** Call once per frame; redraws only when `quest_version` changes. */
  update(): void {
    const g = this.game;
    const v = g.quest_version();
    if (v === this.version) return;
    this.version = v;

    // Detect newly completed quests during live play (skip initial load snapshot).
    const doneNow = new Set<number>();
    for (let i = 0; i < this.totalQuests; i++) {
      if (g.quest_is_done(i)) doneNow.add(i);
    }
    if (this.completedSeen === null) {
      this.completedSeen = doneNow;
    } else {
      for (const id of doneNow) {
        if (!this.completedSeen.has(id)) {
          this.completedSeen.add(id);
          this.celebrate(id);
          if (this.pinnedId === id) {
            if (this.savedPinId !== null && !doneNow.has(this.savedPinId)) {
              this.pinnedId = this.savedPinId;
              this.savedPinId = null;
            } else {
              this.pinnedId = null;
              this.savedPinId = null;
            }
            saveNumber(KEY_PIN_PREFIX + this.worldKey, this.pinnedId);
            saveNumber(KEY_PREV_PREFIX + this.worldKey, this.savedPinId);
          }
        }
      }
    }

    const openingActive = g.opening_step() > 0;
    const targetId = this.pickTrackedId();
    this.syncTracked(openingActive ? -1 : targetId);
    if (!this.visible || (this.creative && this.pinnedId === null) || openingActive || targetId < 0) {
      this.el.classList.add('hidden');
      this.shownId = -1;
      return;
    }

    const snap = parseQuestSnapshot(g.quest_snapshot(targetId));
    if (!snap) {
      this.el.classList.add('hidden');
      this.shownId = -1;
      return;
    }

    const ch = this.chapters[snap.chapter] ?? { index: 0, title: 'Quests', subtitle: '', accent: '#fa9549' };
    this.el.style.setProperty('--qh-accent', ch.accent);
    this.el.classList.remove('hidden');
    if (this.shownId !== snap.id) {
      this.el.classList.remove('qh-enter');
      void this.el.offsetWidth;
      this.el.classList.add('qh-enter');
      this.shownId = snap.id;
    }

    const pinTag = this.pinnedId === snap.id ? ' · Pinned' : '';
    const chLabel = snap.chapter === this.sideChapter ? 'Side Quest' : ch.title;
    this.chBadge.textContent = `${chLabel}${pinTag}`;
    this.countBadge.textContent = `${doneNow.size}/${this.totalQuests}`;

    // Compact hero: icon + title + destination bearing
    const ico = this.makeIcon(snap.icon, 'qh-ico');
    const frame = h('div', 'qh-ico-frame');
    frame.append(ico);
    const titles = h('div', 'qh-titles');
    titles.append(h('div', 'qh-title', snap.title));
    if (snap.bearing) titles.append(h('div', 'qh-dest', snap.bearing));
    this.hero.replaceChildren(frame, titles);

    // One-line primary next action + optional concise contextual hint
    this.actionEl.replaceChildren();
    richText(this.actionEl, snap.nextAction || snap.subtitle);
    this.contextEl.classList.toggle('hidden', !snap.contextHint);
    if (snap.contextHint) {
      this.contextEl.replaceChildren();
      richText(this.contextEl, snap.contextHint);
    }

    // Compact inline material summary chips (full multi-stage pipeline cards live in Shift+H Journal)
    const showChips = snap.pipelines.length > 0 && snap.chapter === 1;
    this.chipsEl.classList.toggle('hidden', !showChips);
    if (showChips) {
      this.chipsEl.replaceChildren(
        ...snap.pipelines.map((p) => {
          const seg = pipelineSegments(p);
          const item = p.ingotItem > 0 ? p.ingotItem : p.rawItem;
          const chip = h(
            'span',
            `qh-chip${seg.isReady && !seg.needsCollect ? ' qh-chip-ok' : seg.needsCollect ? ' qh-chip-remote' : ''}`,
          );
          chip.title = `${p.label}: ${seg.total}/${p.goal} (${p.actionHint})`;
          chip.append(this.makeIcon(item, 'qh-chip-ico'), h('span', '', `${seg.total}/${p.goal}`));
          return chip;
        }),
      );
    } else {
      this.chipsEl.replaceChildren();
    }

    // Compact checklist only for non-pipeline quests (keeps HUD height compact above hotbar & craft queue)
    const showObjs = !showChips && snap.objectives.length > 0 && snap.objectives.length <= 3;
    this.objectives.classList.toggle('hidden', !showObjs);
    if (showObjs) {
      this.objectives.replaceChildren(
        ...snap.objectives.map((o) => {
          const row = h('div', `qh-obj${o.done ? ' qh-obj-done' : ''}`);
          const mark = h('span', 'qh-check', o.done ? '✓' : '');
          const label = h('span', 'qh-obj-lbl');
          richText(label, o.label);
          row.append(mark, label);
          if (o.target > 1) row.append(h('span', 'qh-obj-num', `${o.cur}/${o.target}`));
          return row;
        }),
      );
    } else {
      this.objectives.replaceChildren();
    }

    // Optional side-quest strip: offer "Light the Night" on dusk/underground, OR "Back to <prev>" when on a side quest
    this.updateSideBar(snap.id, snap.chapter === this.sideChapter);
  }

  private updateSideBar(activeId: number, onSideQuest: boolean): void {
    const g = this.game;
    if (onSideQuest && this.savedPinId !== null) {
      const prevSnap = parseQuestSnapshot(g.quest_snapshot(this.savedPinId));
      const backBtn = button('qh-side-btn', `← ${prevSnap?.title ?? 'Previous goal'}`, () => this.restorePrevious());
      this.sideBar.replaceChildren(h('span', 'qh-side-txt', 'Saved destination:'), backBtn);
      this.sideBar.classList.remove('hidden');
      return;
    }
    const offer = g.quest_side_offer();
    if (offer >= 0 && offer !== activeId) {
      const offerSnap = parseQuestSnapshot(g.quest_snapshot(offer));
      const accept = button('qh-side-btn', 'Track', () => this.acceptSideQuest(offer));
      this.sideBar.replaceChildren(h('span', 'qh-side-txt', `Optional · ${offerSnap?.title ?? 'Side quest'}`), accept);
      this.sideBar.classList.remove('hidden');
      return;
    }
    this.sideBar.classList.add('hidden');
    this.sideBar.replaceChildren();
  }

  private pickTrackedId(): number {
    if (this.pinnedId !== null && this.pinnedId >= 0 && this.pinnedId < this.totalQuests) {
      if (!this.game.quest_is_done(this.pinnedId)) return this.pinnedId;
    }
    return this.game.quest_recommended();
  }

  private syncTracked(id: number): void {
    if (id === this.lastTracked) return;
    this.lastTracked = id;
    this.game.set_tracked_quest(id);
  }

  private makeIcon(item: number, cls: string): HTMLCanvasElement {
    const c = h('canvas', cls);
    c.width = c.height = ICON_PX;
    c.getContext('2d')!.drawImage(this.icon(item), 0, 0);
    return c;
  }

  private celebrate(id: number): void {
    const snap = parseQuestSnapshot(this.game.quest_snapshot(id));
    if (!snap) return;
    this.onComplete();
    this.el.classList.remove('qh-cheer');
    void this.el.offsetWidth;
    this.el.classList.add('qh-cheer');

    const ico = this.makeIcon(snap.icon, 'qh-toast-ico');
    const body = h('div', 'qh-toast-body');
    body.append(h('div', 'qh-toast-kicker', 'Quest Complete ✓'), h('div', 'qh-toast-title', snap.title));
    this.toast.replaceChildren(ico, body);
    this.toast.classList.remove('hidden', 'qh-toast-show');
    void this.toast.offsetWidth;
    this.toast.classList.add('qh-toast-show');
    window.clearTimeout(this.toastTimer);
    this.toastTimer = window.setTimeout(() => this.toast.classList.add('hidden'), 4200);
  }
}

function loadVisible(): boolean {
  try {
    return localStorage.getItem(KEY_VISIBLE) !== '0';
  } catch {
    return true;
  }
}

function saveVisible(on: boolean): void {
  try {
    localStorage.setItem(KEY_VISIBLE, on ? '1' : '0');
  } catch {
    // Storage unavailable.
  }
}

function loadNumber(key: string): number | null {
  try {
    const raw = localStorage.getItem(key);
    if (raw === null || raw === '') return null;
    const n = Number(raw);
    return Number.isInteger(n) && n >= 0 ? n : null;
  } catch {
    return null;
  }
}

function saveNumber(key: string, id: number | null): void {
  try {
    if (id === null) localStorage.removeItem(key);
    else localStorage.setItem(key, String(id));
  } catch {
    // Storage unavailable.
  }
}
