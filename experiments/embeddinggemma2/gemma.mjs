import path from 'node:path';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {verifyCandidate,candidateId} from './runtime-candidate.mjs';
import {readJson, verifyBundle, requireValue, normalize, modelSpace, pngDimensions,encodingPolicy} from './core.mjs';

export const queryPrefix = encodingPolicy.queryPrefix;
export const documentPrefix = encodingPolicy.documentPrefix;
// Processor/model records are flat tensor maps. Deduplicate underlying tensors
// because a runtime can expose multiple wrappers around the same allocation.
export function releaseTensors(...records) {
  const seen=new Set(),errors=[];
  for(const record of records)for(const tensor of Object.values(record??{})){
    if(!Array.isArray(tensor?.dims) || typeof tensor.dispose!=='function')continue;
    const identity=tensor.ort_tensor??tensor;
    if(seen.has(identity))continue;seen.add(identity);
    try{tensor.dispose();}catch(error){errors.push(error);}
  }
  return errors;
}
export function offlinePolicy(api) {
  api.env.allowRemoteModels = false;
  api.env.allowLocalModels = true;
  api.env.useFSCache = false;
  api.env.useBrowserCache = false;
}
export async function installedRuntime(root, lock, candidate) {
  const metadata = await readJson(path.join(root,'node_modules','@huggingface','transformers','package.json'),1024*1024);
  requireValue(metadata.name === lock.runtime.package && metadata.version === lock.runtime.version, 'Runtime version mismatch');
  // No model assets, metadata or helper code may be fetched by the JS loader.
  globalThis.fetch = async () => { throw Error('Network requests are disabled in the offline evaluator'); };
  const require = createRequire(path.join(path.resolve(root),'package.json'));
  const selected=candidate?await verifyCandidate(root,candidate):null;
  const imported = await import(pathToFileURL(selected?.file??require.resolve('@huggingface/transformers')).href);
  const api = imported.AutoModel ? imported : imported.default;
  requireValue(api?.AutoModel && api.AutoConfig && api.AutoProcessor && api.RawImage, 'Runtime lacks the required multimodal API');
  offlinePolicy(api);
  return api;
}
export async function createGemmaEncoder({lock, bundle, runtime, dimensions = 512, candidate}, loadRuntime = installedRuntime) {
  const root = await verifyBundle(lock,bundle), space = modelSpace(lock,dimensions);
  const api = await loadRuntime(runtime,lock,candidate); offlinePolicy(api);
  const options = {local_files_only:true};
  const config = await api.AutoConfig.from_pretrained(root,options);
  requireValue(config.vision_config, 'Pinned model lacks a vision encoder');
  config.audio_config = null;
  let processor = await api.AutoProcessor.from_pretrained(root,options);
  requireValue(processor.image_processor, 'Pinned processor lacks image processing');
  processor.image_processor.max_soft_tokens = encodingPolicy.visionTokens;
  let model = await api.AutoModel.from_pretrained(root,{...options,config,device:'cpu',dtype:'q8',session_options:{intraOpNumThreads:1,interOpNumThreads:1}});
  let disposed = false,disposePromise;
  return {
    space, dimensions, runtimeProfile:{...lock.runtime,intraOpNumThreads:1,interOpNumThreads:1,tensorCleanup:'explicit-v1',runtimeCandidate:candidate?candidateId:null},
    async encode(input) {
      requireValue(!disposed,'Encoder is disposed');
      let tensors,outputs,result,failure;
      try {
        if (input.type === 'image') {
          requireValue(Buffer.isBuffer(input.bytes) && input.bytes.length <= 16*1024*1024,'Bounded image bytes required');
          pngDimensions(input.bytes);
          const image = await api.RawImage.fromBlob(new Blob([input.bytes],{type:'image/png'}));
          tensors = await processor(null,image);
        } else {
          requireValue(['text','query'].includes(input.type) && typeof input.text === 'string' && input.text.trim() && Buffer.byteLength(input.text) <= 4096 && !input.text.includes('\0'), 'Unsupported text input');
          tensors = await processor([(input.type === 'query' ? queryPrefix : documentPrefix)+input.text]);
        }
        outputs = await model(tensors);
        const output = outputs.sentence_embedding;
        requireValue(output && output.dims?.length === 2 && output.dims[0] === 1 && output.dims[1] === 768 && output.data?.length === 768,'Unexpected Gemma output tensor');
        // Copy the embedding before releasing every owned input/output tensor,
        // including unused per-token hidden states and malformed outputs.
        result = normalize(Array.from(output.data),dimensions);
      } catch(error) { failure=error; }
      const errors=releaseTensors(outputs,tensors);
      if(failure && errors.length)throw new AggregateError([failure,...errors],'Inference and tensor cleanup failed');
      if(failure)throw failure;
      if(errors.length)throw new AggregateError(errors,'Tensor cleanup failed');
      return result;
    },
    dispose() {
      disposed=true;
      return disposePromise??=(async()=>{try{await model.dispose();}finally{model=null;processor=null;}})();
    },
  };
}
