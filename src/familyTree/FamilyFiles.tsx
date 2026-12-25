import {useEffect,useRef,useState} from "react";
import {open,save} from "@tauri-apps/plugin-dialog";
import type {FamilyTreeReply,FamilyTreeSession} from "./client";
import type {GedcomExport,GedcomPreview,LeftOut} from "./records";

const FILTERS=[{name:"GEDCOM family tree",extensions:["ged"]}];
const count=(value:number,one:string,many=`${one}s`)=>`${value.toLocaleString()} ${value===1?one:many}`;
/** Common GEDCOM tags in plain words. The tag stays visible for anything else. */
const TAGS:Record<string,string>={SEX:"Sex",OBJE:"Photos and other files",CHAN:"Dates of last change",REFN:"Reference numbers",RIN:"Record numbers",_UID:"Record numbers",UID:"Record numbers",ASSO:"Links to friends and witnesses",AGE:"Ages",ADDR:"Addresses",QUAY:"Ratings of sources",MAP:"Map positions",REPO:"Archives and libraries",AGNC:"Responsible offices",HUSB:"Ages",WIFE:"Ages",NCHI:"Numbers of children"};
export const leftOutText=({item,count:times}:LeftOut)=>{
  const tag=/^[A-Z0-9_.]+\.([A-Z0-9_]+)$/.exec(item)?.[1];
  return `${tag?TAGS[tag]?`${TAGS[tag]} (${item})`:`Other details (${item})`:item}: ${times.toLocaleString()}`;
};
const nameOf=(path:string)=>path.split(/[\\/]/).at(-1)||path;
function LeftOutList({items}:{items:LeftOut[]}){return <ul>{items.map(item=><li key={item.item}>{leftOutText(item)}</li>)}</ul>;}

/** Brings families in from other programs and writes one for them. */
export function FamilyFiles({session,family,onImported}:{session:FamilyTreeSession;/** The family that is shown, unless there is none with people. */family?:{id:string;name:string};onImported:(id:string,name:string)=>Promise<void>}){
  const [chosen,setChosen]=useState<{path:string;preview:GedcomPreview}|null>(null),[name,setName]=useState("");
  const [withhold,setWithhold]=useState(true),[written,setWritten]=useState<GedcomExport|null>(null);
  const [busy,setBusy]=useState(""),[error,setError]=useState(""),alive=useRef(true),review=useRef<HTMLElement>(null);
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;};},[]);
  useEffect(()=>{if(chosen)review.current?.focus();},[chosen]);
  /** `undefined` means that there is nothing to continue with. */
  async function run<T>(text:string,work:()=>Promise<FamilyTreeReply<T>>):Promise<T|undefined>{
    setBusy(text);
    try{
      const reply=await work();if(!alive.current)return undefined;
      if(reply.state==="error")setError(reply.error.message);
      return reply.state==="ok"?reply.value:undefined;
    }finally{if(alive.current)setBusy("");}
  }
  async function pick(ask:()=>Promise<string|null>){
    setError("");setWritten(null);
    try{return await ask();}catch{setError("The file window could not be opened. Try again.");return null;}
  }
  async function choose(){
    const path=await pick(()=>open({multiple:false,directory:false,title:"Choose a GEDCOM file",filters:FILTERS}));if(!path||!alive.current)return;
    setChosen(null);
    const preview=await run("Reading the file…",()=>session.previewGedcom(path));
    if(preview){setChosen({path,preview});setName(nameOf(path).replace(/\.ged$/i,"").slice(0,200));}
  }
  async function bring(){
    if(!chosen||busy)return;const title=name.trim();setError("");
    if(!title){setError("Enter a name for this family.");return;}
    const id=await run("Saving the family…",()=>session.importGedcom(chosen.path,chosen.preview.fingerprint,title));
    if(id){setChosen(null);await onImported(id,title);}
  }
  async function write(){
    if(!family)return;
    const path=await pick(()=>save({title:"Export as GEDCOM",defaultPath:`${family.name.replace(/[<>:"/\\|?*]/g," ").trim()||"Family"}.ged`,filters:FILTERS}));if(!path||!alive.current)return;
    const result=await run("Writing the file…",()=>session.exportGedcom(family.id,path,withhold));
    if(result)setWritten(result);
  }
  const preview=chosen?.preview;
  return <details className="family-tree-archived family-files"><summary>Other family tree programs</summary>
    <p>GEDCOM is a file format that most family tree programs can read and write.</p>
    <div className="feedback-actions"><button className="secondary-button" disabled={!!busy} onClick={()=>void choose()}>Import a GEDCOM file</button></div>
    {error&&<p role="alert" className="field-error">{error}</p>}<p role="status">{busy}</p>
    {chosen&&preview&&<section ref={review} tabIndex={-1} aria-label="Review before importing"><h3>Review {nameOf(chosen.path)}</h3>
      <p>Nothing is saved yet. This adds {count(preview.people,"person","people")}, {count(preview.couples,"couple")}, {count(preview.parents,"parent link")}, {count(preview.facts,"fact")}, {count(preview.events,"event")} and {count(preview.sources,"source")} as a new family. Your other families stay as they are.</p>
      {preview.assumed>0&&<p>{count(preview.assumed,"parent link does","parent links do")} not say how they are related. Each is saved as biological, with its certainty not stated.</p>}
      {preview.private>0&&<p>{count(preview.private,"private detail")}, such as health details or identity numbers, will be left out. Notes are kept as written, so check them for anything private.</p>}
      {preview.left_out.length>0&&<><p>These details have no place here and will be left out:</p><LeftOutList items={preview.left_out}/></>}
      <label>Name of the new family <input value={name} maxLength={200} disabled={!!busy} onChange={event=>setName(event.target.value)}/></label>
      <div className="feedback-actions"><button className="secondary-button" disabled={!!busy} onClick={()=>setChosen(null)}>Cancel</button><button className="primary-button" disabled={!!busy} onClick={()=>void bring()}>Import as a new family</button></div>
    </section>}
    {family&&<section aria-label="Export"><h3>Export {family.name}</h3>
      <label className="family-files-option"><input type="checkbox" checked={withhold} disabled={!!busy} onChange={event=>{setWithhold(event.target.checked);setWritten(null);}}/> Hide people who may be living</label>
      <p>{withhold?"Anyone without a recorded death or burial is written as “Living person”, without details. Notes about other people are kept as written, so check them for anything private.":"Everyone is written with all their details. Only share this file with people who may see them."}</p>
      <p>The file is not encrypted. It leaves out photos, archived people and removed records. The format needs a husband and a wife for each couple, so Open-Photo fills those places in no particular order.</p>
      <div className="feedback-actions"><button className="secondary-button" disabled={!!busy} onClick={()=>void write()}>Export as GEDCOM</button></div>
      {written&&<div role="status"><p>Exported {count(written.people,"person","people")}, {count(written.events,"event")} and {count(written.sources,"source")}.{written.withheld>0&&` ${count(written.withheld,"person is","people are")} hidden.`}</p>{written.left_out.length>0&&<><p>Left out:</p><LeftOutList items={written.left_out}/></>}</div>}
    </section>}
  </details>;
}
