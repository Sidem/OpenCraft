// The `WATER` variant's GLSL, spliced into shaders.ts's chunk shaders (render/water.ts draws it). A liquid vertex carries
// its surface drop, the kind of water and its flow direction instead of AO and a texture layer (engine
// `mesher/water.rs` says how they are packed). GFX-WATER2 adds shadow-masked sun glint, depth-aware soft shorelines,
// Beer-Lambert depth absorption, screen-space refraction and 16-step SSR on water pixels only (gated by `u_waterFx.x`).

/** Vertex declarations (in place of the terrain's texture-layer outputs). */
export const WATER_VERT_DECL = /* glsl */ `
uniform float u_waterLayer; // the one tile every liquid vertex shares
flat out uvec3 v_water; // kind of water, flow direction (eighths of a turn from +X to +Z), face
out float v_depth; // the surface's height above the block's floor (0..1) on a top face
`;

/** Vertex main, after `p`, `face` and `ao` are read: the surface drop, kind and flow. */
export const WATER_VERT = /* glsl */ `
  float drop = float(ao | (((a_vert >> 28u) & 3u) << 2u)) / 16.0;
  p.y -= drop;
  uint info = (a_vert >> 23u) & 31u;
  v_water = uvec3(info & 3u, info >> 2u, face);
  v_depth = face == 2u ? 1.0 - drop : 1.0;
`;

/** Fragment declarations: the light, the water's own inputs, depth/scene samplers for GFX-WATER2 and noise. */
export const WATER_FRAG_DECL = /* glsl */ `
uniform float u_time; // seconds
uniform vec3 u_sunDir;
uniform vec3 u_direct;
uniform vec4 u_wind; // (dirX, dirZ, strength 0..1+, integrated phase)
uniform vec3 u_skyZenith; // the sky overhead and at the horizon (render/sky.ts), for the reflection
uniform vec3 u_skyHorizon;
uniform sampler2D u_sceneColor; // resolved opaque colour before water (unit 6, GFX-WATER2)
uniform sampler2D u_sceneDepth; // resolved opaque depth before water (unit 8, GFX-WATER2)
uniform vec4 u_waterFx; // (depthFxOn 0/1, 0, 1/width, 1/height)
uniform vec4 u_waterProj; // (1/proj[0], 1/proj[5], proj[10], proj[14])
uniform mat4 u_waterViewProj; // camera view-projection for SSR ray projection
flat in uvec3 v_water; // kind (0 still, 1 laminar, 2 turbulent, 3 falling), direction, face
in float v_depth;
in vec2 v_ground;
in vec2 v_open;
const vec2 FLOW_DIR[8] = vec2[8](vec2(1, 0), vec2(0.7071, 0.7071), vec2(0, 1), vec2(-0.7071, 0.7071), vec2(-1, 0),
                                 vec2(-0.7071, -0.7071), vec2(0, -1), vec2(0.7071, -0.7071));
#ifdef LINEAR
const vec3 FOAM = vec3(0.71, 0.93, 0.95);
#else
const vec3 FOAM = vec3(0.86, 0.97, 0.98);
#endif
float waterHash(vec2 p) {
  return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}
float waterNoise(vec2 p) {
  vec2 cell = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(waterHash(cell), waterHash(cell + vec2(1, 0)), f.x), mix(waterHash(cell + vec2(0, 1)), waterHash(cell + vec2(1, 1)), f.x), f.y);
}
float waterLinearZ(float d) {
  return u_waterProj.w / ((d * 2.0 - 1.0) + u_waterProj.z);
}
vec4 traceWaterSSR(vec3 startRel, vec3 reflDir) {
  float stepLen = 0.45;
  float jitter = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
  vec3 pos = startRel + reflDir * (0.25 + jitter * 0.25);
  for (int i = 0; i < 16; i++) {
    pos += reflDir * stepLen;
    stepLen *= 1.18;
    vec4 clip = u_waterViewProj * vec4(pos, 1.0);
    if (clip.w <= 0.05) break;
    vec3 ndc = clip.xyz / clip.w;
    vec2 uv = ndc.xy * 0.5 + 0.5;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) break;
    float dScene = texture(u_sceneDepth, uv).r;
    if (dScene >= 0.9999) continue;
    float zRay = waterLinearZ(ndc.z * 0.5 + 0.5);
    float zScene = waterLinearZ(dScene);
    float diff = zRay - zScene;
    if (diff > 0.04 && diff < max(1.2, stepLen * 1.4)) {
      vec2 edge = smoothstep(0.0, 0.08, uv) * smoothstep(1.0, 0.92, uv);
      float fade = edge.x * edge.y * (1.0 - float(i) / 17.0);
      return vec4(texture(u_sceneColor, uv).rgb, fade);
    }
  }
  return vec4(0.0);
}
`;

/** Fragment main, after `tint`: the water's look by kind; writes `o_color`. */
export const WATER_FRAG = /* glsl */ `
  float t = u_time;
  vec2 uv = v_uvl.xy;
  float layer = v_uvl.z;
  bool top = v_water.z == 2u;
  uint kind = v_water.x;
  if (!top && kind == 2u) kind = 3u; // the wall of a drop is a fall
  vec2 d = FLOW_DIR[v_water.y];
  vec2 across = vec2(-d.y, d.x);
  vec4 a, b;
  float foam = 0.0, ripple = 0.9, shine = 1.0;
  float wStr = u_wind.z * (top ? v_open.x : 0.0);
  vec2 wdir = u_wind.xy;
  vec2 wperp = vec2(-wdir.y, wdir.x);
  if (kind == 0u) {
    float drift = 0.05 + 0.14 * wStr;
    vec2 wuv = vec2(dot(uv, wperp), dot(uv, wdir));
    a = texture(u_tex, vec3(wuv + vec2(t * 0.03, -t * drift), layer));
    b = texture(u_tex, vec3(vec2(0.5 - wuv.x * 1.15 - t * 0.025, wuv.y * 1.15 + 0.37 - t * (drift * 1.35)), layer));
    ripple = 0.45 + 0.95 * wStr;
    shine = 1.4;
    if (wStr > 0.15) {
      float chop = waterNoise(vec2(wuv.x * 2.2, wuv.y * 4.4 - u_wind.w * 0.9));
      float chop2 = waterNoise(vec2(wuv.x * 4.8 + 1.7, wuv.y * 8.5 - u_wind.w * 1.45));
      float crest = chop * 0.65 + chop2 * 0.35;
      foam = smoothstep(0.86 - 0.16 * min(wStr, 1.4), 0.97, crest) * smoothstep(0.60, 1.25, wStr) * 0.65;
    }
  } else if (kind == 1u) {
    vec2 s = vec2(dot(uv, across), dot(uv, d) * 0.4);
    a = texture(u_tex, vec3(s + vec2(0.0, -t * 0.22), layer));
    b = texture(u_tex, vec3(vec2(0.31 - s.x * 1.3, s.y * 1.3 + 0.2 - t * 0.37), layer));
    ripple = 0.7;
    foam = smoothstep(0.78, 0.95, waterNoise(s * vec2(7.0, 3.0) - vec2(0.0, t * 0.9))) * 0.35;
  } else if (kind == 2u) {
    vec2 s = vec2(dot(uv, across), dot(uv, d) * 0.6);
    a = texture(u_tex, vec3(s * 1.2 + vec2(0.0, -t * 0.9), layer));
    b = texture(u_tex, vec3(vec2(0.37 - s.x * 1.7, s.y * 1.7 + 0.2 - t * 0.6), layer));
    ripple = 1.4;
    float churn = waterNoise(uv * 5.0 + d * t * 1.4) * 0.55 + (a.g + b.g) * 0.4;
    foam = smoothstep(0.62, 0.95, churn) * 0.9;
  } else {
    vec2 s = vec2(uv.x * 1.6 + uv.y * 0.08, uv.y * 0.35 - t * 1.5);
    a = texture(u_tex, vec3(s, layer));
    b = texture(u_tex, vec3(vec2(s.x * 1.9 + 0.3, s.y * 1.6 + 0.4 - t * 0.5), layer));
    ripple = 0.3;
    foam = smoothstep(0.35, 0.8, waterNoise(vec2(uv.x * 7.0, uv.y * 1.2 - t * 3.0)) * 0.7 + (a.g + b.g) * 0.3) * 0.8;
  }
  vec4 c = mix(a, b, 0.5);
  // The sun (the moon at night) glints on open water, masked by the shadow cascades (GFX-WATER2).
  vec3 n = normalize(vec3((a.r - b.r) * ripple, 1.0, (a.g - b.g) * ripple));
  vec3 view = normalize(v_rel);
  vec3 reflDir = reflect(view, n);
  float specPow = mix(160.0, 58.0, clamp(wStr * 0.75, 0.0, 1.0));
  float glint = pow(max(dot(reflDir, u_sunDir), 0.0), specPow)
              * step(0.95, v_light) * clamp(v_tint.g * 1.5 - 0.2, 0.0, 1.0) * (top && kind < 2u ? shine : 0.0)
              * sunShadow(v_rel);
  float fresnel = 0.02 + 0.98 * pow(1.0 - clamp(-dot(view, n), 0.0, 1.0), 5.0);
  vec3 reflCol = mix(u_skyHorizon, u_skyZenith, smoothstep(0.0, 0.6, reflDir.y));
  float mirror = fresnel * v_open.x * (top && view.y < 0.0 ? (kind < 2u ? 0.85 : 0.4) : 0.0);

  vec3 col;
  float alpha;
  if (u_waterFx.x > 0.5 && top && view.y < 0.0) {
    vec2 suv = gl_FragCoord.xy * u_waterFx.zw;
    float zW = waterLinearZ(gl_FragCoord.z);
    float zBg = waterLinearZ(texture(u_sceneDepth, suv).r);
    float thick = max(zBg - zW, 0.0);
    // Soft shoreline + subtle ripple foam right at the bank
    float shore = smoothstep(0.0, 0.38, thick);
    if (kind == 0u) foam = max(foam, (1.0 - smoothstep(0.04, 0.28, thick)) * (0.22 + 0.18 * sin(t * 2.2 + v_ground.x * 1.7 + v_ground.y * 1.3)));
    // Screen-space refraction (rejected if sample lands in front of water surface)
    vec2 refrOff = n.xz * (clamp(thick * 0.16, 0.0, 0.35) * 0.028);
    vec2 ruv = clamp(suv + refrOff, vec2(0.001), vec2(0.999));
    float zRefr = waterLinearZ(texture(u_sceneDepth, ruv).r);
    vec2 bedUv = zRefr > zW ? ruv : suv;
    float bedThick = zRefr > zW ? max(zRefr - zW, 0.0) : thick;
    vec3 bed = texture(u_sceneColor, bedUv).rgb;
    // Beer-Lambert depth absorption: shallow turquoise -> deep teal-blue
    vec3 absorb = exp(-bedThick * vec3(0.36, 0.14, 0.075));
#ifdef LINEAR
    vec3 deepTint = c.rgb * vec3(0.20, 0.50, 0.76) * v_light * tint;
#else
    vec3 deepTint = c.rgb * vec3(0.45, 0.72, 0.88) * v_light * tint;
#endif
    col = mix(deepTint, bed * mix(vec3(1.0), c.rgb * 1.35, 0.22), absorb);
    // Screen-space reflections on water pixels only (falls back smoothly to sky gradient)
    if (kind < 2u && mirror > 0.03) {
      vec4 ssr = traceWaterSSR(v_rel, reflDir);
      reflCol = mix(reflCol, ssr.rgb, ssr.a * 0.85);
    }
    col = mix(col, reflCol, mirror) + u_direct * glint * 1.6;
    col = mix(col, FOAM * (0.35 + 0.65 * v_light) * tint, foam);
    alpha = max(shore, max(foam * 0.9, min(glint, 1.0)));
  } else {
    col = c.rgb * v_light * tint + u_direct * glint * 1.6;
    col = mix(col, reflCol, mirror);
    col = mix(col, FOAM * (0.35 + 0.65 * v_light) * tint, foam);
    alpha = c.a * mix(0.45, 1.0, smoothstep(0.0, 0.5, v_depth));
    alpha = max(kind == 3u ? max(alpha, 0.7) : alpha, foam * 0.9);
    alpha = max(max(alpha, min(glint, 1.0)), mirror);
  }
  o_color = vec4(applyFog(col, v_rel), alpha);
`;
