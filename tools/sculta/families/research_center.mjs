// Research Center: Mk1 envelope in research_center.sculta plus tier modules. Part "shutter" is one of four
// petal shutters hinged around the dome (research_center-shutter.sculta at Mk1).
import {mk, box, cyl, pipe, repeat, read, join} from '../components.mjs';

export const block = 'RESEARCH_CENTER';
export const tiers = 5;

export function body(t) {
  const p=mk[t], base=read('research_center');
  if(!t)return base;
  return join(base,
    pipe('collar',.75,.67,.085,[0,0,.145],p.metal,p.segments),
    repeat(4,i=>{const x=(i%2*2-1)*.76,y=(Math.floor(i/2)*2-1)*.76;return join(
      box('corner'+i,[.24,.24,.46],[x,y,-.37],p.metal,.04),
      box('cornerLamp'+i,[.12,.12,.08],[x,y,-.10],'tier_lamp',.018));}),
    t>=2?repeat(2,i=>pipe('dataRing'+i,.71+i*.045,.65+i*.045,.035,[0,0,.04+i*.07],p.signal,p.segments)):'',
    t>=3?repeat(2,i=>box('dataBank'+i,[.22,.64,.22],[(i*2-1)*.67,0,-.21],p.metal,.04)):'',
    t===4?join(pipe('bloomBase',.83,.77,.08,[0,0,-.02],'ivory',16),
      repeat(4,i=>cyl('beacon'+i,.075,.22,[(i%2*2-1)*.77,(Math.floor(i/2)*2-1)*.77,.16],'tier_lamp',12))):'');
}

export const parts = {
  shutter: {
    mesh(t) {
      if(!t)return read('research_center-shutter');
      const p=mk[t], width=.19+t*.018, tip=.15+t*.012, height=.55+t*.022;
      const section=(z,w,d)=>'('+z+', [('+(-w)+','+(-d)+'),('+w+','+(-d)+'),('+w+','+d+'),('+(-w)+','+d+')])';
      return join('shell = loft(['+section(0,.19,.07)+','+section(.24,width+.065,.10)+','+section(height,tip,.06)+']) | mat("ivory",color=(0.98431,0.94902,0.86275))',
        box('rib',[.09,.045,height-.075],[0,.107,height/2],p.metal,.009),
        cyl('hinge',.069,.38,[0,0,.035],'copper',12,'x'),
        repeat(t+1,i=>box('lumen'+i,[.11,.018,.024],[0,.135,.17+i*.055],'status_lamp',.004)));
    },
    // Four petals hinged around the dome: open and breathing while it researches, closed when idle.
    motion: t=>({kind:'hinge', pivot:[0,-.57,.28], base:.39+.019*t, amp:.035, rate:1.8+t*.25, rest:-.5,
      copies:4, stagger:.35*t}),
  },
};
