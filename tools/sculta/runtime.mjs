// Resolve the pinned isolated installation; explicit offline snapshot fallback for this review.
import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'../..');
const pin=JSON.parse(fs.readFileSync(path.join(root,'tools/sculta/version.json'),'utf8'));
const pkg=path.join(root,'.sculta/npm/node_modules',pin.package);
export async function loadAuthoringTool() {
  if(fs.existsSync(path.join(pkg,'package.json'))){
    const installed=JSON.parse(fs.readFileSync(path.join(pkg,'package.json'),'utf8'));
    if(installed.version!==pin.version)throw Error('Run npm run art:setup to install pinned Sculta '+pin.version);
    console.log('Sculta release '+pin.version);
    return import(pathToFileURL(path.join(pkg,'lib/index.mjs')));
  }
  if(process.env.CI || !fs.existsSync(path.join(root,'.sculta/lib/index.mjs')))throw Error('Run npm run art:setup before generating art');
  console.warn('Using existing offline Sculta development snapshot, not release '+pin.version+'.');
  return import('../../.sculta/lib/index.mjs');
}
