// Full Visual Quest Journal modal (Shift+H, or clicking the HUD Quest Tracker): chapter tabs, live overall
// journey progress bar, selectable quest list with mini progress bars, detailed visual resource-processing
// pipelines, objectives checklist, and HUD pinning / visibility toggle. Reads all state from `api/quests.rs`.

import './machine.css';
import './quest-journal.css';
import type { Game } from '../wasm/engine.js';
import { button, h } from './dom';
import type { QuestHud } from './quest-hud';
import {
  parseChapterMeta,
  parseQuestSnapshot,
  questProgressFraction,
  type QuestChapter,
  type QuestSnap,
} from './quest-model';
import { renderPipeline } from './quest-pipeline';
import { richText } from './tip-text';

const ICON_PX = 64;

export class QuestJournal {
  /** Called after the screen closes. `resume` is true when play should continue. */
  onClose: (resume: boolean) => void = () => {};

  private readonly backdrop = h('div', 'mp-backdrop hidden');
  private readonly dialog = h('div', 'mp qj-dialog');
  private readonly progressText = h('span', 'qj-prog-txt');
  private readonly progressFill = h('div', 'qj-prog-fill');
  private readonly hudToggle: HTMLButtonElement;
  private readonly tabsEl = h('div', 'qj-tabs');
  private readonly listEl = h('div', 'qj-list');
  private readonly detailEl = h('div', 'qj-detail');

  private readonly chapters: QuestChapter[] = [];
  private readonly totalQuests: number;
  private activeChapter = 0;
  private selectedId = 0;
  private drawnVersion = -1;

  constructor(
    private readonly game: Game,
    private readonly icon: (item: number) => HTMLCanvasElement,
    private readonly hud: QuestHud,
  ) {
    this.totalQuests = game.quest_count();
    const chCount = game.quest_chapter_count();
    for (let i = 0; i < chCount; i++) {
      this.chapters.push(parseChapterMeta(i, game.quest_chapter_meta(i)));
    }
    this.dialog.setAttribute('role', 'dialog');
    this.dialog.setAttribute('aria-modal', 'true');
    this.dialog.tabIndex = -1;

    const head = h('div', 'mp-head');
    this.hudToggle = button('qj-hud-btn', '', () => {
      this.hud.setVisible(!this.hud.isVisible);
      this.syncHudToggle();
    });
    this.syncHudToggle();
    const close = button('close-btn', '×', () => this.close(true));
    close.setAttribute('aria-label', 'Close');
    head.append(
      h('h2', '', 'Early-Game Quests'),
      h('span', 'mp-keys', 'Shift+H, Esc or click outside to return'),
      this.hudToggle,
      close,
    );

    // Overall journey progress bar
    const progRow = h('div', 'qj-prog');
    const progTrack = h('div', 'qj-prog-track');
    progTrack.append(this.progressFill);
    progRow.append(
      h('span', 'qj-prog-lbl', 'Journey Progress'),
      progTrack,
      this.progressText,
    );

    const workspace = h('div', 'qj-work');
    workspace.append(this.listEl, this.detailEl);

    const body = h('div', 'mp-body qj-body');
    body.append(progRow, this.tabsEl, workspace);
    this.dialog.append(head, body);
    this.backdrop.append(this.dialog);

    this.backdrop.addEventListener('pointerdown', (e) => {
      if (e.target === this.backdrop) this.close(true);
    });
    window.addEventListener('keydown', (e) => {
      if (!this.isOpen) return;
      if (e.code === 'Escape' || (e.code === 'KeyH' && e.shiftKey)) {
        e.preventDefault();
        this.close(true);
      }
    });
    document.body.append(this.backdrop);
  }

  get isOpen(): boolean {
    return !this.backdrop.classList.contains('hidden');
  }

  open(focusQuestId?: number): void {
    const rec = this.game.quest_recommended();
    const pick = focusQuestId ?? (rec >= 0 ? rec : 0);
    const snap = parseQuestSnapshot(this.game.quest_snapshot(pick));
    if (snap) {
      this.selectedId = snap.id;
      this.activeChapter = snap.chapter;
    }
    this.backdrop.classList.remove('hidden');
    this.drawnVersion = -1;
    this.syncHudToggle();
    this.draw();
    this.dialog.focus();
  }

  close(resume = true): void {
    if (!this.isOpen) return;
    this.backdrop.classList.add('hidden');
    this.onClose(resume);
  }

  update(): void {
    if (!this.isOpen) return;
    const v = this.game.quest_version();
    if (v === this.drawnVersion) return;
    this.drawnVersion = v;
    this.draw();
  }

  private syncHudToggle(): void {
    const on = this.hud.isVisible;
    this.hudToggle.textContent = on ? 'HUD Tracker: On' : 'HUD Tracker: Off';
    this.hudToggle.classList.toggle('qj-hud-on', on);
  }

  private draw(): void {
    const g = this.game;
    const all: QuestSnap[] = [];
    for (let i = 0; i < this.totalQuests; i++) {
      const s = parseQuestSnapshot(g.quest_snapshot(i));
      if (s) all.push(s);
    }

    const doneCount = all.filter((q) => q.done).length;
    const pct = this.totalQuests > 0 ? Math.round((doneCount / this.totalQuests) * 100) : 0;
    this.progressFill.style.width = `${pct}%`;
    this.progressText.textContent = `${doneCount} / ${this.totalQuests} (${pct}%)`;

    // Chapter tabs
    this.tabsEl.replaceChildren(
      ...this.chapters.map((ch) => {
        const qs = all.filter((q) => q.chapter === ch.index);
        const chDone = qs.filter((q) => q.done).length;
        const complete = qs.length > 0 && chDone === qs.length;
        const tab = button(
          `qj-tab${this.activeChapter === ch.index ? ' qj-tab-on' : ''}${complete ? ' qj-tab-done' : ''}`,
          '',
          () => {
            this.activeChapter = ch.index;
            const first = qs.find((q) => !q.done) ?? qs[0];
            if (first) this.selectedId = first.id;
            this.draw();
          },
        );
        tab.style.setProperty('--qj-accent', ch.accent);
        const top = h('div', 'qj-tab-top');
        top.append(
          h('i', 'qj-tab-dot'),
          h('span', 'qj-tab-name', `${ch.index + 1}. ${ch.title}`),
          h('span', 'qj-tab-cnt', complete ? '✓' : `${chDone}/${qs.length}`),
        );
        tab.append(top);
        return tab;
      }),
    );

    // Left list: quests in the selected chapter
    const chQuests = all.filter((q) => q.chapter === this.activeChapter);
    if (!chQuests.some((q) => q.id === this.selectedId) && chQuests.length > 0) {
      this.selectedId = chQuests[0].id;
    }
    const pinned = this.hud.pinned;
    const rec = g.quest_recommended();

    this.listEl.replaceChildren(
      ...chQuests.map((q) => {
        const ch = this.chapters[q.chapter];
        const frac = questProgressFraction(q);
        const isTracked = (pinned !== null ? pinned : rec) === q.id;
        const row = button(
          `qj-item${this.selectedId === q.id ? ' qj-item-sel' : ''}${q.done ? ' qj-item-done' : ''}`,
          '',
          () => {
            this.selectedId = q.id;
            this.draw();
          },
        );
        row.style.setProperty('--qj-accent', ch?.accent ?? '#fa9549');

        const ico = this.makeIcon(q.icon, 'qj-item-ico');
        const mid = h('div', 'qj-item-mid');
        const titleRow = h('div', 'qj-item-trow');
        titleRow.append(h('span', 'qj-item-title', q.title));
        if (isTracked && !q.done) titleRow.append(h('span', 'qj-pin-tag', 'HUD'));
        const miniTrack = h('div', 'qj-mini-track');
        const miniFill = h('div', 'qj-mini-fill');
        miniFill.style.width = `${Math.round(frac * 100)}%`;
        miniTrack.append(miniFill);
        mid.append(titleRow, h('div', 'qj-item-sub', q.subtitle), miniTrack);

        const state = h('span', 'qj-item-state', q.done ? '✓' : `${Math.round(frac * 100)}%`);
        row.append(ico, mid, state);
        return row;
      }),
    );

    // Right detail sheet
    const active = all.find((q) => q.id === this.selectedId) ?? chQuests[0];
    if (active) this.drawDetail(active);
  }

  private drawDetail(q: QuestSnap): void {
    const g = this.game;
    const ch = this.chapters[q.chapter] ?? { index: 0, title: '', subtitle: '', accent: '#fa9549' };
    this.detailEl.style.setProperty('--qj-accent', ch.accent);

    // Hero header
    const hero = h('div', 'qj-dhero');
    const frame = h('div', 'qj-dframe');
    frame.append(this.makeIcon(q.icon, 'qj-dico'));
    const hmeta = h('div', 'qj-dmeta');
    const kicker = h('div', 'qj-dkicker');
    kicker.append(
      h('span', 'qj-dch', `Chapter ${q.chapter + 1} · ${ch.title}`),
      h('span', `qj-status${q.done ? ' qj-status-done' : ''}`, q.done ? 'Completed ✓' : 'In Progress'),
    );
    hmeta.append(kicker, h('h3', 'qj-dtitle', q.title), h('div', 'qj-dsub', q.subtitle));

    const isPinned = this.hud.pinned === q.id;
    const isSide = q.chapter === this.chapters.length - 1;
    const pinBtn = button(`qj-pin-btn${isPinned ? ' qj-pin-on' : ''}`, isPinned ? 'Pinned on HUD ×' : 'Pin to HUD', () => {
      if (isPinned) {
        this.hud.setPinned(null);
      } else if (isSide) {
        this.hud.acceptSideQuest(q.id);
      } else {
        this.hud.setPinned(q.id);
      }
      if (!isPinned && !this.hud.isVisible) {
        this.hud.setVisible(true);
        this.syncHudToggle();
      }
      this.draw();
    });
    hero.append(frame, hmeta, pinBtn);

    // Designer guidance blurb with keycaps & highlighted terms
    const blurb = h('p', 'qj-blurb');
    richText(blurb, q.blurb);

    const children: HTMLElement[] = [hero];
    if (!q.done && q.nextAction) {
      const next = h('div', 'qj-sec');
      next.append(h('div', 'qj-sec-head', q.bearing ? `Next Action · ${q.bearing}` : 'Next Action'));
      const act = h('p', 'qj-blurb');
      richText(act, q.nextAction);
      next.append(act);
      children.push(next);
    }
    children.push(blurb);

    // Resource Processing Pipelines (if any)
    if (q.pipelines.length > 0) {
      const sec = h('div', 'qj-sec');
      sec.append(h('div', 'qj-sec-head', 'Resource Processing Pipeline'));
      const box = h('div', 'qj-pipes');
      for (const p of q.pipelines) {
        box.append(renderPipeline(p, this.icon, (id) => g.item_name(id), false));
      }
      sec.append(box);
      children.push(sec);
    }

    // Objectives checklist
    const osec = h('div', 'qj-sec');
    osec.append(h('div', 'qj-sec-head', 'Objectives'));
    const olist = h('div', 'qj-objs');
    for (const o of q.objectives) {
      const row = h('div', `qj-obj${o.done ? ' qj-obj-done' : ''}`);
      const check = h('span', 'qj-ocheck', o.done ? '✓' : '');
      const ico = this.makeIcon(o.icon, 'qj-oico');
      const body = h('div', 'qj-obody');
      const lbl = h('div', 'qj-olbl');
      richText(lbl, o.label);
      body.append(lbl);
      if (o.target > 1) {
        const bar = h('div', 'qj-obar');
        const fill = h('div', 'qj-ofill');
        fill.style.width = `${Math.round(Math.min(1, o.cur / Math.max(1, o.target)) * 100)}%`;
        bar.append(fill);
        body.append(bar);
      }
      const num = h('span', 'qj-onum', o.target > 1 ? `${o.cur}/${o.target}` : o.done ? 'Done' : 'To do');
      row.append(check, ico, body, num);
      olist.append(row);
    }
    osec.append(olist);
    children.push(osec);

    // Leads-to / Unlocks footer
    if (q.unlocks.length > 0) {
      const usec = h('div', 'qj-sec');
      usec.append(h('div', 'qj-sec-head', 'Key Items & Next Steps'));
      const chips = h('div', 'qj-unlocks');
      for (const item of q.unlocks) {
        const chip = h('span', 'qj-uchip');
        chip.append(this.makeIcon(item, 'qj-uico'), h('span', '', g.item_name(item)));
        chips.append(chip);
      }
      usec.append(chips);
      children.push(usec);
    }

    this.detailEl.replaceChildren(...children);
  }

  private makeIcon(item: number, cls: string): HTMLCanvasElement {
    const c = h('canvas', cls);
    c.width = c.height = ICON_PX;
    c.getContext('2d')!.drawImage(this.icon(item), 0, 0);
    return c;
  }
}
