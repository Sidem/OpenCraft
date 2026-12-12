// One dial of the sensor panel (ui/sensor-panel.ts): a name, a slider and its value. Styles are sensor-panel.css.

import { h } from './dom';

export interface Dial {
  row: HTMLElement;
  name: HTMLElement;
  slider: HTMLInputElement;
  value: HTMLElement;
}

export function makeDial(onInput: (value: number) => void): Dial {
  const slider = h('input', 'lg-slider');
  slider.type = 'range';
  slider.addEventListener('input', () => onInput(Number(slider.value)));
  const dial = { row: h('div', 'lg-dial-row'), name: h('span', 'lg-dial-name'), slider, value: h('span', 'lg-dial-val') };
  dial.row.append(dial.name, slider, dial.value);
  return dial;
}

/** Shows `value` on a dial from `range[0]` to `range[1]` (the same twice: the dial is hidden); `zero` stands for 0. */
export function setDial(d: Dial, name: string, range: number[], value: number, unit: string, zero?: string): void {
  d.row.classList.toggle('hidden', range[0] === range[1]);
  d.name.textContent = name;
  d.slider.min = String(range[0]);
  d.slider.max = String(range[1]);
  d.slider.value = String(value);
  d.slider.setAttribute('aria-label', name);
  d.value.textContent = value === 0 && zero ? zero : `${value}${unit}`;
}
