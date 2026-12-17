// Launch the installed Sculta MCP server over stdio (optional; scripted builds are authoritative).
import {spawn} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import fs from 'node:fs';
const pkg=new URL('../../.sculta/npm/node_modules/sculta-3d/package.json',import.meta.url);
if(!fs.existsSync(pkg))throw Error('Run npm run art:setup first');
const manifest=JSON.parse(fs.readFileSync(pkg,'utf8'));
const pin=JSON.parse(fs.readFileSync(new URL('./version.json',import.meta.url),'utf8'));
if(manifest.version!==pin.version)throw Error('Run npm run art:setup first');
const bin=manifest.bin?.['sculta-mcp'];
if(!bin)throw Error('Pinned Sculta package does not expose sculta-mcp');
const child=spawn(process.execPath,[fileURLToPath(new URL(bin,pkg))],{stdio:'inherit'});
child.on('exit',code=>process.exit(code??1));
