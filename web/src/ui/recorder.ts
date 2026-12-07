// Settings -> Record page (`#record-settings` in index.html): capture mode, resolution, frame rate, quality
// presets, custom bitrate, audio toggle, format/streaming options, and live file-size/performance estimates.
// This UI lives solely inside the pause/settings menu, which pauses capture before opening so no recording UI
// is ever captured in any recording mode.

import './recorder.css';
import type { GameRecorder } from '../capture/recorder';
import {
  AUDIO_KBPS_OPTIONS,
  FORMAT_OPTIONS,
  FPS_OPTIONS,
  PRESETS,
  RESOLUTIONS,
  WATERMARK_URL,
  formatBytes,
  formatDuration,
  formatMb,
  type AudioKbps,
  type CaptureSource,
  type FormatPreference,
  type FpsOption,
  type QualityPresetId,
  type ResolutionCap,
} from '../capture/settings';
import { button, h } from './dom';

const SOURCES: readonly { id: CaptureSource; label: string; help: string }[] = [
  { id: 'world', label: 'World only', help: 'Clean 3D view, instant start, no browser prompt.' },
  { id: 'screen', label: 'Full game (HUD)', help: 'Includes hotbar, minimap & panels. Asks tab permission once.' },
];

export class RecorderPanel {
  readonly el = h('div', 'rec');

  private readonly actionBtn: HTMLButtonElement;
  private readonly liveMeta = h('div', 'rec-live-meta');
  private readonly banner = h('div', 'rec-banner hidden');

  private readonly estOut = h('strong', 'rec-stat-val');
  private readonly estSize = h('strong', 'rec-stat-val');
  private readonly estSizeSub = h('span', 'rec-stat-sub');
  private readonly estFormat = h('strong', 'rec-stat-val');
  private readonly estFormatSub = h('span', 'rec-stat-sub');
  private readonly estLoad = h('strong', 'rec-stat-val');
  private readonly estLoadSub = h('span', 'rec-stat-sub');
  private readonly estNote = h('p', 'rec-note');

  private readonly controlsEl = h('div', 'rec-controls');
  private readonly syncs: (() => void)[] = [];

  constructor(private readonly recorder: GameRecorder) {
    const store = recorder.store;

    // ---- Top action bar (Start / Stop & Save)
    const bar = h('div', 'rec-bar');
    this.actionBtn = button('rec-primary', 'Start recording', () => {
      void this.recorder.toggle();
    });
    const barRight = h('div', 'rec-bar-info');
    barRight.append(this.liveMeta);
    bar.append(this.actionBtn, barRight);

    // ---- Live estimate grid
    const estGrid = h('div', 'rec-stats');
    const stat = (title: string, val: HTMLElement, sub?: HTMLElement) => {
      const box = h('div', 'rec-stat');
      box.append(h('span', 'rec-stat-label', title), val);
      if (sub) box.append(sub);
      return box;
    };
    estGrid.append(
      stat('Output', this.estOut),
      stat('Est. file size', this.estSize, this.estSizeSub),
      stat('Bitrate & format', this.estFormat, this.estFormatSub),
      stat('Performance', this.estLoad, this.estLoadSub),
    );

    // ---- Optional clip title (written to MP4 metadata as `OpenCraft - <title>` and filename)
    const titleGroup = h('div', 'rec-field');
    const titleRow = h('div', 'rec-title-row');
    const titlePrefix = h('span', 'rec-title-prefix', 'OpenCraft -');
    const titleInput = h('input', 'rec-input');
    titleInput.type = 'text';
    titleInput.maxLength = 80;
    titleInput.placeholder = 'Optional clip title (e.g. Iron smelting line)';
    titleInput.addEventListener('input', () => store.update({ title: titleInput.value }));
    titleRow.append(titlePrefix, titleInput);
    titleGroup.append(
      h('span', 'rec-label', 'Video title'),
      titleRow,
      h('span', 'rec-field-help', 'Saved into the MP4 title metadata and filename. Leave blank for "OpenCraft".'),
    );
    this.syncs.push(() => {
      if (document.activeElement !== titleInput) titleInput.value = store.settings.title;
    });

    // ---- Source selector (World only vs Full game with HUD)
    const srcGroup = h('div', 'rec-field');
    const srcHelp = h('span', 'rec-field-help');
    const srcRow = h('div', 'rec-btn-row');
    const srcBtns = SOURCES.map((src) => {
      const b = button('secondary-btn', src.label, () => store.update({ source: src.id }));
      if (src.id === 'screen' && !recorder.supportsScreenCapture) {
        b.disabled = true;
        b.title = 'Not supported in this browser';
      }
      return b;
    });
    srcRow.append(...srcBtns);
    srcGroup.append(h('span', 'rec-label', 'Capture'), srcRow, srcHelp);
    this.syncs.push(() => {
      const cur = store.settings.source;
      srcBtns.forEach((b, i) => b.classList.toggle('active', SOURCES[i].id === cur));
      srcHelp.textContent = SOURCES.find((x) => x.id === cur)?.help ?? '';
    });

    // ---- Resolution & FPS
    const resRow = this.segRow<ResolutionCap>(
      'Resolution',
      RESOLUTIONS,
      () => store.settings.resolution,
      (resolution) => store.update({ resolution }),
    );
    const fpsRow = this.segRow<FpsOption>(
      'Frame rate',
      FPS_OPTIONS.map((f) => ({ id: f, label: `${f} fps` })),
      () => store.settings.fps,
      (fps) => store.update({ fps }),
    );
    const videoGrid = h('div', 'rec-two-col');
    videoGrid.append(resRow, fpsRow);

    // ---- Quality preset + custom bitrate slider
    const presetGroup = h('div', 'rec-field');
    const presetHelp = h('span', 'rec-field-help');
    const presetRow = h('div', 'rec-btn-row');
    const allPresets: { id: QualityPresetId; label: string; hint: string }[] = [
      ...PRESETS.map((p) => ({ id: p.id, label: p.label, hint: p.hint })),
      { id: 'custom', label: 'Custom', hint: 'Set an exact target bitrate below.' },
    ];
    const presetBtns = allPresets.map((p) =>
      button('secondary-btn', p.label, () => {
        if (p.id === 'custom') {
          const cur = this.recorder.estimate().videoMbps;
          store.update({ preset: 'custom', videoMbps: cur });
        } else {
          store.update({ preset: p.id });
        }
      }),
    );
    presetRow.append(...presetBtns);

    const bitrateWrap = h('label', 'rec-slider-row');
    const bitrateVal = h('span', 'rec-slider-val');
    const bitrateRange = h('input');
    bitrateRange.type = 'range';
    bitrateRange.min = '1';
    bitrateRange.max = '35';
    bitrateRange.step = '0.5';
    bitrateRange.addEventListener('input', () => {
      store.update({ preset: 'custom', videoMbps: Number(bitrateRange.value) });
    });
    bitrateWrap.append(h('span', '', 'Target video bitrate'), bitrateRange, bitrateVal);
    presetGroup.append(h('span', 'rec-label', 'Quality'), presetRow, presetHelp, bitrateWrap);
    this.syncs.push(() => {
      const cur = store.settings.preset;
      presetBtns.forEach((b, i) => b.classList.toggle('active', allPresets[i].id === cur));
      presetHelp.textContent = allPresets.find((p) => p.id === cur)?.hint ?? '';
      const mbps = this.recorder.estimate().videoMbps;
      bitrateRange.value = String(mbps);
      bitrateVal.textContent = `${mbps.toFixed(1)} Mbps`;
    });

    // ---- Audio controls
    const audioGroup = h('div', 'rec-field');
    const audioTop = h('label', 'rec-check');
    const audioBox = h('input');
    audioBox.type = 'checkbox';
    audioBox.addEventListener('change', () => store.update({ includeAudio: audioBox.checked }));
    audioTop.append(audioBox, 'Record game audio (effects, music, ambience & factory beat)');
    const audioRow = h('div', 'rec-btn-row');
    const audioBtns = AUDIO_KBPS_OPTIONS.map((kbps) =>
      button('secondary-btn', `${kbps} kbps`, () => store.update({ audioKbps: kbps as AudioKbps })),
    );
    audioRow.append(...audioBtns);
    audioGroup.append(audioTop, audioRow);
    this.syncs.push(() => {
      const on = store.settings.includeAudio;
      audioBox.checked = on;
      audioRow.classList.toggle('rec-dim', !on);
      audioBtns.forEach((b, i) => {
        b.classList.toggle('active', AUDIO_KBPS_OPTIONS[i] === store.settings.audioKbps);
        b.disabled = !on || this.recorder.isActive;
      });
    });

    // ---- Format & file streaming
    const fmtRow = this.segRow<FormatPreference>(
      'Format',
      FORMAT_OPTIONS,
      () => store.settings.format,
      (format) => store.update({ format }),
    );
    const extraRow = h('div', 'rec-footer');
    if (recorder.supportsFileStreaming) {
      const streamLbl = h('label', 'rec-check');
      const streamBox = h('input');
      streamBox.type = 'checkbox';
      streamBox.addEventListener('change', () => store.update({ streamToFile: streamBox.checked }));
      streamLbl.append(streamBox, 'Stream directly to file (best for long recordings)');
      extraRow.append(streamLbl);
      this.syncs.push(() => {
        streamBox.checked = store.settings.streamToFile;
      });
    }
    const resetBtn = button('secondary-btn rec-reset', 'Reset defaults', () => store.reset());
    extraRow.append(resetBtn);

    this.controlsEl.append(titleGroup, srcGroup, videoGrid, presetGroup, audioGroup, fmtRow, extraRow);

    const privacyNote = h(
      'p',
      'rec-note',
      `Recording UI never appears in the video — the browser tab shows the live timer, and opening this menu pauses capture automatically. Saved clips include a small bottom-right watermark (${WATERMARK_URL}).`,
    );

    this.el.append(bar, this.banner, estGrid, this.estNote, this.controlsEl, privacyNote);

    store.subscribe(() => this.refresh());
    recorder.subscribe(() => this.refresh());
    this.refresh();
  }

  private segRow<T extends string | number>(
    title: string,
    items: readonly { id: T; label: string }[],
    get: () => T,
    set: (v: T) => void,
  ): HTMLElement {
    const group = h('div', 'rec-field');
    const row = h('div', 'rec-btn-row');
    const btns = items.map((it) => button('secondary-btn', it.label, () => set(it.id)));
    row.append(...btns);
    group.append(h('span', 'rec-label', title), row);
    this.syncs.push(() => {
      const cur = get();
      btns.forEach((b, i) => b.classList.toggle('active', items[i].id === cur));
    });
    return group;
  }

  refresh(): void {
    const snap = this.recorder.snapshot();
    const est = this.recorder.estimate();
    const fmt = this.recorder.chosenFormat();
    const s = this.recorder.store.settings;
    const locked = this.recorder.isActive || snap.state === 'saving';

    // Action button + live status
    if (!this.recorder.isSupported) {
      this.actionBtn.textContent = 'Recording unavailable';
      this.actionBtn.disabled = true;
      this.actionBtn.classList.remove('recording');
      this.liveMeta.textContent = 'This browser does not support MediaRecorder canvas capture.';
    } else if (snap.state === 'starting') {
      this.actionBtn.textContent = 'Starting...';
      this.actionBtn.disabled = true;
      this.actionBtn.classList.remove('recording');
      this.liveMeta.textContent = s.source === 'screen' ? 'Choose this tab in the browser prompt to begin.' : 'Preparing capture...';
    } else if (snap.state === 'saving') {
      this.actionBtn.textContent = 'Saving...';
      this.actionBtn.disabled = true;
      this.actionBtn.classList.remove('recording');
      this.liveMeta.textContent = 'Finalising video file...';
    } else if (snap.state === 'recording' || snap.state === 'paused') {
      this.actionBtn.textContent = 'Stop & save (F9)';
      this.actionBtn.disabled = false;
      this.actionBtn.classList.add('recording');
      const modeText = snap.state === 'paused' ? 'Paused while menu is open · closes to resume' : 'Recording';
      this.liveMeta.textContent = `${modeText} · ${formatDuration(snap.elapsedSec)} · ${formatBytes(snap.bytes)}`;
    } else {
      this.actionBtn.textContent = 'Start recording (F9)';
      this.actionBtn.disabled = false;
      this.actionBtn.classList.remove('recording');
      this.liveMeta.textContent = 'Press F9 any time while playing to start or stop without opening the menu.';
    }

    // Banner (errors, memory warning, or last saved file)
    this.banner.className = 'rec-banner';
    if (snap.error) {
      this.banner.classList.add('rec-banner-err');
      this.banner.textContent = snap.error;
    } else if (snap.memoryWarning) {
      this.banner.classList.add('rec-banner-warn');
      this.banner.textContent = `Using ${formatBytes(snap.bytes)} of browser memory — stop soon or enable "Stream directly to file".`;
    } else if (snap.lastSaved && snap.state === 'idle') {
      this.banner.classList.add('rec-banner-ok');
      const saved = snap.lastSaved;
      const where = saved.streamed ? 'Saved to disk' : 'Downloaded';
      this.banner.textContent = `${where}: ${saved.filename} · ${formatDuration(saved.durationSec)} · ${formatBytes(saved.bytes)} (${saved.width}×${saved.height})`;
    } else {
      this.banner.classList.add('hidden');
    }

    // Upfront estimate cards
    this.estOut.textContent = `${est.width}×${est.height} · ${s.fps} fps`;
    this.estSize.textContent = `~${formatMb(est.mbPerMin)}/min`;
    this.estSizeSub.textContent = `~${formatMb(est.mbPer5Min)} / 5m · ~${formatMb(est.mbPer30Min)} / 30m`;
    this.estFormat.textContent = `${est.videoMbps.toFixed(1)} Mbps${est.audioKbps ? ` + ${est.audioKbps}k` : ''}`;
    this.estFormatSub.textContent = fmt.label;
    this.estLoad.textContent = est.loadLabel;
    this.estLoad.dataset.level = est.loadLevel;
    this.estLoadSub.textContent = est.loadHint;

    this.estNote.textContent = s.streamToFile && this.recorder.supportsFileStreaming
      ? 'Actual size varies with scene motion (VBR). Streaming directly to disk removes browser memory limits.'
      : `Actual size varies with scene motion (VBR). Buffered mode comfortably holds ~${est.ramSafeMinutes} min in memory.`;

    // Disable setting inputs while a take is active
    this.controlsEl.classList.toggle('rec-locked', locked);
    for (const el of this.controlsEl.querySelectorAll<HTMLButtonElement | HTMLInputElement>('button, input')) {
      if (el.textContent === 'Full game (HUD)' && !this.recorder.supportsScreenCapture) {
        el.disabled = true;
      } else {
        el.disabled = locked;
      }
    }
    for (const sync of this.syncs) sync();
  }
}
