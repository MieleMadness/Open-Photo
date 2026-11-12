import * as fs from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {readJson,validateLock,validateCorpus,verifyBundle,buildIndex,evaluate,compare,writeExclusive,requireValue} from './core.mjs';
import {createGemmaEncoder,installedRuntime} from './gemma.mjs';
import {candidateId} from './runtime-candidate.mjs';

const help = `Offline EmbeddingGemma 2 evaluator (experimental, no automatic downloads)
  verify --bundle DIR [--lock FILE]
  runtime --runtime DIR [--lock FILE] [--runtime-candidate DIR]
  encode --bundle DIR --runtime DIR --corpus FILE --out NEW.json [--dimensions 512] [--lock FILE] [--runtime-candidate DIR]
  score --index FILE --corpus FILE --out NEW.json [--k 10]
  compare --baseline FILE --candidate FILE --out NEW.json
Runtime and model installation are separate steps. Output parents must exist.
Input corpus: schema 1; items are text or checksum-pinned relative PNG fixtures;
queries contain text and nonempty relevant document IDs. See RUNNING.md.`;
export async function main(args) {
  const [command,...flags] = args;
  if (!command || command === '--help') { console.log(help); return; }
  requireValue(['verify','runtime','encode','score','compare'].includes(command),'Unknown command');
  const allowed = {verify:['bundle','lock'],runtime:['runtime','lock','runtime-candidate'],encode:['bundle','runtime','corpus','out','dimensions','lock','runtime-candidate'],score:['index','corpus','out','k'],compare:['baseline','candidate','out']}[command];
  const options = {};
  for (let i=0;i<flags.length;i+=2) {
    const key = flags[i]?.slice(2);
    requireValue(flags[i]?.startsWith('--') && allowed.includes(key) && !(key in options) && flags[i+1] && !flags[i+1].startsWith('--'),'Invalid, duplicate or unknown option');
    options[key] = flags[i+1];
  }
  const required = {verify:['bundle'],runtime:['runtime'],encode:['bundle','runtime','corpus','out'],score:['index','corpus','out'],compare:['baseline','candidate','out']}[command];
  requireValue(required.every(key => options[key]),'Missing required option');
  if (options.out) {
    const output = path.resolve(options.out);
    for (const key of ['bundle','runtime']) if (options[key]) {
      const relative = path.relative(path.resolve(options[key]),output);
      requireValue(relative.startsWith('..'+path.sep) || relative === '..' || path.isAbsolute(relative), 'Output must be outside model/runtime storage');
    }
    if (options.corpus) {
      const relative = path.relative(path.dirname(path.resolve(options.corpus)),output);
      requireValue(relative.startsWith('..'+path.sep) || relative === '..' || path.isAbsolute(relative),'Output must be outside the fixture corpus directory');
    }
    await fs.access(path.dirname(output));
    try {await fs.lstat(output);throw Error('Output already exists (EEXIST); choose a new filename');}
    catch(error){if(error.code!=='ENOENT')throw error;}
  }
  if (command === 'verify' || command === 'runtime' || command === 'encode') {
    const lockPath = options.lock ?? fileURLToPath(new URL('./model-lock.json',import.meta.url));
    const lock = validateLock(await readJson(lockPath,1024*1024));
    if (command === 'runtime') {
      const api=await installedRuntime(options.runtime,lock,options['runtime-candidate']);requireValue(typeof api.EmbeddingGemma2Model==='function' && api.env.allowRemoteModels===false,'Missing Gemma model or offline configuration');
      let blocked=false;try{await fetch('https://example.invalid/offline-probe');}catch(error){blocked=error.message==='Network requests are disabled in the offline evaluator';}
      requireValue(blocked,'JS network gate is unavailable');
      console.log(JSON.stringify({runtime:lock.runtime,runtimeCandidate:options['runtime-candidate']?candidateId:null,gemmaClass:true,remoteModels:false,jsFetchBlocked:true,nativeTelemetryAudit:'pending'}));return;
    }
    if (command === 'verify') {
      await verifyBundle(lock,options.bundle);console.log(JSON.stringify({verified:true,model:lock.modelId,revision:lock.revision,weightsDownloaded:false}));return;
    }
    const corpus = await readJson(options.corpus,1024*1024);
    validateCorpus(corpus);
    const started = performance.now();
    const encoder = await createGemmaEncoder({lock,bundle:options.bundle,runtime:options.runtime,candidate:options['runtime-candidate'],dimensions:options.dimensions ? Number(options.dimensions) : 512});
    try {
      const loadMilliseconds = performance.now()-started;
      const index = await buildIndex(corpus,path.dirname(path.resolve(options.corpus)),encoder,{space:encoder.space,dimensions:encoder.dimensions});
      index.measurement.loadAndVerificationMilliseconds = loadMilliseconds;
      index.measurement.runtime = encoder.runtimeProfile;
      await verifyBundle(lock,options.bundle);
      await writeExclusive(options.out,index);
      console.log(JSON.stringify({encoded:true,space:index.space,documents:index.items.length,queries:index.queries.length,output:options.out}));
    } finally { await encoder.dispose(); }
  } else if (command === 'score') {
    await writeExclusive(options.out,evaluate(await readJson(options.index),await readJson(options.corpus,1024*1024),options.k ? Number(options.k) : 10));
    console.log('Scored vector set; this does not certify actual model inference.');
  } else {
    await writeExclusive(options.out,compare(await readJson(options.baseline),await readJson(options.candidate)));
    console.log('Compared matching judged-corpus reports.');
  }
}
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main(process.argv.slice(2)).catch(error=>{console.error(error.message);process.exitCode=1;});
