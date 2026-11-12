// Reproducible local overlay. Never overwrite the npm-installed runtime bundle.
import * as fs from 'node:fs/promises';
import path from 'node:path';
import {createRequire} from 'node:module';
import {fileURLToPath} from 'node:url';
import {readBytes,readJson,ordinary,sha,requireValue,writeExclusive,canonical} from './core.mjs';

export const candidateId='openphoto-file-response-cancel-v2';
export const originalBundleHash='daaa615b3d336b7e3abb61bcc6bcd07f8068311e2147587d3019bcde81e2d100';
const patches=[
  ['    return result;\n  }\n  if (response instanceof FileResponse) {','    if (response instanceof FileResponse && !response.body?.locked) await response.body?.cancel();\n    return result;\n  }\n  if (response instanceof FileResponse) {'],
  ['  if (response instanceof FileResponse) {\n    return response.filePath;','  if (response instanceof FileResponse) {\n    if (!response.body?.locked) await response.body?.cancel();\n    return response.filePath;'],
  ['  if (cachedResponse instanceof FileResponse) {\n    return cachedResponse.filePath;','  if (cachedResponse instanceof FileResponse) {\n    if (!cachedResponse.body?.locked) await cachedResponse.body?.cancel();\n    return cachedResponse.filePath;'],
];
export function patchBundle(bytes){
  requireValue(sha(bytes)===originalBundleHash,'Unsupported original runtime bundle');
  return Buffer.from(patchLocalResponses(bytes.toString('utf8')));
}
export function patchLocalResponses(source){
  for(const [before,after] of patches){requireValue(source.split(before).length===2,'Runtime patch target is not unique');source=source.replace(before,after);}
  return source;
}
async function sourceBundle(runtime){
  const metadata=await readJson(path.join(runtime,'node_modules','@huggingface','transformers','package.json'));
  requireValue(metadata.name==='@huggingface/transformers' && metadata.version==='4.3.2','Unsupported candidate runtime');
  const require=createRequire(path.join(path.resolve(runtime),'package.json'));
  const source=require.resolve('@huggingface/transformers');
  const bytes=await readBytes(source,16*1024*1024);return {source,bytes,patched:patchBundle(bytes)};
}
export async function verifyCandidate(runtime,directory){
  const root=path.resolve(runtime),expected=path.join(root,'candidates',candidateId);
  requireValue(path.resolve(directory)===expected,'Candidate must use its dedicated runtime-local directory');
  await ordinary(expected,true);
  const {source,patched}=await sourceBundle(root);
  const manifest={schema:1,id:candidateId,package:'@huggingface/transformers',version:'4.3.2',originalSha256:originalBundleHash,candidateSha256:sha(patched),changes:patches.length};
  requireValue(canonical(await readJson(path.join(expected,'manifest.json')))===canonical(manifest),'Candidate manifest mismatch');
  const file=path.join(expected,'transformers.candidate.cjs');
  requireValue(sha(await readBytes(file,16*1024*1024))===manifest.candidateSha256,'Candidate bundle checksum mismatch');
  return {file,manifest,original:source};
}
export async function buildCandidate(runtime){
  const root=await ordinary(runtime,true),{source,bytes,patched}=await sourceBundle(root);
  const parent=path.join(root,'candidates');
  try{await fs.mkdir(parent);}catch(error){if(error.code!=='EEXIST')throw error;}
  await ordinary(parent,true);
  const output=path.join(parent,candidateId);await fs.mkdir(output);
  const manifest={schema:1,id:candidateId,package:'@huggingface/transformers',version:'4.3.2',originalSha256:originalBundleHash,candidateSha256:sha(patched),changes:patches.length};
  await fs.writeFile(path.join(output,'transformers.candidate.cjs'),patched,{flag:'wx'});
  await writeExclusive(path.join(output,'manifest.json'),manifest);
  requireValue(sha(await readBytes(source,16*1024*1024))===sha(bytes),'Original bundle changed during candidate build');
  await verifyCandidate(root,output);return {output,...manifest};
}
if(process.argv[1] && path.resolve(process.argv[1])===fileURLToPath(import.meta.url)){
  Promise.resolve().then(()=>{requireValue(process.argv.length===4 && process.argv[2]==='--runtime','Usage: node runtime-candidate.mjs --runtime DIR');return buildCandidate(process.argv[3]);}).then(result=>console.log(JSON.stringify(result))).catch(error=>{console.error(error.message);process.exitCode=1;});
}
