import * as fs from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {deflateSync} from 'node:zlib';
import {ordinary,sha,requireValue,writeExclusive} from './core.mjs';

export function redPng() {
  const chunk=(name,bytes)=>{const content=Buffer.concat([Buffer.from(name),bytes]);let crc=0xffffffff;for(const byte of content){crc^=byte;for(let bit=0;bit<8;bit++)crc=(crc>>>1)^((crc&1)?0xedb88320:0);}const output=Buffer.alloc(bytes.length+12);output.writeUInt32BE(bytes.length);content.copy(output,4);output.writeUInt32BE((crc^0xffffffff)>>>0,output.length-4);return output;};
  const width=64,height=64,header=Buffer.alloc(13);header.writeUInt32BE(width);header.writeUInt32BE(height,4);header[8]=8;header[9]=2;
  const pixels=Buffer.alloc(height*(width*3+1));for(let y=0;y<height;y++)for(let x=0;x<width;x++)pixels[y*(width*3+1)+1+x*3]=255;
  return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),chunk('IHDR',header),chunk('IDAT',deflateSync(pixels)),chunk('IEND',Buffer.alloc(0))]);
}
export async function makeFixture(output) {
  output=path.resolve(output);await ordinary(path.dirname(output),true);await fs.mkdir(output);
  const image=redPng();await fs.writeFile(path.join(output,'red.png'),image,{flag:'wx'});await fs.writeFile(path.join(output,'red.xmp'),'synthetic unchanged XMP sentinel\n',{flag:'wx'});
  const corpus={schema:1,id:'synthetic-smoke-v1',items:[{id:'cat',type:'text',text:'A cat sleeping on a sofa.'},{id:'dog',type:'text',text:'A dog playing in a park.'},{id:'red',type:'image',path:'red.png',sha256:sha(image)}],queries:[{id:'cat-query',text:'a sleeping cat',relevant:['cat']},{id:'dog-query',text:'a dog outdoors',relevant:['dog']},{id:'red-query',text:'a completely red square',relevant:['red']}]};
  await writeExclusive(path.join(output,'corpus.json'),corpus);return corpus;
}
if(process.argv[1] && path.resolve(process.argv[1])===fileURLToPath(import.meta.url)){
  Promise.resolve().then(()=>{requireValue(process.argv.length===4 && process.argv[2]==='--out','Usage: node make-fixture.mjs --out NEW_DIRECTORY');return makeFixture(process.argv[3]);}).then(()=>console.log('Synthetic smoke fixture created; not a model-quality benchmark.')).catch(error=>{console.error(error.message);process.exitCode=1;});
}
