// Reload and verify the actual static/dynamic mesh records emitted by the renderer.
import fs from 'node:fs';
import zlib from 'node:zlib';
import assert from 'node:assert/strict';
import {initSync,Game} from '../../web/src/wasm/engine.js';
import {recipes} from './families.mjs';
const w=initSync({module:fs.readFileSync('web/src/wasm/engine_bg.wasm')});
for(const name of ['Research','Gallery']){
  const g=Game.load(zlib.gunzipSync(fs.readFileSync('artifacts/sculta/TekBloom-Mk-'+name+'.ocworld')),4);
  const staticIds=new Set(), dynamicIds=new Set(), pitch=new Map();
  function collect(ptr,count,ids,poses=false){
    const v=new Uint32Array(w.memory.buffer,ptr,count*8);
    for(let n=6;n<v.length;n+=8)if(v[n]&0x40000000){
      const id=(v[n]>>>20)&1023;ids.add(id);
      if(poses){let values=pitch.get(id);if(!values)pitch.set(id,values=new Set());values.add(v[n-1]&8191);}
    }
  }
  for(let t=0;t<5;t++)for(const [x,family] of [[-5,'Smelter'],[0,'Assembler'],[5,'Research Center']])
    assert.equal(g.machine_name(x,141,-6*t),family+' Mk'+(t+1));
  for(let i=0;i<120;i++){
    g.update(1/60);g.begin_work();while(g.work_step()){}while(g.next_event()){}
    while(g.next_static_box_event())collect(g.static_box_ptr(),g.static_box_count(),staticIds);
    collect(g.instance_ptr(),g.instance_count(),dynamicIds,true);
  }
  const stat=recipes.filter(a=>['smelter','assembler','center'].includes(a.family));
  const dyn=recipes.filter(a=>!stat.includes(a));
  for(const a of stat)assert(staticIds.has(a.id),'Missing static '+a.name);
  for(const a of dyn)assert(dynamicIds.has(a.id),'Missing dynamic '+a.name);
  if(name==='Research')for(const a of recipes.filter(a=>a.family==='shutter'))assert(pitch.get(a.id).size>1,'Inactive '+a.name);
  console.log(name,staticIds.size+' static mesh IDs',dynamicIds.size+' animated mesh IDs, all 15 Mk names verified');
  g.free();
}
