// Narrow diagnostic of the pinned runtime's local FileResponse implementation.
// Writes only a new generated directory; never patches the installed runtime.
import fs from 'node:fs';
import * as fsp from 'node:fs/promises';
import path from 'node:path';
import {pathToFileURL} from 'node:url';
import {ordinary,readBytes,readJson,sha,requireValue,writeExclusive} from './core.mjs';

async function main(args){
  requireValue(args.length===4 && args[0]==='--runtime' && args[2]==='--out','Usage: node probe-file-response.mjs --runtime DIR --out NEW_DIRECTORY');
  const runtime=path.resolve(args[1]),output=path.resolve(args[3]);
  const relative=path.relative(runtime,output);requireValue(relative==='..' || relative.startsWith('..'+path.sep) || path.isAbsolute(relative),'Probe output must be outside runtime storage');
  const packageRoot=path.join(runtime,'node_modules','@huggingface','transformers');
  const metadata=await readJson(path.join(packageRoot,'package.json'));
  requireValue(metadata.name==='@huggingface/transformers' && metadata.version==='4.3.2','Unsupported probe runtime');
  const source=path.join(packageRoot,'src','utils','hub','FileResponse.js');
  const sourceHash=sha(await readBytes(source,16384));
  requireValue(sourceHash==='3552856187db8e11f687aafc69ddc570c1edb3283abfcd1addeb8ed1ebc7e073','Unexpected FileResponse implementation');
  const {FileResponse}=await import(pathToFileURL(source).href);
  await ordinary(path.dirname(output),true);await fsp.mkdir(output);
  const bytes=8*1024*1024,file=path.join(output,'generated-zero-buffer.bin');
  await fsp.writeFile(file,Buffer.alloc(bytes),{flag:'wx'});
  const original=fs.createReadStream,streams=[],responses=[],completions=[];let bytesRead=0;
  try{
    // Instrument this diagnostic process only, restoring the API in finally.
    fs.createReadStream=(...values)=>{
      requireValue(values[0]===file,'Unexpected file read in diagnostic');
      const stream=original(...values);streams.push(stream);
      stream.on('data',chunk=>{bytesRead+=chunk.length;});
      completions.push(new Promise((resolve,reject)=>{stream.once('end',resolve);stream.once('error',reject);}));
      return stream;
    };
    responses.push(new FileResponse(file),new FileResponse(file));
    let timer;
    try{await Promise.race([Promise.all(completions),new Promise((_,reject)=>{timer=setTimeout(()=>reject(Error('FileResponse diagnostic timed out')),5000);})]);}
    finally{clearTimeout(timer);}
    requireValue(responses.every(response=>response.body.locked===false),'Probe unexpectedly acquired a stream reader');
    requireValue(streams.length===2 && bytesRead===bytes*2,'Eager local-file reads were not reproduced');
    // Cancel the unconsumed queues explicitly after recording the observation.
    await Promise.all(responses.map(response=>response.body.cancel()));
  }finally{
    fs.createReadStream=original;
    for(const stream of streams)stream.destroy();
    await Promise.allSettled(responses.map(response=>response.body.cancel()));
  }
  requireValue(sourceHash===sha(await readBytes(source,16384)),'Installed source changed');
  const result={schema:1,kind:'pinned-file-response-eager-read',runtime:'4.3.2',sourceHash,syntheticOnly:true,fixtureBytes:bytes,streamsOpened:streams.length,bytesReadBeforeConsumption:bytesRead,readersAcquired:0,queuesCancelled:true,runtimeSourceUnchanged:true,note:'Reproduces eager reads in pinned source; does not attribute all process retention to this mechanism.'};
  await writeExclusive(path.join(output,'report.json'),result);console.log(JSON.stringify(result));
}
main(process.argv.slice(2)).catch(error=>{console.error(error.message);process.exitCode=1;});
