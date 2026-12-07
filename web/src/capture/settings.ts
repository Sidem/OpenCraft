// Recorder settings, codec probing, resolution math, and file-size/performance estimates for the built-in
// game recorder (capture/recorder.ts, ui/recorder.ts). Pure logic and localStorage persistence only — no
// MediaRecorder or DOM work here, so web/test/recorder.test.mjs can test every calculation directly.
// To add a quality preset: add an entry to PRESETS; to add a setting: add a field to RecorderSettings and DEFAULTS.

export type CaptureSource = 'world' | 'screen';
export type ResolutionCap = 0 | 1080 | 720 | 480;
export type FpsOption = 60 | 30 | 24;
export type QualityPresetId = 'light' | 'balanced' | 'high' | 'crisp' | 'custom';
export type FormatPreference = 'auto' | 'mp4' | 'webm';
export type AudioKbps = 96 | 128 | 192;
export type LoadLevel = 'low' | 'medium' | 'high';

export interface RecorderSettings {
  /** Optional custom clip title written to MP4 metadata as `OpenCraft - <title>` and used in the filename. */
  title: string;
  /** 'world' captures only the 3D canvas (no prompt); 'screen' captures the tab with HUD/panels (asks permission). */
  source: CaptureSource;
  /** Output height cap in pixels (0 = native canvas/screen resolution, capped at 2160p). */
  resolution: ResolutionCap;
  fps: FpsOption;
  preset: QualityPresetId;
  /** Used directly when `preset === 'custom'`; otherwise derived from resolution, fps, and preset. */
  videoMbps: number;
  audioKbps: AudioKbps;
  includeAudio: boolean;
  format: FormatPreference;
  /** When supported (Chromium), stream chunks directly to a chosen file on disk for unlimited length. */
  streamToFile: boolean;
}

export interface PresetSpec {
  id: Exclude<QualityPresetId, 'custom'>;
  label: string;
  hint: string;
  /** Target bits per pixel at 30 fps (scales sub-linearly with fps). */
  bpp30: number;
}

export const PRESETS: readonly PresetSpec[] = [
  { id: 'light', label: 'Small file', hint: 'Easy to share on Discord or chat', bpp30: 0.065 },
  { id: 'balanced', label: 'Balanced', hint: 'Good sharpness and modest size', bpp30: 0.115 },
  { id: 'high', label: 'High', hint: 'Clean foliage and fast movement', bpp30: 0.185 },
  { id: 'crisp', label: 'Ultra', hint: 'Near-lossless for editing or YouTube', bpp30: 0.29 },
];

export const RESOLUTIONS: readonly { id: ResolutionCap; label: string }[] = [
  { id: 0, label: 'Native' },
  { id: 1080, label: '1080p' },
  { id: 720, label: '720p' },
  { id: 480, label: '480p' },
];

export const FPS_OPTIONS: readonly FpsOption[] = [60, 30, 24];
export const AUDIO_KBPS_OPTIONS: readonly AudioKbps[] = [96, 128, 192];
export const FORMAT_OPTIONS: readonly { id: FormatPreference; label: string }[] = [
  { id: 'auto', label: 'Auto' },
  { id: 'mp4', label: 'MP4' },
  { id: 'webm', label: 'WebM' },
];

/** Soft RAM budget for buffered (non-streamed) recordings before warning or stopping. */
export const MEMORY_WARN_BYTES = 512 * 1024 * 1024;
export const MEMORY_MAX_BYTES = 900 * 1024 * 1024;
export const WATERMARK_URL = 'hexlife.itch.io/opencraft';

export const DEFAULTS: RecorderSettings = {
  title: '',
  source: 'world',
  resolution: 1080,
  fps: 30,
  preset: 'balanced',
  videoMbps: 8,
  audioKbps: 128,
  includeAudio: true,
  format: 'auto',
  streamToFile: false,
};

const STORAGE_KEY = 'opencraft.recorder';
const MAX_NATIVE_HEIGHT = 2160;
const MIN_VIDEO_MBPS = 1;
const MAX_VIDEO_MBPS = 35;

/** Rounds `n` down to an even integer >= 2 (video encoders require even dimensions). */
export function evenDim(n: number): number {
  const v = Math.max(2, Math.floor(n));
  return v - (v % 2);
}

/** Computes locked even output dimensions preserving aspect ratio without upscaling. */
export function computeOutputSize(srcWidth: number, srcHeight: number, capHeight: ResolutionCap): { width: number; height: number } {
  const sw = Math.max(64, Math.round(srcWidth || 1280));
  const sh = Math.max(64, Math.round(srcHeight || 720));
  const maxH = capHeight === 0 ? MAX_NATIVE_HEIGHT : capHeight;
  const scale = sh > maxH ? maxH / sh : 1;
  return {
    width: evenDim(Math.max(64, sw * scale)),
    height: evenDim(Math.max(64, sh * scale)),
  };
}

/** Recommended video bitrate (Mbps) for a given output size, frame rate, and preset. */
export function recommendBitrateMbps(width: number, height: number, fps: FpsOption, preset: Exclude<QualityPresetId, 'custom'>): number {
  const spec = PRESETS.find((p) => p.id === preset) ?? PRESETS[1];
  const pixels = width * height;
  const fpsFactor = (fps / 30) ** 0.72;
  const rawMbps = (pixels * 30 * spec.bpp30 * fpsFactor) / 1_000_000;
  const clamped = Math.min(MAX_VIDEO_MBPS, Math.max(MIN_VIDEO_MBPS, rawMbps));
  return Math.round(clamped * 2) / 2;
}

export interface RecordingEstimate {
  width: number;
  height: number;
  videoMbps: number;
  audioKbps: number;
  videoBps: number;
  audioBps: number;
  mbPerMin: number;
  mbPer5Min: number;
  mbPer30Min: number;
  ramSafeMinutes: number;
  loadLevel: LoadLevel;
  loadLabel: string;
  loadHint: string;
}

/** Upfront size and performance estimate for the chosen settings and live frame time. */
export function estimateRecording(
  settings: RecorderSettings,
  srcWidth: number,
  srcHeight: number,
  currentFrameMs = 0,
): RecordingEstimate {
  const { width, height } = computeOutputSize(srcWidth, srcHeight, settings.resolution);
  const videoMbps = settings.preset === 'custom'
    ? Math.min(MAX_VIDEO_MBPS, Math.max(MIN_VIDEO_MBPS, settings.videoMbps))
    : recommendBitrateMbps(width, height, settings.fps, settings.preset);
  const audioKbps = settings.includeAudio ? settings.audioKbps : 0;
  const videoBps = Math.round(videoMbps * 1_000_000);
  const audioBps = audioKbps * 1000;
  const bytesPerSec = (videoBps + audioBps) / 8;
  const mbPerMin = (bytesPerSec * 60) / (1024 * 1024);
  const ramSafeMinutes = Math.max(1, Math.floor(MEMORY_WARN_BYTES / Math.max(1, bytesPerSec * 60)));

  // Pixel throughput (MP/s) plus current game frame headroom estimate encoder load.
  const mpPerSec = (width * height * settings.fps) / 1_000_000;
  const liveFps = currentFrameMs > 0.5 ? 1000 / currentFrameMs : 60;
  let loadLevel: LoadLevel = 'low';
  let loadLabel = 'Light impact';
  let loadHint = 'Smooth on most desktop GPUs.';

  if (mpPerSec > 160 || (currentFrameMs > 0.5 && liveFps < settings.fps * 0.85)) {
    loadLevel = 'high';
    loadLabel = 'Heavy impact';
    loadHint = currentFrameMs > 0.5 && liveFps < settings.fps * 0.85
      ? `Game is running near ${Math.round(liveFps)} fps — try 30 fps or 720p.`
      : 'High pixel rate; drop to 1080p or 30 fps if frames dip.';
  } else if (mpPerSec > 65 || settings.fps >= 60 || (currentFrameMs > 0.5 && currentFrameMs > 13)) {
    loadLevel = 'medium';
    loadLabel = 'Moderate impact';
    loadHint = 'May add a few ms per frame during busy factory scenes.';
  }

  return {
    width,
    height,
    videoMbps,
    audioKbps,
    videoBps,
    audioBps,
    mbPerMin,
    mbPer5Min: mbPerMin * 5,
    mbPer30Min: mbPerMin * 30,
    ramSafeMinutes,
    loadLevel,
    loadLabel,
    loadHint,
  };
}

export interface ChosenFormat {
  mimeType: string;
  ext: 'mp4' | 'webm';
  label: string;
}

interface FormatCandidate {
  mimeType: string;
  ext: 'mp4' | 'webm';
  label: string;
}

const MP4_WITH_AUDIO: readonly FormatCandidate[] = [
  { mimeType: 'video/mp4;codecs=avc1.640028,mp4a.40.2', ext: 'mp4', label: 'MP4 (H.264 + AAC)' },
  { mimeType: 'video/mp4;codecs=avc1.42E01E,mp4a.40.2', ext: 'mp4', label: 'MP4 (H.264 + AAC)' },
  { mimeType: 'video/mp4', ext: 'mp4', label: 'MP4' },
];

const MP4_VIDEO_ONLY: readonly FormatCandidate[] = [
  { mimeType: 'video/mp4;codecs=avc1.640028', ext: 'mp4', label: 'MP4 (H.264)' },
  { mimeType: 'video/mp4;codecs=avc1.42E01E', ext: 'mp4', label: 'MP4 (H.264)' },
  { mimeType: 'video/mp4', ext: 'mp4', label: 'MP4' },
];

const WEBM_WITH_AUDIO: readonly FormatCandidate[] = [
  { mimeType: 'video/webm;codecs=vp9,opus', ext: 'webm', label: 'WebM (VP9 + Opus)' },
  { mimeType: 'video/webm;codecs=vp8,opus', ext: 'webm', label: 'WebM (VP8 + Opus)' },
  { mimeType: 'video/webm', ext: 'webm', label: 'WebM' },
];

const WEBM_VIDEO_ONLY: readonly FormatCandidate[] = [
  { mimeType: 'video/webm;codecs=vp9', ext: 'webm', label: 'WebM (VP9)' },
  { mimeType: 'video/webm;codecs=vp8', ext: 'webm', label: 'WebM (VP8)' },
  { mimeType: 'video/webm', ext: 'webm', label: 'WebM' },
];

/** Picks the best MediaRecorder MIME type supported by this browser for `preference`. */
export function pickRecorderFormat(
  preference: FormatPreference,
  includeAudio: boolean,
  isSupported: (mime: string) => boolean,
): ChosenFormat {
  const mp4 = includeAudio ? MP4_WITH_AUDIO : MP4_VIDEO_ONLY;
  const webm = includeAudio ? WEBM_WITH_AUDIO : WEBM_VIDEO_ONLY;
  const order = preference === 'webm'
    ? [...webm, ...mp4]
    : [...mp4, ...webm];
  for (const c of order) {
    try {
      if (isSupported(c.mimeType)) return c;
    } catch {
      // Ignore probe errors on strict browsers.
    }
  }
  return { mimeType: '', ext: 'webm', label: 'Browser default (WebM)' };
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 MB';
  const mb = bytes / (1024 * 1024);
  if (mb >= 1024) return `${(mb / 1024).toFixed(2)} GB`;
  if (mb >= 100) return `${Math.round(mb)} MB`;
  return `${mb.toFixed(1)} MB`;
}

export function formatMb(mb: number): string {
  if (!Number.isFinite(mb) || mb <= 0) return '0 MB';
  if (mb >= 1024) return `${(mb / 1024).toFixed(1)} GB`;
  if (mb >= 100) return `${Math.round(mb)} MB`;
  return `${mb.toFixed(1)} MB`;
}

export function formatDuration(seconds: number): string {
  const total = Math.max(0, Math.floor(seconds));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const pad = (n: number) => String(n).padStart(2, '0');
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

/** Formats the full video title: `OpenCraft - <Title>` when provided, else `OpenCraft`. */
export function buildVideoTitle(customTitle: string): string {
  const clean = customTitle.trim();
  return clean ? `OpenCraft - ${clean}` : 'OpenCraft';
}

/** Builds a clean download filename like `opencraft-iron-factory-20261207-165500.mp4`. */
export function buildFilename(customTitle: string, ext: 'mp4' | 'webm', now = new Date()): string {
  const slug = customTitle
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 40);
  const pad = (n: number) => String(n).padStart(2, '0');
  const stamp = `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}`;
  return `opencraft${slug ? `-${slug}` : ''}-${stamp}.${ext}`;
}

function loadSettings(): RecorderSettings {
  const s: RecorderSettings = { ...DEFAULTS };
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null');
    if (typeof raw !== 'object' || raw === null) return s;
    const r = raw as Record<string, unknown>;
    if (typeof r.title === 'string') s.title = r.title.slice(0, 80);
    if (r.source === 'world' || r.source === 'screen') s.source = r.source;
    if (r.resolution === 0 || r.resolution === 1080 || r.resolution === 720 || r.resolution === 480) s.resolution = r.resolution;
    if (r.fps === 60 || r.fps === 30 || r.fps === 24) s.fps = r.fps;
    if (r.preset === 'light' || r.preset === 'balanced' || r.preset === 'high' || r.preset === 'crisp' || r.preset === 'custom') s.preset = r.preset;
    if (typeof r.videoMbps === 'number' && Number.isFinite(r.videoMbps)) {
      s.videoMbps = Math.round(Math.min(MAX_VIDEO_MBPS, Math.max(MIN_VIDEO_MBPS, r.videoMbps)) * 2) / 2;
    }
    if (r.audioKbps === 96 || r.audioKbps === 128 || r.audioKbps === 192) s.audioKbps = r.audioKbps;
    if (typeof r.includeAudio === 'boolean') s.includeAudio = r.includeAudio;
    if (r.format === 'auto' || r.format === 'mp4' || r.format === 'webm') s.format = r.format;
    if (typeof r.streamToFile === 'boolean') s.streamToFile = r.streamToFile;
  } catch {
    // Storage unavailable or corrupt: keep defaults.
  }
  return s;
}

export class RecorderStore {
  readonly settings: RecorderSettings = loadSettings();
  private readonly listeners = new Set<() => void>();

  subscribe(fn: () => void): () => void {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  update(patch: Partial<RecorderSettings>): void {
    Object.assign(this.settings, patch);
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(this.settings));
    } catch {
      // Session-only when storage is blocked.
    }
    for (const fn of this.listeners) fn();
  }

  reset(): void {
    this.update({ ...DEFAULTS });
  }
}
