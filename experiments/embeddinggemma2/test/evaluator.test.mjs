import test from 'node:test';
import assert from 'node:assert/strict';
import * as fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import {deflateSync,inflateSync} from 'node:zlib';
import {main} from '../cli.mjs';
import {createGemmaEncoder,releaseTensors} from '../gemma.mjs';
import {fetchModel} from '../fetch-model.mjs';
import {makeFixture} from '../make-fixture.mjs';
import {parseOptions as parseSoakOptions,main as runSoak} from '../repeatability.mjs';
import {patchBundle,patchLocalResponses,verifyCandidate} from '../runtime-candidate.mjs';
import {importNativeVectors,openclipHashes} from '../openclip-import.mjs';
import {imagePng,imageCorpus,makeImageFixtures} from '../image-fixtures.mjs';
import {sha,readJson,readBytes,validateLock,verifyBundle,modelSpace,normalize,validateCorpus,corpusFingerprint,buildIndex,evaluate,compare,writeExclusive,pngDimensions,child} from '../core.mjs';

export function png() {
  const chunk=(name,bytes)=>{const tag=Buffer.from(name),content=Buffer.concat([tag,bytes]);let crc=0xffffffff;for(const b of content){crc^=b;for(let n=0;n<8;n++)crc=(crc>>>1)^((crc&1)?0xedb88320:0);}const result=Buffer.alloc(bytes.length+12);result.writeUInt32BE(bytes.length);content.copy(result,4);result.writeUInt32BE((crc^0xffffffff)>>>0,result.length-4);return result;};
  const header=Buffer.alloc(13);header.writeUInt32BE(1,0);header.writeUInt32BE(1,4);header[8]=8;header[9]=2;
  return Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),chunk('IHDR',header),chunk('IDAT',deflateSync(Buffer.from([0,255,0,0]))),chunk('IEND',Buffer.alloc(0))]);
}
const basis=(n,length=768)=>Array.from({length},(_,i)=>i===n?1:0);
const corpus=()=>({schema:1,id:'fixture-v1',items:[{id:'cat',type:'text',text:'cat'},{id:'dog',type:'text',text:'dog'}],queries:[{id:'find-cat',text:'cat',relevant:['cat']},{id:'find-dog',text:'dog',relevant:['dog']}]});
async function fixture(t) {
  const root=await fs.mkdtemp(path.join(os.tmpdir(),'openphoto-gemma-test-'));
  t.after(async()=>{assert.equal(path.dirname(root),path.resolve(os.tmpdir()));assert.ok(path.basename(root).startsWith('openphoto-gemma-test-'));await fs.rm(root,{recursive:true,force:true});});
  return root;
}
async function bundle(t) {
  const parent=await fixture(t),root=path.join(parent,'bundle');await fs.mkdir(root);await fs.mkdir(path.join(root,'onnx'));
  const lock=structuredClone(await readJson(lockFile));
  for(const entry of lock.files){const bytes=Buffer.from('synthetic '+entry.path);entry.bytes=bytes.length;entry.sha256=sha(bytes);await fs.writeFile(child(root,entry.path),bytes);}
  return {parent,root,lock};
}
// readJson accepts filesystem paths; convert a file URL for portable fixture loading.
import {fileURLToPath} from 'node:url';
const lockFile=fileURLToPath(new URL('../model-lock.json',import.meta.url));

test('image-only fixtures match the pinned predeclared contract and preserve existing output',async t=>{
  const expected=await readJson(fileURLToPath(new URL('../image-corpus-v1.json',import.meta.url))),c=imageCorpus();
  assert.deepEqual(c,expected);validateCorpus(c);assert.equal(c.items.length,8);assert.equal(c.queries.length,12);assert.ok(c.items.every(i=>i.type==='image'));
  assert.equal(new Set(c.items.map(i=>i.sha256)).size,8);
  for(const item of c.items){const bytes=imagePng(item.id);assert.equal(sha(bytes),item.sha256);assert.deepEqual(pngDimensions(bytes),{width:192,height:192});}
  assert.throws(()=>imagePng('personal-file'),/Unsupported/);
  const root=await fixture(t),out=path.join(root,'drawings');await makeImageFixtures(out);await assert.rejects(makeImageFixtures(out),/EEXIST/);
  assert.deepEqual(await readJson(path.join(out,'corpus.json')),expected);for(const item of c.items)assert.equal(await fs.readFile(path.join(out,item.id+'.xmp'),'utf8'),'synthetic unchanged XMP sentinel\n');
});

test('generated PNG pixels independently match color, shape and spatial judgments',()=>{
  const pixel=(id,x,y)=>{const png=imagePng(id),length=png.readUInt32BE(33),raw=inflateSync(png.subarray(41,41+length)),offset=y*(192*3+1)+1+x*3;return [...raw.subarray(offset,offset+3)];};
  for(const [color,rgb] of Object.entries({red:[220,30,30],blue:[30,75,220],green:[25,160,65],yellow:[240,200,25]})){
    assert.deepEqual(pixel(color+'-square',0,0),[255,255,255]);assert.deepEqual(pixel(color+'-square',96,96),rgb);
  }
  assert.deepEqual(pixel('red-square',48,48),[220,30,30]);assert.deepEqual(pixel('red-circle',48,48),[255,255,255]);assert.deepEqual(pixel('red-circle',96,96),[220,30,30]);
  assert.deepEqual(pixel('blue-circle',96,96),[30,75,220]);
  assert.deepEqual(pixel('red-blue-vertical',20,170),[220,30,30]);assert.deepEqual(pixel('red-blue-vertical',170,20),[30,75,220]);
  assert.deepEqual(pixel('red-blue-horizontal',20,20),[220,30,30]);assert.deepEqual(pixel('red-blue-horizontal',20,170),[30,75,220]);
});

test('native vector admission preserves distinct model identity and refuses changed contracts',async()=>{
  const c=corpus(),rows=await buildIndex(c,'.',{encode:async input=>basis(input.text==='cat'?0:1)},{space:'fixture',dimensions:512});
  const raw={schema:1,kind:'openclip-native-fixture-vectors',syntheticOnly:true,fixturesPreserved:true,modelsReverified:true,corpus:c,modelHashes:openclipHashes,runtime:{package:'ort',version:'2.0.0-rc.15',provider:'cpu',telemetry:false},preprocessing:'production OpenCLIP oriented image preprocessing and 77-token text policy',appVersion:'0.56.140',items:rows.items,queries:rows.queries};
  const index=importNativeVectors(raw,c);assert.ok(index.space.startsWith('openclip-native-'));assert.equal(evaluate(index,c,1).metrics.hit,1);
  for(const change of [r=>r.modelHashes={...r.modelHashes,vision:'a'.repeat(64)},r=>r.fixturesPreserved=false,r=>r.corpus.id='other',r=>r.items[0].sourceSha256='b'.repeat(64),r=>r.queries[0].vector[0]=NaN,r=>r.runtime.telemetry=true,r=>r.appVersion='future']){const bad=structuredClone(raw);change(bad);assert.throws(()=>importNativeVectors(bad,c));}
});

test('runtime candidate rejects unpinned source, ambiguous patches and arbitrary executable paths',async t=>{
  assert.throws(()=>patchBundle(Buffer.from('untrusted code')),/Unsupported original/);
  assert.throws(()=>patchLocalResponses('missing target'),/not unique/);
  const root=await fixture(t);await assert.rejects(verifyCandidate(root,path.join(root,'arbitrary')),/dedicated/);
});

test('runtime candidate awaits cancellation on buffer, direct-path and cached-path returns',async()=>{
  const body=`  if (result) {
    if (!apis.IS_NODE_ENV && return_path) {
      throw new Error("Cannot return path in a browser environment.");
    }
    return result;
  }
  if (response instanceof FileResponse) {
    return response.filePath;
  }
  const cachedResponse = await cache2?.match(cacheKey);
  if (cachedResponse instanceof FileResponse) {
    return cachedResponse.filePath;
  } else if (cachedResponse instanceof Response) {
    return new Uint8Array(await cachedResponse.arrayBuffer());
  } else if (typeof cachedResponse === "string") {
    return cachedResponse;
  }`;
  const patched=patchLocalResponses(body);assert.throws(()=>patchLocalResponses(body+body),/not unique/);assert.throws(()=>patchLocalResponses(patched),/not unique/);
  const AsyncFunction=Object.getPrototypeOf(async function(){}).constructor;
  const run=new AsyncFunction('response','result','cache2','FileResponse',`const apis={IS_NODE_ENV:true},return_path=true,cacheKey='fixture';\n${patched}`);
  let cancelled=0;class FileResponse{constructor(){this.filePath='fixture.onnx';this.body={cancel:async()=>{await Promise.resolve();cancelled++;}};}}
  const buffer=new Uint8Array([1]);assert.equal(await run(new FileResponse(),buffer,null,FileResponse),buffer);assert.equal(cancelled,1);
  assert.equal(await run(new FileResponse(),null,null,FileResponse),'fixture.onnx');assert.equal(cancelled,2);
  assert.equal(await run(null,null,{match:async()=>new FileResponse()},FileResponse),'fixture.onnx');assert.equal(cancelled,3);
  const bad=new FileResponse();bad.body.cancel=async()=>{throw Error('cancel failed');};await assert.rejects(run(bad,null,null,FileResponse),/cancel failed/);
  const consumed=new FileResponse();consumed.body=new ReadableStream({start(controller){controller.close();}});const reader=consumed.body.getReader();await reader.read();
  assert.equal(consumed.body.locked,true);assert.equal(await run(consumed,buffer,null,FileResponse),buffer);assert.equal(cancelled,3);reader.releaseLock();
});

test('real-model soak counts are bounded before any runtime or file access',()=>{
  const args=['--bundle','b','--runtime','r','--corpus','c','--reference','i','--out','o'];
  assert.equal(parseSoakOptions(args).passes,2);assert.equal(parseSoakOptions(args).cycles,1);
  assert.equal(parseSoakOptions([...args,'--passes','6','--cycles','2']).passes,6);
  for(const extra of [['--passes','0'],['--passes','7'],['--passes','2.5'],['--cycles','3'],['--cycles','-1'],['--passes','2','--passes','3'],['--unknown','1']])assert.throws(()=>parseSoakOptions([...args,...extra]));
});

test('load-only observations cannot silently run inference or claim zero-pass repeatability',()=>{
  const args=['--bundle','b','--runtime','r','--corpus','c','--reference','i','--out','o'];
  const load=parseSoakOptions([...args,'--mode','load-only','--cycles','2']);assert.equal(load.passes,0);assert.equal(load.mode,'load-only');assert.equal(load.cycles,2);
  assert.equal(parseSoakOptions(args).mode,'inference');
  assert.equal(parseSoakOptions([...args,'--settle-ms','1000']).settleMilliseconds,1000);
  for(const value of ['-1','2001','NaN','0.5'])assert.throws(()=>parseSoakOptions([...args,'--settle-ms',value]));
  for(const extra of [['--mode','other'],['--mode','load-only','--passes','1'],['--mode','load-only','--cycles','3'],['--mode','load-only','--mode','inference']])assert.throws(()=>parseSoakOptions([...args,...extra]));
});

test('real-model soak rejects existing results and altered synthetic content before model load',async t=>{
  const root=await fixture(t),input=path.join(root,'input'),output=path.join(root,'result.json');const c=await makeFixture(input);
  const args=['--bundle',path.join(root,'absent-bundle'),'--runtime',path.join(root,'absent-runtime'),'--corpus',path.join(input,'corpus.json'),'--reference',path.join(root,'reference.json'),'--out',output];
  await writeExclusive(output,{preserved:true});await assert.rejects(runSoak(args),/Output exists/);assert.deepEqual(await readJson(output),{preserved:true});
  await writeExclusive(path.join(root,'reference.json'),{});c.items[0].text='altered';await fs.writeFile(path.join(input,'corpus.json'),JSON.stringify(c));
  const other=[...args];other[other.length-1]=path.join(root,'new.json');await assert.rejects(runSoak(other),/Only the generated/);await assert.rejects(fs.access(path.join(root,'new.json')),/ENOENT/);
});

test('pinned candidate lock has immutable revision and exactly text/vision artifacts',async()=>{
  const lock=await readJson(lockFile);validateLock(lock);assert.equal(lock.files.reduce((n,f)=>n+f.bytes,0),541792313);assert.equal(lock.files.some(f=>f.path.includes('audio')),false);
});
test('candidate lock rejects missing/duplicate files and mutable revisions',async()=>{
  const good=await readJson(lockFile);
  for(const change of [l=>l.files.pop(),l=>l.files[0]=l.files[1],l=>l.revision='main',l=>l.files[0].sha256='x',l=>l.runtime.device='auto',l=>l.modalities.push('audio')]){const lock=structuredClone(good);change(lock);assert.throws(()=>validateLock(lock));}
});
test('relative paths cannot escape through traversal, drives or alternate separators',()=>{
  for(const name of ['../secret','/absolute','C:/secret','a\\b','a//b','a/./b','x\0y'])assert.throws(()=>child('/fixture',name));
});
test('normalization truncates before renormalizing and rejects malformed vectors',()=>{
  const v=basis(0);v[600]=3;const short=normalize(v,512);assert.equal(short.length,512);assert.equal(short[0],1);
  for(const values of [Array(768).fill(0),[1],basis(0).map(()=>NaN),basis(0).map(()=>Infinity)])assert.throws(()=>normalize(values,512));
  assert.throws(()=>normalize(basis(0),128));
});
test('model-space identity changes with revision, artifact hashes or dimensions',async()=>{
  const good=await readJson(lockFile),other=structuredClone(good);other.files[0].sha256='a'.repeat(64);
  assert.notEqual(modelSpace(good,512),modelSpace(other,512));assert.notEqual(modelSpace(good,512),modelSpace(good,768));
});
test('closed bundle verification accepts pinned bytes and rejects corrupt or extra files',async t=>{
  const {root,lock}=await bundle(t);await verifyBundle(lock,root);await fs.writeFile(path.join(root,'extra.py'),'untrusted');await assert.rejects(verifyBundle(lock,root),/Unlisted/);await fs.unlink(path.join(root,'extra.py'));
  await fs.writeFile(child(root,lock.files[0].path),Buffer.alloc(lock.files[0].bytes));await assert.rejects(verifyBundle(lock,root),/checksum/);
});
test('bundle hash verification rejects hard-linked artifacts without modifying either link',async t=>{
  const {root,parent,lock}=await bundle(t),file=child(root,lock.files[0].path);const before=await fs.readFile(file);await fs.link(file,path.join(parent,'alias'));await assert.rejects(verifyBundle(lock,root),/linked|ordinary/i);assert.deepEqual(await fs.readFile(file),before);
});
test('input byte limits and no-overwrite output preserve originals and sentinels',async t=>{
  const root=await fixture(t),file=path.join(root,'record.json');await writeExclusive(file,{original:true});const before=await fs.readFile(file);await assert.rejects(writeExclusive(file,{original:false}),/EEXIST/);assert.deepEqual(await fs.readFile(file),before);await assert.rejects(readBytes(file,2),/budget/);
});
test('corpus rejects duplicate IDs, unknown judgments, empty relevance and network image paths',()=>{
  for(const change of [c=>c.items.push(c.items[0]),c=>c.queries[0].relevant=['unknown'],c=>c.queries[0].relevant=[],c=>c.queries[0].text='',c=>c.items[0]={id:'cat',type:'image',path:'https://example.com/image.png',sha256:'a'.repeat(64)}]){const c=corpus();change(c);assert.throws(()=>validateCorpus(c));}
});
test('image corpus fingerprint follows source hashes rather than local fixture locations',()=>{
  const a=corpus();a.items[0]={id:'cat',type:'image',path:'one.png',sha256:'a'.repeat(64)};const b=structuredClone(a);b.items[0].path='other.png';assert.equal(corpusFingerprint(a),corpusFingerprint(b));b.items[0].sha256='b'.repeat(64);assert.notEqual(corpusFingerprint(a),corpusFingerprint(b));
});
test('PNG dimensions are checked before decoder dispatch',()=>{
  const bytes=png();assert.deepEqual(pngDimensions(bytes),{width:1,height:1});const large=Buffer.from(bytes);large.writeUInt32BE(20001,16);assert.throws(()=>pngDimensions(large),/budget/);assert.throws(()=>pngDimensions(Buffer.from('not png')));
});
test('indexing hashes PNG fixture bytes and preserves image/XMP contents',async t=>{
  const root=await fixture(t),bytes=png(),c=corpus();await fs.writeFile(path.join(root,'photo.png'),bytes);await fs.writeFile(path.join(root,'photo.xmp'),'preserved');c.items[0]={id:'cat',type:'image',path:'photo.png',sha256:sha(bytes)};
  const index=await buildIndex(c,root,{encode:async input=>basis(input.type==='image'||input.text==='cat'?0:1)},{space:'fixture',dimensions:512,provenance:'synthetic-test'});assert.equal(index.items[0].sourceSha256,sha(bytes));assert.deepEqual(await fs.readFile(path.join(root,'photo.png')),bytes);assert.equal(await fs.readFile(path.join(root,'photo.xmp'),'utf8'),'preserved');
  c.items[0].sha256='a'.repeat(64);await assert.rejects(buildIndex(c,root,{encode:async()=>basis(0)},{space:'fixture',dimensions:512}),/checksum/);
});
test('judged metrics recover known rankings and compare independent model spaces',async()=>{
  const c=corpus(),index=await buildIndex(c,'.',{encode:async input=>basis(input.text==='cat'?0:1)},{space:'candidate',dimensions:512,provenance:'synthetic-test'}),candidate=evaluate(index,c,1);assert.deepEqual(candidate.metrics,{recall:1,hit:1,mrr:1,ndcg:1});
  const other=structuredClone(index);other.space='baseline';other.queries.forEach(q=>q.vector=q.vector.map(v=>-v));const baseline=evaluate(other,c,1);assert.equal(baseline.metrics.hit,0);assert.equal(compare(baseline,candidate).delta.hit,1);
});
test('binary recall and truncated reciprocal rank handle multiple relevant results',async()=>{
  const c=corpus();c.queries=[{id:'all',text:'all',relevant:['cat','dog']}];const index=await buildIndex(c,'.',{encode:async()=>basis(0)},{space:'ties',dimensions:512,provenance:'synthetic-test'});const report=evaluate(index,c,1);assert.equal(report.metrics.recall,0.5);assert.equal(report.perQuery[0].ranking[0].id,'cat');assert.equal(report.metrics.mrr,1);
});
test('scoring rejects mismatched corpora, dimensions, vector IDs and source fingerprints',async()=>{
  const c=corpus(),index=await buildIndex(c,'.',{encode:async()=>basis(0)},{space:'fixture',dimensions:512,provenance:'synthetic-test'});
  for(const change of [i=>i.corpusFingerprint='bad',i=>i.items[0].id='other',i=>i.items[0].sourceSha256='a'.repeat(64),i=>i.items[0].vector.pop(),i=>i.queries.push(i.queries[0])]){const bad=structuredClone(index);change(bad);assert.throws(()=>evaluate(bad,c));}
  assert.throws(()=>evaluate(index,c,0));
});
test('comparison rejects mismatched judgments/top-k and same-space self comparison',async()=>{
  const c=corpus(),index=await buildIndex(c,'.',{encode:async()=>basis(0)},{space:'fixture',dimensions:512,provenance:'synthetic-test'}),report=evaluate(index,c);assert.throws(()=>compare(report,report));
  for(const change of [r=>r.k=1,r=>r.corpusFingerprint='a'.repeat(64),r=>r.metrics.hit=NaN,r=>r.queryCount=42]){const other=structuredClone(report);other.space='other';change(other);assert.throws(()=>compare(report,other));}
});
test('Gemma adapter uses offline CPU q8, disables audio, prefixes text and renormalizes outputs',async t=>{
  const {root,lock}=await bundle(t),calls=[];let disposed=0;const processor=async(...args)=>{calls.push(args);return {};};processor.image_processor={};const model=async()=>({sentence_embedding:{dims:[1,768],data:new Float32Array(basis(0))}});model.dispose=async()=>{disposed++;};
  const api={env:{},AutoConfig:{from_pretrained:async()=>({vision_config:{},audio_config:{}})},AutoProcessor:{from_pretrained:async()=>processor},AutoModel:{from_pretrained:async(_,options)=>{assert.equal(options.config.audio_config,null);assert.equal(options.device,'cpu');assert.equal(options.dtype,'q8');assert.equal(options.local_files_only,true);assert.deepEqual(options.session_options,{intraOpNumThreads:1,interOpNumThreads:1});return model;}},RawImage:{fromBlob:async blob=>{assert.equal(blob.type,'image/png');return 'decoded fixture';}}};
  const encoder=await createGemmaEncoder({lock,bundle:root,runtime:'unused',dimensions:512},async()=>api);assert.equal(api.env.allowRemoteModels,false);assert.equal(processor.image_processor.max_soft_tokens,280);
  assert.equal((await encoder.encode({type:'query',text:'cat'})).length,512);await encoder.encode({type:'text',text:'cat'});await encoder.encode({type:'image',bytes:png()});assert.deepEqual(calls[0],[['task: search result | query: cat']]);assert.deepEqual(calls[1],[['title: none | text: cat']]);assert.deepEqual(calls[2],[null,'decoded fixture']);await encoder.dispose();await encoder.dispose();assert.equal(disposed,1);await assert.rejects(encoder.encode({type:'query',text:'cat'}),/disposed/);
});
test('artifact failure prevents loading executable runtime code',async t=>{
  const {root,lock}=await bundle(t);await fs.unlink(child(root,lock.files[0].path));let called=false;await assert.rejects(createGemmaEncoder({lock,bundle:root,runtime:'unused'},async()=>{called=true;}));assert.equal(called,false);
});
test('downloader verifies pinned files and refuses an existing output directory',async t=>{
  const {parent,root,lock}=await bundle(t),out=path.join(parent,'download');let requests=0;
  await fetchModel(lock,out,async url=>{requests++;assert.ok(url.includes('/'+lock.revision+'/'));const entry=lock.files.find(e=>url.endsWith('/'+e.path));return new Response(await fs.readFile(child(root,entry.path)));});assert.equal(requests,10);await verifyBundle(lock,out);
  await assert.rejects(fetchModel(lock,out,async()=>{throw Error('must not fetch');}),/EEXIST/);
});
test('downloader rejects corruption before publishing an artifact',async t=>{
  const {parent,lock}=await bundle(t),out=path.join(parent,'failed');await assert.rejects(fetchModel(lock,out,async()=>new Response('bad bytes')),/integrity/);assert.deepEqual(await fs.readdir(out),[]);
});
test('CLI rejects missing/duplicate/unknown arguments and source-directory output',async t=>{
  for(const args of [['unknown'],['score'],['verify','--bundle','x','--bundle','y'],['verify','--remote','yes']])await assert.rejects(main(args));
  const root=await fixture(t);await assert.rejects(main(['encode','--bundle',path.join(root,'models'),'--runtime',path.join(root,'runtime'),'--corpus',path.join(root,'corpus.json'),'--out',path.join(root,'report.json')]),/outside/);
});
test('synthetic smoke corpus is reproducible and cannot replace an existing directory',async t=>{
  const root=await fixture(t),input=path.join(root,'input');const c=await makeFixture(input);validateCorpus(c);assert.equal(c.items[2].sha256,sha(await readBytes(path.join(input,'red.png'),1024*1024)));assert.deepEqual(pngDimensions(await readBytes(path.join(input,'red.png'),1024*1024)),{width:64,height:64});await assert.rejects(makeFixture(input),/EEXIST/);
});
test('CLI scores and compares complete vector files while preserving fixture inputs',async t=>{
  const root=await fixture(t),input=path.join(root,'input'),output=path.join(root,'output');await fs.mkdir(input);await fs.mkdir(output);const c=corpus(),corpusFile=path.join(input,'corpus.json');await writeExclusive(corpusFile,c);
  const index=await buildIndex(c,input,{encode:async value=>basis(value.text==='cat'?0:1)},{space:'candidate',dimensions:512,provenance:'synthetic-test'}),indexFile=path.join(output,'index.json');await writeExclusive(indexFile,index);
  const candidateFile=path.join(output,'candidate.json');await main(['score','--index',indexFile,'--corpus',corpusFile,'--out',candidateFile,'--k','1']);const baseline=await readJson(candidateFile);baseline.space='baseline';await writeExclusive(path.join(output,'baseline.json'),baseline);
  await main(['compare','--baseline',path.join(output,'baseline.json'),'--candidate',candidateFile,'--out',path.join(output,'comparison.json')]);assert.equal((await readJson(path.join(output,'comparison.json'))).delta.hit,0);await assert.rejects(main(['score','--index',indexFile,'--corpus',corpusFile,'--out',candidateFile]),/EEXIST/);assert.deepEqual(await readJson(corpusFile),c);
});

test('comparison rejects missing, empty or non-string model-space identities',async()=>{
  const c=corpus(),index=await buildIndex(c,'.',{encode:async()=>basis(0)},{space:'fixture',dimensions:512}),report=evaluate(index,c);
  for(const space of [undefined,null,'',42,'x'.repeat(201)]){
    const other={...report,space};assert.throws(()=>compare(report,other),/model-space/);assert.throws(()=>compare(other,report),/model-space/);
  }
});

test('CLI rejects invalid corpus and existing output before loading a runtime',async t=>{
  const root=await fixture(t),input=path.join(root,'input'),out=path.join(root,'output');await fs.mkdir(input);await fs.mkdir(out);
  const c=corpus();c.queries[0].relevant=['missing'];const corpusFile=path.join(input,'invalid.json');await writeExclusive(corpusFile,c);
  const args=['encode','--bundle',path.join(root,'absent-bundle'),'--runtime',path.join(root,'absent-runtime'),'--corpus',corpusFile,'--out',path.join(out,'new.json')];
  await assert.rejects(main(args),/judgments/);await assert.rejects(fs.access(path.join(out,'new.json')),/ENOENT/);
  await writeExclusive(path.join(out,'new.json'),{sentinel:true});await assert.rejects(main(args),/EEXIST/);assert.deepEqual(await readJson(path.join(out,'new.json')),{sentinel:true});
});

test('bad tensors and invalid image inputs fail without dispatching unsafe images',async t=>{
  const {root,lock}=await bundle(t);let modelCalls=0,decodeCalls=0,disposals=0;
  let output={dims:[1,512],data:new Float32Array(basis(0,512))};
  const processor=async()=>({});processor.image_processor={};const model=async()=>{modelCalls++;return {sentence_embedding:output};};model.dispose=async()=>{disposals++;};
  const api={env:{},AutoConfig:{from_pretrained:async()=>({vision_config:{}})},AutoProcessor:{from_pretrained:async()=>processor},AutoModel:{from_pretrained:async()=>model},RawImage:{fromBlob:async()=>{decodeCalls++;return {};}}};
  const encoder=await createGemmaEncoder({lock,bundle:root,runtime:'unused'},async()=>api);
  try {
    await assert.rejects(encoder.encode({type:'image',bytes:Buffer.from('bad png')}));
    const huge=png();huge.writeUInt32BE(20001,16);await assert.rejects(encoder.encode({type:'image',bytes:huge}),/budget/);
    assert.equal(decodeCalls,0);assert.equal(modelCalls,0);
    for(const bad of [output,{dims:[1,768],data:new Float32Array(768)},{dims:[1,768],data:Array(768).fill(NaN)}]){output=bad;await assert.rejects(encoder.encode({type:'query',text:'cat'}));}
    await assert.rejects(encoder.encode({type:'query',text:'a'.repeat(4097)}),/text input/);
  } finally {await encoder.dispose();}
  assert.equal(disposals,1);
});

test('tensor cleanup deduplicates wrappers and attempts all releases after a failure',()=>{
  let released=0;const identity={},a={dims:[1],ort_tensor:identity,dispose(){released++;}},alias={...a};
  const errors=releaseTensors({a,alias,b:{dims:[1],dispose(){throw Error('release error');}}},{again:a,c:{dims:[1],dispose(){released++;}}});
  assert.equal(released,2);assert.equal(errors.length,1);assert.match(errors[0].message,/release error/);
});

test('encoder copies results and releases inputs plus unused outputs on success and failure',async t=>{
  const {root,lock}=await bundle(t);let count=0,mode='success';
  const tensor=(data,dims)=>({data,dims,dispose(){count++;this.data=null;}});
  const processor=async()=>({input_ids:tensor([1n],[1,1])});processor.image_processor={};
  const model=async()=>{if(mode==='throws')throw Error('inference error');return {sentence_embedding:tensor(basis(0),mode==='malformed'?[1,512]:[1,768]),last_hidden_state:tensor([2],[1,1,1])};};model.dispose=async()=>{};
  const api={env:{},AutoConfig:{from_pretrained:async()=>({vision_config:{}})},AutoProcessor:{from_pretrained:async()=>processor},AutoModel:{from_pretrained:async()=>model}};
  const encoder=await createGemmaEncoder({lock,bundle:root,runtime:'unused'},async()=>api);
  try{
    const vector=await encoder.encode({type:'query',text:'cat'});assert.equal(vector[0],1);assert.equal(count,3);
    mode='malformed';await assert.rejects(encoder.encode({type:'query',text:'cat'}),/output tensor/);assert.equal(count,6);
    mode='throws';await assert.rejects(encoder.encode({type:'query',text:'cat'}),/inference error/);assert.equal(count,7);
  }finally{await encoder.dispose();}
});

test('encoder preserves inference and cleanup errors and shares awaited model disposal',async t=>{
  const {root,lock}=await bundle(t);let releaseModel;const released=new Promise(resolve=>{releaseModel=resolve;});let disposeCount=0;
  const processor=async()=>({input_ids:{dims:[1],dispose(){throw Error('cleanup error');}}});processor.image_processor={};
  const model=async()=>{throw Error('inference error');};model.dispose=async()=>{disposeCount++;await released;};
  const api={env:{},AutoConfig:{from_pretrained:async()=>({vision_config:{}})},AutoProcessor:{from_pretrained:async()=>processor},AutoModel:{from_pretrained:async()=>model}};
  const encoder=await createGemmaEncoder({lock,bundle:root,runtime:'unused'},async()=>api);
  await assert.rejects(encoder.encode({type:'query',text:'cat'}),error=>error instanceof AggregateError && error.errors[0].message==='inference error' && error.errors[1].message==='cleanup error');
  const a=encoder.dispose(),b=encoder.dispose();assert.equal(a,b);assert.equal(disposeCount,1);releaseModel();await Promise.all([a,b]);await assert.rejects(encoder.encode({type:'query',text:'cat'}),/disposed/);
});
