// Reproducible, real simulation saves: five rows, one row per Mk.
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import assert from 'node:assert/strict';
import {initSync,Game} from '../../web/src/wasm/engine.js';
initSync({module:readFileSync(new URL('../../web/src/wasm/engine_bg.wasm',import.meta.url))});
const research=process.argv.includes('--research');
const g=research?new Game(42,4):Game.new_creative(42,4);
const y=141, rows=Array.from({length:5},(_,t)=>({t,z:-6*t}));
const families=[[-5,'Smelter'],[0,'Assembler'],[5,'Research Center']];
for(let i=0;i<10000&&!g.ready();i++){g.update(1/60);g.begin_work();while(g.work_step()){}while(g.next_event()){}}
assert(g.ready(),'World did not load');
const block=name=>{for(let i=0;i<g.block_count();i++)if(g.block_name(i).toLowerCase()===name.toLowerCase())return i;throw Error('Block '+name);};
const catalog=Game.new_creative(42,4), items=[...catalog.creative_items()];
const item=name=>{const id=items.find(i=>g.item_name(i).toLowerCase()===name.toLowerCase());assert(id!==undefined,'Missing item '+name);return id;};
const place=(x,z,name,yy=y)=>{g.place_at(x,yy,z,block(name),0);assert.equal(g.block_at(x,yy,z),block(name),'Placement '+name+' '+x+','+z);};
g.fill_blocks(-15,y-1,-31,17,y-1,12,block('Concrete'));
g.skip_time(((0.45-g.time_of_day()+1)%1)*g.day_seconds());
const coal=item('Charcoal');
// Use a long finite topic, with all earlier research unlocked in the normal review world.
let topic;
if(research){
  topic=Array.from({length:g.tech_count()},(_,i)=>i).find(i=>g.tech_name(i)==='Space Elevator');
  assert(topic!==undefined && g.prepare_scene_research(topic),'Cannot prepare live research topic');
  console.log('Researching',g.tech_name(topic));
}
const stock = (x,z,name,t) => {
  const r=g.machine_recipes(block(name))[0], a=g.machine_recipe_inputs(r);
  for(let i=0;i<a.length;i+=2)g.stock_at(x,y,z,a[i],1000);
  if(x===-5&&t<2)g.stock_at(x,y,z,coal,1000);
};
for(const {t,z} of rows){
  for(const [x,name] of families){
    const id=t===0?item(name):item(name+' Mk'+(t+1));
    g.place_item_at(x,y,z,id,0);
    assert.equal(g.block_at(x,y,z),block(name));
    assert(g.machine_name(x,y,z).includes('Mk'+(t+1)),g.machine_name(x,y,z));
    place(x-1,z+2,'Sign');
    g.edit_sign(x-1,y,z+2,name.replace(' ','\n')+'\nMk'+(t+1),0x17343b,0xf2e6cf);
    if(x===5)continue;
    const r=g.machine_recipes(block(name))[0];
    g.set_machine_recipe(x,y,z,r);g.run_ticks(1);

  }
  // Independent per-row grid: poles within reach of all three machines and stacked generation.
  for(const x of [-7,-2,3,8])place(x,z-2,'Power Pole');
  for(const x of [-7,-2,3])g.connect_at(x,y,z-2,x+5,y,z-2);
  for(const [x,p] of [[-5,-7],[0,-2],[5,3]])g.connect_at(p,y,z-2,x,y,z);
  for(const x of [-7,-2,3,8]){
    place(x,z-4,'Coal Generator');
    g.stock_at(x,y,z-4,coal,100);
    g.connect_at(x,y,z-2,x,y,z-4);
  }
}
// Stock only after construction is complete: fast Mk5 machines must not exhaust inputs while building.
for(const {t,z} of rows){
  for(const [x,name] of families)if(x!==5)stock(x,z,name,t);
  if(research)for(const id of g.tech_packs(topic))g.stock_at(5,y,z,id,1000);
}
if(!research)g.toggle_fly();
g.teleport(0.5,y+(research?0.04:3.3),7.9);
g.set_look(0,-0.23);g.run_ticks(4);
for(const {t,z} of rows){
  const statuses=families.map(([x])=>g.machine_status(x,y,z));
  console.log('Mk'+(t+1),statuses);
  assert(statuses[0].startsWith('Smelting')&&statuses[1].startsWith('Assembling'),'Inactive production Mk'+(t+1));
  if(research)assert(statuses[2].startsWith('Researching'),'Inactive research Mk'+(t+1));
}
const bytes=g.save(), back=Game.load(bytes,4);
for(const {t,z} of rows)for(const [x,name] of families)
  assert(back.machine_name(x,y,z).includes('Mk'+(t+1)),name+' round trip');
mkdirSync('artifacts/sculta',{recursive:true});
writeFileSync('artifacts/sculta/TekBloom-Mk-'+(research?'Research':'Gallery')+'.ocworld',gzipSync(bytes));
console.log('Gallery saved');

