import path from 'node:path';
import {createRequire} from 'node:module';
import {pathToFileURL} from 'node:url';
import {readJson, verifyBundle, requireValue, normalize, modelSpace, pngDimensions,encodingPolicy} from './core.mjs';

export const queryPrefix = encodingPolicy.queryPrefix;
export const documentPrefix = encodingPolicy.documentPrefix;
export function offlinePolicy(api) {
  api.env.allowRemoteModels = false;
  api.env.allowLocalModels = true;
  api.env.useFSCache = false;
  api.env.useBrowserCache = false;
}
export async function installedRuntime(root, lock) {
  const metadata = await readJson(path.join(root,'node_modules','@huggingface','transformers','package.json'),1024*1024);
  requireValue(metadata.name === lock.runtime.package && metadata.version === lock.runtime.version, 'Runtime version mismatch');
  // No model assets, metadata or helper code may be fetched by the JS loader.
  globalThis.fetch = async () => { throw Error('Network requests are disabled in the offline evaluator'); };
  const require = createRequire(path.join(path.resolve(root),'package.json'));
  const imported = await import(pathToFileURL(require.resolve('@huggingface/transformers')).href);
  const api = imported.AutoModel ? imported : imported.default;
  requireValue(api?.AutoModel && api.AutoConfig && api.AutoProcessor && api.RawImage, 'Runtime lacks the required multimodal API');
  offlinePolicy(api);
  return api;
}
export async function createGemmaEncoder({lock, bundle, runtime, dimensions = 512}, loadRuntime = installedRuntime) {
  const root = await verifyBundle(lock,bundle), space = modelSpace(lock,dimensions);
  const api = await loadRuntime(runtime,lock); offlinePolicy(api);
  const options = {local_files_only:true};
  const config = await api.AutoConfig.from_pretrained(root,options);
  requireValue(config.vision_config, 'Pinned model lacks a vision encoder');
  config.audio_config = null;
  const processor = await api.AutoProcessor.from_pretrained(root,options);
  requireValue(processor.image_processor, 'Pinned processor lacks image processing');
  processor.image_processor.max_soft_tokens = encodingPolicy.visionTokens;
  const model = await api.AutoModel.from_pretrained(root,{...options,config,device:'cpu',dtype:'q8',session_options:{intraOpNumThreads:1,interOpNumThreads:1}});
  let disposed = false;
  return {
    space, dimensions, runtimeProfile:{...lock.runtime,intraOpNumThreads:1,interOpNumThreads:1},
    async encode(input) {
      requireValue(!disposed,'Encoder is disposed');
      let tensors;
      if (input.type === 'image') {
        requireValue(Buffer.isBuffer(input.bytes) && input.bytes.length <= 16*1024*1024,'Bounded image bytes required');
        pngDimensions(input.bytes);
        const image = await api.RawImage.fromBlob(new Blob([input.bytes],{type:'image/png'}));
        tensors = await processor(null,image);
      } else {
        requireValue(['text','query'].includes(input.type) && typeof input.text === 'string' && input.text.trim() && Buffer.byteLength(input.text) <= 4096 && !input.text.includes('\0'), 'Unsupported text input');
        tensors = await processor([(input.type === 'query' ? queryPrefix : documentPrefix)+input.text]);
      }
      const output = (await model(tensors)).sentence_embedding;
      requireValue(output && output.dims?.length === 2 && output.dims[0] === 1 && output.dims[1] === 768 && output.data?.length === 768,'Unexpected Gemma output tensor');
      return normalize(Array.from(output.data),dimensions);
    },
    async dispose() { if (!disposed) { disposed = true; await model.dispose(); } },
  };
}
