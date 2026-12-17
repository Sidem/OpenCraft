// Family recipes reuse the Mk1 authored functional envelope and compose tier-specific modules.
import {readFileSync} from 'node:fs';
import {mk, box, cyl, pipe, repeat, omit} from './components.mjs';
const read = name => readFileSync(new URL(name+'.sculta',import.meta.url),'utf8');
const join = (...parts) => parts.flat(Infinity).filter(Boolean).join('\n');
function smelter(t) {
  const p=mk[t], base=read('smelter');
  if(t===0) return base;
  return join(t>=2?omit(base,['flue','fluebase','fluelip','header','guard','vents']):base,
    repeat(2,i=>box('strap'+i,[.09,.61,.49],[(i*2-1)*.39,.10,-.01],p.metal,.018)),
    repeat(p.ribs,i=>box('vent'+i,[.033,.31,.025],[-.445,.1,-.12+i*.055],p.signal)),
    t===1?join(box('reinforcedCap',[.75,.58,.09],[0,.1,.414],'steel',.025),
      cyl('draftStack',.092,.15,[-.26,.28,.84],'graphite',12)):join(
      box('electrodeDeck',[.74,.58,.13],[0,.1,.38],p.metal,.035),
      repeat(2,i=>join(cyl('coil'+i,.105,.23,[(i*2-1)*.23,.20,.55],'graphite',p.segments),
        repeat(t+1,j=>pipe('coilBand'+i+'x'+j,.113,.085,.025,[(i*2-1)*.23,.20,.45+j*.06],p.signal,p.segments)))),
      box('bus',[.63,.15,.09],[0,.20,.68],p.metal,.025)),
    t>=3?box('precisionCrown',[.81,.42,.12],[0,.17,.75],t===4?'porcelain':'petrol',.05):'',
    t===4?join(pipe('bloomCrown',.22,.16,.07,[0,.15,.84],'turquoise',16),
      cyl('bloomCore',.14,.095,[0,.15,.87],'graphite',16)):'');
}
function assembler(t) {
  const p=mk[t], base=read('assembler');
  if(!t)return base;
  return join(base,
    repeat(4,i=>box('collar'+i,[.22,.22,.11],[(i%2*2-1)*.86,(Math.floor(i/2)*2-1)*.86,.52],p.metal,.03)),
    repeat(2,i=>box('sideRail'+i,[.10,1.51,.12],[(i*2-1)*.78,0,.81],p.metal,.018)),
    repeat(p.ribs,i=>box('signal'+i,[.09,.035,.065],[-.48+i*.16,-.935,.88],p.signal,.009)),
    t>=2?repeat(2,i=>join(box('servo'+i,[.25,.33,.23],[(i*2-1)*.72,0,1.02],p.metal,.04),
      cyl('servoCap'+i,.10,.045,[(i*2-1)*.72,0,1.16],p.signal,p.segments))):'',
    t>=3?repeat(2,i=>box('shield'+i,[.08,.56,.63],[(i*2-1)*.92,.52,.46],p.metal,.035)):'',
    t===4?join(box('crown',[1.54,.27,.12],[0,0,1.19],'porcelain',.04),
      box('crownStrip',[1.36,.055,.03],[0,-.12,1.26],'turquoise')):'');
}
function center(t) {
  const p=mk[t], base=read('center');
  if(!t)return base;
  return join(base,
    pipe('collar',.75,.67,.085,[0,0,.145],p.metal,p.segments),
    repeat(4,i=>{const x=(i%2*2-1)*.76,y=(Math.floor(i/2)*2-1)*.76;return join(
      box('corner'+i,[.24,.24,.46],[x,y,-.37],p.metal,.04),
      box('cornerLamp'+i,[.12,.12,.08],[x,y,-.10],p.signal,.018));}),
    t>=2?repeat(2,i=>pipe('dataRing'+i,.71+i*.045,.65+i*.045,.035,[0,0,.04+i*.07],p.signal,p.segments)):'',
    t>=3?repeat(2,i=>box('dataBank'+i,[.22,.64,.22],[(i*2-1)*.67,0,-.21],p.metal,.04)):'',
    t===4?join(pipe('bloomBase',.83,.77,.08,[0,0,-.02],'porcelain',16),
      repeat(4,i=>cyl('beacon'+i,.075,.22,[(i%2*2-1)*.77,(Math.floor(i/2)*2-1)*.77,.16],'turquoise',12))):'');
}
function shutter(t) {
  if(!t)return read('shutter');
  const p=mk[t], width=.19+t*.018, tip=.15+t*.012, height=.55+t*.022;
  const section=(z,w,d)=>'('+z+', [('+(-w)+','+(-d)+'),('+w+','+(-d)+'),('+w+','+d+'),('+(-w)+','+d+')])';
  return join('shell = loft(['+section(0,.19,.07)+','+section(.24,width+.065,.10)+','+section(height,tip,.06)+']) | mat("ceramic",color=(0.95,0.90,0.81))',
    box('rib',[.09,.045,height-.075],[0,.107,height/2],p.metal,.009),
    cyl('hinge',.069,.38,[0,0,.035],'copper',12,'x'),
    repeat(t+1,i=>box('lumen'+i,[.11,.018,.024],[0,.135,.17+i*.055],p.signal,.004)));
}
// Animated parts; each generated at a defined pivot, not a copied per-tier model.
function smelterDial(t) {
  const p=mk[t], r=.068+t*.007;
  return join(cyl('hub',r,.035,[0,0,0],p.metal,12),
    box('needle',[.022,r*1.6,.035],[0,0,.023],p.signal,.003),
    t>=2?pipe('rim',r+.014,r,.027,[0,0,.015],p.signal,12):'');
}
function scan(t) {
  const p=mk[t], w=.26+t*.052;
  return join(box('housing',[w,.12,.10],[0,0,0],p.metal,.025),
    box('light',[w-.06,.085,.035],[0,0,-.055],p.signal,.009),
    t>=3?repeat(2,i=>cyl('lens'+i,.048,.045,[(i*2-1)*w*.32,0,-.07],p.signal,12)):'');
}
// Explicit stable ranges retain the original Mk1 IDs. Never derive IDs from array order.
const families = [
  ['smelter',smelter,[1,5,6,7,8]], ['assembler',assembler,[2,9,10,11,12]],
  ['center',center,[3,13,14,15,16]], ['shutter',shutter,[4,17,18,19,20]],
  ['smelter_dial',smelterDial,[21,22,23,24,25]], ['assembler_scan',scan,[26,27,28,29,30]],
];
export const recipes = families.flatMap(([family,make,ids])=>ids.map((id,tier)=>({
  id, family, tier, name:family+'-mk'+(tier+1), source:make(tier),
})));
