/** Offline Sculta -> rigid game meshes. No modelling runtime ships to the browser. */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
process.chdir(root);
import {recipes, families, assignIds} from './registry.mjs';
import {loadAuthoringTool} from './runtime.mjs';
import {packMeshes} from './pack.mjs';
import {palette} from './components.mjs';
// Vertices carry a material index into this list; the pack stores the names, the game colours them (mesh-palette.json).
const materials=Object.keys(palette);
const {loadSculta} = await loadAuthoringTool();
const check = process.argv.includes('--check');
assignIds(!check);
const engine = await loadSculta();
assert.equal(new Set(recipes.map(a=>a.id)).size, recipes.length);
const dir = 'artifacts/sculta';
fs.mkdirSync(dir,{recursive:true});
const rounded = n => +n.toFixed(6);
const rust = n => Number.isInteger(rounded(n)) ? rounded(n).toFixed(1) : String(rounded(n));
function compile(bytes) {
  const b = Buffer.from(bytes);
  assert.equal(b.readUInt32LE(0),0x46546c67);
  const end = 20+b.readUInt32LE(12);
  const j = JSON.parse(b.subarray(20,end));
  const bin = b.subarray(end+8);
  function accessor(id) {
    const a=j.accessors[id], v=j.bufferViews[a.bufferView];
    const arity=a.type==='VEC3'?3:1;
    const size={5126:4,5125:4,5123:2,5121:1}[a.componentType];
    assert(size && !a.sparse && !a.normalized);
    return i=>Array.from({length:arity},(_,k)=>{
      const o=(v.byteOffset??0)+(a.byteOffset??0)+i*(v.byteStride??size*arity)+size*k;
      return a.componentType===5126?bin.readFloatLE(o):size===4?bin.readUInt32LE(o):size===2?bin.readUInt16LE(o):bin.readUInt8(o);
    });
  }
  const vertices=[];
  const lo=[Infinity,Infinity,Infinity], hi=[-Infinity,-Infinity,-Infinity];
  for (const n of j.scenes[j.scene??0].nodes) {
    const node=j.nodes[n];
    assert(!node.matrix && !node.rotation && !node.children,'Expected rigid baked Sculta scene');
    assert(node.extras?.sculta?.watertight,'Sculta part must be watertight');
    for (const p of j.meshes[node.mesh].primitives) {
      assert.equal(p.mode??4,4);
      const pos=accessor(p.attributes.POSITION), normal=accessor(p.attributes.NORMAL), index=accessor(p.indices);
      const material=materials.indexOf(j.materials[p.material].name);
      assert(material>=0,'Material '+j.materials[p.material].name+' is not in web/src/art/mesh-palette.json');
      assert.equal(j.materials[p.material].pbrMetallicRoughness.baseColorFactor[3],1);
      const count=j.accessors[p.indices].count;
      assert.equal(count%3,0);
      for(let k=0;k<count;k++){
        const [i]=index(k), xyz=pos(i).map((v,a)=>v*(node.scale?.[a]??1)+(node.translation?.[a]??0)), norm=normal(i).map((v,a)=>v/(node.scale?.[a]??1));
        xyz.forEach((v,a)=>{lo[a]=Math.min(lo[a],v);hi[a]=Math.max(hi[a],v)});
        vertices.push([xyz,norm,material]);
      }
    }
  }
  assert(vertices.length>0 && vertices.length<=9000,'Prototype mesh triangle budget: 3000');
  const size=hi.map((v,i)=>v-lo[i]), center=hi.map((v,i)=>(v+lo[i])/2);
  assert(size.every(v=>Number.isFinite(v)&&v>0));
  const data=vertices.flatMap(([p,n,c])=>[...p.map((v,i)=>(v-center[i])/size[i]),0,...n.map((v,i)=>v*size[i]),c]).map(rounded);
  assert(data.every(Number.isFinite));
  const unique=[], indices=[], keys=new Map();
  for(let i=0;i<data.length;i+=8){
    const v=data.slice(i,i+8), key=v.join(',');
    if(!keys.has(key)){keys.set(key,unique.length/8);unique.push(...v);}
    indices.push(keys.get(key));
  }
  assert(unique.length/8<65536);
  return {center,size,data:unique,indices};
}
const assets=[];
for (const recipe of recipes){
  const {name,source}=recipe,session=engine.createSession();
  session.eval(source,{strict:true});
  const glb=session.exportSceneBytes('glb');
  if(!check){
    fs.writeFileSync(dir+'/'+name+'.sculta',source);
    fs.writeFileSync(dir+'/'+name+'.glb',glb);
    fs.writeFileSync(dir+'/'+name+'.png',session.exportViewPngBytes({scene:true,size:640,view:'iso',labels:false}));
  }
  const asset={...recipe,...compile(glb)};
  assets.push(asset);
  console.log(name,asset.indices.length/3,'triangles',asset.size.map(rounded));
}
function output(file,data) {
  if(check) assert(Buffer.isBuffer(data)?fs.readFileSync(file).equals(data):fs.readFileSync(file,'utf8').replace(/\r\n/g,'\n')===data,'Stale generated asset: '+file);
  else fs.writeFileSync(file,data);
}
output('web/src/art/hybrid-meshes.bin',packMeshes(assets,materials));
// Per block: its body per tier, its animated parts (mesh and motion per tier) and its anchors per tier, all in the
// game's Y-up frame. Motion and anchor numbers are printed exactly, so Rust reads the doubles the recipe computed.
const game = ([x,y,z])=>[x,z,-y];
const exact = n=>{const v=n+0; return Number.isInteger(v)?v.toFixed(1):String(v);};
const vec = (v,f=exact)=>'['+v.map(f).join(', ')+']';
const pascal = s=>s[0].toUpperCase()+s.slice(1);
const mesh = a=>'Mesh { id: '+a.id+', centre: '+vec(a.center,rust)+', size: '+vec(a.size,rust)+' }';
const motion = m=>'Motion { kind: Kind::'+pascal(m.kind)+', pivot: '+vec(game(m.pivot))+', axis: '+vec(game(m.axis))
  +', rate: '+exact(m.rate)+', amp: '+exact(m.amp)+', base: '+exact(m.base)+', rest: '+exact(m.rest)
  +', copies: '+m.copies+', stagger: '+exact(m.stagger)+' }';
const anchor = a=>'Anchor { kind: AnchorKind::'+pascal(a.kind)+', at: '+vec(game(a.at))+', size: '+exact(a.size)+' }';
const blocks = [...new Set(assets.map(a=>a.block))];
const of = (block,part)=>assets.filter(a=>a.block===block&&a.part===part);
const arm = (block,body)=>'        block::'+block+' => &[\n'+body+'\n        ],';
const list = (items,indent)=>items.map(s=>indent+s+',').join('\n');
const partsOf = b=>[...new Set(assets.filter(a=>a.block===b&&a.part!=='body').map(a=>a.part))];
const anchorsOf = b=>families.find(f=>f.block===b).anchors;
output('crates/engine/src/factory/process/sculta/meshes.rs',`//! Generated by tools/sculta/build.mjs from tools/sculta/families; do not edit.

use super::{Anchor, AnchorKind, Kind, Mesh, Motion, Moving};
use crate::block::{self, BlockId};

/// Every authored tier of a block's static body, lowest first; empty when it is not a Sculta mesh.
#[rustfmt::skip]
pub(super) fn bodies(id: BlockId) -> &'static [Mesh] {
    match id {
${blocks.map(b=>arm(b,list(of(b,'body').map(mesh),'            '))).join('\n')}
        _ => &[],
    }
}

/// A block's animated parts, each with every authored tier lowest first.
#[rustfmt::skip]
pub(super) fn parts(id: BlockId) -> &'static [&'static [Moving]] {
    match id {
${blocks.filter(b=>partsOf(b).length).map(b=>arm(b,list(partsOf(b).map(p=>'&[\n'+list(of(b,p).map(a=>'Moving { mesh: '+mesh(a)+', motion: '+motion(a.motion)+' }'),'                ')+'\n            ]'),'            '))).join('\n')}
        _ => &[],
    }
}

/// A block's anchors at every authored tier, lowest first.
#[rustfmt::skip]
pub(super) fn anchors(id: BlockId) -> &'static [&'static [Anchor]] {
    match id {
${blocks.filter(b=>anchorsOf(b).some(t=>t.length)).map(b=>arm(b,list(anchorsOf(b).map(t=>'&['+t.map(anchor).join(', ')+']'),'            '))).join('\n')}
        _ => &[],
    }
}

/// Every block with Sculta meshes, for tests.
#[cfg(test)]
pub(super) const ALL: &[BlockId] = &[${blocks.map(b=>'block::'+b).join(', ')}];
`);
