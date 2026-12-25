import {useEffect,useRef,useState} from "react";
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
type Shown={src:string;version:string};
async function load(session:FamilyTreeSession,folder:string,path:string,version:string|undefined,signal:AbortSignal):Promise<Shown|undefined>{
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
 * `version` is the confirmed content of a link. `onShown` tells which content is visible.
 */
export function FamilyThumbnail({session,folder,path,version,name,onShown}:{session:FamilyTreeSession;folder:string;path:string;version?:string;name:string;onShown?:(version:string|null)=>void}){
  const [src,setSrc]=useState(""),[failed,setFailed]=useState(false),tell=useRef(onShown);
  tell.current=onShown;
  useEffect(()=>{
    const leave=new AbortController();
    setSrc("");setFailed(false);tell.current?.(null);
    void inTurn(leave.signal,()=>load(session,folder,path,version,leave.signal)).catch(()=>undefined).then(shown=>{
      if(leave.signal.aborted)return;
      if(!shown){setFailed(true);return;}
      setSrc(shown.src);tell.current?.(shown.version);
    });
    return()=>leave.abort();
  },[session,folder,path,version]);
  return src?<img className="photo-image" src={src} alt={name}/>:<div className="photo-fallback"><Images size={28}/><small>{failed?"Preview unavailable":"Loading preview…"}</small></div>;
}
