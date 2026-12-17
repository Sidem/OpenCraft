// Smelter: Mk1 is the authored envelope in smelter.sculta; higher tiers compose modules. Part "dial" spins on top.
import {mk, box, cyl, pipe, repeat, omit, read, join} from '../components.mjs';

export const block = 'SMELTER';
export const tiers = 5;

export function body(t) {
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
    t>=3?box('precisionCrown',[.81,.42,.12],[0,.17,.75],t===4?'ivory':'petrol',.05):'',
    t===4?join(pipe('bloomCrown',.22,.16,.07,[0,.15,.84],'tier_lamp',16),
      cyl('bloomCore',.14,.095,[0,.15,.87],'graphite',16)):'');
}

export const parts = {
  // Mechanically driven draft governor that becomes an inductive flux indicator; authored at its pivot.
  dial: {
    mesh(t) {
      const p=mk[t], r=.068+t*.007;
      return join(cyl('hub',r,.035,[0,0,0],p.metal,12),
        box('needle',[.022,r*1.6,.035],[0,0,.023],'poppy',.003),
        t>=2?pipe('rim',r+.014,r,.027,[0,0,.015],p.signal,12):'');
    },
    motion: t=>({kind:'spin', pivot:[.23,-.29,.45], rate:1.3+t*.6}),
  },
};

// The flue mouth smokes while it burns fuel; the electric tiers (Mk3 on) have no flue.
export function anchors(t) {
  return t<2?[{kind:'smoke', at:[-.26,.28,.84], size:.5}]:[];
}
