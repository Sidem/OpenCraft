// The blueprint library, kept for all of the player's worlds (and while playing in someone else's): one record per
// blueprint in the browser's storage, holding the engine's text for it (`blueprint_code`) and the player's notes on it
// (its folder, when it was last used). The engine holds the list while playing; `sync` stores what changed in it.
// Blueprints are known by `id`, which their layout gives them, so the same layout is the same blueprint everywhere.
// Another open tab may have added blueprints: only ones this page had itself are ever deleted.
// To keep another note per blueprint: a field on `Note`.

import type { Game } from '../wasm/engine.js';
import type { WorldStore } from './store';

export interface Note {
  /** The folder it is in, or ''. */
  folder: string;
  /** When it was copied or last taken in hand (ms since 1970). */
  used: number;
}

interface Stored extends Partial<Note> {
  code: string;
}

/** One line of the engine's `blueprint_list`; `at` is its place in it. */
export interface BlueprintRow {
  at: number;
  id: string;
  pieces: number;
  named: boolean;
  title: string;
}

export function blueprintRows(game: Pick<Game, 'blueprint_list'>): BlueprintRow[] {
  const list = game.blueprint_list();
  if (!list) return [];
  return list.split('\n').map((line, at) => {
    const [id, pieces, named, title] = line.split('\t');
    return { at, id, pieces: Number(pieces), named: named === '1', title };
  });
}

export class BlueprintLibrary {
  private readonly game: Game;
  private readonly store: WorldStore | null;
  private readonly notes = new Map<string, Note>();
  /** The blueprints stored, with the names they have there. */
  private readonly stored = new Map<string, string>();
  /** `blueprint_version` when the list was last looked at. */
  private seen = -1;

  private constructor(store: WorldStore | null, game: Game) {
    this.store = store;
    this.game = game;
  }

  /** The library as stored, loaded into `game`. Without storage it lasts as long as the page. */
  static async open(store: WorldStore | null, game: Game): Promise<BlueprintLibrary> {
    const library = new BlueprintLibrary(store, game);
    await library.load().catch(() => {});
    return library;
  }

  private async load(): Promise<void> {
    if (!this.store) return;
    const records = (await this.store.library()) as [string, Stored][];
    // The least used first: the engine lets go of unnamed copies in this order.
    records.sort((a, b) => (a[1].used ?? 0) - (b[1].used ?? 0));
    for (const [id, r] of records) this.notes.set(id, { folder: r.folder ?? '', used: r.used ?? 0 });
    if (records.length) this.game.blueprint_paste(records.map((r) => r[1].code).join('\n'), false);
    for (const row of blueprintRows(this.game)) if (this.notes.has(row.id)) this.stored.set(row.id, nameOf(row));
    // Before 0.19 each world kept its own: they join the library, and the worlds let go of them once it is stored.
    const old = (await this.store.list()).filter((w) => w.blueprints);
    for (const w of old) this.game.blueprint_import(w.blueprints!);
    await this.sync();
    for (const w of old) await this.store.put({ ...w, blueprints: undefined });
  }

  note(id: string): Note {
    return this.notes.get(id) ?? { folder: '', used: 0 };
  }

  /** The folders blueprints are in, by name. */
  folders(): string[] {
    const here = new Set(blueprintRows(this.game).map((row) => this.note(row.id).folder));
    here.delete('');
    return [...here].sort((a, b) => a.localeCompare(b));
  }

  /** Changes the player's notes on a blueprint. */
  setNote(id: string, change: Partial<Note>): void {
    this.notes.set(id, { ...this.note(id), ...change });
    this.stored.delete(id); // written again by the next sync
    this.seen = -1;
  }

  /** Stores what changed; call it every frame (nothing to do is one comparison). */
  sync(): Promise<void> {
    const version = this.game.blueprint_version();
    if (version === this.seen) return Promise.resolve();
    this.seen = version;
    const rows = blueprintRows(this.game);
    const put: [string, Stored][] = [];
    for (const row of rows) {
      if (!this.notes.has(row.id)) this.notes.set(row.id, { folder: '', used: Date.now() });
      if (this.stored.get(row.id) === nameOf(row)) continue;
      this.stored.set(row.id, nameOf(row));
      put.push([row.id, { code: this.game.blueprint_code(row.at), ...this.note(row.id) }]);
    }
    const here = new Set(rows.map((r) => r.id));
    const gone = [...this.stored.keys()].filter((id) => !here.has(id));
    for (const id of gone) {
      this.stored.delete(id);
      this.notes.delete(id);
    }
    if (!this.store || (!put.length && !gone.length)) return Promise.resolve();
    return this.store.changeLibrary(put, gone);
  }
}

function nameOf(row: BlueprintRow): string {
  return row.named ? row.title : '';
}