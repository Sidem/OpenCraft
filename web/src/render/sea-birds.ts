// Sea birds over fishing grounds (`FISH-GROUND`): presentation only. The engine names flocks near the camera
// (`game.sea_birds()`, api/fish.rs: a centre over a ground's best patch and a bird count that drops as the ground is
// fished down); this pass gives each bird its own circle, height, speed and wingbeat on the GPU and draws them all in
// one instanced call of a small gull (white body, grey wings, dark tips) that flaps, glides and banks into its turn.
// Owned and drawn by AnimalPass (animals.ts). To tune: the constants below and the flight lines of the vertex shader.

import { createProgram, uniforms } from './gl';
import { FOG } from './shaders';
import type { Sky } from './sky';

/** Floats per flock from the engine (checked against `game.sea_bird_floats()`), and per bird instance here. */
const FLOCK = 5;
const BIRD = 4;
const MAX_BIRDS = 512;
/** Frames between reads of the flocks (they only move when the camera crosses into other grounds). */
const POLL_FRAMES = 30;

const VERT = /* glsl */ `#version 300 es
precision highp float;
layout(location = 0) in vec3 a_pos;   // gull in blocks: x across the wings, y up, z forward
layout(location = 1) in float a_tip;  // 1 on the dark wing tips
layout(location = 2) in vec4 i_bird;  // flock centre xyz, bird seed
uniform mat4 u_viewProj;
uniform vec3 u_eye;
uniform float u_time;
out vec3 v_rel;
out float v_tip;

float rand(float s) { return fract(sin(s * 12.9898) * 43758.5453); }

void main() {
  float s = i_bird.w;
  float radius = 4.0 + 10.0 * rand(s);
  float height = 7.0 + 9.0 * rand(s + 1.7);
  float dir = rand(s + 3.1) < 0.5 ? -1.0 : 1.0;
  float speed = (0.22 + 0.18 * rand(s + 4.3)) * dir;
  float phase = 6.2832 * rand(s + 5.9);
  float a = phase + u_time * speed;
  vec3 centre = i_bird.xyz + vec3(sin(u_time * 0.05 + phase) * 6.0, 0.0, cos(u_time * 0.04 + phase) * 6.0);
  vec3 at = centre + vec3(cos(a) * radius, height + sin(u_time * 0.6 + phase) * 1.3, sin(a) * radius);
  vec3 fwd = normalize(vec3(-sin(a), 0.0, cos(a)) * dir);
  vec3 up = vec3(0.0, 1.0, 0.0);
  vec3 right = normalize(cross(up, fwd));
  float roll = -dir * 0.35;
  vec3 r2 = right * cos(roll) + up * sin(roll);
  vec3 u2 = up * cos(roll) - right * sin(roll);

  // Wingbeats in bursts between glides; the outer wing bends further than the inner.
  float flapping = smoothstep(0.1, 0.6, sin(u_time * 0.45 + phase * 3.0));
  float f = mix(0.12, 0.55 * sin(u_time * (6.5 + rand(s + 7.7)) + phase), flapping);
  vec3 p = a_pos;
  float span = abs(p.x);
  if (span > 0.05) {
    float inner = min(span, 0.4), outer = max(span - 0.4, 0.0);
    p.y += sin(f) * inner + sin(f * 1.6) * outer;
    p.x = sign(p.x) * (cos(f) * inner + cos(f * 1.6) * outer);
  }
  vec3 world = at + (r2 * p.x + u2 * p.y + fwd * p.z) * 1.4;
  v_rel = world - u_eye;
  v_tip = a_tip;
  gl_Position = u_viewProj * vec4(v_rel, 1.0); // the view is camera-relative
}
`;

const FRAG = /* glsl */ `#version 300 es
precision highp float;
${FOG}
uniform vec3 u_skyLight;
uniform vec3 u_direct;
uniform vec3 u_sunDir;
in vec3 v_rel;
in float v_tip;
out vec4 o_color;
void main() {
  vec3 c = gl_FrontFacing ? vec3(0.93, 0.94, 0.95) : vec3(0.70, 0.73, 0.77);
  c = mix(c, vec3(0.10, 0.10, 0.11), v_tip);
  #ifdef LINEAR
  c = pow(c, vec3(2.2));
  #endif
  vec3 light = 0.7 * u_skyLight + 0.45 * u_direct * max(u_sunDir.y, 0.0);
  o_color = vec4(applyFog(c * light, v_rel), 1.0);
}
`;

/** The gull: a spindle body, a tail and two wings of an inner and outer panel, as triangles (x, y, z, tip). */
function gull(): Float32Array {
  const v: number[] = [];
  const tri = (a: number[], b: number[], c: number[], tip = 0) => v.push(...a, tip, ...b, tip, ...c, tip);
  const N = [0, 0, 0.3], T = [0, 0, -0.3], L = [-0.06, 0, 0], R = [0.06, 0, 0], U = [0, 0.05, 0], D = [0, -0.05, 0];
  for (const [a, b] of [[U, R], [R, D], [D, L], [L, U]]) {
    tri(N, a, b);
    tri(T, b, a);
  }
  tri([-0.09, 0, -0.42], [0.09, 0, -0.42], [0, 0, -0.26]);
  for (const s of [-1, 1]) {
    const root = [[s * 0.05, 0, 0.1], [s * 0.05, 0, -0.12]];
    const elbow = [[s * 0.4, 0, 0.13], [s * 0.4, 0, -0.1]];
    const tip = [s * 0.75, 0, -0.2];
    tri(root[0], elbow[0], elbow[1]);
    tri(root[0], elbow[1], root[1]);
    tri(elbow[0], tip, elbow[1], 0);
    tri([s * 0.6, 0, 0.0], tip, [s * 0.6, 0, -0.14], 1);
  }
  return new Float32Array(v);
}

export class SeaBirds {
  private readonly prog: WebGLProgram;
  private readonly u;
  private readonly vao: WebGLVertexArrayObject;
  private readonly inst: WebGLBuffer;
  private readonly verts: number;
  private readonly buf = new Float32Array(MAX_BIRDS * BIRD);
  private source: (() => Float32Array) | undefined;
  private count = 0;
  private frame = 0;

  constructor(private readonly gl: WebGL2RenderingContext, linear: boolean) {
    this.prog = createProgram(gl, VERT, FRAG, linear ? ['LINEAR'] : []);
    this.u = uniforms(gl, this.prog, ['u_viewProj', 'u_eye', 'u_time', 'u_skyLight', 'u_direct', 'u_sunDir', 'u_fogColor', 'u_fog']);
    const mesh = gull();
    this.verts = mesh.length / 4;
    this.vao = gl.createVertexArray()!;
    gl.bindVertexArray(this.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()!);
    gl.bufferData(gl.ARRAY_BUFFER, mesh, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 16, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 1, gl.FLOAT, false, 16, 12);
    this.inst = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.inst);
    gl.bufferData(gl.ARRAY_BUFFER, this.buf.byteLength, gl.DYNAMIC_DRAW);
    gl.enableVertexAttribArray(2);
    gl.vertexAttribPointer(2, 4, gl.FLOAT, false, BIRD * 4, 0);
    gl.vertexAttribDivisor(2, 1);
    gl.bindVertexArray(null);
  }

  /** Takes flocks from `source`, packed `floats` each (`game.sea_bird_floats()`, which must match). */
  connect(source: () => Float32Array, floats: number): void {
    if (floats !== FLOCK) throw new Error(`sea bird flocks are ${floats} floats, the pass reads ${FLOCK}`);
    this.source = source;
    this.frame = 0;
  }

  /** Reads the flocks every few frames and spreads each into its birds. */
  poll(): void {
    if (!this.source || this.frame++ % POLL_FRAMES !== 0) return;
    const raw = this.source();
    let n = 0;
    for (let f = 0; f + FLOCK <= raw.length; f += FLOCK) {
      for (let i = 0; i < raw[f + 3] && n < MAX_BIRDS; i++, n++) {
        this.buf.set([raw[f], raw[f + 1], raw[f + 2], (raw[f + 4] % 9973) + i * 13.37], n * BIRD);
      }
    }
    this.count = n;
    if (n === 0) return;
    this.gl.bindBuffer(this.gl.ARRAY_BUFFER, this.inst);
    this.gl.bufferSubData(this.gl.ARRAY_BUFFER, 0, this.buf.subarray(0, n * BIRD));
  }

  /** Draws every bird in one call; returns [drawCalls, triangles]. */
  draw(
    viewProj: Float32Array, eye: [number, number, number], sky: Sky,
    fog: { color: [number, number, number]; range: [number, number] }, nowMs: number,
  ): [number, number] {
    if (this.count === 0) return [0, 0];
    const gl = this.gl, u = this.u;
    gl.disable(gl.CULL_FACE);
    gl.enable(gl.DEPTH_TEST);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    gl.useProgram(this.prog);
    gl.uniformMatrix4fv(u.u_viewProj, false, viewProj);
    gl.uniform3f(u.u_eye, eye[0], eye[1], eye[2]);
    gl.uniform1f(u.u_time, nowMs * 0.001);
    gl.uniform3f(u.u_skyLight, ...sky.light);
    gl.uniform3f(u.u_direct, ...sky.direct);
    gl.uniform3f(u.u_sunDir, ...sky.lightDir);
    gl.uniform3f(u.u_fogColor, ...fog.color);
    gl.uniform2f(u.u_fog, ...fog.range);
    gl.bindVertexArray(this.vao);
    gl.drawArraysInstanced(gl.TRIANGLES, 0, this.verts, this.count);
    gl.bindVertexArray(null);
    gl.enable(gl.CULL_FACE);
    return [1, (this.verts / 3) * this.count];
  }
}
