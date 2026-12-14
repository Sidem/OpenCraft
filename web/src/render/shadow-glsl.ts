// Sun shadows as every lit pass reads them: the GLSL (`SHADOW_GLSL`, spliced into the fragment shaders), the depth-only
// fragment shader the cascades are drawn with (`SHADOW_DEPTH_FRAG`), and this frame's shared uniforms (`setSunLight`, then
// `uploadSunLight` in each pass, as held-light.ts does for torches). shadows.ts draws the cascades and fills the state.
// `u_lightMix` is (ambient share, direct share, 1 when shadow maps decide where the sun reaches); shaders.ts `LIGHT` reads
// it, and every program that includes `LIGHT` or `HELD_LIGHT` must upload it. To add a receiver: `SHADOW_GLSL` in its
// fragment shader, `sunShadow(rel)` on its direct light, and `uploadSunLight` with `SUN_UNIFORMS` among its uniforms.

/** The texture unit of the cascades' depth array (0 atlas, 1 rain or Milky Way, 2 clouds, 3 grass or smoke, 4 glow). */
export const SHADOW_UNIT = 5;
export const CASCADES = 3;

/** Uniform names a receiving program looks up. */
export const SUN_UNIFORMS = ['u_lightMix', 'u_shadowMap', 'u_shadowMat', 'u_shadow', 'u_shadowTexel'] as const;

/** Light shares without shadows (the look before GFX-SHADOW) and with them: a weaker sky, a stronger sun. */
export const PLAIN_LIGHT = [0.8, 0.34, 0] as const;
export const SHADOWED_LIGHT = [0.6, 0.62, 1] as const;
/** Re-tuned ambient and direct shares for linear-light shading (GFX-LINEAR). */
export const PLAIN_LIGHT_LIN = [0.68, 0.44, 0] as const;
export const SHADOWED_LIGHT_LIN = [0.44, 1.06, 1] as const;

export const SHADOW_GLSL = /* glsl */ `
uniform highp sampler2DArrayShadow u_shadowMap;
uniform mat4 u_shadowMat[${CASCADES}]; // camera-relative position to the cascade's uv and depth (shadows.ts)
uniform vec4 u_shadow; // 1 when on, one texel in uv
uniform vec3 u_shadowTexel; // one texel of each cascade in blocks
// How much of the direct light reaches this fragment (1 when shadows are off or it lies past the last cascade). A
// cascade serves the square of its reach round the camera (half its width: texels × size / 2). The sample point moves
// off the surface along its own (camera-facing) normal by a texel and a half of its cascade, so flat ground doesn't
// shadow itself.
float sunShadowN(vec3 rel, vec3 n) {
  if (u_shadow.x < 0.5) return 1.0;
  vec3 s = vec3(0.5, 0.5, 2.0);
  float layer = -1.0, dist = max(abs(rel.x), abs(rel.z));
  for (int i = 0; i < ${CASCADES}; i++) {
    vec3 c = (u_shadowMat[i] * vec4(rel + n * u_shadowTexel[i] * 1.5, 1.0)).xyz;
    bool inside = dist < u_shadowTexel[i] * 0.5 / u_shadow.y && all(greaterThan(c, vec3(0.01, 0.01, 0.0)))
      && all(lessThan(c, vec3(0.99, 0.99, 1.0)));
    if (layer < 0.0 && inside) {
      s = c;
      layer = float(i);
    }
  }
  // Four taps half a texel apart, each a hardware 2x2 comparison: a soft edge about two texels wide.
  float d = u_shadow.y * 0.5, z = s.z;
  float k = texture(u_shadowMap, vec4(s.xy + vec2(-d, -d), max(layer, 0.0), z))
          + texture(u_shadowMap, vec4(s.xy + vec2(d, -d), max(layer, 0.0), z))
          + texture(u_shadowMap, vec4(s.xy + vec2(-d, d), max(layer, 0.0), z))
          + texture(u_shadowMap, vec4(s.xy + vec2(d, d), max(layer, 0.0), z));
  // Past the last cascade the light is unshadowed; near its edge the shadow fades out instead of ending in a line.
  vec2 e = abs(s.xy - 0.5) * 2.0;
  float fade = layer > ${CASCADES - 1.5} ? smoothstep(0.8, 0.97, max(e.x, e.y)) : 0.0;
  return layer < 0.0 ? 1.0 : mix(k * 0.25, 1.0, fade);
}
float sunShadow(vec3 rel) {
  if (u_shadow.x < 0.5) return 1.0;
  vec3 cr = cross(dFdx(rel), dFdy(rel));
  float c2 = dot(cr, cr);
  vec3 n = c2 > 1e-12 ? cr * inversesqrt(c2) : vec3(0.0, 1.0, 0.0);
  if (dot(n, rel) > 0.0) n = -n;
  return sunShadowN(rel, n);
}
`;

/** Depth only: alpha-tested parts (leaves, cutout blocks, box textures) let light through where they are clear. */
export const SHADOW_DEPTH_FRAG = /* glsl */ `#version 300 es
precision highp float;
precision highp sampler2DArray;
uniform sampler2DArray u_tex;
#ifdef CUTOUT
in vec3 v_uvl;
#endif
#if defined(SHAPED) && defined(CUTOUT)
in vec2 v_card;
in float v_bud;
#endif
#ifdef BOXES
in float v_haze; // 0 for a beacon: light, not a thing, so it casts no shadow
#endif
void main() {
#ifdef BOXES
  if (v_haze < 0.5) discard;
#endif
#ifdef CUTOUT
  float a = texture(u_tex, v_uvl).a;
#ifdef SHAPED
  if (v_card.x >= 0.0) {
    vec2 d = (v_card * 2.0 - 1.0) / max(v_bud, 0.35);
    a *= 1.0 - smoothstep(0.8, 1.0, dot(d, d));
  }
#endif
  if (a < 0.5) discard;
#endif
}
`;

/** This frame's sun light, shared by every receiving pass. */
const state = {
  mix: new Float32Array(PLAIN_LIGHT),
  mats: new Float32Array(16 * CASCADES),
  shadow: new Float32Array(4),
  texels: new Float32Array(CASCADES),
};

/** Called by shadows.ts once a frame. `on`: the setting (the light shares follow it, so dusk never jumps); `cast`: the
 *  cascades are read this frame (not while the light is at the horizon); then their matrices (depth bias included) and
 *  texel sizes in blocks. */
export function setSunLight(on: boolean, cast: boolean, mats: Float32Array, uvTexel: number, texels: ArrayLike<number>, linear = false): void {
  const plain = linear ? PLAIN_LIGHT_LIN : PLAIN_LIGHT;
  const shadowed = linear ? SHADOWED_LIGHT_LIN : SHADOWED_LIGHT;
  state.mix.set(on ? shadowed : plain);
  state.mats.set(mats);
  state.shadow.set([on && cast ? 1 : 0, uvTexel, 0, 0]);
  state.texels.set(texels);
}

type SunLocations = Record<(typeof SUN_UNIFORMS)[number], WebGLUniformLocation | null>;

/** Uploads this frame's sun light to the program in use. */
export function uploadSunLight(gl: WebGL2RenderingContext, u: SunLocations): void {
  gl.uniform3fv(u.u_lightMix, state.mix);
  gl.uniform1i(u.u_shadowMap, SHADOW_UNIT);
  gl.uniformMatrix4fv(u.u_shadowMat, false, state.mats);
  gl.uniform4fv(u.u_shadow, state.shadow);
  gl.uniform3fv(u.u_shadowTexel, state.texels);
}
