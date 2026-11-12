import * as fs from 'node:fs/promises';
import path from 'node:path';
import {createHash} from 'node:crypto';

export function requireValue(ok, message) { if (!ok) throw Error(message); }
export const sha = bytes => createHash('sha256').update(bytes).digest('hex');
export function canonical(value) {
  if (Array.isArray(value)) return `[${value.map(canonical).join(',')}]`;
  if (value && typeof value === 'object') return `{${Object.keys(value).sort().map(k => `${JSON.stringify(k)}:${canonical(value[k])}`).join(',')}}`;
  return JSON.stringify(value);
}
export const fingerprint = value => sha(canonical(value));
const digest = value => typeof value === 'string' && /^[a-f0-9]{64}$/.test(value);
const identifier = value => typeof value === 'string' && /^[a-zA-Z0-9_.-]{1,120}$/.test(value);
export const encodingPolicy = Object.freeze({name:'offline-text-png-cpu1-v1',visionTokens:280,queryPrefix:'task: search result | query: ',documentPrefix:'title: none | text: '});
export async function ordinary(file, directory = false) {
  const absolute = path.resolve(file);
  for (let current = absolute;; current = path.dirname(current)) {
    const stat = await fs.lstat(current);
    requireValue(!stat.isSymbolicLink(), 'Linked paths are unsupported');
    requireValue(current === absolute && !directory ? stat.isFile() && stat.nlink === 1 : stat.isDirectory(), 'An ordinary, singly linked input is required');
    if (path.dirname(current) === current) break;
  }
  return absolute;
}
export function child(root, relative) {
  requireValue(typeof relative === 'string' && relative.length <= 512 && !relative.includes('\\') && !relative.includes(':') && !relative.includes('\0') && !path.isAbsolute(relative), 'Invalid relative artifact path');
  requireValue(relative.split('/').every(part => part && part !== '.' && part !== '..'), 'Ambiguous relative path');
  return path.join(root, ...relative.split('/'));
}
export async function readBytes(file, limit) {
  await ordinary(file);
  const handle = await fs.open(file, 'r');
  try {
    const before = await handle.stat();
    requireValue(before.isFile() && before.nlink === 1 && before.size <= limit, 'Input exceeds the read budget or is linked');
    const bytes = Buffer.alloc(before.size + 1);
    let offset = 0;
    while (offset < bytes.length) {
      const {bytesRead} = await handle.read(bytes, offset, bytes.length - offset, null);
      if (!bytesRead) break;
      offset += bytesRead;
    }
    const after = await handle.stat(), now = await fs.lstat(file);
    requireValue(offset === before.size && after.size === before.size && after.mtimeMs === before.mtimeMs && now.dev === before.dev && now.ino === before.ino && now.nlink === 1 && !now.isSymbolicLink(), 'Input changed during read');
    return bytes.subarray(0, offset);
  } finally { await handle.close(); }
}
export async function readJson(file, limit = 32 * 1024 * 1024) { return JSON.parse((await readBytes(file, limit)).toString('utf8').replace(/^\uFEFF/, '')); }
export async function hashFile(file, expectedBytes) {
  await ordinary(file);
  const handle = await fs.open(file, 'r');
  try {
    const before = await handle.stat();
    requireValue(before.isFile() && before.nlink === 1 && before.size === expectedBytes, 'Artifact size/type mismatch');
    const hash = createHash('sha256'), buffer = Buffer.alloc(256 * 1024);
    let total = 0;
    for (;;) {
      const {bytesRead} = await handle.read(buffer, 0, buffer.length, null);
      if (!bytesRead) break;
      total += bytesRead; requireValue(total <= expectedBytes, 'Artifact grew during verification'); hash.update(buffer.subarray(0, bytesRead));
    }
    const after = await handle.stat(), now = await fs.lstat(file);
    requireValue(total === expectedBytes && after.size === before.size && after.mtimeMs === before.mtimeMs && now.dev === before.dev && now.ino === before.ino && now.nlink === 1 && !now.isSymbolicLink(), 'Artifact changed during verification');
    return hash.digest('hex');
  } finally { await handle.close(); }
}
const requiredArtifacts = ['config.json','tokenizer_config.json','processor_config.json','preprocessor_config.json','config_sentence_transformers.json','tokenizer.json','onnx/model_quantized.onnx','onnx/model_quantized.onnx_data','onnx/vision_encoder_quantized.onnx','onnx/vision_encoder_quantized.onnx_data'];
export function validateLock(lock) {
  requireValue(lock?.schema === 1 && lock.modelId === 'onnx-community/embeddinggemma-2-ONNX' && lock.upstream === 'google/embeddinggemma-2' && /^[a-f0-9]{40}$/.test(lock.revision), 'Unsupported model identity/revision');
  requireValue(lock.dtype === 'q8' && lock.nativeDimensions === 768 && canonical(lock.modalities) === canonical(['text','image']), 'Unsupported model profile');
  requireValue(lock.runtime?.package === '@huggingface/transformers' && lock.runtime.version === '4.3.2' && lock.runtime.device === 'cpu', 'Unsupported runtime profile');
  requireValue(Array.isArray(lock.files) && lock.files.length === requiredArtifacts.length, 'Incomplete artifact lock');
  const seen = new Set(); let total = 0;
  for (const entry of lock.files) {
    requireValue(requiredArtifacts.includes(entry.path) && !seen.has(entry.path) && digest(entry.sha256) && Number.isSafeInteger(entry.bytes) && entry.bytes > 0 && entry.bytes <= 512 * 1024 * 1024, 'Invalid artifact entry');
    seen.add(entry.path); total += entry.bytes;
  }
  requireValue(total <= 1024 * 1024 * 1024, 'Artifact bundle exceeds 1 GiB');
  return lock;
}
export async function verifyBundle(lock, root) {
  validateLock(lock); root = await ordinary(root, true);
  const allowed = new Set(lock.files.map(f => f.path)); let count = 0;
  async function walk(directory, prefix = '') {
    for (const name of await fs.readdir(directory)) {
      requireValue(++count <= 16, 'Too many bundle entries');
      const relative = prefix + name, file = child(root, relative), stat = await fs.lstat(file);
      requireValue(!stat.isSymbolicLink(), 'Linked artifact is unsupported');
      if (stat.isDirectory()) { requireValue(relative === 'onnx', 'Unexpected bundle directory'); await walk(file, 'onnx/'); }
      else requireValue(allowed.has(relative), 'Unlisted artifact in closed bundle');
    }
  }
  await walk(root);
  for (const entry of lock.files) requireValue(await hashFile(child(root, entry.path), entry.bytes) === entry.sha256, `Artifact checksum mismatch: ${entry.path}`);
  return root;
}
export function modelSpace(lock, dimensions) {
  validateLock(lock); requireValue([256,512,768].includes(dimensions), 'Unsupported visual embedding dimension');
  const {name:policy,...settings}=encodingPolicy;
  return `eg2-${fingerprint({lock,dimensions,policy,...settings})}`;
}
export function normalize(vector, dimensions = vector?.length) {
  requireValue(Array.isArray(vector) && [256,512,768].includes(dimensions) && vector.length >= dimensions && vector.length <= 768 && vector.every(v => typeof v === 'number' && Number.isFinite(v)), 'Invalid embedding shape/values');
  const slice = vector.slice(0, dimensions), norm = Math.hypot(...slice);
  requireValue(Number.isFinite(norm) && norm > 0, 'Zero/invalid embedding norm');
  return slice.map(v => v / norm);
}
export function validateCorpus(corpus) {
  requireValue(corpus?.schema === 1 && identifier(corpus.id) && Array.isArray(corpus.items) && corpus.items.length > 0 && corpus.items.length <= 1000 && Array.isArray(corpus.queries) && corpus.queries.length > 0 && corpus.queries.length <= 200, 'Invalid/bounded corpus required');
  const ids = new Set(), queries = new Set();
  const text = value => typeof value === 'string' && value.trim() && Buffer.byteLength(value) <= 4096 && !value.includes('\0');
  for (const item of corpus.items) {
    requireValue(identifier(item.id) && !ids.has(item.id), 'Duplicate/invalid document ID'); ids.add(item.id);
    requireValue(item.type === 'text' ? text(item.text) : item.type === 'image' && digest(item.sha256) && typeof item.path === 'string' && item.path.endsWith('.png'), 'Unsupported document');
    if (item.type === 'image') child('.', item.path);
  }
  for (const query of corpus.queries) {
    requireValue(identifier(query.id) && !queries.has(query.id) && text(query.text), 'Duplicate/invalid query'); queries.add(query.id);
    requireValue(Array.isArray(query.relevant) && query.relevant.length > 0 && query.relevant.length <= 1000 && new Set(query.relevant).size === query.relevant.length && query.relevant.every(id => ids.has(id)), 'Invalid/unknown relevance judgments');
  }
  return corpus;
}
export function corpusFingerprint(corpus) {
  validateCorpus(corpus);
  return fingerprint({schema:1,id:corpus.id,items:corpus.items.map(({path:ignored,...item}) => item),queries:corpus.queries});
}
export function pngDimensions(bytes) {
  requireValue(bytes.length >= 33 && bytes.subarray(0,8).equals(Buffer.from([137,80,78,71,13,10,26,10])) && bytes.toString('ascii',12,16) === 'IHDR', 'Only PNG fixtures are supported');
  const width = bytes.readUInt32BE(16), height = bytes.readUInt32BE(20);
  requireValue(width > 0 && height > 0 && width <= 20000 && height <= 20000 && width * height <= 50000000, 'PNG fixture exceeds pixel budget');
  return {width,height};
}
export async function buildIndex(corpus, root, encoder, {space,dimensions,provenance = 'local-inference'}) {
  validateCorpus(corpus); requireValue(typeof space === 'string' && space.length <= 200, 'Embedding space required');
  const before = performance.now(), items = [], queries = []; let sampledRss = process.memoryUsage().rss;
  for (const item of corpus.items) {
    let input = {type:'text',text:item.text}, sourceSha256;
    if (item.type === 'image') {
      const bytes = await readBytes(child(root, item.path), 16 * 1024 * 1024);
      requireValue(sha(bytes) === item.sha256, 'Fixture checksum mismatch'); pngDimensions(bytes);
      input = {type:'image',bytes}; sourceSha256 = item.sha256;
    }
    const started = performance.now(), vector = normalize(await encoder.encode(input), dimensions);
    items.push({id:item.id,vector,sourceSha256:sourceSha256 ?? sha(item.text),milliseconds:performance.now()-started}); sampledRss = Math.max(sampledRss, process.memoryUsage().rss);
  }
  for (const query of corpus.queries) {
    const started = performance.now(), vector = normalize(await encoder.encode({type:'query',text:query.text}), dimensions);
    queries.push({id:query.id,vector,milliseconds:performance.now()-started}); sampledRss = Math.max(sampledRss, process.memoryUsage().rss);
  }
  return {schema:1,kind:'gemma-evaluation-index',space,dimensions,provenance,corpusFingerprint:corpusFingerprint(corpus),items,queries,measurement:{milliseconds:performance.now()-before,sampledRssBytes:sampledRss,node:process.version,platform:process.platform,architecture:process.arch}};
}
export function evaluate(index, corpus, k = 10) {
  validateCorpus(corpus);
  requireValue(index?.schema === 1 && index.kind === 'gemma-evaluation-index' && typeof index.space === 'string' && index.space.length > 0 && index.space.length <= 200 && index.corpusFingerprint === corpusFingerprint(corpus) && [256,512,768].includes(index.dimensions), 'Index/corpus/space mismatch');
  requireValue(Number.isInteger(k) && k >= 1 && k <= 100, 'Invalid top-k');
  requireValue(Array.isArray(index.items) && index.items.length === corpus.items.length && Array.isArray(index.queries) && index.queries.length === corpus.queries.length, 'Incomplete vector set');
  function mapVectors(rows, expected) {
    const result = new Map();
    for (const row of rows) { requireValue(expected.has(row.id) && !result.has(row.id) && row.vector?.length === index.dimensions, 'Duplicate/unknown vector ID or dimensions'); result.set(row.id,normalize(row.vector,index.dimensions)); }
    return result;
  }
  const items = mapVectors(index.items, new Set(corpus.items.map(i => i.id))), queries = mapVectors(index.queries,new Set(corpus.queries.map(q => q.id)));
  for (const row of index.items) {
    const item=corpus.items.find(item=>item.id===row.id);
    requireValue(row.sourceSha256===(item.type==='image'?item.sha256:sha(item.text)), 'Vector source fingerprint mismatch');
  }
  const perQuery = corpus.queries.map(query => {
    const vector = queries.get(query.id), relevant = new Set(query.relevant);
    const ranked = [...items].map(([id,value]) => ({id,score:value.reduce((sum,v,i) => sum + v * vector[i],0)})).sort((a,b) => b.score-a.score || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)).slice(0,k);
    const hits = ranked.map((row,i) => relevant.has(row.id) ? i+1 : 0).filter(Boolean);
    const ideal = Array.from({length:Math.min(k,relevant.size)},(_,i) => 1/Math.log2(i+2)).reduce((a,b) => a+b,0);
    return {id:query.id,recall:hits.length/relevant.size,hit:Number(hits.length>0),mrr:hits.length?1/hits[0]:0,ndcg:hits.reduce((sum,rank)=>sum+1/Math.log2(rank+1),0)/ideal,ranking:ranked};
  });
  const mean = key => perQuery.reduce((sum,q) => sum+q[key],0)/perQuery.length;
  return {schema:1,kind:'gemma-evaluation-report',space:index.space,provenance:index.provenance,corpusFingerprint:index.corpusFingerprint,indexFingerprint:fingerprint(index),k,queryCount:perQuery.length,metrics:{recall:mean('recall'),hit:mean('hit'),mrr:mean('mrr'),ndcg:mean('ndcg')},perQuery};
}
export function compare(baseline,candidate) {
  const keys=['recall','hit','mrr','ndcg'];
  for (const report of [baseline,candidate]) requireValue(typeof report?.space === 'string' && report.space.length > 0 && report.space.length <= 200, 'Comparison requires a model-space identity');
  for (const report of [baseline,candidate]) requireValue(report?.schema === 1 && report.kind === 'gemma-evaluation-report' && digest(report.corpusFingerprint) && digest(report.indexFingerprint) && Number.isInteger(report.k) && report.k>0 && report.k<=100 && Number.isInteger(report.queryCount) && report.queryCount>0 && keys.every(key=>typeof report.metrics?.[key] === 'number' && Number.isFinite(report.metrics[key]) && report.metrics[key]>=0 && report.metrics[key]<=1), 'Invalid comparison report');
  requireValue(baseline.corpusFingerprint === candidate.corpusFingerprint && baseline.k === candidate.k && baseline.queryCount === candidate.queryCount && baseline.space !== candidate.space, 'Comparison requires identical corpus/judgments/top-k and different model spaces');
  return {schema:1,kind:'gemma-evaluation-comparison',corpusFingerprint:baseline.corpusFingerprint,k:baseline.k,baselineSpace:baseline.space,candidateSpace:candidate.space,delta:Object.fromEntries(keys.map(key=>[key,candidate.metrics[key]-baseline.metrics[key]])),note:'Metric differences alone do not certify model identity, runtime compatibility or adoption.'};
}
export async function writeExclusive(file, value) {
  requireValue(path.extname(file) === '.json', 'Evaluation output must be JSON');
  await ordinary(path.dirname(path.resolve(file)),true);
  const handle = await fs.open(file,'wx');
  try { await handle.writeFile(JSON.stringify(value,null,2)+'\n'); await handle.sync(); } finally { await handle.close(); }
}
