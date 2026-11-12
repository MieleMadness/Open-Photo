// Explicit artifact acquisition only; inference never calls this module.
import * as fs from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {randomUUID,createHash} from 'node:crypto';
import {readJson,validateLock,ordinary,child,verifyBundle,requireValue} from './core.mjs';

export async function fetchModel(lock, output, request = fetch) {
  validateLock(lock);output=path.resolve(output);await ordinary(path.dirname(output),true);
  // A new explicit directory only. Never replace/resume an existing model directory.
  await fs.mkdir(output);
  for (const entry of lock.files) {
    const destination=child(output,entry.path);if(entry.path.startsWith('onnx/'))await fs.mkdir(path.dirname(destination),{recursive:true});
    const temporary=destination+'.partial-'+randomUUID();const file=await fs.open(temporary,'wx');
    try {
      const response=await request(`https://huggingface.co/${lock.modelId}/resolve/${lock.revision}/${entry.path}`,{signal:AbortSignal.timeout(600000)});
      requireValue(response.ok && response.body,`Download failed for ${entry.path}`);
      const hash=createHash('sha256');let bytes=0;
      for await(const chunk of response.body){bytes+=chunk.length;requireValue(bytes<=entry.bytes,'Download exceeds pinned size');hash.update(chunk);await file.writeFile(chunk);}
      requireValue(bytes===entry.bytes && hash.digest('hex')===entry.sha256,`Downloaded artifact failed integrity: ${entry.path}`);
      await file.sync();await file.close();
      await fs.link(temporary,destination); // Atomic, same-directory, no-overwrite publication.
      console.log(`Verified ${entry.path} (${bytes} bytes)`);
    } finally {await file.close().catch(()=>{});await fs.unlink(temporary);}
  }
  await verifyBundle(lock,output);
  return output;
}
async function main(args){
  requireValue(args.length===3 && args[0]==='--accept-download' && args[1]==='--out','Usage: node fetch-model.mjs --accept-download --out NEW_DIRECTORY');
  const lock=validateLock(await readJson(fileURLToPath(new URL('./model-lock.json',import.meta.url))));
  console.log(`Explicit download: ${lock.files.reduce((sum,f)=>sum+f.bytes,0)} bytes; ${lock.modelId}@${lock.revision}`);
  await fetchModel(lock,args[2]);
}
if(process.argv[1] && path.resolve(process.argv[1])===fileURLToPath(import.meta.url))main(process.argv.slice(2)).catch(error=>{console.error(error.message);process.exitCode=1;});
