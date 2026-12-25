import {useLayoutEffect,useRef,useState} from "react";
import {Images} from "lucide-react";
import type {FamilyTreeSession} from "./client";

const EDGE=320,AT_ONCE=3;
let running=0;const waiting:(()=>void)[]=[];
/** Files are read a few at a time. Whoever left while waiting is skipped. */
async function inTurn<T>(signal:AbortSignal,work:()=>Promise<T>):Promise<T|undefined>{
  if(running>=AT_ONCE)await new Promise<void>(resolve=>waiting.push(resolve));else running++;
  try{return signal.aborted?undefined:await work();}
  finally{const next=waiting.shift();if(next)next();else running--;}
}
type Loaded={src:string;version:string};
/** One loaded answer. Once `leave` is aborted, nothing it still causes counts. */
type Shown=Loaded&{leave:AbortController;report?:(version:string|null)=>void};
async function load(session:FamilyTreeSession,folder:string,path:string,version:string|undefined,signal:AbortSignal):Promise<Loaded|undefined>{
  const ask=()=>session.preview(folder,path,version);
  let reply=await ask();
  // Any saved setting, such as the volume, refuses a request that is under way. A second
  // one makes every check again. Another workspace answers with `dropped`.
  if(reply.state==="error"&&reply.error.code==="workspace_changed"&&!signal.aborted)reply=await ask();
  if(reply.state!=="ok"||signal.aborted)return undefined;
  if(!/\.hei[cf]$/i.test(path))return {src:reply.value.image,version:reply.value.version};
  const {decodeHeicPreview}=await import("../heicPreview");
  return {src:await decodeHeicPreview(reply.value.image,EDGE,signal),version:reply.value.version};
}

/**
 * One file of this workspace. It does not use the Library's previews or their cache, because
 * those know nothing about excluded folders. Every showing asks again and nothing is kept.
 * `version` is the confirmed content of a link. `onShown` tells which content is visible: only
 * after the browser has loaded and decoded the image, and `null` as soon as that no longer holds.
 */
export function FamilyThumbnail({session,folder,path,version,name,onShown}:{session:FamilyTreeSession;folder:string;path:string;version?:string;name:string;onShown?:(version:string|null)=>void}){
  const [shown,setShown]=useState<Shown|null>(null),[failed,setFailed]=useState(false),tell=useRef(onShown);
  tell.current=onShown;
  // A layout effect takes the old image and its version away before anyone can act on them.
  useLayoutEffect(()=>{
    // What this request finds goes to whoever made it, also when it ends.
    const leave=new AbortController(),report=tell.current;
    setShown(null);setFailed(false);report?.(null);
    void inTurn(leave.signal,()=>load(session,folder,path,version,leave.signal)).catch(()=>undefined).then(loaded=>{
      if(leave.signal.aborted)return;
      if(loaded?.src)setShown({...loaded,leave,report});else setFailed(true);
    });
    return()=>{leave.abort();report?.(null);};
  },[session,folder,path,version]);
  function fail({leave,report}:Shown){
    if(leave.signal.aborted)return;
    leave.abort();setShown(null);setFailed(true);report?.(null);
  }
  async function loaded(image:HTMLImageElement,shown:Shown){
    // A damaged image can still load when its header is intact. Decoding finds that.
    try{await image.decode();}catch{fail(shown);return;}
    if(!shown.leave.signal.aborted)shown.report?.(shown.version);
  }
  return shown?<img className="photo-image" src={shown.src} alt={name} onLoad={event=>void loaded(event.currentTarget,shown)} onError={()=>fail(shown)}/>:<div className="photo-fallback"><Images size={28}/><small>{failed?"Preview unavailable":"Loading preview…"}</small></div>;
}
