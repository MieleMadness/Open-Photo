import {useEffect,useMemo,useRef,useState} from "react";
import {open} from "@tauri-apps/plugin-dialog";
import {LibraryThumbnail} from "../LibraryThumbnail";
import type {FamilyTreeSession} from "./client";
import {FamilySuggestions} from "./FamilySuggestions";
import type {LinkedPhoto,LinkedPhotos,PhotoOwner,PhotoState} from "./records";

const EXTENSIONS=["jpg","jpeg","png","webp","gif","tif","tiff","bmp","heic","heif","avif","dng","cr2","cr3","nef","arw","raf","iiq","mov","mp4","m4v","avi","mkv","webm"];
const PROBLEM:Record<Exclude<PhotoState,"available">,string>={
  changed:"This file changed after it was linked. Check it, then confirm it again.",
  missing:"Not found. It may have moved, or its drive may be disconnected.",
  excluded:"In a folder that this workspace excludes.",
  folder_removed:"Its folder is no longer part of this workspace.",
};
const nameOf=(path:string)=>path.split(/[\\/]/).at(-1)||path;
/** A version is `source-v1:bytes:seconds:nanoseconds:hash`. */
export function media(photo:LinkedPhoto){
  const [,bytes,modified]=photo.version.split(":"),name=nameOf(photo.path);
  return {path:photo.path,name,extension:name.split(".").at(-1)??"",bytes:Number(bytes)||0,modified_unix:Number(modified)||0,source_version:photo.version};
}

/** Photos and videos that someone chose for a person or an event. Give it the owner's ID as its `key`. */
export function FamilyPhotos({session,dataset,owner:given,name,merged,onPortrait,recognised}:{session:FamilyTreeSession;dataset:string;owner:PhotoOwner;name:string;/** Names of people shown as this person. */merged?:Map<string,string>;/** The portrait of this person changed. */onPortrait?:()=>void;/** Where to look for recognised people. Leave it out while recognition is off. */recognised?:{workspace:string;roots:string[]}}){
  const [shown,setShown]=useState<LinkedPhotos|null>(null),[removed,setRemoved]=useState<LinkedPhotos|null>(null);
  const [error,setError]=useState(""),[message,setMessage]=useState(""),[portrait,setPortrait]=useState<string|null>(null),[busy,setBusy]=useState(false);
  const kind="person" in given?"person":"event",id="person" in given?given.person:given.event;
  // A caller may write the owner in place, so keep one object for the same ID.
  const as=(value:string):PhotoOwner=>kind==="person"?{person:value}:{event:value},owner=useMemo(()=>as(id),[kind,id]); // eslint-disable-line react-hooks/exhaustive-deps
  const alive=useRef(true),turn=useRef(0);
  async function load(count=0){
    const own=++turn.current,keep=async(archived:boolean)=>{
      const photos:LinkedPhoto[]=[];let total=0;
      // Read again as many pages as were open.
      do{
        const reply=await session.photos(dataset,owner,{archived,offset:photos.length});
        if(!alive.current||own!==turn.current||reply.state==="dropped")return;
        if(reply.state==="error"){setError(reply.error.message);return;}
        total=reply.value.total;photos.push(...reply.value.photos);
        if(!reply.value.photos.length)break;
      }while(!archived&&photos.length<Math.min(count,total));
      return {total,photos};
    };
    const [open,gone,chosen]=await Promise.all([keep(false),keep(true),kind==="person"?session.portraits(dataset,[id]):null]);
    if(!alive.current||own!==turn.current)return;
    if(chosen?.state==="ok")setPortrait(chosen.value[0]?.photo.id??null);
    if(open)setShown(open);if(gone)setRemoved(gone);
  }
  useEffect(()=>{alive.current=true;void load();return()=>{alive.current=false;};},[session,dataset,owner]); // eslint-disable-line react-hooks/exhaustive-deps

  /** Works through every item, so one refused file does not stop the others. */
  async function run(steps:(()=>ReturnType<FamilyTreeSession["linkPhoto"]>)[],done:(saved:number)=>string){
    setBusy(true);setError("");setMessage("");
    let saved=0,problem="";
    for(const step of steps){
      const reply=await step();
      if(!alive.current||reply.state==="dropped")return 0;
      if(reply.state==="ok")saved++;else problem=reply.error.message;
    }
    await load(shown?.photos.length);
    if(!alive.current)return 0;
    setBusy(false);setMessage(saved?done(saved):"");
    if(problem)setError(steps.length>1?`${steps.length-saved} of ${steps.length} files were not linked. ${problem}`:problem);
    return saved;
  }
  async function choose(){
    let chosen:string[]|string|null;
    try{chosen=await open({multiple:true,title:`Photos and videos of ${name}`,filters:[{name:"Photos and videos",extensions:EXTENSIONS}]});}
    catch{if(alive.current)setError("The file window could not be opened.");return;}
    const files=typeof chosen==="string"?[chosen]:chosen??[];
    if(files.length&&alive.current)await run(files.map(file=>()=>session.linkPhoto(dataset,owner,file)),saved=>saved===1?"1 file linked.":`${saved} files linked.`);
  }
  /** Every link into the moved folder follows, also those of other people. */
  async function follow(photo:LinkedPhoto){
    let to:string|string[]|null;
    try{to=await open({directory:true,title:`Choose the folder that holds ${nameOf(photo.path)} now`});}
    catch{if(alive.current)setError("The folder window could not be opened.");return;}
    if(typeof to!=="string"||!alive.current)return;
    setBusy(true);setError("");setMessage("");
    const reply=await session.relinkPhotos(dataset,photo.path,to);
    if(!alive.current||reply.state==="dropped")return;
    await load(shown?.photos.length);
    if(!alive.current)return;
    setBusy(false);
    if(reply.state==="error"){setError(reply.error.message);return;}
    const {moved,not_found,kept}=reply.value,left=not_found+kept;
    if(moved){setMessage(`${moved===1?"1 link now points":`${moved} links now point`} to the new folder.`);onPortrait?.();}
    if(left||!moved)setError(`${left===1?"1 link stays as it was":left?`${left} links stay as they were`:"Nothing was changed"}, because the same file was not found there${kept?" or is already linked":""}.`);
  }
  const archive=(photo:LinkedPhoto,archived:boolean)=>run([()=>session.change(dataset,{change:"archive",record:kind==="person"?"photo":"event_photo",edit:{id:photo.id,revision:photo.revision},archived})],()=>archived?"Link removed. The file was not changed.":"Link restored.");

  const stand=async(photo:string|null)=>{await run([()=>session.change(dataset,{change:"portrait",person:id,photo})],()=>photo?`This is now the portrait of ${name}.`:`${name} has no portrait now.`);if(alive.current)onPortrait?.();};

  return <section aria-label={`Photos of ${name}`}><header><h3>Photos</h3><button className="text-button" disabled={busy} onClick={()=>void choose()}>Link photos</button></header>
    <p role="status">{busy?"Working…":message}</p>{error&&<p role="alert">{error}</p>}
    {shown&&shown.photos.length>0&&<ul className="family-photos">{shown.photos.map(photo=>{
      const file=nameOf(photo.path),source=photo.owner!==id&&merged?.get(photo.owner);
      return <li key={photo.id}><div className="family-photo">{photo.state==="available"?<LibraryThumbnail grid root={photo.folder} photo={media(photo)} maxEdge={320}/>:<p>{PROBLEM[photo.state]}</p>}</div>
        <p title={photo.path}>{file}</p>{photo.id===portrait&&<p>Portrait</p>}{source&&<p>Linked to {source}</p>}
        <div className="family-tree-actions">{photo.state==="changed"&&<button className="text-button" disabled={busy} aria-label={`Confirm ${file} again`} onClick={()=>void run([()=>session.linkPhoto(dataset,as(photo.owner),photo.path)],()=>"The current file is confirmed.")}>Confirm again</button>}
          {(photo.state==="missing"||photo.state==="folder_removed")&&<button className="text-button" disabled={busy} aria-label={`Find the folder of ${file}`} onClick={()=>void follow(photo)}>Find its folder</button>}
          <button className="text-button" disabled={busy} aria-label={`Remove link to ${file}`} onClick={()=>void archive(photo,true).then(()=>{if(photo.id===portrait)onPortrait?.();})}>Remove link</button>
          {kind==="person"&&(photo.id===portrait?<button className="text-button" disabled={busy} aria-label={`Stop using ${file} as the portrait`} onClick={()=>void stand(null)}>Stop using as portrait</button>:photo.state==="available"&&<button className="text-button" disabled={busy} aria-label={`Use ${file} as the portrait`} onClick={()=>void stand(photo.id)}>Use as portrait</button>)}</div></li>;
    })}</ul>}
    {shown&&shown.photos.length<shown.total&&<button className="secondary-button" disabled={busy} onClick={()=>void load(shown.photos.length+1)}>Show more ({shown.total-shown.photos.length} left)</button>}
    {recognised&&kind==="person"&&<FamilySuggestions session={session} dataset={dataset} person={id} name={name} {...recognised} busy={busy} onLink={async file=>await run([()=>session.linkPhoto(dataset,owner,file)],()=>"1 file linked.")>0}/>}
    {removed&&removed.total>0&&<details><summary>Removed links ({removed.total})</summary><ul>{removed.photos.map(photo=><li key={photo.id}><span>{nameOf(photo.path)}</span><button className="text-button" disabled={busy} aria-label={`Restore link to ${nameOf(photo.path)}`} onClick={()=>void archive(photo,false)}>Restore</button></li>)}</ul></details>}
  </section>;
}
