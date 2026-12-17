// Shared TekBloom palette and parametric component vocabulary. Sculta coordinates: Z up.
import {readFileSync} from 'node:fs';
/** An authored Sculta source in families/, e.g. read('smelter') for families/smelter.sculta. */
export const read = name => readFileSync(new URL('./families/'+name+'.sculta', import.meta.url), 'utf8');
/** Join recipe statements, skipping empty and false parts. */
export const join = (...parts) => parts.flat(Infinity).filter(Boolean).join('\n');
/** Material names from web/src/art/mesh-palette.json, the game's runtime colours (D-080). */
export const palette = JSON.parse(readFileSync(new URL('../../web/src/art/mesh-palette.json', import.meta.url), 'utf8')).materials;
const hex = h => [1,3,5].map(i=>parseInt(h.slice(i,i+2),16)/255);
/** sRGB 0..1 colour Sculta previews a material with; tier and status materials preview as Mk1 white and working green. */
export const preview = key => {
  const m = palette[key];
  if(!m) throw new Error('Unknown material "'+key+'": add it to web/src/art/mesh-palette.json');
  return hex(m.colour ?? (m.tier ? '#F2F2F2' : '#5CE65C'));
};
// Static accents take the machine's tier colour; metals are finishes (D-080).
export const mk = [
  {name:'Foundry', metal:'copper', signal:'tier', ribs:2, segments:12},
  {name:'Reinforced', metal:'steel', signal:'tier', ribs:3, segments:12},
  {name:'Electrified', metal:'steel', signal:'tier', ribs:4, segments:12},
  {name:'Precision', metal:'petrol', signal:'tier', ribs:5, segments:16},
  {name:'Bloom', metal:'ivory', signal:'tier', ribs:6, segments:16},
];
const tuple = a => '('+a.map(v=>+v.toFixed(5)).join(',')+')';
const material = key => ' | mat("'+key+'",color='+tuple(preview(key))+')';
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
