// Save-free character inspection using real engine input, articulation and the production renderer.
// A quiet presentation stage replaces terrain here; the game link opens the ordinary playable world.
import init, { Game } from '../src/wasm/engine.js';
import { Renderer } from '../src/render/renderer.ts';
import { boxViews, waterConstants } from '../src/render/frame.ts';

import { CLEAR } from '../src/render/sky/weather.ts';

const status = document.querySelector('#status');
try {
  const wasm = await init();
  const game = new Game(2024, 2);
  const stride = game.instance_floats();
  // Static stage boxes use the same eight-word layout as the renderer (box_pack).
  const half = new DataView(new ArrayBuffer(4));
  const packSize = (x, y) => {
    half.setFloat16(0, x, true);
    half.setFloat16(2, y, true);
    return half.getUint32(0, true);
  };
  const renderer = new Renderer(document.querySelector('#scene'), 2, stride);
  renderer.setTextures(new Uint8Array(wasm.memory.buffer, game.texture_ptr(), game.texture_byte_len()),
    game.texture_size(), game.texture_layers());
  renderer.setTurns(new Uint32Array(game.texture_turns()), new Uint16Array(game.texture_looks()));
  renderer.fovY = 48 * Math.PI / 180;
  game.set_third_person(4);
  game.set_view_cone(0, 1);
  renderer.setWater(waterConstants(game));
  const pick = game.find_item('Iron Pickaxe')[0];
  const stone = game.find_item('Stone')[0];
  game.give(pick, 1);
  game.give(stone, 64);
  const seasonFoliage = game.season_foliage(), seasonGround = game.season_ground();
  const empty = new Float32Array(0);
  for (let i = 0; i < 3; i++) {
    game.update(1 / 60);
    game.begin_work();
    while (game.work_step());
  }
  // Find a clear, level patch; the spawn's nearby trees can pull the real camera into the head.
  const columns = new Map();
  const top = (x, z) => {
    const key = `${x},${z}`;
    if (!columns.has(key)) {
      let y = 120;
      while (y > 0 && game.block_at(x, y, z) === 0) y--;
      columns.set(key, { y, block: game.block_at(x, y, z) });
    }
    return columns.get(key);
  };
  let patch = null, score = Infinity;
  for (let x = -28; x <= 28; x += 4) for (let z = -20; z <= 28; z += 4) {
    const ground = top(x, z);
    if (!['Grass', 'Sand', 'Stone'].includes(game.block_name(ground.block))) continue;
    let variation = 0;
    for (let dx = -3; dx <= 3; dx++) for (let dz = -8; dz <= 4; dz++) {
      const height = top(x + dx, z + dz).y;
      if (Math.abs(dx) <= 2 && dz >= -3 && height > ground.y) variation = Infinity;
      variation += Math.abs(height - ground.y);
    }
    if (variation < score) { patch = [x + 0.5, ground.y + 1, z + 0.5]; score = variation; }
  }
  if (!patch) {
    let highest = 0;
    for (let x = -12; x <= 12; x++) for (let z = -12; z <= 12; z++) {
      if (top(x, z).y > highest) { highest = top(x, z).y; patch = [x + 0.5, highest + 1, z + 0.5]; }
    }
  }
  if (patch) game.teleport(...patch);
  for (let i = 0; i < 60; i++) game.update(1 / 60);
  let pose = 'idle', view = 'front', clock = 0, last = performance.now();
  document.querySelector('#aim').addEventListener('change', (event) => game.set_look(0, Number(event.target.value)));
  const start = [game.player_x(), game.player_y(), game.player_z()];
  document.querySelectorAll('[data-pose]').forEach((button) => button.addEventListener('click', () => {
    pose = button.dataset.pose;
    clock = 0;
    game.teleport(...start);
    const item = pose === 'place' ? stone : pose === 'mine' ? pick : 0;
    for (let i = 0; i < game.hotbar_size(); i++) {
      if (game.slot_item(i) === item) { game.select_slot(i); break; }
    }
    document.querySelectorAll('[data-pose]').forEach((b) => b.setAttribute('aria-pressed', String(b === button)));
  }));
  document.querySelectorAll('[data-view]').forEach((button) => button.addEventListener('click', () => {
    view = button.dataset.view;
    renderer.fovY = (view === 'shoulder' ? 72 : 48) * Math.PI / 180;
    document.querySelector('#crosshair').style.display = view === 'shoulder' ? 'block' : 'none';
    document.querySelectorAll('[data-view]').forEach((b) => b.setAttribute('aria-pressed', String(b === button)));
  }));

  function frame(now) {
    const dt = Math.min((now - last) / 1000, 0.05);
    last = now;
    clock += dt;
    const moving = ['walk', 'sprint', 'sneak'].includes(pose);
    // Walk short lengths on the real spawn ground; return to the start between demonstrations.
    if (clock > 1.6 && moving) { game.teleport(...start); clock = 0; }
    game.set_move(moving ? 1 : 0, 0, pose === 'jump' && clock % 1.4 < 0.12,
      pose === 'sprint', pose === 'crouch' || pose === 'sneak');
    game.set_mining(pose === 'mine');
    game.set_using(pose === 'place');
    game.update(dt);
    game.begin_work();
    for (let i = 0; i < 8 && game.work_step(); i++);
    const source = [game.eye_x(), game.eye_y(), game.eye_z()];
    const feet = [game.player_x(), game.player_y(), game.player_z()];
    const yaw = view === 'back' ? -0.35 : view === 'shoulder' ? game.camera_yaw() : Math.PI + 0.35;
    const pitch = view === 'shoulder' ? game.camera_pitch() : -0.08;
    const distance = view === 'portrait' ? .85 : 3.18;
    const eye = view === 'shoulder' ? source : [feet[0] - Math.sin(yaw) * distance,
      feet[1] + (view === 'portrait' ? 1.54 : .795) - Math.sin(pitch) * distance, feet[2] + Math.cos(yaw) * distance];
    const views = boxViews(game, wasm.memory, stride);
    const count = views.boxCount;
    const boxes = new Float32Array((count + 2) * stride);
    boxes.set(views.boxes);
    // The engine emits camera-relative instance positions and 3x4 bone matrices.
    // Copy before changing translation so the preview never modifies WASM storage.
    const round = views.round.slice(), avatars = views.avatars.slice();
    for (const data of [boxes, round]) {
      for (let i = 0; i < data.length; i += stride) {
        for (let a = 0; a < 3; a++) data[i + a] += source[a] - eye[a];
      }
    }
    const size = game.avatar_floats();
    for (let i = 0; i < avatars.length; i += size) {
      for (let b = 0; b < size - 8; b += 12) {
        for (let a = 0; a < 3; a++) avatars[i + b + a * 4 + 3] += source[a] - eye[a];
      }
    }
    const words = new Uint32Array(boxes.buffer);
    const platform = (i, offset, width, height, depth, layer) => {
      boxes.set([feet[0] - eye[0], start[1] - offset - eye[1], feet[2] - eye[2]], i * stride);
      words.set([packSize(width, height), packSize(depth, 0), 0, layer | layer << 10 | layer << 20,
        15 | 2048 << 12], i * stride + 3);
    };
    platform(count, .08, 7, .12, 7, 164);
    platform(count + 1, .013, .72, .007, .55, 162);
    renderer.render({ ...views, eye, yaw, pitch, time: 0.39, days: 1.39, boxes, boxCount: count + 2, round, avatars,
      weather: CLEAR, wind: [1, 0, 0], seasonFoliage, seasonGround, satellites: game.sky_satellites(), renderTime: game.render_time(),
      target: null, targetFit: [], targetCorners: [], selectedItem: [], chopMark: new Int32Array(),
      held: empty, halos: empty, haloCount: 0, haloFloats: game.halo_floats(),
      fire: empty, fireCount: 0, fireFloats: game.fire_floats(),
      smoke: new Uint32Array(), smokeCount: 0, smokeFloats: game.smoke_floats(), smokePhase: 0,
      mineProgress: 0, lineCells: new Int32Array(), quarryBoxes: new Int32Array(), cracks: new Int32Array(), underwater: false });
    status.textContent = `${document.querySelector('[data-pose][aria-pressed="true"]').textContent} · Live character animation · Your worlds are untouched`;
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
} catch (error) {
  status.textContent = String(error);
  console.error(error);
}
