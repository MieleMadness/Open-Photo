// Deterministic drawings; no user media, fonts, downloads or image library.
import * as fs from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {deflateSync} from 'node:zlib';
import {sha,canonical,readJson,ordinary,requireValue,writeExclusive} from './core.mjs';

export const imageIds=['red-square','blue-square','green-square','yellow-square','red-circle','blue-circle','red-blue-vertical','red-blue-horizontal'];
const colors={red:[220,30,30],blue:[30,75,220],green:[25,160,65],yellow:[240,200,25]};
function chunk(name,bytes){
  const content=Buffer.concat([Buffer.from(name),bytes]);let crc=0xffffffff;
  for(const byte of content){crc^=byte;for(let bit=0;bit<8;bit++)crc=(crc>>>1)^((crc&1)?0xedb88320:0);}
  const output=Buffer.alloc(bytes.length+12);output.writeUInt32BE(bytes.length);content.copy(output,4);output.writeUInt32BE((crc^0xffffffff)>>>0,output.length-4);return output;
}
export function imagePng(id){
  requireValue(imageIds.includes(id),'Unsupported generated image');
  const width=192,height=192,header=Buffer.alloc(13);header.writeUInt32BE(width);header.writeUInt32BE(height,4);header[8]=8;header[9]=2;
  const pixels=Buffer.alloc(height*(width*3+1));
  for(let y=0;y<height;y++)for(let x=0;x<width;x++){
    let rgb=[255,255,255];
    if(id==='red-blue-vertical')rgb=x<width/2?colors.red:colors.blue;
    else if(id==='red-blue-horizontal')rgb=y<height/2?colors.red:colors.blue;
    else{
      const [color,shape]=id.split('-');
      const inside=shape==='square'?x>=48&&x<144&&y>=48&&y<144:(x-95.5)**2+(y-95.5)**2<=48**2;
      if(inside)rgb=colors[color];
    }
    for(let c=0;c<3;c++)pixels[y*(width*3+1)+1+x*3+c]=rgb[c];
  }
  return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),chunk('IHDR',header),chunk('IDAT',deflateSync(pixels,{level:0})),chunk('IEND',Buffer.alloc(0))]);
}
export function imageCorpus(){
  const query=(id,text,relevant,group)=>({id,text,relevant,group});
  return {schema:1,id:'synthetic-images-v1',items:imageIds.map(id=>({id,type:'image',path:id+'.png',sha256:sha(imagePng(id))})),queries:[
    query('red-square-query','a red square on a white background',['red-square'],'color'),
    query('blue-square-query','a blue square on a white background',['blue-square'],'color'),
    query('green-square-query','a green square on a white background',['green-square'],'color'),
    query('yellow-square-query','a yellow square on a white background',['yellow-square'],'color'),
    query('red-circle-query','a red circle on a white background',['red-circle'],'shape'),
    query('blue-circle-query','a blue circle on a white background',['blue-circle'],'shape'),
    query('left-right-query','red on the left and blue on the right',['red-blue-vertical'],'spatial'),
    query('top-bottom-query','red on top and blue on the bottom',['red-blue-horizontal'],'spatial'),
    query('red-not-square-query','a circle, not a square, colored red',['red-circle'],'negation'),
    query('blue-not-red-query','a circle that is blue rather than red',['blue-circle'],'negation'),
    query('green-not-blue-query','a square that is green instead of blue',['green-square'],'negation'),
    query('two-halves-query','an image divided into red and blue halves',['red-blue-vertical','red-blue-horizontal'],'broad'),
  ]};
}
export async function makeImageFixtures(output){
  const expected=await readJson(fileURLToPath(new URL('./image-corpus-v1.json',import.meta.url)),16384),corpus=imageCorpus();
  requireValue(canonical(corpus)===canonical(expected),'Generated image contract/hash drift');
  output=path.resolve(output);await ordinary(path.dirname(output),true);await fs.mkdir(output);
  for(const item of corpus.items){await fs.writeFile(path.join(output,item.path),imagePng(item.id),{flag:'wx'});await fs.writeFile(path.join(output,item.id+'.xmp'),'synthetic unchanged XMP sentinel\n',{flag:'wx'});}
  await writeExclusive(path.join(output,'corpus.json'),corpus);return corpus;
}
if(process.argv[1] && path.resolve(process.argv[1])===fileURLToPath(import.meta.url)){
  Promise.resolve().then(()=>{requireValue(process.argv.length===4 && process.argv[2]==='--out','Usage: node image-fixtures.mjs --out NEW_DIRECTORY');return makeImageFixtures(process.argv[3]);}).then(()=>console.log('Created eight pinned drawings with twelve predeclared judged queries.')).catch(error=>{console.error(error.message);process.exitCode=1;});
}
