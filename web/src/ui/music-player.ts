// Music player component embedded on the Sound page (ui/sound-panel.ts): shows the current track, playback progress
// with scrub bar, Prev / Play-Pause / Next / Repeat controls, automatic mode buttons (region & time, always calm,
// always adventurous) vs manual track lock, and the full clickable library of pieces (audio/music-pieces.ts).
// To extend: tracks come from `PIECES`, modes from `MODES`; nothing is mirrored here.

import './music-player.css';
import { MODES } from '../audio/music';
import { CONTEXT_LABELS, PIECES, type Piece } from '../audio/music-pieces';
import type { SoundSystem } from '../audio/sound';
import { button, h } from './dom';

const MANUAL_HELP = 'Plays the song you picked without switching when you change biomes or time of day.';

function fmtTrackTime(sec: number): string {
  if (!Number.isFinite(sec) || sec <= 0) return '0:00';
  const total = Math.floor(sec);
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, '0')}`;
}

function pieceTag(piece: Piece): string {
  const ctx = piece.contexts.find((c) => c !== 'any');
  const place = ctx ? CONTEXT_LABELS[ctx] : 'Anywhere';
  return `${place} · ${piece.mood === 'calm' ? 'Calm' : 'Lively'}`;
}

export class MusicPlayer {
  readonly el = h('div', 'mplay');

  constructor(sound: SoundSystem) {
    const music = sound.music;

    // ---- Now Playing header + transport + progress bar
    const nowCard = h('div', 'mplay-now');
    const note = h('div', 'mplay-disc', '♪');
    const meta = h('div', 'mplay-meta');
    const title = h('div', 'mplay-title');
    const sub = h('div', 'mplay-sub');
    meta.append(title, sub);

    const transport = h('div', 'mplay-transport');
    const prevBtn = button('mplay-btn', '⏮', () => {
      sound.unlock();
      music.stepTrack(-1);
    });
    prevBtn.title = 'Previous song';
    const playBtn = button('mplay-btn mplay-play', '▶', () => {
      sound.unlock();
      music.togglePause();
    });
    playBtn.title = 'Play or pause';
    const nextBtn = button('mplay-btn', '⏭', () => {
      sound.unlock();
      music.stepTrack(1);
    });
    nextBtn.title = 'Next song';
    const repeatBtn = button('mplay-btn', '↻', () => {
      sound.unlock();
      music.setRepeat(!music.settings.repeat);
    });
    repeatBtn.title = 'Repeat current song (in manual mode)';
    transport.append(prevBtn, playBtn, nextBtn, repeatBtn);

    const topRow = h('div', 'mplay-top');
    topRow.append(note, meta, transport);

    const progRow = h('div', 'mplay-progress');
    const elapsed = h('span', 'mplay-time', '0:00');
    const track = h('div', 'mplay-bar');
    const fill = h('div', 'mplay-fill');
    track.append(fill);
    const total = h('span', 'mplay-time', '0:00');
    track.addEventListener('pointerdown', (e) => {
      const rect = track.getBoundingClientRect();
      if (rect.width <= 0) return;
      music.seek((e.clientX - rect.left) / rect.width);
      drawProgress();
    });
    progRow.append(elapsed, track, total);
    nowCard.append(topRow, progRow);

    // ---- Mode strip (Auto: Region & time / Calm / Adventurous + Manual)
    const modeRow = h('div', 'mplay-modes');
    const modeBtns = MODES.map((m) =>
      button('secondary-btn', m.label, () => {
        sound.unlock();
        music.setMode(m.id);
      }),
    );
    const manualBtn = button('secondary-btn', 'Manual', () => {
      sound.unlock();
      music.setAuto(false);
    });
    modeRow.append(...modeBtns, manualBtn);
    const help = h('p', 'mplay-help');

    // ---- Track list
    const list = h('div', 'mplay-list');
    const rows = PIECES.map((piece) => {
      const item = button('mplay-track', '', () => {
        sound.unlock();
        music.playTrack(piece.id);
      });
      const dot = h('span', 'mplay-eq', '♪');
      const name = h('span', 'mplay-tname', piece.label);
      const tag = h('span', 'mplay-ttag', pieceTag(piece));
      item.append(dot, name, tag);
      list.append(item);
      return { piece, item };
    });

    const drawProgress = () => {
      const cur = music.currentTime;
      const dur = music.duration;
      elapsed.textContent = fmtTrackTime(cur);
      total.textContent = dur > 0 ? fmtTrackTime(dur) : '--:--';
      fill.style.width = dur > 0 ? `${Math.min(100, (cur / dur) * 100).toFixed(1)}%` : '0%';
    };

    const draw = () => {
      const piece = music.currentPiece;
      const playing = music.isPlaying;
      const auto = music.settings.auto;
      const mode = music.settings.mode;
      const modeLabel = MODES.find((m) => m.id === mode)?.label ?? 'Auto';

      note.classList.toggle('playing', playing);
      title.textContent = piece ? piece.label : music.audible ? 'Quiet between pieces' : 'Music muted';
      if (piece) {
        const badge = auto ? `${modeLabel} · ${music.contextLabel}` : music.settings.repeat ? 'Manual · Loop' : 'Manual · Playlist';
        sub.textContent = music.isPaused ? `Paused · ${badge}` : badge;
      } else {
        sub.textContent = auto ? `Waiting for ${music.contextLabel}` : 'Click a song or Play to listen';
      }

      playBtn.textContent = playing ? '⏸' : '▶';
      repeatBtn.classList.toggle('active', music.settings.repeat);

      modeBtns.forEach((b, i) => b.classList.toggle('active', auto && MODES[i].id === mode));
      manualBtn.classList.toggle('active', !auto);
      help.textContent = auto ? (MODES.find((m) => m.id === mode)?.help ?? '') : MANUAL_HELP;

      const curId = piece?.id ?? null;
      for (const r of rows) {
        r.item.classList.toggle('active', r.piece.id === curId);
        r.item.classList.toggle('playing', r.piece.id === curId && playing);
      }
      drawProgress();
    };

    sound.subscribe(draw);
    draw();
    // Refresh the progress bar lightly while the Sound page is visible.
    window.setInterval(() => {
      if (this.el.offsetParent !== null) drawProgress();
    }, 500);

    this.el.append(nowCard, modeRow, help, list);
  }
}
