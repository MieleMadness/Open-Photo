// Own-app QA only: generated gradient, fresh profile and loopback WebView2 CDP.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {createHash} from 'node:crypto';
import {deflateSync} from 'node:zlib';
const [port,profile,positiveArg,quarterArg]=process.argv.slice(2);
const positiveFixture=positiveArg&&positiveArg!=='-'?positiveArg:undefined;
const quarterFixture=quarterArg&&quarterArg!=='-'?quarterArg:undefined;
assert.match(port??'',/^\d+$/);
assert.ok(path.isAbsolute(profile??''));
const sleep=ms=>new Promise(resolve=>setTimeout(resolve,ms));
let page;
for(let n=0;n<120&&!page;n++){
  try{page=(await(await fetch(`http://127.0.0.1:${port}/json`)).json()).find(item=>item.type==='page'&&/^https?:\/\/tauri\.localhost\//.test(item.url));}catch{}
  if(!page)await sleep(250);
}
assert.ok(page,'Owned packaged WebView2 page');
assert.ok(fs.readdirSync(path.join(profile,'webview')).length>0,'Explicit isolated browser directory must be in use');
const socket=new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve,reject)=>{socket.onopen=resolve;socket.onerror=reject;});
let sequence=0;const pending=new Map();
socket.onmessage=event=>{const response=JSON.parse(event.data),entry=pending.get(response.id);if(entry){pending.delete(response.id);clearTimeout(entry.timer);response.error?entry.reject(Error(response.error.message)):entry.resolve(response.result);}};
socket.onclose=()=>{for(const entry of pending.values()){clearTimeout(entry.timer);entry.reject(Error('Owned QA WebView closed'));}pending.clear();};
const call=(method,params={})=>new Promise((resolve,reject)=>{const id=++sequence;const timer=setTimeout(()=>{pending.delete(id);reject(Error(`QA timeout: ${method}`));},120000);pending.set(id,{resolve,reject,timer});socket.send(JSON.stringify({id,method,params}));});
const evaluate=async expression=>{const result=await call('Runtime.evaluate',{expression,awaitPromise:true,returnByValue:true});if(result.exceptionDetails)throw Error(result.exceptionDetails.exception?.description??result.exceptionDetails.text);return result.result.value;};
const hash=buffer=>createHash('sha256').update(buffer).digest('hex');
// Generate a valid RGB PNG without an external fixture or image dependency.
function chunk(type,bytes){const data=Buffer.concat([Buffer.from(type),bytes]);let crc=0xffffffff;for(const byte of data){crc^=byte;for(let n=0;n<8;n++)crc=(crc>>>1)^((crc&1)?0xedb88320:0);}const size=Buffer.alloc(4),tail=Buffer.alloc(4);size.writeUInt32BE(bytes.length);tail.writeUInt32BE((crc^0xffffffff)>>>0);return Buffer.concat([size,data,tail]);}
const header=Buffer.alloc(13);header.writeUInt32BE(64);header.writeUInt32BE(48,4);header[8]=8;header[9]=2;
const pixels=Buffer.alloc(48*(1+64*3));for(let y=0;y<48;y++)for(let x=0;x<64;x++){const offset=y*193+1+x*3;pixels[offset]=x*4;pixels[offset+1]=y*5;pixels[offset+2]=120;}
const png=Buffer.concat([Buffer.from('89504e470d0a1a0a','hex'),chunk('IHDR',header),chunk('IDAT',deflateSync(pixels)),chunk('IEND',Buffer.alloc(0))]);
const root=path.join(profile,'synthetic-library'),source=path.join(root,'qa-gradient.png');
fs.mkdirSync(root);fs.writeFileSync(source,png,{flag:'wx'});
const batchSource=path.join(root,'qa-batch.png');
fs.writeFileSync(batchSource,png,{flag:'wx'});
try{
  // Wait for React to finish initial settings hydration/default writes.
  for(let n=0;n<100;n++){if(await evaluate(`Boolean(document.querySelector('main')&&window.__TAURI_INTERNALS__)`))break;await sleep(100);}
  const result=await evaluate(`(async()=>{
    const invoke=window.__TAURI_INTERNALS__.invoke,root=${JSON.stringify(root)},path=${JSON.stringify(source)},batchPath=${JSON.stringify(batchSource)};
    const before=await invoke('load_user_data',{legacy:{}});
    if(JSON.parse(before['openphoto.workspaces']||'[]').length)throw Error('Expected an empty isolated workspace');
    if((await invoke('updater_channel_status')).enabled)throw Error('Updates must be disabled in QA');
    const scan=await invoke('scan_indexed',{root});
    if(scan.photos.length!==2||!scan.photos.some(photo=>photo.path===path)||!scan.photos.some(photo=>photo.path===batchPath)||scan.incomplete)throw Error('Synthetic scan mismatch');
    const preview=await invoke('preview_image',{root,path,maxEdge:64});
    if(!preview.length)throw Error('Preview missing');
    const dimensions=await invoke('ai_index_semantic_image',{root,path,device:'cpu'});
    if(dimensions!==512)throw Error('Unexpected semantic dimensions');
    const hits=await invoke('ai_search_semantic_text',{root,query:'a colorful gradient',limit:5,device:'cpu'});
    if(hits.length!==1||hits[0].path!==path||!Number.isFinite(hits[0].score))throw Error('CPU semantic retrieval mismatch');
    const automaticDimensions=await invoke('ai_index_semantic_image',{root,path,device:'auto'});
    const automaticHits=await invoke('ai_search_semantic_text',{root,query:'a colorful gradient',limit:5,device:'auto'});
    if(automaticDimensions!==512||automaticHits.length!==1||automaticHits[0].path!==path||!Number.isFinite(automaticHits[0].score)||Math.abs(automaticHits[0].score-hits[0].score)>=0.005)throw Error('Automatic/CPU semantic retrieval disagreement');
    const status=await invoke('ai_embedding_status',{root});
    if(status.indexed!==1||status.stale!==0)throw Error('Semantic database routing mismatch');
    const batch=await invoke('ai_index_semantic_batch',{root,paths:[batchPath,batchPath],device:'auto'});
    if(batch.requested!==2||batch.indexed!==1||batch.skipped!==1||batch.failed!==0)throw Error('Semantic batch duplicate handling mismatch');
    if((await invoke('ai_embedding_status',{root})).indexed!==2)throw Error('Batch must store exactly one new embedding');
    const faces=await invoke('ai_face_index_status',{roots:[root]});
    if(faces.faces!==0||faces.indexed_images!==0)throw Error('Face store must start empty');
    if((await invoke('ai_search_ocr',{roots:[root],query:'synthetic',limit:5})).length)throw Error('OCR store must start empty');
    if((await invoke('ai_ocr_photo',{root,path:batchPath,device:'auto'})).text.trim())throw Error('Generated non-text gradient produced spurious OCR text');
    const faceBatch=await invoke('ai_index_faces_batch',{root,paths:[batchPath,batchPath],device:'auto'});
    if(faceBatch.requested!==2||faceBatch.indexed_images!==1||faceBatch.skipped_images!==1||faceBatch.failed_images!==0)throw Error('Face batch duplicate handling mismatch');
    const ocrBatch=await invoke('ai_index_ocr_batch',{root,paths:[batchPath,batchPath],device:'auto'});
    if(ocrBatch.requested!==2||ocrBatch.indexed!==1||ocrBatch.skipped!==1||ocrBatch.failed!==0)throw Error('OCR batch duplicate handling mismatch');
    if((await invoke('recent_video_projects',{root})).length)throw Error('Video store must start empty');
    if(await invoke('ai_remove_model',{kind:'faces'}))throw Error('Fresh custom model store must be empty');
    const workspace={id:'qa-synthetic',name:'Synthetic QA',root,roots:[root]};
    for(const [key,value] of Object.entries({'openphoto.workspaces':JSON.stringify([workspace]),'openphoto.activeWorkspace':workspace.id,'openphoto.ai.device':'cpu'}))await invoke('save_user_data',{key,value});
    const saved=await invoke('load_user_data',{legacy:{}});
    if(saved['openphoto.activeWorkspace']!==workspace.id)throw Error('Settings persistence failed');
    return {cpuSemanticSearch:true,automaticSemanticSearch:true,nonTextGradientEmpty:true,batchIndexed:batch.indexed,batchSkipped:batch.skipped,faceBatchIndexed:faceBatch.indexed_images,faceBatchSkipped:faceBatch.skipped_images,ocrBatchIndexed:ocrBatch.indexed,ocrBatchSkipped:ocrBatch.skipped,dimensions,score:hits[0].score,automaticScore:automaticHits[0].score,scan:true,preview:true,initialStoresEmpty:true,customModelStoreEmpty:true,settingsPersistence:true,updatesDisabled:true};
  })()`);
  if(positiveFixture){
    const manifest=JSON.parse(fs.readFileSync(path.join(positiveFixture,'fixture.json'),'utf8'));
    assert.equal(manifest.generator,'create-ocr-fixture-v1');assert.equal(manifest.expected,'EXIT123');
    const bytes=fs.readFileSync(path.join(positiveFixture,'synthetic-exit-123.png'));assert.equal(hash(bytes),manifest.sha256);
    const positive=path.join(root,'qa-exit-123.png');fs.writeFileSync(positive,bytes,{flag:'wx'});
    const positiveResult=await evaluate(`(async()=>{
      const invoke=window.__TAURI_INTERNALS__.invoke,root=${JSON.stringify(root)},path=${JSON.stringify(positive)};
      const clean=value=>value.replace(/\\s/g,'').toUpperCase();
      const photo=await invoke('ai_ocr_photo',{root,path,device:'auto'});
      if(clean(photo.text)!=='EXIT123')throw Error('Positive OCR text mismatch');
      const batch=await invoke('ai_index_ocr_batch',{root,paths:[path,path],device:'auto'});
      if(batch.indexed!==1||batch.skipped!==1||batch.failed)throw Error('Positive OCR index mismatch');
      const hits=await invoke('ai_search_ocr',{roots:[root],query:'EXIT',limit:10});
      if(!hits.some(hit=>hit.path===path))throw Error('Positive OCR search mismatch');
      return {positiveOcrText:photo.text,positiveOcrIndexed:batch.indexed,positiveOcrSearch:true};
    })()`);
    assert.equal(hash(fs.readFileSync(positive)),manifest.sha256);
    Object.assign(result,positiveResult);
  }
  if(quarterFixture){
    const manifest=JSON.parse(fs.readFileSync(path.join(quarterFixture,'fixtures.json'),'utf8'));
    assert.equal(manifest.generator,'create-ocr-layout-fixtures-v4-quarterturn');
    let verified=0;
    for(const entry of manifest.cases.filter(entry=>[90,270].includes(entry.rotation))){
      assert.ok(['quarter-turn.png','quarter-turn-left.png'].includes(entry.file));assert.equal(entry.expected,'EXIT123');
      const bytes=fs.readFileSync(path.join(quarterFixture,entry.file));assert.equal(hash(bytes),entry.sha256);
      const target=path.join(root,'qa-'+entry.file);fs.writeFileSync(target,bytes,{flag:'wx'});
      const evidence=await evaluate(`(async()=>{
        const invoke=window.__TAURI_INTERNALS__.invoke,root=${JSON.stringify(root)},path=${JSON.stringify(target)};
        const photo=await invoke('ai_ocr_photo',{root,path,device:'auto'});
        if(photo.text.replace(/\\s/g,'').toUpperCase()!=='EXIT123')throw Error('Quarter-turn OCR mismatch');
        if(!photo.regions.length||photo.regions.some(r=>r.rotation_degrees!==${entry.rotation===90?270:90}||r.x<0||r.y<0||r.x+r.width>${entry.width}||r.y+r.height>${entry.height}))throw Error('Quarter-turn coordinate mapping mismatch');
        const batch=await invoke('ai_index_ocr_batch',{root,paths:[path,path],device:'auto'});
        if(batch.indexed!==1||batch.skipped!==1||batch.failed)throw Error('Quarter-turn index mismatch');
        const hits=await invoke('ai_search_ocr',{roots:[root],query:'EXIT',limit:10});
        if(!hits.some(hit=>hit.path===path))throw Error('Quarter-turn search mismatch');
        return {text:photo.text,rotation:photo.regions[0].rotation_degrees};
      })()`);
      assert.equal(hash(fs.readFileSync(target)),entry.sha256);assert.ok(evidence.text);verified++;
    }
    assert.equal(verified,2);Object.assign(result,{quarterTurnCases:verified,quarterTurnOcrSearch:true,quarterTurnCoordinates:true});
  }
  await call('Page.reload');
  let gallery=false;
  for(let n=0;n<150;n++){gallery=await evaluate(`Boolean([...document.querySelectorAll('img')].some(image=>image.alt.includes('qa-gradient')&&image.complete&&image.naturalWidth>0))`);if(gallery)break;await sleep(100);}
  assert.ok(gallery,'Synthetic photo renders after persisted workspace reload');
  for(const file of ['user-data.sqlite','media-index.sqlite','ai-embeddings.sqlite','ai-faces.sqlite','ai-ocr.sqlite','video-projects.sqlite'])assert.ok(fs.statSync(path.join(profile,'data',file)).size>0,`Routed ${file}`);
  assert.ok(fs.statSync(path.join(profile,'data','ai-models')).isDirectory());
  assert.ok(fs.readdirSync(path.join(profile,'cache','previews-v1')).some(name=>name.endsWith('.png')));
  assert.ok(fs.readdirSync(path.join(profile,'webview')).length>0);
  assert.equal(hash(fs.readFileSync(source)),hash(png),'Generated source unchanged');
  assert.equal(hash(fs.readFileSync(batchSource)),hash(png),'Generated batch source unchanged');
  await evaluate(`document.querySelector('img[alt="qa-gradient.png"]')?.scrollIntoView({block:'center'})`);
  await sleep(200);
  const screenshot=await call('Page.captureScreenshot',{format:'png'});
  fs.writeFileSync(path.join(profile,'synthetic-gallery.png'),Buffer.from(screenshot.data,'base64'),{flag:'wx'});
  const report={...result,packagedWebView2:true,galleryAfterReload:true,routedDatabases:6,previewCacheIsolated:true,webviewDirectoryPopulated:true,sourceUnchanged:true,scope:'Generated-photo CPU/automatic semantic search and semantic/face/OCR duplicate-path batches; no injected faults or GPU attribution; not accuracy, private-data security or full UI acceptance'};
  fs.writeFileSync(path.join(profile,'acceptance.json'),JSON.stringify(report,null,2)+'\n',{flag:'wx'});
  console.log(JSON.stringify(report));
}finally{socket.close();}
