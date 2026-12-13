// Rest in bed on screen (REST, the engine's `rest_state`): a moon pill at the top of the left HUD column and a dark night
// rim round the view while the local player lies down. Shows nothing until it matters: a dim moon with the use key where
// the player could lie down (a town house, empty-handed: a bed shows its own key in the block card), a moon with one bed
// per player, filled when they lie down, while the others are still up, and the moon lit with the speed (e.g. 8×) once
// the world runs faster. Words stay in the tooltip (the "show, don't write" rule). Look: `rest-cue.css`.

import './rest-cue.css';
import type { Game } from '../wasm/engine.js';
import { h } from './dom';

const SVG = 'http://www.w3.org/2000/svg';
const MOON = '<path d="M11 2a6.5 6.5 0 1 0 5 10.6A7 7 0 0 1 11 2z" />';
const BED = '<path d="M1 9V3M1 7h14v3M15 10V7M3 7V5.5h3V7" />';

export class RestCue {
  private readonly el = h('div', 'hidden');
  private readonly rim = h('div');
  private readonly beds = h('span', 'beds');
  private readonly label = h('span', 'speed');
  private last = '';

  constructor(private readonly game: Game) {
    this.el.id = 'rest-cue';
    this.rim.id = 'rest-rim';
    this.el.append(svg(MOON, '0 0 18 16'), this.beds, this.label);
    document.getElementById('hud')!.append(this.rim);
    document.getElementById('hud-left')!.append(this.el);
  }

  /** Once a frame: follows the engine's rest state. */
  update(): void {
    const [lying, down, players, speed, canLie, pace] = this.game.rest_state();
    const key = `${lying} ${down} ${players} ${speed} ${canLie} ${pace}`;
    if (key === this.last) return;
    this.last = key;
    const fast = speed > 1 && down > 0;
    this.el.classList.toggle('hidden', !lying && down === 0 && !canLie);
    this.el.classList.toggle('on', fast);
    this.rim.classList.toggle('on', lying === 1);
    this.label.textContent = fast ? `${speed}×` : lying || down > 0 ? '' : 'RMB';
    this.label.classList.toggle('key', !fast && !lying && down === 0);
    this.beds.replaceChildren(...(fast || players < 2 ? [] : Array.from({ length: players }, (_, i) => bed(i < down))));
    this.el.title = fast
      ? `Everyone is resting: the world runs ${speed}× as fast (this computer keeps up with ${pace}×). Move to get up.`
      : lying || down > 0
        ? `${down} of ${players} players resting. The world runs faster once everyone lies down.`
        : 'Right-click with an empty hand to lie down in this house.';
  }
}

function bed(filled: boolean): SVGElement {
  const el = svg(BED, '0 0 16 11');
  el.classList.toggle('filled', filled);
  return el;
}

function svg(inner: string, viewBox: string): SVGElement {
  const el = document.createElementNS(SVG, 'svg');
  el.setAttribute('viewBox', viewBox);
  el.setAttribute('aria-hidden', 'true');
  el.innerHTML = inner;
  return el;
}
