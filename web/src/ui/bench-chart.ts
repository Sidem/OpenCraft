// The Logic Bench's chart (ui/bench-panel.ts): a line a post over the puzzle's steps. Inputs are drawn as they will be
// driven; outputs as a pale band where they have to be, with the line the circuit really gave over it, green where it is
// right and red where it is not. Steps that do not matter are hatched. The input badges flip their post by hand.

import './bench-chart.css';
import { button, h } from './dom';

export interface Row {
  post: string;
  label: string;
  /** A level a step: `0`, `1`, or `.` for either. */
  wave: string;
}

export interface Puzzle {
  name: string;
  job: string;
  hint: string;
  par: number;
  ins: Row[];
  outs: Row[];
}

export type Run = 'idle' | 'settling' | 'running' | 'wrong' | 'solved';

export interface Live {
  run: Run;
  posts: number;
  step: number;
  wrong: number;
  got: number;
  seen: number[];
}

/** Reads a puzzle as `Game.bench_puzzle` writes it: name, job, hint, par, then `in|A|Dry|0110` lines. */
export function parsePuzzle(text: string): Puzzle {
  const [name, job, hint, par, ...rows] = text.split('\n');
  const of = (kind: string): Row[] =>
    rows.map((r) => r.split('|')).filter((r) => r[0] === kind).map(([, post, label, wave]) => ({ post, label, wave }));
  return { name, job, hint, par: Number(par), ins: of('in'), outs: of('out') };
}

const STEP = 20;
const HIGH = 5;
const LOW = 23;
const HEIGHT = 28;

/** The line of `wave` from step `from` to before `to`, as an SVG path that breaks where a step is `.`. */
export function wavePath(wave: string, from = 0, to = wave.length): string {
  let d = '';
  for (let i = from; i < to; i++) {
    if (wave[i] === '.') continue;
    const y = wave[i] === '1' ? HIGH : LOW;
    const joined = i > from && wave[i - 1] !== '.';
    d += `${joined ? 'V' : `M${i * STEP} `}${y}H${(i + 1) * STEP}`;
  }
  return d;
}

function svg(tag: string, attrs: Record<string, string | number>): SVGElement {
  const e = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
  return e;
}

export class BenchChart {
  readonly el = h('div', 'lb-chart');
  private readonly line = h('div', 'lb-cursor hidden');
  private badges: HTMLElement[] = [];
  private seen: SVGElement[] = [];

  /** `stepsASecond`: how long a step is, for the scale under the lines. */
  constructor(private readonly flip: (post: number) => void, private readonly stepsASecond: number) {}

  /** Lays the rows out for puzzle `p`. */
  lay(p: Puzzle): void {
    this.badges = [];
    this.seen = [];
    const rows = [...p.ins, ...p.outs].map((row, i) => this.row(row, i, i < p.ins.length));
    const track = h('div', 'lb-track');
    track.append(this.line);
    const scale = h('span', 'lb-scale', '1 s');
    scale.style.width = `${(this.stepsASecond / p.ins[0].wave.length) * 100}%`;
    const under = h('div', 'lb-under');
    under.append(scale);
    this.el.replaceChildren(...rows, track, under);
  }

  private row(row: Row, i: number, input: boolean): HTMLElement {
    const el = h('div', `lb-line ${input ? 'in' : 'out'}`);
    const badge = input ? button('lb-post', row.post, () => this.flip(i)) : h('span', 'lb-post', row.post);
    badge.title = input ? 'Click: switch this post by hand' : 'What reaches this post';
    this.badges.push(badge);
    const n = row.wave.length;
    const wave = svg('svg', { viewBox: `0 0 ${n * STEP} ${HEIGHT}`, preserveAspectRatio: 'none', class: 'lb-wave' });
    for (let s = 0; s < n; s++) {
      const kind = row.wave[s] === '.' ? 'any' : s % 2 ? 'odd' : 'even';
      wave.append(svg('rect', { x: s * STEP, y: 0, width: STEP, height: HEIGHT, class: `lb-step ${kind}` }));
    }
    wave.append(svg('path', { d: wavePath(row.wave), class: 'lb-asked' }));
    if (!input) {
      const seen = svg('g', {});
      this.seen.push(seen);
      wave.append(seen);
    }
    el.append(badge, h('span', 'lb-label', row.label), wave);
    return el;
  }

  /** Lights the posts and draws what the outputs have given so far. */
  show(p: Puzzle, live: Live): void {
    const lit = (i: number) => (i < p.ins.length ? (live.posts >> i) & 1 : (live.got >> (i - p.ins.length)) & 1);
    this.badges.forEach((b, i) => b.classList.toggle('lit', lit(i) === 1));
    const steps = p.ins[0].wave.length;
    const done = { idle: 0, settling: 0, running: live.step, wrong: live.step + 1, solved: steps }[live.run];
    p.outs.forEach((out, o) => {
      const gave = Array.from({ length: done }, (_, s) => String((live.seen[o] >>> s) & 1)).join('');
      const paths: SVGElement[] = [svg('path', { d: wavePath(gave), class: 'lb-gave' })];
      const last = done - 1;
      if (live.run === 'wrong' && (live.wrong >> o) & 1) {
        paths.push(svg('rect', { x: last * STEP, y: 0, width: STEP, height: HEIGHT, class: 'lb-bad' }));
        paths.push(svg('path', { d: wavePath(gave, last), class: 'lb-gave bad' }));
      }
      this.seen[o].replaceChildren(...paths);
      this.seen[o].setAttribute('data-post', out.post);
    });
  }

  /** Puts the moving line at `share` (0 to 1) of the steps; below 0 takes it away. */
  cursor(share: number): void {
    this.line.classList.toggle('hidden', share < 0);
    this.line.style.left = `${Math.max(0, share) * 100}%`;
  }
}
