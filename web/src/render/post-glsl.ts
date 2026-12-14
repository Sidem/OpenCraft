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

const CLEAN_RGB = /* glsl */ `
vec3 cleanRgb(vec3 c) {
  vec3 z = vec3(0.0);
  c = mix(c, z, isnan(c));
  c = mix(c, z, isinf(c));
  return max(c, z);
}
`;

const HEAD = /* glsl */ `#version 300 es
precision highp float;
uniform sampler2D u_src;
uniform vec2 u_texel; // one texel of the source
in vec2 v_uv;
out vec4 o_color;
${CLEAN_RGB}
vec3 tap(vec2 o) { return cleanRgb(texture(u_src, v_uv + o * u_texel).rgb); }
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

/** Scene plus bloom, a grade (cool shade, warm light), a shoulder (or Khronos PBR Neutral filmic curve + sRGB encode
 *  when `u_post.w > 1.5`, GFX-LINEAR), and a 1/255 dither so sky gradients never band in 8 bits. */
export const COMPOSITE_FRAG = /* glsl */ `#version 300 es
precision highp float;
uniform sampler2D u_scene;
uniform sampler2D u_bloom;
uniform vec4 u_post; // bloom strength, shoulder knee (1: none), grade strength, 1 display dither / 2 linear filmic+sRGB
uniform float u_sharpen; // 0: off; else 0..1, how hard
in vec2 v_uv;
out vec4 o_color;

vec3 pbrNeutral(vec3 color) {
  const float startCompression = 0.76;
  const float desaturation = 0.15;
  float x = min(color.r, min(color.g, color.b));
  float offset = x < 0.08 ? x - 6.25 * x * x : 0.04;
  color -= offset;
  float peak = max(color.r, max(color.g, color.b));
  if (peak < startCompression) return color;
  const float d = 1.0 - startCompression;
  float newPeak = 1.0 - d * d / (peak + d - startCompression);
  color *= newPeak / peak;
  float g = 1.0 - 1.0 / (desaturation * (peak - newPeak) + 1.0);
  return mix(color, vec3(newPeak), g);
}

vec3 linToSrgb(vec3 c) {
  vec3 lo = c * 12.92;
  vec3 hi = 1.055 * pow(max(c, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055;
  return mix(lo, hi, step(vec3(0.0031308), c));
}

${CLEAN_RGB}

void main() {
  vec3 c = cleanRgb(texture(u_scene, v_uv).rgb);
  if (u_sharpen > 0.0) {
    // Contrast-adaptive sharpening (after AMD FidelityFX CAS): per-channel contrast on tone-compressed RGB, using the
    // gentlest channel weight across RGB and clamping to the cross's per-channel [min, max] so bright green grass
    // edges can never overshoot complementary channels into purple/magenta or amplify single-pixel sparkles.
    ivec2 p = ivec2(gl_FragCoord.xy);
    ivec2 sz = textureSize(u_scene, 0) - ivec2(1);
    vec3 c0 = cleanRgb(texelFetch(u_scene, clamp(p, ivec2(0), sz), 0).rgb);
    vec3 n = cleanRgb(texelFetch(u_scene, clamp(p + ivec2(0, 1), ivec2(0), sz), 0).rgb);
    vec3 s = cleanRgb(texelFetch(u_scene, clamp(p - ivec2(0, 1), ivec2(0), sz), 0).rgb);
    vec3 e = cleanRgb(texelFetch(u_scene, clamp(p + ivec2(1, 0), ivec2(0), sz), 0).rgb);
    vec3 w = cleanRgb(texelFetch(u_scene, clamp(p - ivec2(1, 0), ivec2(0), sz), 0).rgb);
    vec3 mn = min(c0, min(min(n, s), min(e, w)));
    vec3 mx = max(c0, max(max(n, s), max(e, w)));
    vec3 mnT = mn / (1.0 + mn), mxT = mx / (1.0 + mx);
    vec3 amp = sqrt(clamp(min(mnT, 1.0 - mxT) / max(mxT, vec3(1e-4)), 0.0, 1.0));
    vec3 k = -amp / mix(8.0, 5.0, u_sharpen);
    float kw = max(k.r, max(k.g, k.b));
    c = clamp((c0 + (n + s + e + w) * kw) / (1.0 + 4.0 * kw), mn, mx);
  }
  c += cleanRgb(texture(u_bloom, v_uv).rgb) * u_post.x;
  c = max(c, 0.0);
  if (u_post.w > 1.5) {
    // Linear light (GFX-LINEAR): subtle cool-shadow/warm-light grade, Khronos PBR Neutral filmic curve, then sRGB encode.
    float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
    c *= mix(vec3(1.0), mix(vec3(0.92, 0.97, 1.08), vec3(1.05, 1.0, 0.93), smoothstep(0.04, 0.65, l)), u_post.z);
    c = linToSrgb(clamp(pbrNeutral(c), 0.0, 1.0));
  } else {
    float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
    c *= mix(vec3(1.0), mix(vec3(0.95, 0.985, 1.06), vec3(1.035, 1.0, 0.95), smoothstep(0.06, 0.7, l)), u_post.z);
    float m = max(c.r, max(c.g, c.b)), k = u_post.y;
    if (m > k && k < 1.0) c *= (k + (1.0 - k) * (1.0 - exp(-(m - k) / (1.0 - k)))) / m;
    c = min(c, 1.0);
  }
  float n = fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5;
  o_color = vec4(c + n * step(0.5, u_post.w) / 255.0, 1.0);
}
`;
