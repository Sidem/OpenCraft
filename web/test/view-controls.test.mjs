// Input events can land between two engine frames. No real pointer lock or WASM needed.
import assert from 'node:assert/strict';
import test from 'node:test';
import { Input } from '../src/input.ts';
import { ViewControls } from '../src/controls/view.ts';

function play(t) {
  const canvas = new EventTarget();
  const hud = { classList: { toggle: (_, value) => { hud.hidden = value; } } };
  globalThis.window = new EventTarget();
  globalThis.document = Object.assign(new EventTarget(), { getElementById: () => hud, pointerLockElement: canvas });
  t.after(() => { delete globalThis.window; delete globalThis.document; });
  const input = new Input(canvas);
  document.dispatchEvent(new Event('pointerlockchange'));
  const calls = [];
  let showing = false;
  const game = {
    set_view_mode() {}, set_move() {}, cancel_line() {}, close_scope() {},
    set_mining(v) { assert.equal(v, false); },
    set_using(v) { assert.equal(v, false); },
    set_left_using(v) { assert.equal(v, false); },
    inspect_player(on, x, y, z) { showing = on; calls.push([on, x, y, z]); },
    showing_player() { return showing; },
    look() { assert.fail('orbit leaked into aim'); },
    scroll_slot() { assert.fail('zoom changed the hotbar'); },
  };
  const views = new ViewControls(game, input, {}, { subscribe() {} });
  const frame = () => {
    views.advance(0.5);
    for (const action of input.takeActions()) assert.ok(views.action(action));
    views.frame();
  };
  const key = type => window.dispatchEvent(Object.assign(new Event(type), { code: 'F2' }));
  const gesture = () => {
    document.dispatchEvent(Object.assign(new Event('mousemove'), { movementX: 8, movementY: -2 }));
    window.dispatchEvent(Object.assign(new Event('wheel'), { deltaY: 100, deltaMode: 0 }));
    canvas.dispatchEvent(Object.assign(new Event('mousedown'), { button: 0 }));
  };
  return { calls, frame, key, gesture, hud };
}

test('F2 orbits and zooms without mining or leaking the last gesture on release', t => {
  const { calls, frame, key, gesture, hud } = play(t);
  key('keydown');
  gesture();
  frame();
  assert.equal(hud.hidden, true);
  assert.deepEqual(calls, [[true, 4, -1, 0], [true, 0, 0, 1]]);
  gesture();
  key('keyup');
  frame();
  assert.deepEqual(calls.at(-1), [false, 0, 0, 0]);
  assert.equal(hud.hidden, false);
});

test('blur and pointer unlock restore the HUD even without a keyup', t => {
  const { calls, frame, key, gesture, hud } = play(t);
  for (const loseFocus of [
    () => window.dispatchEvent(new Event('blur')),
    () => { document.pointerLockElement = null; document.dispatchEvent(new Event('pointerlockchange')); },
  ]) {
    key('keydown');
    frame();
    gesture();
    loseFocus();
    frame();
    assert.equal(hud.hidden, false);
    assert.deepEqual(calls.at(-1), [false, 0, 0, 0]);
  }
});
