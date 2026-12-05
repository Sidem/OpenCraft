// GPU milliseconds per render pass, from timer queries (EXT_disjoint_timer_query_webgl2: Chrome has it, Firefox and Safari
// mostly not). Off until `enable`, and then each `mark(label)` closes the running query and opens one for `label`;
// `endFrame` closes the last. Results arrive a few frames late, are summed per label per frame, and `report` gives each
// label's mean or median over the frames kept. `scripts/frame-bench.mjs` (`GPU=1`) reads it as `opencraft.renderer.gpu`.
// To time a new pass: a `mark` where it starts (renderer.ts).

const KEEP = 600;

interface Pending {
  query: WebGLQuery;
  label: string;
  frame: number;
}

export class GpuTimer {
  private readonly ext: { TIME_ELAPSED_EXT: number; GPU_DISJOINT_EXT: number } | null;
  private on = false;
  private running: WebGLQuery | null = null;
  private frame = 0;
  private readonly pending: Pending[] = [];
  private readonly sums = new Map<number, Map<string, number>>();
  private samples = new Map<string, number[]>();
  private frames = 0;

  constructor(private readonly gl: WebGL2RenderingContext) {
    this.ext = gl.getExtension('EXT_disjoint_timer_query_webgl2');
  }

  get available(): boolean {
    return this.ext !== null;
  }

  /** Starts (and clears) or stops timing. */
  enable(on: boolean): void {
    this.on = on && this.ext !== null;
    this.samples = new Map();
    this.frames = 0;
  }

  mark(label: string): void {
    if (!this.on) return;
    const gl = this.gl;
    if (this.running) gl.endQuery(this.ext!.TIME_ELAPSED_EXT);
    const query = gl.createQuery()!;
    gl.beginQuery(this.ext!.TIME_ELAPSED_EXT, query);
    this.running = query;
    this.pending.push({ query, label, frame: this.frame });
  }

  endFrame(): void {
    const gl = this.gl;
    if (this.running) {
      gl.endQuery(this.ext!.TIME_ELAPSED_EXT);
      this.running = null;
    }
    this.frame++;
    if (this.pending.length === 0) return;
    if (gl.getParameter(this.ext!.GPU_DISJOINT_EXT)) {
      for (const p of this.pending) gl.deleteQuery(p.query);
      this.pending.length = 0;
      this.sums.clear();
      return;
    }
    while (this.pending.length > 0 && gl.getQueryParameter(this.pending[0].query, gl.QUERY_RESULT_AVAILABLE)) {
      const p = this.pending.shift()!;
      const ms = gl.getQueryParameter(p.query, gl.QUERY_RESULT) / 1e6;
      gl.deleteQuery(p.query);
      let sums = this.sums.get(p.frame);
      if (!sums) this.sums.set(p.frame, (sums = new Map()));
      sums.set(p.label, (sums.get(p.label) ?? 0) + ms);
    }
    const oldest = this.pending.length > 0 ? this.pending[0].frame : this.frame;
    for (const [frame, sums] of this.sums) {
      if (frame >= oldest) continue;
      this.keep(sums);
      this.sums.delete(frame);
    }
  }

  /** GPU milliseconds of each label over the frames kept, and their total as `frame`: the mean (the average load, which
   *  passes drawn only some frames need), or the median (the typical frame). */
  report(stat: 'mean' | 'median' = 'mean'): Record<string, number> {
    const out: Record<string, number> = {};
    for (const [label, values] of this.samples) out[label] = stat === 'mean' ? mean(values) : median(values);
    return out;
  }

  private keep(sums: Map<string, number>): void {
    let total = 0;
    for (const v of sums.values()) total += v;
    sums.set('frame', total);
    // A label missing from a frame counts as zero there, so medians stay comparable.
    for (const label of new Set([...this.samples.keys(), ...sums.keys()])) {
      let list = this.samples.get(label);
      if (!list) this.samples.set(label, (list = new Array<number>(this.frames).fill(0)));
      list.push(sums.get(label) ?? 0);
      if (list.length > KEEP) list.shift();
    }
    this.frames = Math.min(this.frames + 1, KEEP);
  }
}

function median(values: number[]): number {
  const s = [...values].sort((a, b) => a - b);
  return s.length === 0 ? 0 : Math.round(s[s.length >> 1] * 1000) / 1000;
}

function mean(values: number[]): number {
  return values.length === 0 ? 0 : Math.round((values.reduce((a, b) => a + b, 0) / values.length) * 1000) / 1000;
}
