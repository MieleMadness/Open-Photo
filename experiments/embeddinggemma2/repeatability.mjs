// Opt-in real CPU regression using only the existing generated smoke corpus.
import * as fs from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {redPng} from './make-fixture.mjs';
import {createGemmaEncoder} from './gemma.mjs';
import {readJson,readBytes,sha,requireValue,canonical,buildIndex,evaluate,normalize,modelSpace,verifyBundle,writeExclusive,ordinary} from './core.mjs';

async function main(args) {
  const options={};
  for(let i=0;i<args.length;i+=2){const key=args[i]?.slice(2);requireValue(args[i]?.startsWith('--') && ['bundle','runtime','corpus','reference','out'].includes(key) && !options[key] && args[i+1] && !args[i+1].startsWith('--'),'Invalid smoke-test option');options[key]=args[i+1];}
  requireValue(['bundle','runtime','corpus','reference','out'].every(k=>options[k]),'Required: --bundle --runtime --corpus --reference --out');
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
  const encoder=await createGemmaEncoder({lock,bundle:options.bundle,runtime:options.runtime,dimensions:768});
  const passes=[];
  try{for(let i=0;i<2;i++)passes.push(await buildIndex(corpus,root,encoder,{space:encoder.space,dimensions:768}));}
  finally{await encoder.dispose();}
  let maxRepeatDelta=0,maxReferenceDelta=0;
  const dimensionResults=[];
  for(const dimensions of [256,512,768]){
    const projected=passes.map(index=>({...index,dimensions,space:modelSpace(lock,dimensions),items:index.items.map(row=>({...row,vector:normalize(row.vector,dimensions)})),queries:index.queries.map(row=>({...row,vector:normalize(row.vector,dimensions)}))}));
    for(const key of ['items','queries'])for(let i=0;i<projected[0][key].length;i++){
      const a=projected[0][key][i].vector,b=projected[1][key][i].vector;
      requireValue(Math.abs(Math.hypot(...a)-1)<1e-6,'Non-unit vector');
      for(let j=0;j<a.length;j++){maxRepeatDelta=Math.max(maxRepeatDelta,Math.abs(a[j]-b[j]));if(dimensions===512)maxReferenceDelta=Math.max(maxReferenceDelta,Math.abs(a[j]-reference[key][i].vector[j]));}
    }
    const reports=projected.map(index=>evaluate(index,corpus,1));
    requireValue(reports.every(r=>r.metrics.hit===1),'Synthetic top-1 regression');
    dimensionResults.push({dimensions,metrics:reports.map(r=>r.metrics)});
  }
  requireValue(maxRepeatDelta<=1e-5 && maxReferenceDelta<=1e-5,'Embedding repeatability regression');
  await verifyBundle(lock,options.bundle);requireValue(canonical(before)===canonical(await snapshot()),'Fixture changed during inference');
  const result={schema:1,kind:'gemma-synthetic-repeatability',syntheticOnly:true,modelRevision:lock.revision,runtime:encoder.runtimeProfile,passes:passes.map(p=>p.measurement),dimensionResults,maxRepeatDelta,maxReferenceDelta,tolerance:1e-5,fixturesPreserved:true,bundleReverified:true,qualityComparison:false};
  await writeExclusive(output,result);console.log(JSON.stringify(result));
}
main(process.argv.slice(2)).catch(error=>{console.error(error.message);process.exitCode=1;});
