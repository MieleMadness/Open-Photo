import {invoke} from "@tauri-apps/api/core";
import {ThumbnailCache} from "./thumbnailCache";

export type PreviewRequest={root:string;path:string;maxEdge:number;sourceVersion?:string|null;bytes:number;modified:number;kind:"image"|"video"|"heic"};
function previewKey(request:PreviewRequest){return JSON.stringify([request.root,request.path,request.sourceVersion??null,request.bytes,request.modified,request.maxEdge,request.kind]);}
// Rust canonicalizes editor bindings to extended Windows paths. Preserve
// case and components, treating only the local drive or UNC prefix as optional.
function binding(path:string){
  return path.replace(/^\\\\\?\\(?=[A-Za-z]:\\)/,"").replace(/^\\\\\?\\UNC\\/,"\\\\");
}
function posterKey(root:string,path:string,digest:string){
  return JSON.stringify([binding(root),binding(path),digest]);
}
type Job={key:string;request:PreviewRequest;controller:AbortController;listeners:Map<(value?:string)=>void,"grid"|"viewer">};
type Load=(request:PreviewRequest,signal:AbortSignal)=>Promise<string>;
/** One owner for deduplication, concurrency, cancellation and content-versioned caches. */
export class PreviewService {
  private waiting:Job[]=[];
  private jobs=new Map<string,Job>();
  private cache=new ThumbnailCache();
  // Keys only. The existing byte-bounded cache owns the image data.
  private posters=new Map<string,string>();
  private running=0;
  private heicRunning=0;
  private gridHolds=0;
  constructor(private load:Load=loadPreview){}
  /** Keep cached and visible viewer previews available. Let in-flight loads finish. */
  holdGrid(){
    this.gridHolds++;
    let held=true;
    return ()=>{
      if(!held)return;
      held=false;
      if(--this.gridHolds===0)this.pump();
    };
  }
  /** Read an already verified thumbnail without starting work or changing eviction order. */
  peek(request:PreviewRequest){
    return request.sourceVersion?this.cache.peek(previewKey(request)):undefined;
  }
  /** Only use after the editor resolves a verified project source. */
  peekVideoPoster(root:string,path:string,sha256:string){
    const key=this.posters.get(posterKey(root,path,sha256));
    return key?this.cache.peek(key):undefined;
  }
  private remember(job:Job,uri:string){
    const {kind,root,path,bytes,sourceVersion}=job.request;
    if(!sourceVersion)return;
    this.cache.set(job.key,uri);
    if(kind!=="video"||!this.cache.peek(job.key))return;
    const version=/^source-v1:(\d+):\d+:\d+:([0-9a-f]{64})$/.exec(sourceVersion);
    if(!version||version[1]!==String(bytes))return;
    const key=posterKey(root,path,version[2]);
    this.posters.delete(key);
    this.posters.set(key,job.key);
    while(this.posters.size>80)this.posters.delete(this.posters.keys().next().value!);
  }
  subscribe(request:PreviewRequest,notify:(value?:string)=>void,surface:"grid"|"viewer"="viewer"){
    const key=previewKey(request);
    const cached=request.sourceVersion?this.cache.get(key):undefined;
    if(cached){notify(cached);return()=>{};}
    let job=this.jobs.get(key);
    if(!job){job={key,request,controller:new AbortController(),listeners:new Map()};this.jobs.set(key,job);this.waiting.push(job);}
    job.listeners.set(notify,surface);this.pump();
    return()=>{
      job.listeners.delete(notify);
      if(!job.listeners.size){job.controller.abort();if(this.jobs.get(key)===job)this.jobs.delete(key);this.pump();}
    };
  }
  private pump(){
    this.waiting=this.waiting.filter(job=>!job.controller.signal.aborted);
    while(this.running<3){
      const index=this.waiting.findIndex(job=>{
        if(job.request.kind==="heic"&&this.heicRunning>=1)return false;
        return !this.gridHolds||Array.from(job.listeners.values()).includes("viewer");
      });
      if(index<0)return;
      const job=this.waiting.splice(index,1)[0];this.running++;
      if(job.request.kind==="heic")this.heicRunning++;
      void this.execute(job);
    }
  }
  private async execute(job:Job){
    let value:string|undefined;
    try{
      const result=await this.load(job.request,job.controller.signal);
      if(!job.controller.signal.aborted&&typeof result==="string"&&result){value=result;this.remember(job,result);}
    }catch{/* The caller retains its preview placeholder on a decode or identity failure. */}
    finally{
      if(this.jobs.get(job.key)===job)this.jobs.delete(job.key);
      this.running--;if(job.request.kind==="heic")this.heicRunning--;
      for(const notify of job.listeners.keys())notify(value);
      this.pump();
    }
  }
}
async function loadPreview(request:PreviewRequest,signal:AbortSignal){
  const {root,path,maxEdge,sourceVersion,kind}=request;
  const binding=sourceVersion?{expectedSourceVersion:sourceVersion}:{};
  if(kind!=="heic")return invoke<string>(kind==="video"?"video_poster":"preview_image",{root,path,maxEdge,...binding});
  const encoded=await invoke<string>("read_iphone_media",{root,path,...binding});
  if(signal.aborted)throw new DOMException("Cancelled","AbortError");
  const {decodeHeicPreview}=await import("./heicPreview");
  if(signal.aborted)throw new DOMException("Cancelled","AbortError");
  return decodeHeicPreview(encoded,maxEdge,signal);
}
export const libraryPreviews=new PreviewService();
