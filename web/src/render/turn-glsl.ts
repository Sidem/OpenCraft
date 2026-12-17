// Turning tiles and the six looks on chunk faces (engine `block/turn.rs`, `block/looks.rs`): `TURN_GLSL` is spliced into
// litFrag for the cube passes (`TERRAIN` without `SHAPED`). Every block face is one cell of its quad's tile grid; a hash of
// that cell and the face's plane and side picks one of the layer's six looks (`u_looks`: per layer its five other looks,
// 0 where it has one) and turns it as the layer allows (`v_turn.w`). Nothing reaches the mesher, so greedy quads stay
// merged, and a large floor, wall or hillside of one block never shows one tile repeating. Setup uploads both
// tables once (`uploadTurns`). Which layers turn or have looks is engine data; how a face picks is `turnUv`.
import type { TerrainProgram } from './terrain';

/** The texture unit of the looks table; 0-12 belong to the other passes (renderer.ts). `bindTerrain` points `u_looks` here
 *  every pass; a page that never uploads the table reads 0 there: no looks. */
export const LOOKS_UNIT = 13;

export const TURN_GLSL = /* glsl */ `
flat in vec4 v_turn;
uniform highp usampler2D u_looks;
uint turnHash(ivec3 c) {
  uvec3 u = uvec3(c + 4096);
  uint h = (u.x * 0x8da6b343u) ^ (u.y * 0xd8163841u) ^ (u.z * 0xcb1ab31fu);
  h ^= h >> 16u;
  h *= 0x7feb352du;
  h ^= h >> 15u;
  h *= 0x846ca68bu;
  return h ^ (h >> 16u);
}
// A turning block face's tile: one of its layer's looks (z), in one of its orientations (xy), picked by the face's cell;
// the gradients turn with it so the mip level stays the same across block edges. Also returns the tile's 2×2
// orientation matrix for normal mapping. Looks only exist for layers that turn (engine looks/tests.rs).
vec3 turnUv(vec3 uvl, inout vec2 dx, inout vec2 dy, out mat2 turnM) {
  if (v_turn.w == 0.0) { turnM = mat2(1.0); return uvl; }
  vec2 cell = floor(uvl.xy);
  uint h = turnHash(ivec3(cell + v_turn.xy, v_turn.z));
  uint look = (h >> 8u) % 6u; // bits the orientation below leaves alone
  if (look > 0u) {
    uint other = texelFetch(u_looks, ivec2(int(look) - 1, int(uvl.z + 0.5)), 0).r;
    if (other != 0u) uvl.z = float(other);
  }
  mat2 m = mat2((h & 1u) == 1u ? -1.0 : 1.0, 0.0, 0.0, 1.0);
  if (v_turn.w > 2.5) {
    uint r = (h >> 1u) & 3u;
    vec2 cs = r == 0u ? vec2(1, 0) : (r == 1u ? vec2(0, 1) : (r == 2u ? vec2(-1, 0) : vec2(0, -1)));
    m = mat2(cs.x, cs.y, -cs.y, cs.x) * m;
  } else if (v_turn.w > 1.5 && (h & 2u) == 2u) {
    m[1][1] = -1.0;
  }
  dx = m * dx;
  dy = m * dy;
  turnM = m;
  return vec3(cell + 0.5 + m * (uvl.xy - cell - 0.5), uvl.z);
}
`;

/**
 * Gives the cube passes how each layer turns (`game.texture_turns()`: two bits a layer, 32 uvec4s; zeros turn none) and
 * each layer's five other looks (`game.texture_looks()`: five layer ids a layer, kept as an R16UI texture on `LOOKS_UNIT`).
 */
export function uploadTurns(gl: WebGL2RenderingContext, passes: TerrainProgram[], mask: Uint32Array, looks: Uint16Array): void {
  const texture = gl.createTexture();
  gl.activeTexture(gl.TEXTURE0 + LOOKS_UNIT);
  gl.bindTexture(gl.TEXTURE_2D, texture);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 2);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.R16UI, 5, looks.length / 5, 0, gl.RED_INTEGER, gl.UNSIGNED_SHORT, looks);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
  gl.activeTexture(gl.TEXTURE0);
  for (const p of passes) {
    gl.useProgram(p.prog);
    gl.uniform4uiv(p.u.u_turns, mask);
  }
}
