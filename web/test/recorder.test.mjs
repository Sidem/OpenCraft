// Tests for the built-in recorder's settings, output resolution math, bitrate/file-size estimates,
// codec selection, and filename generation (web/src/capture/settings.ts).

import assert from 'node:assert/strict';
import test from 'node:test';
import {
  DEFAULTS,
  WATERMARK_URL,
  buildFilename,
  buildVideoTitle,
  computeOutputSize,
  estimateRecording,
  evenDim,
  formatBytes,
  formatDuration,
  pickRecorderFormat,
  recommendBitrateMbps,
} from '../src/capture/settings.ts';
import { Mp4StreamPatcher, buildUdtaBox, injectMp4Metadata } from '../src/capture/mp4-meta.ts';

test('evenDim always produces an even integer >= 2', () => {
  assert.equal(evenDim(1920), 1920);
  assert.equal(evenDim(1921), 1920);
  assert.equal(evenDim(1081.9), 1080);
  assert.equal(evenDim(0), 2);
});

test('computeOutputSize downscales cleanly without upscaling and keeps even dimensions', () => {
  assert.deepEqual(computeOutputSize(2560, 1440, 1080), { width: 1920, height: 1080 });
  assert.deepEqual(computeOutputSize(1920, 1080, 720), { width: 1280, height: 720 });
  // Never upscales a smaller canvas.
  assert.deepEqual(computeOutputSize(960, 540, 1080), { width: 960, height: 540 });
  // Native caps extreme 5K/8K displays to 2160p height.
  assert.deepEqual(computeOutputSize(5120, 2880, 0), { width: 3840, height: 2160 });
  // Odd source dimensions still produce even encoder dimensions.
  const odd = computeOutputSize(1365, 767, 0);
  assert.equal(odd.width % 2, 0);
  assert.equal(odd.height % 2, 0);
});

test('recommendBitrateMbps increases with resolution, fps, and preset', () => {
  const b720_30 = recommendBitrateMbps(1280, 720, 30, 'balanced');
  const b1080_30 = recommendBitrateMbps(1920, 1080, 30, 'balanced');
  const b1080_60 = recommendBitrateMbps(1920, 1080, 60, 'balanced');
  const b1080_30_high = recommendBitrateMbps(1920, 1080, 30, 'high');
  assert.ok(b720_30 < b1080_30);
  assert.ok(b1080_30 < b1080_60);
  assert.ok(b1080_30 < b1080_30_high);
});

test('estimateRecording matches bitrate-to-MB/min math and flags tight frame headroom', () => {
  const est = estimateRecording(
    { ...DEFAULTS, resolution: 1080, fps: 30, preset: 'custom', videoMbps: 8, audioKbps: 128, includeAudio: true },
    1920,
    1080,
    8,
  );
  // (8_000_000 + 128_000) / 8 * 60 / 1048576 = 58.135986...
  assert.ok(Math.abs(est.mbPerMin - 58.14) < 0.1, `unexpected mbPerMin ${est.mbPerMin}`);
  assert.ok(Math.abs(est.mbPer5Min - est.mbPerMin * 5) < 1e-6);
  assert.equal(est.loadLevel, 'low');

  // If game runs at ~25 fps (40 ms/frame) while asking for 60 fps, load is flagged high.
  const tight = estimateRecording({ ...DEFAULTS, resolution: 1080, fps: 60 }, 1920, 1080, 40);
  assert.equal(tight.loadLevel, 'high');
  assert.ok(tight.loadHint.includes('30 fps'));

  // Disabling audio zeroes audioBps.
  const silent = estimateRecording({ ...DEFAULTS, includeAudio: false }, 1920, 1080, 8);
  assert.equal(silent.audioBps, 0);
});

test('pickRecorderFormat respects preference and falls back cleanly', () => {
  const onlyWebm = (m) => m.startsWith('video/webm');
  assert.equal(pickRecorderFormat('auto', true, onlyWebm).ext, 'webm');
  assert.equal(pickRecorderFormat('mp4', true, onlyWebm).ext, 'webm');

  const both = (m) => m.includes('avc1') || m.includes('vp9');
  assert.equal(pickRecorderFormat('auto', true, both).ext, 'mp4');
  assert.equal(pickRecorderFormat('webm', true, both).ext, 'webm');

  const none = () => false;
  assert.equal(pickRecorderFormat('auto', true, none).mimeType, '');
});

test('formatting helpers, title builder, and watermark URL are clean', () => {
  assert.equal(WATERMARK_URL, 'hexlife.itch.io/opencraft');
  assert.equal(buildVideoTitle(''), 'OpenCraft');
  assert.equal(buildVideoTitle('   '), 'OpenCraft');
  assert.equal(buildVideoTitle('Iron Smelting Line'), 'OpenCraft - Iron Smelting Line');
  assert.equal(formatDuration(0), '00:00');
  assert.equal(formatDuration(75), '01:15');
  assert.equal(formatDuration(3661), '1:01:01');
  assert.equal(formatBytes(5 * 1024 * 1024), '5.0 MB');
  assert.equal(formatBytes(1.5 * 1024 * 1024 * 1024), '1.50 GB');
  const named = buildFilename('Iron Smelting Line!', 'mp4', new Date(2026, 11, 7, 16, 5, 9));
  assert.equal(named, 'opencraft-iron-smelting-line-20261207-160509.mp4');
  const plain = buildFilename('', 'mp4', new Date(2026, 11, 7, 16, 5, 9));
  assert.equal(plain, 'opencraft-20261207-160509.mp4');
});

function box(type, payload) {
  const out = new Uint8Array(8 + payload.length);
  new DataView(out.buffer).setUint32(0, out.length, false);
  for (let i = 0; i < 4; i++) out[4 + i] = type.charCodeAt(i);
  out.set(payload, 8);
  return out;
}

function concat(...parts) {
  const out = new Uint8Array(parts.reduce((s, p) => s + p.length, 0));
  let o = 0;
  for (const p of parts) {
    out.set(p, o);
    o += p.length;
  }
  return out;
}

test('injectMp4Metadata inserts udta into moov and shifts stco and tfra offsets', () => {
  // Build a tiny synthetic MP4: ftyp + moov(stco=[moofOffset]) + moof + mfra(tfra=[moofOffset])
  const ftyp = box('ftyp', new Uint8Array(12));
  const stcoPayload = new Uint8Array(12); // ver/flags(4) + count(4)=1 + offset(4)
  const stcoDv = new DataView(stcoPayload.buffer);
  stcoDv.setUint32(4, 1, false);
  const stco = box('stco', stcoPayload);
  const stbl = box('stbl', stco);
  const minf = box('minf', stbl);
  const mdia = box('mdia', minf);
  const trak = box('trak', mdia);
  const moov = box('moov', trak);
  const moofOffset = ftyp.length + moov.length;
  // Patch initial stco offset to point at moofOffset
  new DataView(moov.buffer).setUint32(moov.length - 4, moofOffset, false);
  const moof = box('moof', new Uint8Array(16));
  // tfra v0: ver/flags(4) + trackId(4) + packed(4)=0 (1+1+1=3 tail bytes) + count(4)=1 + time(4) + moof_offset(4) + tail(3)
  const tfraPayload = new Uint8Array(16 + 11);
  const tfraDv = new DataView(tfraPayload.buffer);
  tfraDv.setUint32(12, 1, false);
  tfraDv.setUint32(20, moofOffset, false);
  const mfra = box('mfra', box('tfra', tfraPayload));
  const file = concat(ftyp, moov, moof, mfra);

  const meta = {
    title: 'OpenCraft - Megabase Tour',
    artist: 'OpenCraft',
    album: 'OpenCraft',
    genre: 'Video Games',
    date: '2026-12-07',
    comment: 'Recorded in OpenCraft',
    description: 'Factory tour',
    encoder: 'OpenCraft v0.20.2',
    keywords: 'OpenCraft, factory',
  };
  const udta = buildUdtaBox(meta);
  const patched = injectMp4Metadata(file, meta);
  assert.equal(patched.length, file.length + udta.length);
  // New moov size grew by udta.length
  const patchedDv = new DataView(patched.buffer);
  assert.equal(patchedDv.getUint32(ftyp.length, false), moov.length + udta.length);
  // stco offset shifted by +udta.length
  const stcoPos = ftyp.length + moov.length - 4;
  assert.equal(patchedDv.getUint32(stcoPos, false), moofOffset + udta.length);
  // tfra moof_offset shifted by +udta.length
  const mfraPos = ftyp.length + moov.length + udta.length + moof.length;
  assert.equal(patchedDv.getUint32(mfraPos + 8 + 8 + 20, false), moofOffset + udta.length);
  // Embedded UTF-8 metadata text is present inside the patched file
  const text = new TextDecoder().decode(patched);
  assert.ok(text.includes('OpenCraft - Megabase Tour'));
  assert.ok(text.includes('OpenCraft, factory'));

  // Streaming patcher produces identical bytes when fed chunk-by-chunk
  const sp = new Mp4StreamPatcher(meta);
  const c1 = sp.process(concat(ftyp, moov, moof));
  const c2 = sp.process(mfra);
  assert.deepEqual(concat(c1, c2), patched);
});
