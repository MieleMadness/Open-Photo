// Admit explicit native fixture exports to the common scored-vector schema.
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {canonical,fingerprint,readJson,requireValue,validateCorpus,corpusFingerprint,evaluate,writeExclusive} from './core.mjs';

export const openclipHashes=Object.freeze({vision:'7e14f76233d0c840c0621b1ef68f5877efe9357850782b1bbaf0c01693f73b43',text:'252b86e0ef1fc95b22cfd52fbf647142727fdbecc152556ffe0fba0b10a80370',tokenizer:'b556ac8c99757ffb677208af34bc8c6721572114111a6e0aaf5fa69ff0b8d842'});
const runtime={package:'ort',version:'2.0.0-rc.15',provider:'cpu',telemetry:false};
const preprocessing='production OpenCLIP oriented image preprocessing and 77-token text policy';
export function importNativeVectors(raw,corpus){
  validateCorpus(corpus);
  requireValue(raw?.schema===1 && raw.kind==='openclip-native-fixture-vectors' && raw.syntheticOnly===true && raw.fixturesPreserved===true && raw.modelsReverified===true,'Unverified native fixture export');
  requireValue(canonical(raw.corpus)===canonical(corpus),'Native export corpus mismatch');
  requireValue(canonical(raw.modelHashes)===canonical(openclipHashes) && canonical(raw.runtime)===canonical(runtime) && raw.preprocessing===preprocessing && raw.appVersion==='0.56.140','Unsupported native model/runtime/preprocessing identity');
  const index={schema:1,kind:'gemma-evaluation-index',dimensions:512,space:'openclip-native-'+fingerprint({modelHashes:openclipHashes,runtime,preprocessing,appVersion:raw.appVersion}),provenance:'imported-native-fixture-export',corpusFingerprint:corpusFingerprint(corpus),items:raw.items,queries:raw.queries,measurement:raw.measurement};
  // Enforce IDs, shapes, finite/nonzero vectors, source fingerprints and corpus.
  evaluate(index,corpus,1);return index;
}
async function main(args){
  requireValue(args.length===6 && args[0]==='--vectors' && args[2]==='--corpus' && args[4]==='--out','Usage: node openclip-import.mjs --vectors FILE --corpus FILE --out NEW.json');
  const root=path.dirname(path.resolve(args[3])),relative=path.relative(root,path.resolve(args[5]));
  requireValue(relative==='..' || relative.startsWith('..'+path.sep) || path.isAbsolute(relative),'Output must be outside fixture corpus');
  await writeExclusive(args[5],importNativeVectors(await readJson(args[1]),await readJson(args[3],16*1024)));
  console.log('Imported native vector export; provenance depends on the explicit native run evidence.');
}
if(process.argv[1] && path.resolve(process.argv[1])===fileURLToPath(import.meta.url))main(process.argv.slice(2)).catch(error=>{console.error(error.message);process.exitCode=1;});
