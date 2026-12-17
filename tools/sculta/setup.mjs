// Install the exact released authoring tool in an isolated ignored directory; no runtime dependency.
import {readFileSync,mkdirSync,writeFileSync} from 'node:fs';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import path from 'node:path';
const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'../..');
const pinFile=path.join(root,'tools/sculta/version.json');
const pin=JSON.parse(readFileSync(pinFile,'utf8'));
const npm=(args,opts={})=>{
  const r=spawnSync(process.platform==='win32'?'npm.cmd':'npm',args,{cwd:root,encoding:'utf8',shell:process.platform==='win32',...opts});
  if(r.status!==0)throw Error(r.stderr||'npm failed: '+args.join(' '));
  return r.stdout?.trim();
};
if(process.argv.includes('--update')){
  const latest=JSON.parse(npm(['view',pin.package,'version','--json']));
  if(!/^\d+\.\d+\.\d+$/.test(latest))throw Error('Not a stable release: '+latest);
  pin.version=latest;
}
const dest=path.join(root,'.sculta','npm');
mkdirSync(dest,{recursive:true});
npm(['install','--prefix',dest,'--no-save','--ignore-scripts','--no-audit','--no-fund',pin.package+'@'+pin.version],{stdio:'inherit'});
const installed=JSON.parse(readFileSync(path.join(dest,'node_modules',pin.package,'package.json'),'utf8'));
if(installed.version!==pin.version)throw Error('Unexpected installed version');
if(process.argv.includes('--update'))writeFileSync(pinFile,JSON.stringify(pin)+'\n');
console.log('Sculta '+installed.version+' installed locally. Review with npm run art:build.');
