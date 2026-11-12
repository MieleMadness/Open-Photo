// Opt-in real CPU regression using only the existing generated smoke corpus.
import * as fs from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {redPng} from './make-fixture.mjs';
import {createGemmaEncoder} from './gemma.mjs';
import {readJson,readBytes,sha,requireValue,canonical,buildIndex,evaluate,normalize,modelSpace,verifyBundle,writeExclusive,ordinary} from './core.mjs';

export function parseOptions(args) {
  const options={};
  for(let i=0;i<args.length;i+=2){const key=args[i]?.slice(2);requireValue(args[i]?.startsWith('--') && ['bundle','runtime','corpus','reference','out','passes','cycles','mode','settle-ms','runtime-candidate'].includes(key) && !options[key] && args[i+1] && !args[i+1].startsWith('--'),'Invalid smoke-test option');options[key]=args[i+1];}
  requireValue(['bundle','runtime','corpus','reference','out'].every(k=>options[k]),'Required: --bundle --runtime --corpus --reference --out');
  options.mode??='inference';
  requireValue(['inference','load-only'].includes(options.mode),'Unsupported observation mode');
  requireValue(options.mode!=='load-only' || options.passes===undefined,'Load-only mode does not accept inference passes');
  for(const [key,fallback,max] of [['passes',2,6],['cycles',1,2]]){
    requireValue(options[key]===undefined || /^[1-9][0-9]*$/.test(options[key]),'Invalid bounded run count');
    options[key]=options[key]===undefined?fallback:Number(options[key]);
    requireValue(options[key]<=max,'Run count exceeds synthetic soak limit');
  }
  if(options.mode==='load-only')options.passes=0;
  requireValue(options['settle-ms']===undefined || /^(0|[1-9][0-9]*)$/.test(options['settle-ms']),'Invalid settling interval');
  options.settleMilliseconds=Number(options['settle-ms']??0);
  requireValue(options.settleMilliseconds<=2000,'Settling interval exceeds 2000 ms');
  return options;
}
export async function main(args) {
  const options=parseOptions(args);
  const output=path.resolve(options.out),root=path.dirname(path.resolve(options.corpus));
  for(const source of [root,path.resolve(options.bundle),path.resolve(options.runtime)]){const relative=path.relative(source,output);requireValue(relative==='..' || relative.startsWith('..'+path.sep) || path.isAbsolute(relative),'Output must be outside fixture/model/runtime storage');}
  await ordinary(path.dirname(output),true);
  try{await fs.lstat(output);throw Error('Output exists; choose a new filename');}catch(error){if(error.code!=='ENOENT')throw error;}
  const corpus=await readJson(options.corpus),reference=await readJson(options.reference);
  // Match the generated contents exactly; a matching ID alone is insufficient.
  const expected={schema:1,id:'synthetic-smoke-v1',items:[{id:'cat',type:'text',text:'A cat sleeping on a sofa.'},{id:'dog',type:'text',text:'A dog playing in a park.'},{id:'red',type:'image',path:'red.png',sha256:sha(redPng())}],queries:[{id:'cat-query',text:'a sleeping cat',relevant:['cat']},{id:'dog-query',text:'a dog outdoors',relevant:['dog']},{id:'red-query',text:'a completely red square',relevant:['red']}]};
  requireValue(canonical(corpus)===canonical(expected),'Only the generated synthetic smoke corpus is permitted');
  const snapshot=async()=>Object.fromEntries(await Promise.all(['corpus.json','red.png','red.xmp'].map(async name=>[name,sha(await readBytes(path.join(root,name),1024*1024))])));
  const before=await snapshot();
  requireValue(before['red.png']===sha(redPng()) && (await readBytes(path.join(root,'red.xmp'),1024)).toString()==='synthetic unchanged XMP sentinel\n','Fixture sentinel mismatch');
  const lock=await readJson(fileURLToPath(new URL('./model-lock.json',import.meta.url)));
  requireValue(reference.space===modelSpace(lock,512) && reference.dimensions===512,'Reference model space mismatch');evaluate(reference,corpus,1);
  const passes=[],memory=[],dimensionResults=[];
  let firstIndex,runtimeProfile;
  let maxRepeatDelta=0,maxReferenceDelta=0;
  const sample=(stage,cycle,pass)=>memory.push({stage,cycle,...(pass===undefined?{}:{pass}),...process.memoryUsage()});
  for(let cycle=1;cycle<=options.cycles;cycle++){
    sample('before-load',cycle);
    let encoder=await createGemmaEncoder({lock,bundle:options.bundle,runtime:options.runtime,dimensions:768,candidate:options['runtime-candidate']});
    runtimeProfile=encoder.runtimeProfile;sample('after-load',cycle);
    try{
      for(let pass=1;pass<=options.passes;pass++){
        const index=await buildIndex(corpus,root,encoder,{space:encoder.space,dimensions:768});
        firstIndex??=index;passes.push({cycle,pass,...index.measurement});sample('after-pass',cycle,pass);
        for(const dimensions of [256,512,768]){
          const projected={...index,dimensions,space:modelSpace(lock,dimensions),items:index.items.map(row=>({...row,vector:normalize(row.vector,dimensions)})),queries:index.queries.map(row=>({...row,vector:normalize(row.vector,dimensions)}))};
          for(const key of ['items','queries'])for(let i=0;i<projected[key].length;i++){
            const a=projected[key][i].vector,b=normalize(firstIndex[key][i].vector,dimensions);
            requireValue(Math.abs(Math.hypot(...a)-1)<1e-6,'Non-unit vector');
            for(let j=0;j<a.length;j++){maxRepeatDelta=Math.max(maxRepeatDelta,Math.abs(a[j]-b[j]));if(dimensions===512)maxReferenceDelta=Math.max(maxReferenceDelta,Math.abs(a[j]-reference[key][i].vector[j]));}
          }
          const report=evaluate(projected,corpus,1);requireValue(report.metrics.hit===1,'Synthetic top-1 regression');
          dimensionResults.push({cycle,pass,dimensions,metrics:report.metrics});
        }
        console.log(JSON.stringify({progress:true,cycle,pass,milliseconds:index.measurement.milliseconds,rss:memory.at(-1).rss}));
      }
    } finally {
      await encoder.dispose();encoder=null;sample('after-dispose',cycle);
      if(typeof globalThis.gc==='function'){
        await new Promise(resolve=>setImmediate(resolve));globalThis.gc();
        await new Promise(resolve=>setImmediate(resolve));globalThis.gc();sample('after-explicit-gc',cycle);
      }
      if(options.settleMilliseconds){
        await new Promise(resolve=>setTimeout(resolve,options.settleMilliseconds));sample('after-settling',cycle);
        if(typeof globalThis.gc==='function'){
          await new Promise(resolve=>setImmediate(resolve));globalThis.gc();
          await new Promise(resolve=>setImmediate(resolve));globalThis.gc();sample('after-settled-gc',cycle);
        }
      }
    }
  }
  requireValue(maxRepeatDelta<=1e-5 && maxReferenceDelta<=1e-5,'Embedding repeatability regression');
  await verifyBundle(lock,options.bundle);requireValue(canonical(before)===canonical(await snapshot()),'Fixture changed during inference');
  const result={schema:3,kind:options.mode==='load-only'?'gemma-model-load-observation':'gemma-synthetic-repeatability',mode:options.mode,inferenceValidated:options.mode==='inference',syntheticOnly:true,modelRevision:lock.revision,runtime:runtimeProfile,requestedPassesPerCycle:options.passes,requestedCycles:options.cycles,explicitGc:typeof globalThis.gc==='function',passes,memory,dimensionResults,maxRepeatDelta:options.passes?maxRepeatDelta:null,maxReferenceDelta:options.passes?maxReferenceDelta:null,tolerance:1e-5,fixturesPreserved:true,bundleReverified:true,qualityComparison:false};
  result.settleMilliseconds=options.settleMilliseconds;
  result.processId=process.pid;
  await writeExclusive(output,result);console.log(JSON.stringify(result));
}
if(process.argv[1] && path.resolve(process.argv[1])===fileURLToPath(import.meta.url))main(process.argv.slice(2)).catch(error=>{console.error(error.message);process.exitCode=1;});
