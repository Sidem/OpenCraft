// Which blueprints the library shows and in what order, and the text that shares them (blueprints.ts). Pure, tested in
// web/test/blueprint-filter.test.mjs.

/** Discord's longest message: the heading is left out when the text would not fit with it. */
const MESSAGE = 2000;

export interface Found {
  id: string;
  title: string;
  folder: string;
  used: number;
  /** The names of what it takes, so "smelter" finds it whatever it is called. */
  contents: string;
}

/** The blueprints of `folder` ('' is all of them) that match every word of `search`, the newest used first. */
export function shown<T extends Found>(all: T[], folder: string, search: string): T[] {
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  const has = (b: T, w: string) => `${b.title} ${b.folder} ${b.contents}`.toLowerCase().includes(w);
  return all
    .filter((b) => (!folder || b.folder === folder) && words.every((w) => has(b, w)))
    .sort((a, b) => b.used - a.used);
}

/** The text to send someone: a heading that says what it is, then the code (several: one a line). */
export function shareText(blueprints: { title: string; pieces: number; code: string }[]): string {
  const codes = blueprints.map((b) => b.code).join('\n');
  if (blueprints.length !== 1) return codes;
  const [{ title, pieces }] = blueprints;
  const whole = `OpenCraft blueprint: ${title} (${pieces} ${pieces === 1 ? 'piece' : 'pieces'})\n${codes}`;
  return whole.length > MESSAGE ? codes : whole;
}