// Every control the player can use, as data: the Controls page draws its keyboard and its list from this one table
// (ui/controls.ts), so they cannot disagree. A key is a `KeyboardEvent.code` (a place on the keyboard, as input.ts reads it:
// `KeyW` is where W sits on a US keyboard), and `{KeyW}` in a label or text is replaced by what is printed on that place for
// the player's layout (ui/keyboard-layout.ts). `web/test/controls.test.mjs` fails when this table and input.ts disagree.
// To add a control: a row below (and its key in input.ts); a new key place also needs a cap in keyboard-view.ts.

export type Category = 'move' | 'build' | 'screens' | 'plan' | 'other';

/** Category colours: started from the Okabe-Ito set and tuned until every pair stays apart for the common kinds of
 *  colour blindness; `web/test/controls.test.mjs` fails if an edit here loses that. */
export const CATEGORIES: readonly { id: Category; title: string; colour: string }[] = [
  { id: 'move', title: 'Getting around', colour: '#5dc3ff' },
  { id: 'build', title: 'Building', colour: '#e69f00' },
  { id: 'screens', title: 'Screens', colour: '#188e66' },
  { id: 'plan', title: 'Planning and helpers', colour: '#987099' },
  { id: 'other', title: 'Other', colour: '#e7fafe' },
];

export type MouseInput = 'move' | 'left' | 'middle' | 'right' | 'wheel';

export interface Binding {
  cat: Category;
  /** The key places this control uses (all of them light up, and hovering one lists this control). */
  keys: string[];
  /** The mouse inputs it uses. */
  mouse?: MouseInput[];
  /** What the player presses, in words; `{Code}` becomes that key's printed label. */
  label: string;
  /** What it does; `{Code}` works here too. */
  text: string;
}

const key = (cat: Category, keys: string[], label: string, text: string): Binding => ({ cat, keys, label, text });
const mouse = (cat: Category, inputs: MouseInput[], label: string, text: string, keys: string[] = []): Binding => ({ cat, keys, mouse: inputs, label, text });

const WASD = ['KeyW', 'KeyA', 'KeyS', 'KeyD'];
const ARROWS = ['ArrowUp', 'ArrowLeft', 'ArrowDown', 'ArrowRight'];
const SHIFTS = ['ShiftLeft', 'ShiftRight'];
const CTRLS = ['ControlLeft', 'ControlRight'];
const DIGITS = ['Digit1', 'Digit2', 'Digit3', 'Digit4', 'Digit5', 'Digit6', 'Digit7', 'Digit8', 'Digit9'];

/** In the order shown. A key takes the colour of the first row that uses it. */
export const BINDINGS: readonly Binding[] = [
  key('move', ['F2'], 'Hold {F2}', 'See yourself. Move the mouse to orbit and scroll to zoom. Release to return.'),
  mouse('move', ['move'], 'Mouse', 'Look around'),
  key('move', [...WASD, ...ARROWS], '{KeyW} {KeyA} {KeyS} {KeyD}', 'Walk (the arrow keys work too)'),
  key('move', ['Space'], '{Space}', 'Jump; in water, swim up'),
  key('move', SHIFTS, '{ShiftLeft}', 'Sprint'),
  key('move', ['KeyC', ...CTRLS], '{KeyC} / {ControlLeft}', "Crouch (you won't walk off edges)"),
  key('move', ['KeyF'], '{KeyF}', 'Fly on or off, in creative worlds ({Space} and {KeyC} rise and sink)'),

  mouse('build', ['left'], 'Hold left mouse', 'Mine the block you point at'),
  mouse('build', ['right'], 'Right mouse', 'Place the selected block (belts run the way you face; drag to lay a line)'),
  mouse('build', ['right'], 'Right mouse on a box or machine', 'Open it (hold {KeyC} to place against it instead)'),
  mouse('build', ['middle'], 'Middle mouse / {KeyV}', 'Pick the block, machine or ghost you point at into your hand, matching its direction and shape', ['KeyV']),
  key('build', ['KeyR'], '{KeyR}', 'Turn the belt, built building, stair, roof slope or vertical slab you point at (connect/sever wire with a pole, or eyedropper paint with a Paint Sprayer)'),
  key('build', [...SHIFTS, 'KeyR'], '{ShiftLeft} + {KeyR}', 'Bend the belt you point at (or next belt laid); with a building block or roof tile, cycle shape; with a Paint Sprayer, cycle pigment colour'),
  key('build', ['KeyI'], '{KeyI}', 'Pick up the item on a belt you point at (or the one you clicked to select)'),
  mouse('build', ['wheel'], '{Digit1}–{Digit9} / wheel', 'Pick a hotbar slot (press the active number again to hold nothing)', DIGITS),
  key('build', ['Digit0'], '{Digit0}', 'Empty hands (unselect the active hotbar slot)'),
  key('build', ['KeyJ'], '{KeyJ}', 'Swap the selected slot with your left hand (a torch there still lights the way)'),
  key('build', ['KeyG'], '{KeyG}', 'Use your left hand (or a scanner, drill, telescope or hook in your right): ping a scanner (it looks for the ore in your right hand), hold on the ground to core-drill, raise or lower a telescope'),
  key('build', ['KeyQ'], '{KeyQ}', 'Drop one item'),

  key('screens', ['KeyE'], '{KeyE}', 'Inventory and build menu'),
  key('screens', ['KeyT'], '{KeyT}', 'Research: choose what labs work on'),
  key('screens', [...SHIFTS, 'KeyT'], '{ShiftLeft} + {KeyT}', 'Codex: periodic table of elements and achievements'),
  key('screens', ['Enter'], '{Enter}', 'Chat with the players in your world; a line starting with / or ! is a command'),
  key('screens', ['Slash', 'Backquote'], '{Slash} or {Backquote}', 'Command line for testing: weather, time of day, teleport, items (type /help)'),
  key('screens', ['KeyM'], '{KeyM}', "Map: where you've been, your pins, where each ore lies"),
  key('screens', ['KeyN'], '{KeyN}', 'Minimap on or off'),
  key('screens', [...SHIFTS, 'KeyN'], '{ShiftLeft} + {KeyN}', 'Calendar: the seasons, daylight and growth through the year'),
  key('screens', ['KeyP'], '{KeyP}', 'Power and production graphs'),
  key('screens', ['KeyL'], '{KeyL}', 'Blueprints'),
  key('screens', ['Tab'], 'Hold {Tab}', 'Who is playing with you'),

  key('plan', ['KeyB'], '{KeyB}', 'Ghost mode (opens with Assembly): right-click plants a free ghost to build later'),
  key('plan', ['KeyZ', 'Enter'], '{KeyZ}', 'In ghost mode: mark one corner, then the other, to copy what stands between them ({Enter} copies a box the game offers)'),
  key('plan', ['KeyZ'], 'Hold {KeyZ}', 'In ghost mode, on a machine: copy it and what its belts and pipes lead to, further the longer you hold'),
  key('plan', ['KeyZ'], 'Hold {KeyZ} + wheel', 'In ghost mode, at the second corner: the box stays and the wheel grows or shrinks the side you look toward (also up into the air or down into the ground); let go to copy'),
  key('plan', [...CTRLS, 'KeyC'], '{ControlLeft} + {KeyC}', 'In ghost mode: copy the blueprint in hand as text, to paste into a chat or a file (in the library: the one under the mouse)'),
  key('plan', [...CTRLS, 'KeyV'], '{ControlLeft} + {KeyV}', 'Take a blueprint copied as text in hand'),
  key('plan', [...SHIFTS, 'KeyZ'], '{ShiftLeft} + {KeyZ}', 'In ghost mode: copy only the blocks between the two you aim at, also a floor'),
  key('plan', [...CTRLS, 'KeyZ'], '{ControlLeft} + {KeyZ}', 'In ghost mode: clear a marked corner, or take back the last blueprint you planned'),
  key('plan', ['KeyX'], '{KeyX}', 'Build the ghost you aim at, from anywhere in your pack. Hold it to build everything planned around you'),
  key('plan', ['KeyY'], '{KeyY}', 'Personal drone: fetch, put away, store, or fetch the parts and craft. In ghost mode: get the parts your plans take'),
  key('plan', [...SHIFTS, 'KeyY'], '{ShiftLeft} + {KeyY}', 'Your personal drone fetches a stack more of what you hold. In ghost mode: show the raw materials instead of parts'),
  key('plan', ['KeyU'], '{KeyU}', 'Point the scanner at the next deposit'),
  key('plan', [...SHIFTS, 'KeyF'], '{ShiftLeft} + {KeyF}', 'Raise a flare where you look: a column of light in your colour that every player sees for a minute'),
  key('plan', [...SHIFTS, 'KeyX'], '{ShiftLeft} + {KeyX}', 'X-ray goggles on or off (worn in the Head slot): your belts, pipes and machines show through the ground'),

  key('other', ['KeyH'], '{KeyH}', 'Skip the tip on screen'),
  key('screens', [...SHIFTS, 'KeyH'], '{ShiftLeft} + {KeyH}', 'Open the Early-Game Quests journal'),
  key('other', ['KeyK'], '{KeyK}', 'Mute or unmute all sound'),
  key('other', ['KeyO'], '{KeyO}', 'Sound designer'),
  key('other', ['F3'], '{F3}', 'Debug stats'),
  key('other', ['F9'], '{F9}', 'Start or stop recording gameplay video and game audio'),
  key('other', ['Escape'], '{Escape}', 'Close a screen, free the mouse, then this menu; on the menu, play on'),
];

const TOKEN = /\{(\w+)\}/g;

/** The key places named in `{...}` in `text`. */
export function tokensOf(text: string): string[] {
  return [...text.matchAll(TOKEN)].map((m) => m[1]);
}

/** `text` with every `{Code}` replaced by `name(Code)`. */
export function fill(text: string, name: (code: string) => string): string {
  return text.replace(TOKEN, (_, code: string) => name(code));
}

/** Every key place the table uses, for the drift test and for lighting. */
export function boundKeys(): Set<string> {
  return new Set(BINDINGS.flatMap((b) => b.keys));
}

/** The place and colour a key takes: its first row's category. */
export function categoryOf(code: string): Category | null {
  return BINDINGS.find((b) => b.keys.includes(code))?.cat ?? null;
}
