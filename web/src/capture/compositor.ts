// Offscreen video compositor and file/display capture helpers for capture/recorder.ts.
// Keeps the offscreen 2D canvas, aspect-preserving frame blit, bottom-right itch.io watermark,
// getDisplayMedia stream acquisition, File System Access save picker, and Blob download isolated
// so GameRecorder stays focused on recording state and MediaRecorder lifecycle.

import { drawWatermark } from './watermark';

export interface SavePickerWindow extends Window {
  showSaveFilePicker?: (opts: {
    suggestedName: string;
    types: { description: string; accept: Record<string, string[]> }[];
  }) => Promise<{ createWritable: () => Promise<FileSystemWritableFileStream> }>;
}

interface CaptureTrack extends MediaStreamTrack {
  requestFrame?: () => void;
}

interface DisplayMediaOptions extends DisplayMediaStreamOptions {
  preferCurrentTab?: boolean;
  selfBrowserSurface?: 'include' | 'exclude';
}

export interface DisplayCapture {
  stream: MediaStream;
  video: HTMLVideoElement;
  stop: () => void;
}

/** Acquires a tab/screen video stream via getDisplayMedia and binds it to an off-DOM video element. */
export async function openDisplayCapture(fps: number, onEnded: () => void): Promise<DisplayCapture> {
  if (typeof navigator.mediaDevices?.getDisplayMedia !== 'function') {
    throw new Error('Full-screen capture is not supported in this browser.');
  }
  const opts: DisplayMediaOptions = {
    video: { displaySurface: 'browser', frameRate: { ideal: fps, max: fps } },
    audio: false,
    preferCurrentTab: true,
    selfBrowserSurface: 'include',
  };
  const stream = await navigator.mediaDevices.getDisplayMedia(opts);
  const vTrack = stream.getVideoTracks()[0];
  if (!vTrack) {
    for (const t of stream.getTracks()) t.stop();
    throw new Error('No video track was shared.');
  }
  const video = document.createElement('video');
  video.muted = true;
  video.playsInline = true;
  video.srcObject = stream;
  await video.play();
  vTrack.onended = onEnded;
  return {
    stream,
    video,
    stop: () => {
      for (const t of stream.getTracks()) t.stop();
      video.pause();
      video.srcObject = null;
    },
  };
}

/** Opens a direct-to-disk writable file stream using the File System Access API (Chromium). */
export async function openSaveWritable(filename: string, ext: 'mp4' | 'webm'): Promise<FileSystemWritableFileStream> {
  const picker = (window as SavePickerWindow).showSaveFilePicker;
  if (!picker) throw new Error('Direct file streaming is not supported in this browser.');
  const mimeBase = ext === 'mp4' ? 'video/mp4' : 'video/webm';
  const handle = await picker({
    suggestedName: filename,
    types: [{ description: `${ext.toUpperCase()} video`, accept: { [mimeBase]: [`.${ext}`] } }],
  });
  return handle.createWritable();
}

/** Triggers a standard browser file download for a buffered recording Blob. */
export function triggerDownload(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  a.style.display = 'none';
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

/** Off-DOM 2D canvas that scales each frame to locked dimensions, stamps the watermark, and feeds MediaRecorder. */
export class FrameCompositor {
  readonly canvas: HTMLCanvasElement;
  readonly stream: MediaStream;
  private readonly ctx: CanvasRenderingContext2D;
  private readonly track: CaptureTrack | null;
  private readonly manualFrames: boolean;
  private lastDrawAt = -Infinity;

  constructor(width: number, height: number, private readonly fps: number) {
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext('2d', { alpha: false });
    if (!ctx) throw new Error('Could not create recording canvas.');

    // Prefer manual frame pushing (`captureStream(0)` + `requestFrame`) so paused states emit zero frames.
    const probe = canvas.captureStream(0);
    const probeTrack = probe.getVideoTracks()[0] as CaptureTrack | undefined;
    if (probeTrack && typeof probeTrack.requestFrame === 'function') {
      this.stream = probe;
      this.track = probeTrack;
      this.manualFrames = true;
    } else {
      probeTrack?.stop();
      this.stream = canvas.captureStream(fps);
      this.track = (this.stream.getVideoTracks()[0] as CaptureTrack | undefined) ?? null;
      this.manualFrames = false;
    }
    this.canvas = canvas;
    this.ctx = ctx;
  }

  resetPace(): void {
    this.lastDrawAt = -Infinity;
  }

  draw(src: HTMLCanvasElement | HTMLVideoElement, sw: number, sh: number, now: number, force: boolean): boolean {
    if (!sw || !sh) return false;
    const interval = 1000 / this.fps;
    if (!force && now - this.lastDrawAt < interval * 0.92) return false;

    const w = this.canvas.width;
    const h = this.canvas.height;
    const scale = Math.min(w / sw, h / sh);
    const dw = Math.round(sw * scale);
    const dh = Math.round(sh * scale);
    const dx = Math.floor((w - dw) / 2);
    const dy = Math.floor((h - dh) / 2);

    if (dx > 0 || dy > 0) {
      this.ctx.fillStyle = '#000';
      this.ctx.fillRect(0, 0, w, h);
    }
    this.ctx.drawImage(src, dx, dy, dw, dh);
    drawWatermark(this.ctx, w, h);
    if (this.manualFrames) this.track?.requestFrame?.();
    this.lastDrawAt = now;
    return true;
  }

  stop(): void {
    for (const t of this.stream.getTracks()) t.stop();
  }
}
