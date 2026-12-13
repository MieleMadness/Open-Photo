import {useEffect,useRef,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {Film,Image as ImageIcon} from "lucide-react";

import {libraryPreviews} from "./previewService";
import {requestEditorImage} from "./editorImageQueue";

const cache=new Map<string,string>();

/** A placeholder only. Playback always obtains its own native source grant. */
export function cachedEditorPoster(root:string,path:string,sha256:string){
  return cache.get(JSON.stringify([root,path,sha256,false]))||libraryPreviews.peekVideoPoster(root,path,sha256);
}

/** Lazy, bounded posters never start a decoder for every item in the media bin at once. */
export function EditorPoster({root,path,identity,filmstrip=false,photo=false,clipStart=0,clipEnd=0}:{root?:string;path?:string;identity:string;filmstrip?:boolean;photo?:boolean;clipStart?:number;clipEnd?:number}){
  const host=useRef<HTMLSpanElement>(null),[source,setSource]=useState("");
  useEffect(()=>{
    setSource("");if(!root||!path)return;
    const key=JSON.stringify([root,path,identity,photo]);
    let stop:(()=>void)|undefined,started=false;
    const start=()=>{
      if(started)return;
      started=true;observer?.disconnect();
      const cached=photo?cache.get(key):cachedEditorPoster(root,path,identity);
      if(cached){setSource(cached);return;}
      stop=requestEditorImage(key,false,async()=>{
        const image=await invoke<string>(photo?"preview_image":"video_poster",{root,path,maxEdge:320});
        if(typeof image==="string"&&image){
          cache.set(key,image);
          while(cache.size>100)cache.delete(cache.keys().next().value!);
        }
        return image;
      },setSource);
    };
    const observer=typeof IntersectionObserver!=="undefined"?new IntersectionObserver(entries=>{if(entries.some(e=>e.isIntersecting))start();},{rootMargin:"120px"}):null;
    if(observer&&host.current)observer.observe(host.current);else start();
    return()=>{started=true;stop?.();observer?.disconnect();};
  },[root,path,identity,photo]);
  if(filmstrip&&!photo)return <TimelineFrames root={root} path={path} identity={identity} start={clipStart} end={clipEnd} fallback={source} host={host}/>;
  return <span ref={host} className={filmstrip?"editor-poster editor-filmstrip":"editor-poster"} aria-hidden="true">{source?(filmstrip?<span className="editor-filmstrip-frames">{[0,1,2,3].map(frame=><img key={frame} src={source} alt="" loading="lazy"/>)}</span>:<img src={source} alt="" loading="lazy"/>):photo?<ImageIcon size={24}/>:<Film size={24}/>}</span>;
}

/** One request lane for visible timeline clips; hidden/unmounted clips don't queue more work. */
const frameCache=new Map<string,string>();
function TimelineFrames({root,path,identity,start,end,fallback,host}:{root?:string;path?:string;identity:string;start:number;end:number;fallback:string;host:React.RefObject<HTMLSpanElement|null>}){
  const [frames,setFrames]=useState<string[]>([]);
  const [visible,setVisible]=useState(false);
  const [frameCount,setFrameCount]=useState(4);
  useEffect(()=>{
    const element=host.current;
    if(!element)return;
    const measure=()=>setFrameCount(Math.max(1,Math.min(8,Math.ceil((element.getBoundingClientRect().width||320)/90))));
    measure();
    if(typeof ResizeObserver==="undefined")return;
    const observer=new ResizeObserver(measure);
    observer.observe(element);
    return()=>observer.disconnect();
  },[host]);
  useEffect(()=>{
    const element=host.current;
    if(!element)return;
    if(typeof IntersectionObserver==="undefined"){setVisible(true);return;}
    const observer=new IntersectionObserver(entries=>setVisible(entries.some(e=>e.isIntersecting)),{rootMargin:"100px"});
    observer.observe(element);
    return()=>observer.disconnect();
  },[host]);
  useEffect(()=>{
    let cancelled=false;
    const unsubscribe:Array<()=>void>=[];
    if(!visible||!root||!path||!Number.isFinite(start)||!Number.isFinite(end)||end<=start){setFrames([]);return;}
    const timestamps=Array.from({length:frameCount},(_,i)=>start+(end-start)*(i+.5)/frameCount);
    const keys=timestamps.map(time=>JSON.stringify([root,path,identity,Math.round(time*1000)]));
    const initial=keys.map(key=>frameCache.get(key)||"");
    setFrames(initial);
    // A brief debounce collapses rapid zoom/resize changes before queuing native work.
    const timer=window.setTimeout(()=>{
      if(cancelled)return;
      keys.forEach((key,index)=>{
        if(initial[index])return;
        const show=(image:string)=>setFrames(previous=>{
          const next=[...previous];next[index]=image;return next;
        });
        const cached=frameCache.get(key);
        if(cached){show(cached);return;}
        unsubscribe.push(requestEditorImage(key,true,async()=>{
          const image=await invoke<string>("video_timeline_frame",{root,path,seconds:timestamps[index]});
          if(typeof image==="string"&&image){
            frameCache.set(key,image);
            while(frameCache.size>96)frameCache.delete(frameCache.keys().next().value!);
          }
          return image;
        },show));
      });
    },120);
    return()=>{cancelled=true;window.clearTimeout(timer);unsubscribe.forEach(stop=>stop());};
  },[visible,root,path,identity,start,end,frameCount]);
  return <span ref={host} className="editor-poster editor-filmstrip" aria-hidden="true"><span className="editor-filmstrip-frames">{Array.from({length:frameCount},(_,index)=><img key={index} style={{flexBasis:`${100/frameCount}%`,width:`${100/frameCount}%`}} src={frames[index]||fallback||undefined} alt="" loading="lazy"/>)}</span></span>;
}
