// The scene's own target and what is drawn after it: with Glow on (or Smooth edges on a canvas made without
// antialiasing) the world draws into a picture of its own, 16-bit float with Glow and 8-bit without (4× MSAA when Smooth
// edges is on, resolved by a blit), and
// `end` adds a bloom of what is brighter than white (lamps, glowing texels, the sun and its glint on water), grades and
// rolls highlights off onto the canvas, sharpened unless Sharpen is off. Without Glow `end` only copies (and dithers,
// and sharpens). Targets follow the canvas size and
// are freed while nothing needs them. Units 6 and 7 are this pass's own. To change the look: post-glsl.ts and `LOOK`.

import { createProgram, uniforms } from './gl';
import { COMPOSITE_FRAG, DOWN_FRAG, FULL_VERT, UP_FRAG } from './post-glsl';

/** Bloom: where it starts (in display units, 1 = white) and how strong it is; the shoulder's knee; the grade. */
const LOOK = { threshold: 1.0, bloom: 0.55, knee: 0.8, grade: 1 };
/** Bloom levels below the half-size one; each halves again. */
const LEVELS = 6;
const SCENE_UNIT = 6;
const BLOOM_UNIT = 7;

interface Level { tex: WebGLTexture; fbo: WebGLFramebuffer; w: number; h: number }
interface Targets {
  w: number;
  h: number;
  format: number;
  samples: number;
  drawFbo: WebGLFramebuffer; // colour + depth renderbuffers (multisampled when samples > 0), resolved into `scene`
  buffers: WebGLRenderbuffer[];
  scene: Level; // the resolved colour picture + resolved `depthTex` (`DEPTH_COMPONENT24` texture for SSAO/water/shafts)
  depthTex: WebGLTexture;
  levels: Level[];
}

export class PostPass {
  private readonly hdr: number;
  private readonly samples = new Map<number, number>();
  private readonly down;
  private readonly up;
  private readonly composite;
  private readonly vao: WebGLVertexArrayObject;
  private targets: Targets | null = null;
  /** Contrast-adaptive sharpening in the composite (the Sharpen setting, ui/quality.ts): harder when the picture is
   *  drawn smaller than the screen and stretched (render scale under 100%). */
  sharpen = true;

  constructor(private readonly gl: WebGL2RenderingContext) {
    // Float colour targets need this (every desktop GPU has it); without it the picture is 8-bit and can't bloom past white.
    this.hdr = gl.getExtension('EXT_color_buffer_float') ? gl.RGBA16F : gl.RGBA8;
    for (const format of [this.hdr, gl.RGBA8]) {
      const most = gl.getInternalformatParameter(gl.RENDERBUFFER, format, gl.SAMPLES) as Int32Array | null;
      this.samples.set(format, Math.min(4, most && most.length > 0 ? most[0] : 0));
    }
    const prog = (frag: string, names: readonly string[]) => {
      const p = createProgram(gl, FULL_VERT, frag);
      return { prog: p, u: uniforms(gl, p, names) };
    };
    this.down = prog(DOWN_FRAG, ['u_src', 'u_texel', 'u_threshold']);
    this.up = prog(UP_FRAG, ['u_src', 'u_texel']);
    this.composite = prog(COMPOSITE_FRAG, ['u_scene', 'u_bloom', 'u_post', 'u_sharpen']);
    this.vao = gl.createVertexArray()!; // the full-screen triangle comes from gl_VertexID
  }

  /** Binds the scene's target, `w` × `h`, multisampled if `msaa`, in float if `hdr`; the caller sets the
   *  viewport and clears. */
  begin(w: number, h: number, msaa: boolean, hdr: boolean): void {
    const format = hdr ? this.hdr : this.gl.RGBA8, samples = msaa ? this.samples.get(format)! : 0;
    const t = this.targets;
    if (!t || t.w !== w || t.h !== h || t.format !== format || t.samples !== samples) {
      this.release();
      this.targets = this.allocate(w, h, format, samples);
    }
    this.gl.bindFramebuffer(this.gl.FRAMEBUFFER, this.targets!.drawFbo);
  }

  /** Blits the opaque depth (and colour when `needColor`) into the resolved textures so SSAO, water and shafts can sample them, then rebinds `drawFbo`. */
  resolveOpaque(needColor: boolean): void {
    const gl = this.gl, t = this.targets;
    if (!t) return;
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, t.drawFbo);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, t.scene.fbo);
    const mask = needColor ? (gl.DEPTH_BUFFER_BIT | gl.COLOR_BUFFER_BIT) : gl.DEPTH_BUFFER_BIT;
    gl.blitFramebuffer(0, 0, t.w, t.h, 0, 0, t.w, t.h, mask, gl.NEAREST);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
    gl.bindFramebuffer(gl.FRAMEBUFFER, t.drawFbo);
  }

  get depthTex(): WebGLTexture | null { return this.targets?.depthTex ?? null; }
  get sceneTex(): WebGLTexture | null { return this.targets?.scene.tex ?? null; }
  get drawFbo(): WebGLFramebuffer | null { return this.targets?.drawFbo ?? null; }

  /** True when the GPU supports 16-bit float targets (needed for HDR glow and GFX-LINEAR). */
  get hasFloat(): boolean { return this.hdr === this.gl.RGBA16F; }

  /** Resolves the scene, blooms it if `glow`, and draws it onto the canvas. `linear`: GFX-LINEAR filmic + sRGB encode;
   *  `stretched`: the canvas is drawn below the screen's size (render scale under 100%). */
  end(glow: boolean, linear: boolean, resolved: () => void, stretched: boolean): number {
    const gl = this.gl, t = this.targets!;
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, t.drawFbo);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, t.scene.fbo);
    gl.blitFramebuffer(0, 0, t.w, t.h, 0, 0, t.w, t.h, gl.COLOR_BUFFER_BIT, gl.NEAREST);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
    resolved(); // the GPU timer's split between the resolve and the bloom (renderer.ts)
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.CULL_FACE);
    gl.disable(gl.BLEND);
    gl.depthMask(false);
    gl.bindVertexArray(this.vao);
    let calls = 0;
    if (glow) {
      let src = t.scene;
      t.levels.forEach((dst, i) => {
        this.pass(this.down, dst, src);
        gl.uniform1f(this.down.u.u_threshold, i === 0 ? (linear ? 0.95 : LOOK.threshold) : 0);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        src = dst;
        calls++;
      });
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE);
      for (let i = t.levels.length - 1; i > 0; i--) {
        this.pass(this.up, t.levels[i - 1], t.levels[i]);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        calls++;
      }
      gl.disable(gl.BLEND);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, t.w, t.h);
    gl.useProgram(this.composite.prog);
    gl.activeTexture(gl.TEXTURE0 + SCENE_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, t.scene.tex);
    gl.activeTexture(gl.TEXTURE0 + BLOOM_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, t.levels[0].tex);
    gl.activeTexture(gl.TEXTURE0);
    gl.uniform1i(this.composite.u.u_scene, SCENE_UNIT);
    gl.uniform1i(this.composite.u.u_bloom, BLOOM_UNIT);
    gl.uniform4f(
      this.composite.u.u_post,
      glow ? (linear ? 0.42 : LOOK.bloom) : 0,
      glow ? LOOK.knee : 1,
      glow || linear ? LOOK.grade : 0,
      linear ? 2 : 1,
    );
    gl.uniform1f(this.composite.u.u_sharpen, this.sharpen ? (stretched ? 0.8 : 0.4) : 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindVertexArray(null);
    gl.depthMask(true);
    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.CULL_FACE);
    return calls + 1;
  }

  /** Frees the targets (nothing draws through this pass now). */
  release(): void {
    const t = this.targets, gl = this.gl;
    if (!t) return;
    for (const l of [t.scene, ...t.levels]) {
      gl.deleteTexture(l.tex);
      gl.deleteFramebuffer(l.fbo);
    }
    gl.deleteTexture(t.depthTex);
    gl.deleteFramebuffer(t.drawFbo);
    for (const b of t.buffers) gl.deleteRenderbuffer(b);
    this.targets = null;
  }

  /** Binds `dst` as the target and `src` as the source of a bloom pass. */
  private pass(p: { prog: WebGLProgram; u: Record<string, WebGLUniformLocation | null> }, dst: Level, src: Level): void {
    const gl = this.gl;
    gl.bindFramebuffer(gl.FRAMEBUFFER, dst.fbo);
    gl.viewport(0, 0, dst.w, dst.h);
    gl.useProgram(p.prog);
    gl.activeTexture(gl.TEXTURE0 + SCENE_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, src.tex);
    gl.activeTexture(gl.TEXTURE0);
    gl.uniform1i(p.u.u_src, SCENE_UNIT);
    gl.uniform2f(p.u.u_texel, 1 / src.w, 1 / src.h);
  }

  private allocate(w: number, h: number, format: number, samples: number): Targets {
    const gl = this.gl, buffers: WebGLRenderbuffer[] = [];
    const buffer = (format: number, samples: number) => {
      const b = gl.createRenderbuffer()!;
      gl.bindRenderbuffer(gl.RENDERBUFFER, b);
      if (samples > 0) gl.renderbufferStorageMultisample(gl.RENDERBUFFER, samples, format, w, h);
      else gl.renderbufferStorage(gl.RENDERBUFFER, format, w, h);
      buffers.push(b);
      return b;
    };
    const level = (lw: number, lh: number): Level => {
      const tex = gl.createTexture()!;
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texStorage2D(gl.TEXTURE_2D, 1, format, lw, lh);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      const fbo = gl.createFramebuffer()!;
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
      return { tex, fbo, w: lw, h: lh };
    };
    const scene = level(w, h);
    const depthTex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, depthTex);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.DEPTH_COMPONENT24, w, h);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.bindFramebuffer(gl.FRAMEBUFFER, scene.fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, depthTex, 0);

    const drawFbo = gl.createFramebuffer()!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, drawFbo);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, buffer(format, samples));
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, buffer(gl.DEPTH_COMPONENT24, samples));

    const levels: Level[] = [];
    for (let i = 1, lw = w >> 1, lh = h >> 1; i <= LEVELS && lw >= 4 && lh >= 4; i++, lw >>= 1, lh >>= 1) levels.push(level(lw, lh));
    if (levels.length === 0) levels.push(level(1, 1));
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    return { w, h, format, samples, drawFbo, buffers, scene, depthTex, levels };
  }
}
