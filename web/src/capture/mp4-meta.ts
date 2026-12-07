// ISO-BMFF / QuickTime MP4 metadata writer (`moov/udta/meta/ilst`) for capture/recorder.ts.
// Injects title, description, comment, artist, genre, date, keywords, and software tags into MP4
// recordings with zero dependencies, and adjusts `stco`/`co64` and `mfra`/`tfra` byte offsets so
// both standard MP4s and Chromium's fragmented MP4s stay 100% valid for YouTube, X, and media players.

export interface Mp4Meta {
  title: string;
  artist: string;
  album: string;
  genre: string;
  date: string;
  comment: string;
  description: string;
  encoder: string;
  keywords: string;
}

const enc = new TextEncoder();

function ascii4(tag: string): Uint8Array {
  return Uint8Array.from([tag.charCodeAt(0), tag.charCodeAt(1), tag.charCodeAt(2), tag.charCodeAt(3)]);
}

function concatBytes(parts: readonly Uint8Array[]): Uint8Array {
  let len = 0;
  for (const p of parts) len += p.length;
  const out = new Uint8Array(len);
  let o = 0;
  for (const p of parts) {
    out.set(p, o);
    o += p.length;
  }
  return out;
}

function makeBox(type: Uint8Array, payload: Uint8Array): Uint8Array {
  const out = new Uint8Array(8 + payload.length);
  const dv = new DataView(out.buffer);
  dv.setUint32(0, out.length, false);
  out.set(type, 4);
  out.set(payload, 8);
  return out;
}

function makeTextItem(keyBytes: Uint8Array, value: string): Uint8Array {
  const utf8 = enc.encode(value);
  const dataPayload = new Uint8Array(8 + utf8.length);
  const dv = new DataView(dataPayload.buffer);
  dv.setUint32(0, 1, false); // type = 1 (UTF-8)
  dv.setUint32(4, 0, false); // locale = 0
  dataPayload.set(utf8, 8);
  return makeBox(keyBytes, makeBox(ascii4('data'), dataPayload));
}

/** Builds a QuickTime/iTunes-compatible `udta` -> `meta` (`hdlr` mdir/appl) -> `ilst` atom. */
export function buildUdtaBox(meta: Mp4Meta): Uint8Array {
  // 4-byte iTunes FourCC keys; 0xA9 is the ISO-8859-1 copyright symbol expected by MP4 readers.
  const cTag = (a: string, b: string, c: string) => Uint8Array.from([0xa9, a.charCodeAt(0), b.charCodeAt(0), c.charCodeAt(0)]);
  const entries: [Uint8Array, string][] = [
    [cTag('n', 'a', 'm'), meta.title],
    [cTag('A', 'R', 'T'), meta.artist],
    [cTag('a', 'l', 'b'), meta.album],
    [cTag('g', 'e', 'n'), meta.genre],
    [cTag('d', 'a', 'y'), meta.date],
    [cTag('c', 'm', 't'), meta.comment],
    [ascii4('d' + 'esc'), meta.description],
    [cTag('t', 'o', 'o'), meta.encoder],
    [ascii4('keyw'), meta.keywords],
  ];
  const items = entries.filter(([, v]) => v.length > 0).map(([k, v]) => makeTextItem(k, v));
  const ilst = makeBox(ascii4('ilst'), concatBytes(items));

  // `hdlr` FullBox: version/flags (4) + pre_defined (4) + 'mdir' (4) + 'appl' (4) + reserved (8) + NUL (1) = 25 B payload.
  const hdlrPayload = new Uint8Array(25);
  hdlrPayload.set(ascii4('mdir'), 8);
  hdlrPayload.set(ascii4('appl'), 12);
  const hdlr = makeBox(ascii4('hdlr'), hdlrPayload);

  // `meta` is a FullBox: 4-byte version/flags header before its child boxes.
  const metaBox = makeBox(ascii4('meta'), concatBytes([new Uint8Array(4), hdlr, ilst]));
  return makeBox(ascii4('udta'), metaBox);
}

interface BoxInfo {
  offset: number;
  size: number;
  header: number;
  type: string;
}

function readBox(buf: Uint8Array, offset: number, end: number): BoxInfo | null {
  if (offset + 8 > end) return null;
  const dv = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
  let size = dv.getUint32(offset, false);
  const type = String.fromCharCode(buf[offset + 4], buf[offset + 5], buf[offset + 6], buf[offset + 7]);
  let header = 8;
  if (size === 1) {
    if (offset + 16 > end) return null;
    size = Number(dv.getBigUint64(offset + 8, false));
    header = 16;
  } else if (size === 0) {
    size = end - offset;
  }
  if (size < header || offset + size > end) return null;
  return { offset, size, header, type };
}

function writeBoxSize(buf: Uint8Array, box: BoxInfo, newSize: number): void {
  const dv = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
  if (box.header === 16) dv.setBigUint64(box.offset + 8, BigInt(newSize), false);
  else dv.setUint32(box.offset, newSize, false);
}

const CONTAINERS = new Set(['moov', 'trak', 'mdia', 'minf', 'stbl']);

/** Shifts `stco` / `co64` chunk offsets >= `threshold` by `+delta` inside `moov`. */
function shiftMoovChunkOffsets(buf: Uint8Array, start: number, end: number, threshold: number, delta: number): void {
  const dv = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
  for (let o = start; o + 8 <= end; ) {
    const b = readBox(buf, o, end);
    if (!b) break;
    const body = b.offset + b.header;
    const boxEnd = b.offset + b.size;
    if (CONTAINERS.has(b.type)) {
      shiftMoovChunkOffsets(buf, body, boxEnd, threshold, delta);
    } else if (b.type === 'stco' && body + 8 <= boxEnd) {
      const count = dv.getUint32(body + 4, false);
      for (let i = 0; i < count && body + 8 + i * 4 + 4 <= boxEnd; i++) {
        const pos = body + 8 + i * 4;
        const val = dv.getUint32(pos, false);
        if (val >= threshold) dv.setUint32(pos, val + delta, false);
      }
    } else if (b.type === 'co64' && body + 8 <= boxEnd) {
      const count = dv.getUint32(body + 4, false);
      for (let i = 0; i < count && body + 8 + i * 8 + 8 <= boxEnd; i++) {
        const pos = body + 8 + i * 8;
        const val = dv.getBigUint64(pos, false);
        if (val >= BigInt(threshold)) dv.setBigUint64(pos, val + BigInt(delta), false);
      }
    }
    o = boxEnd;
  }
}

/** Shifts `tfra` `moof_offset` values >= `threshold` inside an `mfra` box by `+delta`. */
function shiftMfraOffsets(buf: Uint8Array, mfraStart: number, mfraEnd: number, threshold: number, delta: number): void {
  const dv = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
  for (let o = mfraStart; o + 8 <= mfraEnd; ) {
    const b = readBox(buf, o, mfraEnd);
    if (!b) break;
    const body = b.offset + b.header;
    const boxEnd = b.offset + b.size;
    if (b.type === 'tfra' && body + 16 <= boxEnd) {
      const version = buf[body];
      const packed = dv.getUint32(body + 8, false);
      const count = dv.getUint32(body + 12, false);
      const tailLen = ((packed >> 4) & 3) + 1 + ((packed >> 2) & 3) + 1 + (packed & 3) + 1;
      const entryLen = (version === 1 ? 16 : 8) + tailLen;
      let pos = body + 16;
      for (let i = 0; i < count && pos + entryLen <= boxEnd; i++, pos += entryLen) {
        if (version === 1) {
          const val = dv.getBigUint64(pos + 8, false);
          if (val >= BigInt(threshold)) dv.setBigUint64(pos + 8, val + BigInt(delta), false);
        } else {
          const val = dv.getUint32(pos + 4, false);
          if (val >= threshold) dv.setUint32(pos + 4, val + delta, false);
        }
      }
    }
    o = boxEnd;
  }
}

/** Inserts `udta` metadata into an MP4 buffer and updates all affected chunk/fragment byte offsets. */
export function injectMp4Metadata(bytes: Uint8Array, meta: Mp4Meta): Uint8Array {
  let moov: BoxInfo | null = null;
  for (let o = 0; o + 8 <= bytes.length; ) {
    const b = readBox(bytes, o, bytes.length);
    if (!b) break;
    if (b.type === 'moov') {
      moov = b;
      break;
    }
    o = b.offset + b.size;
  }
  if (!moov) return bytes;

  // Skip if `moov` already carries a `udta` atom.
  const moovEnd = moov.offset + moov.size;
  for (let o = moov.offset + moov.header; o + 8 <= moovEnd; ) {
    const child = readBox(bytes, o, moovEnd);
    if (!child) break;
    if (child.type === 'udta') return bytes;
    o = child.offset + child.size;
  }

  const udta = buildUdtaBox(meta);
  const delta = udta.length;
  const out = new Uint8Array(bytes.length + delta);
  out.set(bytes.subarray(0, moovEnd), 0);
  out.set(udta, moovEnd);
  out.set(bytes.subarray(moovEnd), moovEnd + delta);
  writeBoxSize(out, moov, moov.size + delta);

  shiftMoovChunkOffsets(out, moov.offset + moov.header, moovEnd + delta, moovEnd, delta);
  for (let o = moovEnd + delta; o + 8 <= out.length; ) {
    const b = readBox(out, o, out.length);
    if (!b) break;
    if (b.type === 'mfra') shiftMfraOffsets(out, b.offset + b.header, b.offset + b.size, moovEnd, delta);
    o = b.offset + b.size;
  }
  return out;
}

/** Stateful chunk patcher for direct-to-disk fMP4 streaming: injects `udta` into `moov` and shifts final `mfra`. */
export class Mp4StreamPatcher {
  private readonly meta: Mp4Meta;
  private injected = false;
  private moovEnd = 0;
  private delta = 0;

  constructor(meta: Mp4Meta) {
    this.meta = meta;
  }

  process(chunk: Uint8Array): Uint8Array {
    if (!this.injected) {
      let moov: BoxInfo | null = null;
      for (let o = 0; o + 8 <= chunk.length; ) {
        const b = readBox(chunk, o, chunk.length);
        if (!b) break;
        if (b.type === 'moov') {
          moov = b;
          break;
        }
        o = b.offset + b.size;
      }
      if (moov) {
        const patched = injectMp4Metadata(chunk, this.meta);
        if (patched !== chunk) {
          this.injected = true;
          this.moovEnd = moov.offset + moov.size;
          this.delta = patched.length - chunk.length;
          return patched;
        }
      }
      return chunk;
    }

    if (this.delta <= 0) return chunk;
    // Patch `mfra` if this chunk ends with an MP4 random-access index box.
    for (let o = 0; o + 8 <= chunk.length; ) {
      const b = readBox(chunk, o, chunk.length);
      if (!b) break;
      if (b.type === 'mfra') {
        const copy = chunk.slice();
        shiftMfraOffsets(copy, b.offset + b.header, b.offset + b.size, this.moovEnd, this.delta);
        return copy;
      }
      o = b.offset + b.size;
    }
    return chunk;
  }
}
