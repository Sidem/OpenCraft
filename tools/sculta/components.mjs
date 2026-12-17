// Shared TekBloom palette and parametric component vocabulary. Sculta coordinates: Z up.
import {readFileSync} from 'node:fs';
/** An authored Sculta source in families/, e.g. read('smelter') for families/smelter.sculta. */
export const read = name => readFileSync(new URL('./families/'+name+'.sculta', import.meta.url), 'utf8');
/** Join recipe statements, skipping empty and false parts. */
export const join = (...parts) => parts.flat(Infinity).filter(Boolean).join('\n');
export const palette = {
  enamel: [0.95, 0.90, 0.81], petrol: [0.10, 0.24, 0.26],
  copper: [0.71, 0.47, 0.26], steel: [0.43, 0.50, 0.49],
  graphite: [0.16, 0.20, 0.20], marigold: [1, 0.72, 0.24],
  turquoise: [0.18, 0.73, 0.72], porcelain: [0.84, 0.93, 0.89],
};
export const mk = [
  {name:'Foundry', metal:'copper', signal:'marigold', ribs:2, segments:12},
  {name:'Reinforced', metal:'steel', signal:'marigold', ribs:3, segments:12},
  {name:'Electrified', metal:'steel', signal:'turquoise', ribs:4, segments:12},
  {name:'Precision', metal:'petrol', signal:'turquoise', ribs:5, segments:16},
  {name:'Bloom', metal:'porcelain', signal:'turquoise', ribs:6, segments:16},
];
const tuple = a => '('+a.map(v=>+v.toFixed(5)).join(',')+')';
const material = key => ' | mat("'+key+'",color='+tuple(palette[key])+')';
export function box(name, size, at, mat, bevel=0) {
  return name+' = box'+tuple(size)+(bevel?' | bevel(vertical,'+bevel+')':'')+' | move'+tuple(at)+material(mat);
}
export function cyl(name, r, h, at, mat, seg=12, axis='z') {
  return name+' = cyl('+r+','+h+',segs='+seg+',axis='+axis+') | move'+tuple(at)+material(mat);
}
export function pipe(name, r, inner, h, at, mat, seg=12) {
  return name+' = pipe('+r+','+inner+','+h+',segs='+seg+') | move'+tuple(at)+material(mat);
}
export function repeat(count, fn) { return Array.from({length:count}, (_,i)=>fn(i)); }
export function omit(source, names) {
  return source.split(/\r?\n/).filter(line=>!names.includes(line.split(' = ')[0])).join('\n');
}
