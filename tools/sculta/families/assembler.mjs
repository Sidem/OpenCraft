// Assembler: Mk1 envelope in assembler.sculta plus tier modules. Part "scan" traverses the front rail.
import {mk, box, cyl, repeat, read, join} from '../components.mjs';

export const block = 'ASSEMBLER';
export const tiers = 5;

export function body(t) {
  const p=mk[t], base=read('assembler');
  if(!t)return base;
  return join(base,
    repeat(4,i=>box('collar'+i,[.22,.22,.11],[(i%2*2-1)*.86,(Math.floor(i/2)*2-1)*.86,.52],p.metal,.03)),
    repeat(2,i=>box('sideRail'+i,[.10,1.51,.12],[(i*2-1)*.78,0,.81],p.metal,.018)),
    repeat(p.ribs,i=>box('signal'+i,[.09,.035,.065],[-.48+i*.16,-.935,.88],p.signal,.009)),
    t>=2?repeat(2,i=>join(box('servo'+i,[.25,.33,.23],[(i*2-1)*.72,0,1.02],p.metal,.04),
      cyl('servoCap'+i,.10,.045,[(i*2-1)*.72,0,1.16],p.signal,p.segments))):'',
    t>=3?repeat(2,i=>box('shield'+i,[.08,.56,.63],[(i*2-1)*.92,.52,.46],p.metal,.035)):'',
    t===4?join(box('crown',[1.54,.27,.12],[0,0,1.19],'ivory',.04),
      box('crownStrip',[1.36,.055,.03],[0,-.12,1.26],'tier_lamp')):'');
}

export const parts = {
  scan: {
    mesh(t) {
      const p=mk[t], w=.26+t*.052;
      return join(box('housing',[w,.12,.10],[0,0,0],p.metal,.025),
        box('light',[w-.06,.085,.035],[0,0,-.055],'status_lamp',.009),
        t>=3?repeat(2,i=>cyl('lens'+i,.048,.045,[(i*2-1)*w*.32,0,-.07],'poppy',12)):'');
    },
    // Sweeps along the front rail, wider and quicker per tier.
    motion: t=>({kind:'slide', pivot:[0,-.84,.80], amp:.32+t*.055, rate:1.5+t*.35}),
  },
};
