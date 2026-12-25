import {useEffect,useId,useRef,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import type {FamilyTreeSession} from "./client";
import {FamilyThumbnail} from "./FamilyThumbnail";
import type {PhotoOwner} from "./records";

type Group={id:string;name:string;members:{root:string;path:string}[]};
type Suggested={root:string;path:string};
type Known={id:string;name:string;shared:number;photos:Suggested[]};
const STEP=12;
const nameOf=(path:string)=>path.split(/[\\/]/).at(-1)||path;
const absolute=({root,path}:Suggested)=>/^([a-z]:[\\/]|[\\/]{2})/i.test(path)?path:`${root.replace(/[\\/]+$/,"")}\\${path.replaceAll("/","\\")}`;
/** One spelling for a file, as Windows compares names. */
const same=(path:string)=>path.replaceAll("\\","/").replace(/^\/\/\?\//,"").toLowerCase();

/** Named people from People, those already in this person's linked photos first. */
export function knownPeople(groups:Group[],linked:ReadonlySet<string>,removed:ReadonlySet<string>):Known[]{
  return groups.filter(group=>group.name.trim()).map(group=>{
    const files=new Map(group.members.map(face=>{const path=absolute(face);return [same(path),{root:face.root,path}];}));
    const photos=[...files].filter(([key])=>!linked.has(key)&&!removed.has(key)).map(([,file])=>file);
    return {id:group.id,name:group.name.trim(),shared:[...files.keys()].filter(key=>linked.has(key)).length,photos};
  }).sort((a,b)=>b.shared-a.shared||a.name.localeCompare(b.name));
}

/**
 * Photos of a recognised person, to link one at a time. Someone says who it is every time:
 * the match is not saved, and People and the family tree stay separate.
 */
export function FamilySuggestions({session,dataset,person,name,workspace,roots,busy,onLink}:{session:FamilyTreeSession;dataset:string;person:string;name:string;workspace:string;roots:string[];busy:boolean;/** Answers whether the file was linked. `shown` is the version that was visible. */onLink:(file:string,shown:string)=>Promise<boolean>}){
  const [people,setPeople]=useState<Known[]|null>(null),[chosen,setChosen]=useState(""),[limit,setLimit]=useState(STEP),[reading,setReading]=useState(false),[error,setError]=useState("");
  // Which content each visible preview shows. A new turn loads the previews again, and what
  // was seen in another turn or session never counts.
  const [seen,setSeen]=useState<Record<string,{version:string|null;turn:number;session:FamilyTreeSession}>>({}),[turn,setTurn]=useState(0);
  const alive=useRef(true),list=useRef<HTMLUListElement>(null),select=useRef<HTMLSelectElement>(null),field=useId();
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;};},[]);

  /** Every linked file, or nothing when it could not be read. */
  async function files(archived:boolean){
    const owner:PhotoOwner={person},found=new Set<string>();
    for(let offset=0;;){
      const reply=await session.photos(dataset,owner,{archived,offset});
      if(reply.state==="error")throw Error(reply.error.message);
      if(reply.state==="dropped")return null;
      for(const photo of reply.value.photos)found.add(same(photo.path));
      offset+=reply.value.photos.length;
      if(!reply.value.photos.length||offset>=reply.value.total)return found;
    }
  }
  async function start(){
    setReading(true);setError("");
    try{
      const [groups,linked,removed]=await Promise.all([invoke<Group[]>("ai_people_groups",{workspaceId:workspace,roots,legacyNames:{}}),files(false),files(true)]);
      if(!alive.current||!linked||!removed)return;
      setPeople(knownPeople(groups,linked,removed));setChosen("");setLimit(STEP);setTurn(value=>value+1);
    }catch(reason){if(alive.current)setError(`People could not be read. ${reason instanceof Error?reason.message:String(reason)}`);}
    finally{if(alive.current)setReading(false);}
  }
  const known=people?.find(item=>item.id===chosen);
  function leave(file:Suggested,index:number){
    setPeople(all=>all&&all.map(item=>({...item,photos:item.photos.filter(photo=>same(photo.path)!==same(file.path))})));
    // The pressed button is gone, so continue with the next photo.
    requestAnimationFrame(()=>{const items=list.current?.children;(items?.[Math.min(index,items.length-1)]?.querySelector<HTMLButtonElement>("button:not(:disabled)")??select.current)?.focus();});
  }

  return <details className="family-suggestions" onToggle={event=>{if(event.currentTarget.open&&!people&&!reading)void start();}}><summary>Suggestions from People</summary>
    <p>Choose who {name} is in People, then check each photo. A photo is linked only when you choose Link, exactly as it is shown here, and a face never adds a relationship.</p>
    {reading&&<p role="status">Reading People…</p>}{error&&<p role="alert">{error}</p>}
    {people&&(people.length?<><label htmlFor={field}>Person in People</label><select ref={select} id={field} value={chosen} onChange={event=>{setChosen(event.target.value);setLimit(STEP);}}><option value="">Choose a person</option>
      {people.map(item=><option key={item.id} value={item.id}>{item.name}{item.shared?` (in ${item.shared} linked ${item.shared===1?"photo":"photos"})`:""}</option>)}</select></>:<p>People has no named people in this workspace yet.</p>)}
    {known&&(known.photos.length?<><ul className="family-photos" ref={list}>{known.photos.slice(0,limit).map((file,index)=>{
      const label=nameOf(file.path),last=seen[file.path],shown=last?.turn===turn&&last.session===session?last.version:null;
      return <li key={file.path}><div className="family-photo"><FamilyThumbnail key={turn} session={session} folder={file.root} path={file.path} name={label} onShown={version=>setSeen(all=>({...all,[file.path]:{version,turn,session}}))}/></div><p title={file.path}>{label}</p>
        <div className="family-tree-actions"><button className="text-button" disabled={busy||!shown} aria-label={`Link ${label}`} onClick={()=>{if(shown)void onLink(file.path,shown).then(saved=>{if(!alive.current)return;if(saved)leave(file,index);else setTurn(value=>value+1);});}}>Link</button>
          <button className="text-button" disabled={busy} aria-label={`Skip ${label}`} onClick={()=>leave(file,index)}>Skip</button></div></li>;
    })}</ul>{known.photos.length>limit&&<button className="secondary-button" onClick={()=>setLimit(limit+STEP)}>Show more ({known.photos.length-limit} left)</button>}</>:<p>No more photos to suggest.</p>)}
    {(people||error)&&<button className="text-button" disabled={busy||reading} onClick={()=>void start()}>Read People again</button>}
  </details>;
}
