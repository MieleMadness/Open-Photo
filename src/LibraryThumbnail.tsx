import {useEffect,useState} from "react";
import {Images} from "lucide-react";
import {convertFileSrc,invoke} from "@tauri-apps/api/core";
import {libraryPreviews} from "./previewService";
import {useReleasingVideoRef} from "./mediaPlayback";

function HoverVideo({src,name}:{src:string;name:string}){
  const [,bindVideo]=useReleasingVideoRef();
  return <video ref={bindVideo} className="library-hover-video" src={src} muted loop autoPlay playsInline preload="metadata" aria-label={"Preview "+name}/>;
}

type Media={path:string;name:string;extension:string;bytes:number;modified_unix:number;source_version?:string|null};
export function LibraryThumbnail({root,photo,maxEdge,hoverVideoPath,grid=false,hoverDisabled=false}:{grid?:boolean;hoverDisabled?:boolean;root:string;photo:Media;maxEdge:number;hoverVideoPath?:string}){
  const [src,setSrc]=useState(""),[failed,setFailed]=useState(false),[hovering,setHovering]=useState(false),[hoverSrc,setHoverSrc]=useState("");
  useEffect(()=>{
    setSrc("");setFailed(false);
    if(!root||!("__TAURI_INTERNALS__" in window))return;
    const extension=photo.extension.toLowerCase(),kind=["heic","heif"].includes(extension)?"heic":["mov","mp4","m4v","avi","mkv","webm"].includes(extension)?"video":"image";
    return libraryPreviews.subscribe({root,path:photo.path,maxEdge,sourceVersion:photo.source_version,bytes:photo.bytes,modified:photo.modified_unix,kind},value=>{if(value)setSrc(value);else setFailed(true);},grid?"grid":"viewer");
  },[root,photo.path,photo.extension,photo.source_version,photo.bytes,photo.modified_unix,maxEdge,grid]);
  useEffect(()=>{
    let active=true;setHoverSrc("");
    if(hoverDisabled&&hovering){setHovering(false);return;}
    if(!hovering||!hoverVideoPath||!root||!("__TAURI_INTERNALS__" in window))return;
    const stop=()=>setHovering(false);
    window.addEventListener("blur",stop);
    document.addEventListener("visibilitychange",stop);
    // Skip brief pointer crossings and clicks that open the full player.
    const timer=setTimeout(()=>{
      void invoke<string>("video_source",{root,path:hoverVideoPath})
        .then(path=>{if(active)setHoverSrc(convertFileSrc(path));}).catch(()=>{});
    },180);
    return()=>{
      active=false;clearTimeout(timer);
      window.removeEventListener("blur",stop);
      document.removeEventListener("visibilitychange",stop);
    };
  },[hovering,hoverDisabled,hoverVideoPath,root,photo.source_version]);
  const still=src?<img className="photo-image" src={src} alt={photo.name} loading="lazy"/>:<div className="photo-fallback"><Images size={28}/><small>{failed?"Preview unavailable":"Loading preview…"}</small></div>;
  return hoverVideoPath?<span className="library-hover-preview" onPointerEnter={event=>{if(!hoverDisabled&&!document.hidden&&event.pointerType!=="touch")setHovering(true);}} onPointerDown={()=>setHovering(false)} onPointerCancel={()=>setHovering(false)} onPointerLeave={()=>setHovering(false)}>{still}{!hoverDisabled&&hovering&&hoverSrc&&<HoverVideo src={hoverSrc} name={photo.name}/>}</span>:still;
}
