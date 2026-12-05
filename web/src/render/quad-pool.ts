// Paged GPU vertex arenas and WEBGL_multi_draw batching (GFX-DRAW). Instead of one VAO/VBO per chunk, cube chunks
// and shaped chunks sub-allocate quad slots from shared 256K-quad pages sharing one quad index buffer, so every chunk
// pass and shadow cascade draws up to 128 chunks in one `multiDrawElementsWEBGL` call (falling back to a plain draw
// loop where `WEBGL_multi_draw` is unavailable). To tune memory granularity: `PAGE_QUADS` and `ALIGN`.

export const PAGE_QUADS = 65_536;
export const MULTI_BATCH = 128;
const ALIGN = 64;

export interface WebGLMultiDraw {
  multiDrawElementsWEBGL(
    mode: number,
    countsList: Int32Array | number[],
    countsOffset: number,
    type: number,
    offsetsList: Int32Array | number[],
    offsetsOffset: number,
    drawcount: number,
  ): void;
}

export interface QuadSlot {
  page: number;
  start: number;
  cap: number;
}

interface FreeSpan {
  start: number;
  len: number;
}

/** Packs a chunk coordinate's `(x, y, z) mod 8` into 9 bits for `u_drawOffset[gl_DrawID].w` (`TERRAIN_TINT_PERIOD = 256`). */
export const packOrigin = (x: number, y: number, z: number) => (x & 7) | ((y & 7) << 3) | ((z & 7) << 6);

const alignUp = (n: number) => Math.max(ALIGN, (n + ALIGN - 1) & ~(ALIGN - 1));

/** Free-list allocator over fixed-size `PAGE_QUADS` pages; subclasses create the GPU buffers for each page. */
abstract class PagedPool<P extends { vao: WebGLVertexArrayObject; free: FreeSpan[] }> {
  readonly pages: P[] = [];

  alloc(quads: number): QuadSlot {
    const cap = alignUp(quads);
    for (let pi = 0; pi < this.pages.length; pi++) {
      const free = this.pages[pi].free;
      for (let i = 0; i < free.length; i++) {
        const s = free[i];
        if (s.len >= cap) {
          const start = s.start;
          if (s.len === cap) free.splice(i, 1);
          else { s.start += cap; s.len -= cap; }
          return { page: pi, start, cap };
        }
      }
    }
    const pi = this.pages.length;
    const page = this.createPage();
    page.free.push({ start: cap, len: PAGE_QUADS - cap });
    this.pages.push(page);
    return { page: pi, start: 0, cap };
  }

  free(slot: QuadSlot): void {
    const free = this.pages[slot.page].free;
    let i = 0;
    while (i < free.length && free[i].start < slot.start) i++;
    free.splice(i, 0, { start: slot.start, len: slot.cap });
    if (i + 1 < free.length && free[i].start + free[i].len === free[i + 1].start) {
      free[i].len += free[i + 1].len;
      free.splice(i + 1, 1);
    }
    if (i > 0 && free[i - 1].start + free[i - 1].len === free[i].start) {
      free[i - 1].len += free[i].len;
      free.splice(i, 1);
    }
  }

  protected abstract createPage(): P;
}

interface CubePage {
  vao: WebGLVertexArrayObject;
  vertVbo: WebGLBuffer;
  attrVbo: WebGLBuffer;
  free: FreeSpan[];
}

/** Shared GPU pool for cube chunks: parallel `vertVbo` (16 B/quad) and `attrVbo` (8 B/quad) bound to one VAO per page. */
export class CubePool extends PagedPool<CubePage> {
  constructor(private readonly gl: WebGL2RenderingContext, private readonly quadIndex: WebGLBuffer) {
    super();
  }

  upload(slot: QuadSlot, verts: Uint32Array, totalQuads: number): void {
    const gl = this.gl, p = this.pages[slot.page];
    gl.bindBuffer(gl.ARRAY_BUFFER, p.vertVbo);
    gl.bufferSubData(gl.ARRAY_BUFFER, slot.start * 16, verts.subarray(0, totalQuads * 4));
    gl.bindBuffer(gl.ARRAY_BUFFER, p.attrVbo);
    gl.bufferSubData(gl.ARRAY_BUFFER, slot.start * 8, new Uint8Array(verts.buffer, verts.byteOffset + totalQuads * 16, totalQuads * 8));
  }

  protected createPage(): CubePage {
    const gl = this.gl;
    const vao = gl.createVertexArray()!;
    const vertVbo = gl.createBuffer()!;
    const attrVbo = gl.createBuffer()!;
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, vertVbo);
    gl.bufferData(gl.ARRAY_BUFFER, PAGE_QUADS * 16, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribIPointer(0, 1, gl.UNSIGNED_INT, 4, 0);
    gl.bindBuffer(gl.ARRAY_BUFFER, attrVbo);
    gl.bufferData(gl.ARRAY_BUFFER, PAGE_QUADS * 8, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribIPointer(1, 2, gl.UNSIGNED_BYTE, 2, 0);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.quadIndex);
    gl.bindVertexArray(null);
    return { vao, vertVbo, attrVbo, free: [] };
  }
}

interface ShapedPage {
  vao: WebGLVertexArrayObject;
  vbo: WebGLBuffer;
  free: FreeSpan[];
}

/** Shared GPU pool for shaped chunks (trunks, leaves, ground cover): 48 B/quad (`uvec3` × 4 verts). */
export class ShapedPool extends PagedPool<ShapedPage> {
  constructor(private readonly gl: WebGL2RenderingContext, private readonly quadIndex: WebGLBuffer) {
    super();
  }

  upload(slot: QuadSlot, words: Uint32Array): void {
    const gl = this.gl, p = this.pages[slot.page];
    gl.bindBuffer(gl.ARRAY_BUFFER, p.vbo);
    gl.bufferSubData(gl.ARRAY_BUFFER, slot.start * 48, words);
  }

  protected createPage(): ShapedPage {
    const gl = this.gl;
    const vao = gl.createVertexArray()!;
    const vbo = gl.createBuffer()!;
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, PAGE_QUADS * 48, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribIPointer(0, 3, gl.UNSIGNED_INT, 12, 0);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.quadIndex);
    gl.bindVertexArray(null);
    return { vao, vbo, free: [] };
  }
}

/** Batches up to `MULTI_BATCH` draws per page into one `multiDrawElementsWEBGL` call, or falls back to `drawElements`. */
export class MultiDrawBatch {
  readonly ext: WebGLMultiDraw | null;
  private readonly counts = new Int32Array(MULTI_BATCH);
  private readonly offsets = new Int32Array(MULTI_BATCH);
  private readonly drawOff = new Float32Array(MULTI_BATCH * 4);
  private n = 0;
  private curVao: WebGLVertexArrayObject | null = null;
  private calls = 0;
  private quads = 0;

  constructor(private readonly gl: WebGL2RenderingContext) {
    this.ext = gl.getExtension('WEBGL_multi_draw') as WebGLMultiDraw | null;
  }

  begin(): void {
    this.n = 0;
    this.curVao = null;
    this.calls = 0;
    this.quads = 0;
  }

  push(vao: WebGLVertexArrayObject, uDrawOffset: WebGLUniformLocation | null, uOffset: WebGLUniformLocation | null,
    uWorldOrigin: WebGLUniformLocation | null, firstQuad: number, quadCount: number,
    ox: number, oy: number, oz: number, wx: number, wy: number, wz: number, packedOrigin: number): void {
    if (quadCount <= 0) return;
    this.quads += quadCount;
    if (this.ext && uDrawOffset) {
      if (this.n > 0 && (vao !== this.curVao || this.n === MULTI_BATCH)) this.flush(uDrawOffset);
      this.curVao = vao;
      const i = this.n++;
      this.counts[i] = quadCount * 6;
      this.offsets[i] = firstQuad * 24;
      const o = i * 4;
      this.drawOff[o] = ox;
      this.drawOff[o + 1] = oy;
      this.drawOff[o + 2] = oz;
      this.drawOff[o + 3] = packedOrigin;
      return;
    }
    const gl = this.gl;
    if (vao !== this.curVao) {
      gl.bindVertexArray(vao);
      this.curVao = vao;
    }
    gl.uniform3f(uOffset, ox, oy, oz);
    gl.uniform3f(uWorldOrigin, wx, wy, wz);
    gl.drawElements(gl.TRIANGLES, quadCount * 6, gl.UNSIGNED_INT, firstQuad * 24);
    this.calls++;
  }

  end(uDrawOffset: WebGLUniformLocation | null): [number, number] {
    if (this.n > 0 && uDrawOffset) this.flush(uDrawOffset);
    return [this.calls, this.quads];
  }

  private flush(uDrawOffset: WebGLUniformLocation): void {
    const gl = this.gl;
    gl.bindVertexArray(this.curVao);
    gl.uniform4fv(uDrawOffset, this.drawOff.subarray(0, this.n * 4));
    this.ext!.multiDrawElementsWEBGL(gl.TRIANGLES, this.counts, 0, gl.UNSIGNED_INT, this.offsets, 0, this.n);
    this.calls++;
    this.n = 0;
  }
}
