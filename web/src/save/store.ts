// World storage in IndexedDB. The `worlds` store holds a small record per world (name, seed, play time,
// which save slot is newest), so listing worlds never reads save data. The `saves` store holds the
// engine's save bytes keyed `[world id, slot]`. Each world alternates between two slots, so the
// previous save stays as a backup; bytes and record are written in one transaction, so a crash
// mid-write leaves the old pair intact. Bytes are gzipped when there's time (`pack`); saves made while
// the page closes go in raw, and `unpack` accepts both. The explored map (the engine's `explored_map`,
// up to a few MB) sits in `saves` too, under slot `MAP_SLOT`, so listing worlds never reads it, and so does the
// blueprint library, which belongs to no world (blueprint-store.ts), under `[LIBRARY, blueprint id]`. To store more per
// world: a field on `WorldMeta` if it is small, else another slot.

// The game's old name, kept on purpose: renaming the database (or the `opencraft.*` settings keys) would orphan every
// player's worlds and settings (D-077).
const DB_NAME = 'opencraft';
const DB_VERSION = 1;
/** The `saves` slot holding a world's explored map. */
const MAP_SLOT = 2;
/** Where a world's id stands in the keys of the blueprint library. */
const LIBRARY = 'blueprints';

export interface WorldMeta {
  id: string;
  name: string;
  seed: number;
  /** When the world was last saved or opened (ms since 1970); the latest one opens at startup. */
  updated: number;
  /** Seconds of game time played. */
  playTime: number;
  /** Slot (0 or 1) of the newest save, or null for a world never saved (it starts from its seed). */
  slot: number | null;
  /** Deposits the player has prospected (the engine's `known_deposits`), for the minimap's marks. Kept
   * here, not in the save, since they are the player's notes rather than the world. Missing in older
   * records. */
  marks?: number[];
  /** The player's map pins (ui/pins.ts), their notes too. Missing in older records. */
  pins?: { x: number; y?: number; z: number; kind: string; note: string }[];
  /** Blueprints a world kept itself before 0.19; blueprint-store.ts moves them to the library. */
  blueprints?: Uint8Array;
  /** A creative world (the engine's `is_creative`; the save is the authority, this starts a never-saved
   * world in the right mode and labels it in the list). Missing in older records: a normal world. */
  creative?: boolean;
}

/** A new, never-saved world. */
export function newWorld(name: string, seed: number, creative = false): WorldMeta {
  return { id: crypto.randomUUID(), name, seed, updated: Date.now(), playTime: 0, slot: null, creative };
}

export class WorldStore {
  private constructor(private readonly db: IDBDatabase) {}

  static async open(): Promise<WorldStore> {
    const req = indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      req.result.createObjectStore('worlds', { keyPath: 'id' });
      req.result.createObjectStore('saves');
    };
    return new WorldStore(await done(req));
  }

  /** Every world, most recently played first. */
  async list(): Promise<WorldMeta[]> {
    const all: WorldMeta[] = await done(this.db.transaction('worlds').objectStore('worlds').getAll());
    return all.sort((a, b) => b.updated - a.updated);
  }

  async get(id: string): Promise<WorldMeta | undefined> {
    return done(this.db.transaction('worlds').objectStore('worlds').get(id));
  }

  /** The save bytes in one slot, unpacked, or null if the slot is empty. */
  async read(id: string, slot: number): Promise<Uint8Array | null> {
    const data: Uint8Array | undefined = await done(this.db.transaction('saves').objectStore('saves').get([id, slot]));
    return data ? unpack(data) : null;
  }

  /** A world's explored map, unpacked, or null if it has none. */
  async readMap(id: string): Promise<Uint8Array | null> {
    const data: Uint8Array | undefined = await done(this.db.transaction('saves').objectStore('saves').get([id, MAP_SLOT]));
    return data ? unpack(data) : null;
  }

  /** Stores a world's record (new, or opened) without touching its saves. */
  put(meta: WorldMeta): Promise<void> {
    const tx = this.db.transaction('worlds', 'readwrite');
    tx.objectStore('worlds').put(meta);
    return finished(tx);
  }

  /** Stores `bytes` in slot `meta.slot` together with the record (and the explored map, when given).
   * Starts synchronously and commits at once, so it has the best chance of finishing while the page
   * closes. */
  write(meta: WorldMeta, bytes: Uint8Array, map?: Uint8Array): Promise<void> {
    const tx = this.db.transaction(['worlds', 'saves'], 'readwrite');
    tx.objectStore('saves').put(bytes, [meta.id, meta.slot ?? 0]);
    if (map) tx.objectStore('saves').put(map, [meta.id, MAP_SLOT]);
    tx.objectStore('worlds').put(meta);
    tx.commit?.();
    return finished(tx);
  }

  /** Every record of the blueprint library with its blueprint's id. */
  async library(): Promise<[string, unknown][]> {
    const saves = this.db.transaction('saves').objectStore('saves');
    const range = IDBKeyRange.bound([LIBRARY], [LIBRARY, []]);
    const [keys, records] = await Promise.all([done(saves.getAllKeys(range)), done(saves.getAll(range))]);
    return keys.map((key, i) => [(key as string[])[1], records[i]]);
  }

  /** Stores and deletes records of the blueprint library. */
  changeLibrary(put: [string, unknown][], gone: string[]): Promise<void> {
    const tx = this.db.transaction('saves', 'readwrite');
    for (const [id, record] of put) tx.objectStore('saves').put(record, [LIBRARY, id]);
    for (const id of gone) tx.objectStore('saves').delete([LIBRARY, id]);
    tx.commit?.();
    return finished(tx);
  }

  delete(id: string): Promise<void> {
    const tx = this.db.transaction(['worlds', 'saves'], 'readwrite');
    tx.objectStore('worlds').delete(id);
    tx.objectStore('saves').delete(IDBKeyRange.bound([id, 0], [id, MAP_SLOT]));
    return finished(tx);
  }
}

/** Gzips save bytes with the browser's built-in compressor (no wasm or library cost). */
export async function pack(bytes: Uint8Array): Promise<Uint8Array> {
  return pipe(bytes, new CompressionStream('gzip'));
}

/** Save bytes from stored or imported data, gzipped or not. Throws if the gzip data is broken. */
export async function unpack(data: Uint8Array): Promise<Uint8Array> {
  return data[0] === 0x1f && data[1] === 0x8b ? pipe(data, new DecompressionStream('gzip')) : data;
}

async function pipe(bytes: Uint8Array, stream: CompressionStream | DecompressionStream): Promise<Uint8Array> {
  const out = new Blob([bytes as Uint8Array<ArrayBuffer>]).stream().pipeThrough(stream);
  return new Uint8Array(await new Response(out).arrayBuffer());
}

function done<T>(req: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

function finished(tx: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = tx.onabort = () => reject(tx.error ?? new Error('The browser refused to save.'));
  });
}
