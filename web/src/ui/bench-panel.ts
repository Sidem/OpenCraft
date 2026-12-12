// Logic Bench panel: opens on right-clicking a bench (`block::LOGIC_BENCH`). Sixteen puzzle tiles on the left; on the right
// the picked puzzle as a chart, a line a post (ui/bench-chart.ts), with what the circuit gives drawn over what is asked
// while it runs. The bench, its puzzles and what is solved are the engine's (`api/bench.rs`): this reads them every frame
// and sends picks, runs and flips. A new puzzle needs nothing here.

import './bench-panel.css';
import type { Game } from '../wasm/engine.js';
import { BenchChart, type Puzzle, type Run, parsePuzzle } from './bench-chart';
import { button, h } from './dom';

const RUN_CLASS = ['idle', 'settling', 'running', 'wrong', 'solved'];

export class BenchPanel {
  onClose: (resume: boolean) => void = () => {};

  private readonly backdrop = h('div', 'mp-backdrop lb-backdrop hidden');
  private readonly dialog = h('div', 'mp lb-dialog');
  private readonly count = h('span', 'lb-count');
  private readonly puzzles: Puzzle[] = [];
  private readonly tiles: HTMLButtonElement[] = [];
  private readonly title = h('h3', 'lb-name');
  private readonly parts = h('span', 'lb-parts');
  private readonly job = h('p', 'lb-job');
  private readonly chart: BenchChart;
  private readonly verdict = h('div', 'lb-verdict');
  private readonly hint = h('p', 'lb-hint hidden');
  private readonly runButton = button('secondary-btn lb-run', '', () => this.game.bench_run(...this.at));
  private readonly hintButton = button('secondary-btn', '? Hint', () => this.hint.classList.toggle('hidden'));
  private readonly nextButton = button('secondary-btn lb-next', 'Next ▸', () => this.pick(this.nextUnsolved()));
  private at: [number, number, number] = [0, 0, 0];
  private readonly help = h('details', 'lb-help');
  private readonly example = h('div', 'lb-example');
  private readonly disconnect = button('secondary-btn', 'Disconnect posts', () => {
    if (this.disconnect.textContent === 'Confirm disconnect') {
      this.game.bench_disconnect(...this.at);
      this.disconnect.textContent = 'Disconnect posts';
    } else this.disconnect.textContent = 'Confirm disconnect';
  });
  private shown = '';
  private puzzle = -1;

  constructor(private readonly game: Game) {
    this.chart = new BenchChart((post) => game.bench_flip(...this.at, post), game.bench_steps_a_second());
    this.dialog.setAttribute('role', 'dialog');
    this.dialog.setAttribute('aria-modal', 'true');
    this.dialog.tabIndex = -1;
    const head = h('div', 'mp-head');
    const close = button('close-btn', '×', () => this.close(true));
    close.setAttribute('aria-label', 'Close');
    head.append(h('h2', '', 'Logic Bench'), this.count, close);

    const list = h('div', 'lb-list');
    const rows = game.bench_rows().split('\n');
    const total = game.bench_puzzle_count();
    for (let i = 0; i < total; i++) {
      if (i % (total / rows.length) === 0) list.append(h('span', 'lb-row', rows[i / (total / rows.length)]));
      const puzzle = parsePuzzle(game.bench_puzzle(i));
      this.puzzles.push(puzzle);
      const tile = button('lb-tile', String(i + 1), () => this.pick(i));
      tile.append(h('span', 'lb-star', '★'));
      this.tiles.push(tile);
      list.append(tile);
    }

    const top = h('div', 'lb-top');
    top.append(this.title, this.parts);
    this.parts.title = 'Your best sensor count and the reference circuit target. Fewer earns a star too.';
    const actions = h('div', 'lb-actions');
    actions.append(this.runButton, this.hintButton, this.nextButton);
    const work = h('div', 'lb-work');
    this.help.append(h('summary', '', 'Wiring guide & worked solution'), h('p', '',
      'Close the panel to build. Place one Sensor per # and choose its mode. Hold Copper Wire and right-click each source, then its destination. A + means two separate leads. Repeat a link to remove it.'),
      this.example, h('p', '', 'Changing puzzles keeps your circuit. Disconnect removes only the leads touching this desk.'), this.disconnect);
    work.append(top, this.job, this.chart.el, h('div', 'lb-key', 'Amber = input   ·   Grey band = goal   ·   Thin line = your output'), this.verdict, actions, this.hint, this.help);
    const body = h('div', 'mp-body lb-body');
    body.append(list, work);
    this.dialog.append(head, body);
    this.backdrop.append(this.dialog);
    this.backdrop.addEventListener('pointerdown', (e) => {
      if (e.target === this.backdrop) this.close(true);
    });
    this.backdrop.addEventListener('contextmenu', (e) => e.preventDefault());
    window.addEventListener('keydown', (e) => {
      if (this.isOpen && e.key === 'Escape') {
        e.preventDefault();
        this.close(true);
      }
    });
    document.body.append(this.backdrop);
  }

  get isOpen(): boolean {
    return !this.backdrop.classList.contains('hidden');
  }

  /** Opens the bench with a cell at a block; false (and nothing opens) when none stands there. */
  open(x: number, y: number, z: number): boolean {
    if (this.game.bench_state(x, y, z).length === 0) return false;
    this.at = [x, y, z];
    this.shown = '';
    this.puzzle = -1;
    this.backdrop.classList.remove('hidden');
    this.update();
    this.dialog.focus();
    return true;
  }

  close(resume: boolean): void {
    if (!this.isOpen) return;
    this.backdrop.classList.add('hidden');
    this.onClose(resume);
  }

  /** Follows the bench each frame while open: the moving line always, the rest when something changed. */
  update(): void {
    if (!this.isOpen) return;
    const s = this.game.bench_state(...this.at);
    if (s.length === 0) return this.close(true);
    const [puzzle, run, posts, step, progress, wrong, got, ...seen] = s;
    if (puzzle !== this.puzzle) this.showPuzzle(puzzle);
    this.chart.cursor(run === 0 ? -1 : progress / 1000);
    const best = this.puzzles.map((_, i) => this.game.bench_best(i));
    const key = [puzzle, run, posts, step, wrong, got, ...seen, ...best].join();
    if (key === this.shown) return;
    this.shown = key;
    this.chart.show(this.puzzles[puzzle], { run: RUN_CLASS[run] as Run, posts, step, wrong, got, seen });
    this.showVerdict(run, step, wrong);
    this.showSolved(puzzle, best);
    const busy = run === 1 || run === 2;
    this.disconnect.disabled = busy;
    this.runButton.textContent = busy ? '■ Stop' : '▶ Run';
    this.runButton.classList.toggle('busy', busy);
    this.nextButton.classList.toggle('hidden', run !== 4 || best.every((b) => b >= 0));
  }

  private pick(i: number): void {
    this.game.bench_pick(...this.at, i);
  }

  private showPuzzle(i: number): void {
    this.puzzle = i;
    this.help.open = false;
    this.disconnect.textContent = 'Disconnect posts';
    this.example.textContent = this.game.bench_example(i);
    const p = this.puzzles[i];
    this.title.textContent = `${i + 1}. ${p.name}`;
    this.job.textContent = p.job;
    this.hint.textContent = p.hint;
    // The first one is where wiring is learned, so its hint stands open until it is solved.
    this.hint.classList.toggle('hidden', i > 0 || this.game.bench_best(i) >= 0);
    this.chart.lay(p);
  }

  private showVerdict(run: number, step: number, wrong: number): void {
    const p = this.puzzles[this.puzzle];
    this.verdict.className = `lb-verdict ${RUN_CLASS[run]}`;
    if (run === 4) this.verdict.textContent = '✔ Solved';
    else if (run === 3) {
      const off = p.outs.filter((_, o) => (wrong >> o) & 1);
      const says = off.map((o) => `${o.post} should be ${o.wave[step] === '1' ? 'on' : 'off'}`);
      this.verdict.textContent = `✘ Step ${step + 1}: ${says.join(', ')}`;
    } else this.verdict.textContent = '';
  }

  private showSolved(puzzle: number, best: number[]): void {
    this.count.textContent = best.filter(b => b >= 0).length + ' / ' + best.length + ' solved';
    this.tiles.forEach((tile, i) => {
      const solved = best[i] >= 0;
      tile.classList.toggle('active', i === puzzle);
      tile.classList.toggle('solved', solved);
      tile.classList.toggle('par', solved && best[i] <= this.puzzles[i].par);
      tile.title = this.puzzles[i].name;
      tile.setAttribute('aria-label', `${this.puzzles[i].name}${solved ? ', solved' : ''}`);
    });
    const par = this.puzzles[puzzle].par;
    this.parts.textContent = par === 0 ? 'Wire only' : (best[puzzle] < 0 ? '' : 'Best ' + best[puzzle] + ' · ') + '★ ' + par + ' sensors or fewer';
    this.parts.classList.toggle('par', best[puzzle] >= 0 && best[puzzle] <= par);
  }

  /** The first unsolved puzzle after the one shown, round to the start. */
  private nextUnsolved(): number {
    const n = this.puzzles.length;
    for (let k = 1; k < n; k++) {
      if (this.game.bench_best((this.puzzle + k) % n) < 0) return (this.puzzle + k) % n;
    }
    return this.puzzle;
  }
}
