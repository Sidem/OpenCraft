// Built-in game screen and audio recorder (MediaRecorder + offscreen compositor + Web Audio tap).
// Supports two capture modes: 'world' (direct WebGL2 canvas, instant, no prompt) and 'screen' (full game
// tab with HUD/panels via getDisplayMedia). Both routes composite onto an offscreen canvas with the bottom-right
// itch.io watermark and pause synchronously before the pause menu opens so no recording UI is ever captured.
// To inspect live state or estimates: subscribe() and snapshot().

import type { SoundSystem } from '../audio/sound';
import {
  FrameCompositor,
  openDisplayCapture,
  openSaveWritable,
  triggerDownload,
  type DisplayCapture,
  type SavePickerWindow,
} from './compositor';
import {
  MEMORY_MAX_BYTES,
  MEMORY_WARN_BYTES,
  RecorderStore,
  WATERMARK_URL,
  buildFilename,
  buildVideoTitle,
  computeOutputSize,
  estimateRecording,
  formatBytes,
  pickRecorderFormat,
  type ChosenFormat,
  type RecordingEstimate,
} from './settings';
import { Mp4StreamPatcher, injectMp4Metadata, type Mp4Meta } from './mp4-meta';
import { TabIndicator } from './watermark';

export type RecorderState = 'idle' | 'starting' | 'recording' | 'paused' | 'saving';

export interface SavedRecording {
  filename: string;
  bytes: number;
  durationSec: number;
  width: number;
  height: number;
  formatLabel: string;
  streamed: boolean;
}

export interface RecorderSnapshot {
  state: RecorderState;
  elapsedSec: number;
  bytes: number;
  width: number;
  height: number;
  formatLabel: string;
  streamed: boolean;
  memoryWarning: boolean;
  lastSaved: SavedRecording | null;
  error: string;
}

export interface RecorderDeps {
  canvas: HTMLCanvasElement;
  sound: SoundSystem;
  version: string;
  frameMs: () => number;
  /** Called right before recording starts to hide the menu and return to gameplay. */
  hideMenu: () => void;
  /** True while the pause/settings menu (`#menu`) is currently shown. */
  isMenuOpen: () => boolean;
}

interface ActiveTake {
  compositor: FrameCompositor;
  display: DisplayCapture | null;
  audioTap: { stream: MediaStream; release: () => void } | null;
  audioTrack: MediaStreamTrack | null;
  mediaRecorder: MediaRecorder;
  writable: FileSystemWritableFileStream | null;
  writeChain: Promise<void>;
  streamPatcher: Mp4StreamPatcher | null;
  chunks: Blob[];
  format: ChosenFormat;
  meta: Mp4Meta;
  filename: string;
  width: number;
  height: number;
  source: 'world' | 'screen';
  streamed: boolean;
  bytes: number;
  accumulatedMs: number;
  runStartedAt: number;
}

const waitFrames = async (count: number) => {
  for (let i = 0; i < count; i++) await new Promise<void>((r) => requestAnimationFrame(() => r()));
};

export class GameRecorder {
  readonly store = new RecorderStore();
  private readonly indicator = new TabIndicator();
  private readonly listeners = new Set<() => void>();

  private state: RecorderState = 'idle';
  private menuOpen = false;
  private resumeToken = 0;
  private take: ActiveTake | null = null;
  private tickTimer = 0;
  private lastSaved: SavedRecording | null = null;
  private error = '';

  constructor(private readonly deps: RecorderDeps) {
    this.menuOpen = deps.isMenuOpen();
    window.addEventListener('pagehide', () => {
      if (this.isActive) void this.stop();
    });
  }

  get isActive(): boolean {
    return this.state === 'recording' || this.state === 'paused' || this.state === 'starting';
  }

  get isSupported(): boolean {
    return typeof MediaRecorder !== 'undefined' && typeof HTMLCanvasElement.prototype.captureStream === 'function';
  }

  get supportsScreenCapture(): boolean {
    return typeof navigator.mediaDevices?.getDisplayMedia === 'function';
  }

  get supportsFileStreaming(): boolean {
    return typeof (window as SavePickerWindow).showSaveFilePicker === 'function';
  }

  subscribe(fn: () => void): () => void {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  private emit(): void {
    this.indicator.update(this.state, this.elapsedSec());
    for (const fn of this.listeners) fn();
  }

  private elapsedSec(): number {
    if (!this.take) return 0;
    const live = this.state === 'recording' ? Math.max(0, performance.now() - this.take.runStartedAt) : 0;
    return (this.take.accumulatedMs + live) / 1000;
  }

  /** Current source dimensions (world canvas pixels or CSS viewport pixels for screen capture). */
  sourceSize(): { width: number; height: number } {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    if (this.store.settings.source === 'screen') {
      return { width: Math.round(window.innerWidth * dpr), height: Math.round(window.innerHeight * dpr) };
    }
    return {
      width: this.deps.canvas.width || Math.round(window.innerWidth * dpr),
      height: this.deps.canvas.height || Math.round(window.innerHeight * dpr),
    };
  }

  chosenFormat(): ChosenFormat {
    const ok = (mime: string) => typeof MediaRecorder !== 'undefined' && MediaRecorder.isTypeSupported(mime);
    return pickRecorderFormat(this.store.settings.format, this.store.settings.includeAudio, ok);
  }

  estimate(): RecordingEstimate {
    const { width, height } = this.sourceSize();
    return estimateRecording(this.store.settings, width, height, this.deps.frameMs());
  }

  snapshot(): RecorderSnapshot {
    const t = this.take;
    return {
      state: this.state,
      elapsedSec: this.elapsedSec(),
      bytes: t?.bytes ?? 0,
      width: t?.width ?? 0,
      height: t?.height ?? 0,
      formatLabel: t?.format.label ?? this.chosenFormat().label,
      streamed: t?.streamed ?? false,
      memoryWarning: Boolean(t && !t.streamed && t.bytes >= MEMORY_WARN_BYTES),
      lastSaved: this.lastSaved,
      error: this.error,
    };
  }

  /** Starts recording, or stops and saves if already active (used by the F9 shortcut and Record button). */
  async toggle(): Promise<void> {
    if (this.state === 'starting' || this.state === 'saving') return;
    if (this.state === 'recording' || this.state === 'paused') await this.stop();
    else await this.start();
  }

  /** Synchronously pauses capture before `#menu` opens, and resumes cleanly after it hides. */
  setMenuOpen(open: boolean): void {
    this.menuOpen = open;
    this.resumeToken++;
    if (open) {
      if (this.state === 'recording') this.pauseInternal();
      return;
    }
    if (this.state !== 'paused' || !this.take) return;
    const token = this.resumeToken;
    void waitFrames(this.take.source === 'screen' ? 3 : 2).then(() => {
      if (token !== this.resumeToken || this.menuOpen || this.state !== 'paused') return;
      this.resumeInternal();
    });
  }

  /** Starts a new recording session with the current settings. */
  async start(): Promise<void> {
    if (this.state !== 'idle') return;
    if (!this.isSupported) {
      this.error = 'This browser does not support video recording.';
      this.emit();
      return;
    }

    this.error = '';
    this.state = 'starting';
    this.emit();

    const s = this.store.settings;
    const format = this.chosenFormat();
    const filename = buildFilename(s.title, format.ext);
    const meta: Mp4Meta = {
      title: buildVideoTitle(s.title),
      artist: 'OpenCraft',
      album: 'OpenCraft',
      genre: 'Video Games',
      date: new Date().toISOString().slice(0, 10),
      comment: `Gameplay recorded in OpenCraft v${this.deps.version}. Play free in your browser: https://${WATERMARK_URL}`,
      description: `OpenCraft voxel sandbox and factory automation gameplay. Play free at https://${WATERMARK_URL}`,
      encoder: `OpenCraft v${this.deps.version} (https://${WATERMARK_URL})`,
      keywords: 'OpenCraft, voxel, sandbox, factory, automation, browser game',
    };
    let display: DisplayCapture | null = null;
    let writable: FileSystemWritableFileStream | null = null;

    try {
      if (s.streamToFile && this.supportsFileStreaming) writable = await openSaveWritable(filename, format.ext);
      if (s.source === 'screen') {
        display = await openDisplayCapture(s.fps, () => {
          if (this.isActive) void this.stop();
        });
      }

      const srcW = display?.video.videoWidth || this.deps.canvas.width || window.innerWidth;
      const srcH = display?.video.videoHeight || this.deps.canvas.height || window.innerHeight;
      const { width, height } = computeOutputSize(srcW, srcH, s.resolution);
      const est = estimateRecording(s, srcW, srcH, this.deps.frameMs());

      const compositor = new FrameCompositor(width, height, s.fps);
      const audioTap = s.includeAudio ? this.deps.sound.tapAudio() : null;
      const audioTrack = audioTap?.stream.getAudioTracks()[0] ?? null;
      if (audioTrack) compositor.stream.addTrack(audioTrack);

      // Hide `#menu` and let the browser paint clean gameplay BEFORE MediaRecorder starts.
      this.deps.hideMenu();
      this.menuOpen = false;
      await waitFrames(s.source === 'screen' ? 4 : 2);

      const recOpts: MediaRecorderOptions = { videoBitsPerSecond: est.videoBps };
      if (format.mimeType) recOpts.mimeType = format.mimeType;
      if (audioTrack && est.audioBps > 0) recOpts.audioBitsPerSecond = est.audioBps;
      const mediaRecorder = new MediaRecorder(compositor.stream, recOpts);

      const take: ActiveTake = {
        compositor,
        display,
        audioTap,
        audioTrack,
        mediaRecorder,
        writable,
        writeChain: Promise.resolve(),
        streamPatcher: writable && format.ext === 'mp4' ? new Mp4StreamPatcher(meta) : null,
        chunks: [],
        format,
        meta,
        filename,
        width,
        height,
        source: s.source,
        streamed: writable !== null,
        bytes: 0,
        accumulatedMs: 0,
        runStartedAt: performance.now(),
      };
      this.take = take;

      mediaRecorder.ondataavailable = (ev) => this.onChunk(take, ev.data);
      mediaRecorder.onerror = () => {
        this.error = 'Recording stopped unexpectedly.';
        void this.stop();
      };

      this.drawFrame(performance.now(), true);
      mediaRecorder.start(1000);
      take.runStartedAt = performance.now();
      this.state = 'recording';
      this.tickTimer = window.setInterval(() => this.emit(), 500);
      if (this.deps.isMenuOpen()) this.setMenuOpen(true);
      this.emit();
    } catch (err) {
      display?.stop();
      if (writable) await writable.abort().catch(() => {});
      this.state = 'idle';
      const name = err instanceof DOMException ? err.name : '';
      this.error = name === 'AbortError' || name === 'NotAllowedError'
        ? ''
        : err instanceof Error ? err.message : 'Could not start recording.';
      this.emit();
    }
  }

  /** Stops the active recording and saves the video file. */
  async stop(): Promise<void> {
    const take = this.take;
    if (!take || this.state === 'idle' || this.state === 'saving') return;

    if (this.state === 'recording') take.accumulatedMs += Math.max(0, performance.now() - take.runStartedAt);
    this.state = 'saving';
    clearInterval(this.tickTimer);
    this.tickTimer = 0;
    this.emit();

    const durationSec = take.accumulatedMs / 1000;
    await new Promise<void>((resolve) => {
      take.mediaRecorder.onstop = () => resolve();
      try {
        if (take.mediaRecorder.state !== 'inactive') take.mediaRecorder.stop();
        else resolve();
      } catch {
        resolve();
      }
    });
    await take.writeChain;

    try {
      if (take.writable) {
        await take.writable.close();
      } else if (take.chunks.length > 0) {
        const type = take.format.mimeType || (take.format.ext === 'mp4' ? 'video/mp4' : 'video/webm');
        let blob: Blob;
        if (take.format.ext === 'mp4') {
          const raw = new Uint8Array(await new Blob(take.chunks).arrayBuffer());
          const tagged = injectMp4Metadata(raw, take.meta);
          blob = new Blob([tagged.slice().buffer], { type });
        } else {
          blob = new Blob(take.chunks, { type });
        }
        take.bytes = blob.size;
        triggerDownload(blob, take.filename);
      }
      if (take.bytes > 0) {
        this.lastSaved = {
          filename: take.filename,
          bytes: take.bytes,
          durationSec,
          width: take.width,
          height: take.height,
          formatLabel: take.format.label,
          streamed: take.streamed,
        };
      }
    } catch (err) {
      this.error = err instanceof Error ? err.message : 'Failed to save recording.';
    } finally {
      this.cleanup();
      this.state = 'idle';
      this.emit();
    }
  }

  /** Call immediately after `renderer.render(...)` in main.ts so the WebGL2 drawing buffer is still valid. */
  onGameFrame(now: number): void {
    if (this.state !== 'recording' || this.menuOpen) return;
    this.drawFrame(now, false);
  }

  private drawFrame(now: number, force: boolean): void {
    const take = this.take;
    if (!take) return;
    if (take.source === 'screen') {
      const v = take.display?.video;
      if (!v || v.readyState < 2) return;
      take.compositor.draw(v, v.videoWidth, v.videoHeight, now, force);
    } else {
      const c = this.deps.canvas;
      take.compositor.draw(c, c.width, c.height, now, force);
    }
  }

  private pauseInternal(): void {
    const take = this.take;
    if (!take) return;
    take.accumulatedMs += Math.max(0, performance.now() - take.runStartedAt);
    this.state = 'paused';
    if (take.audioTrack) take.audioTrack.enabled = false;
    try {
      if (take.mediaRecorder.state === 'recording') take.mediaRecorder.pause();
    } catch {
      // Skipping frames still keeps the menu out of the video.
    }
    this.emit();
  }

  private resumeInternal(): void {
    const take = this.take;
    if (!take) return;
    if (take.audioTrack) take.audioTrack.enabled = true;
    try {
      if (take.mediaRecorder.state === 'paused') take.mediaRecorder.resume();
    } catch {
      // Ignore if resume isn't needed.
    }
    take.runStartedAt = performance.now();
    take.compositor.resetPace();
    this.state = 'recording';
    this.drawFrame(performance.now(), true);
    this.emit();
  }

  private onChunk(take: ActiveTake, chunk: Blob): void {
    if (!chunk || chunk.size === 0) return;
    take.bytes += chunk.size;
    if (take.writable) {
      const target = take.writable;
      const patcher = take.streamPatcher;
      take.writeChain = take.writeChain
        .then(async () => {
          if (!patcher) return target.write(chunk);
          const out = patcher.process(new Uint8Array(await chunk.arrayBuffer()));
          return target.write(out.slice().buffer);
        })
        .catch(() => {
          this.error = 'Disk write failed; recording stopped.';
          void this.stop();
        });
    } else {
      take.chunks.push(chunk);
      if (take.bytes >= MEMORY_MAX_BYTES && this.isActive) {
        this.error = `Stopped at ${formatBytes(take.bytes)} to protect browser memory. Enable "Stream directly to file" for longer sessions.`;
        void this.stop();
      }
    }
  }

  private cleanup(): void {
    clearInterval(this.tickTimer);
    this.tickTimer = 0;
    const take = this.take;
    this.take = null;
    if (!take) return;
    take.compositor.stop();
    take.display?.stop();
    take.audioTap?.release();
  }
}
