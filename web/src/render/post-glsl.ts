// The post passes' GLSL (post.ts draws them): a full-screen triangle, the bloom's down and up passes, and the composite
// that adds the bloom, grades, rolls highlights off and writes the canvas. Light stays in display space (the art pack
// was graded there), so the tone curve is the identity below its knee. To change the look: `KNEE` in the down pass,
// and the grade's two tints and the shoulder in `COMPOSITE_FRAG`.

export const FULL_VERT = /* glsl */ `#version 300 es
out vec2 v_uv;
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  v_uv = p;
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
`;

const HEAD = /* glsl */ `#version 300 es
precision highp float;
uniform sampler2D u_src;
uniform vec2 u_texel; // one texel of the source
in vec2 v_uv;
out vec4 o_color;
vec3 tap(vec2 o) { return texture(u_src, v_uv + o * u_texel).rgb; }
`;

/** Halves the picture with 13 bilinear taps; the first pass keeps only light above `u_threshold`, with a soft knee. */
export const DOWN_FRAG = /* glsl */ `${HEAD}
uniform float u_threshold; // 0: keep everything (every pass after the first)
const float KNEE = 0.3;
void main() {
  vec3 c = tap(vec2(0.0)) * 0.125
    + (tap(vec2(-1.0, -1.0)) + tap(vec2(1.0, -1.0)) + tap(vec2(-1.0, 1.0)) + tap(vec2(1.0, 1.0))) * 0.125
    + (tap(vec2(-2.0, 0.0)) + tap(vec2(2.0, 0.0)) + tap(vec2(0.0, -2.0)) + tap(vec2(0.0, 2.0))) * 0.0625
    + (tap(vec2(-2.0, -2.0)) + tap(vec2(2.0, -2.0)) + tap(vec2(-2.0, 2.0)) + tap(vec2(2.0, 2.0))) * 0.03125;
  if (u_threshold > 0.0) {
    float m = max(c.r, max(c.g, c.b));
    float soft = clamp(m - u_threshold + KNEE, 0.0, 2.0 * KNEE);
    c *= max(soft * soft / (4.0 * KNEE), m - u_threshold) / max(m, 1e-4);
    c = min(c, vec3(6.0)); // one sun glint on a wave can't flash the whole screen
  }
  o_color = vec4(c, 1.0);
}
`;

/** Doubles the picture with a 3×3 tent, added (blend ONE, ONE) onto the next larger level. */
export const UP_FRAG = /* glsl */ `${HEAD}
void main() {
  vec3 c = tap(vec2(0.0)) * 0.25
    + (tap(vec2(-1.0, 0.0)) + tap(vec2(1.0, 0.0)) + tap(vec2(0.0, -1.0)) + tap(vec2(0.0, 1.0))) * 0.125
    + (tap(vec2(-1.0, -1.0)) + tap(vec2(1.0, -1.0)) + tap(vec2(-1.0, 1.0)) + tap(vec2(1.0, 1.0))) * 0.0625;
  o_color = vec4(c, 1.0);
}
`;

/** Scene plus bloom, a grade (cool shade, warm light), a shoulder that rolls highlights off above the knee, and a
 *  dither so the sky's gradients don't band in 8 bits. */
export const COMPOSITE_FRAG = /* glsl */ `#version 300 es
precision highp float;
uniform sampler2D u_scene;
uniform sampler2D u_bloom;
uniform vec4 u_post; // bloom strength, the shoulder's knee (1: none), the grade's strength, 1 to dither
in vec2 v_uv;
out vec4 o_color;
void main() {
  vec3 c = texture(u_scene, v_uv).rgb + texture(u_bloom, v_uv).rgb * u_post.x;
  float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
  c *= mix(vec3(1.0), mix(vec3(0.95, 0.985, 1.06), vec3(1.035, 1.0, 0.95), smoothstep(0.06, 0.7, l)), u_post.z);
  c = max(c, 0.0);
  float m = max(c.r, max(c.g, c.b)), k = u_post.y;
  if (m > k && k < 1.0) c *= (k + (1.0 - k) * (1.0 - exp(-(m - k) / (1.0 - k)))) / m;
  float n = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5;
  o_color = vec4(min(c, 1.0) + n * u_post.w / 255.0, 1.0);
}
`;
