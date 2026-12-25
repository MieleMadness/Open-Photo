import {useEffect,useRef,useState} from "react";
import {open,save} from "@tauri-apps/plugin-dialog";
import type {FamilyTreeReply,FamilyTreeSession} from "./client";

const FILTERS=[{name:"Family Tree backup",extensions:["sqlite"]}];
const today=()=>{const now=new Date(),two=(value:number)=>String(value).padStart(2,"0");return `${now.getFullYear()}-${two(now.getMonth()+1)}-${two(now.getDate())}`;};

/** One file window and one request at a time, with what came of it. */
function useBackupWork(){
  const [busy,setBusy]=useState(""),[error,setError]=useState(""),[message,setMessage]=useState(""),alive=useRef(true);
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;};},[]);
  async function run(ask:()=>Promise<string|null>,text:string,/** Answers nothing when it already dealt with the reply. */work:(path:string)=>Promise<FamilyTreeReply<null>|null>,done:()=>void){
    setError("");setMessage("");
    let path:string|null;
    try{path=await ask();}catch{if(alive.current)setError("The file window could not be opened. Try again.");return;}
    if(!path||!alive.current)return;
    setBusy(text);
    const reply=await work(path);if(!alive.current)return;
    setBusy("");
    if(!reply)return;
    if(reply.state==="error")setError(reply.error.message);
    if(reply.state==="ok")done();
  }
  return {busy,run,setMessage,notes:<>{error&&<p role="alert" className="field-error">{error}</p>}<p role="status">{busy||message}</p></>};
}

/** Saves every family of the workspace in one file. */
export function FamilyBackup({session}:{session:FamilyTreeSession}){
  const {busy,run,setMessage,notes}=useBackupWork();
  return <details className="family-tree-archived"><summary>Backup</summary>
    <p>A backup keeps every family in this workspace, with archived people and removed records. It leaves out the photos and videos themselves, and it is not encrypted, so keep it somewhere private.</p>
    <p>It can be restored in a workspace that has no family tree yet, also on another computer. For another program, export a GEDCOM file.</p>
    <div className="feedback-actions"><button className="secondary-button" disabled={!!busy} onClick={()=>void run(()=>save({title:"Save a Family Tree backup",defaultPath:`Family tree ${today()}.sqlite`,filters:FILTERS}),"Saving and checking the backup…",session.backup,()=>setMessage("Backup saved and checked."))}>Save a backup</button></div>
    {notes}
  </details>;
}

/** For a workspace without a family tree. A backup from elsewhere needs a second, separate choice. */
export function FamilyRestore({session,onRestored}:{session:FamilyTreeSession;onRestored:()=>void}){
  const {busy,run,notes}=useBackupWork(),[asked,setAsked]=useState<{session:FamilyTreeSession;path:string;fingerprint:string}|null>(null),review=useRef<HTMLElement>(null),again=useRef<HTMLButtonElement>(null),refocus=useRef(false);
  // An answer counts only for the workspace view that asked.
  const elsewhere=asked?.session===session?asked:null;
  useEffect(()=>{if(elsewhere)review.current?.focus();},[elsewhere]);
  // The button cannot take the focus until the request has ended.
  useEffect(()=>{if(!busy&&refocus.current){refocus.current=false;again.current?.focus();}});
  const choose=()=>{setAsked(null);return open({multiple:false,directory:false,title:"Choose a Family Tree backup",filters:FILTERS});};
  async function check(path:string){
    const reply=await session.restore(path);
    if(reply.state!=="ok")return reply;
    if(!reply.value)return {state:"ok",value:null} as const;
    setAsked({session,path,fingerprint:reply.value.fingerprint});return null;
  }
  /** Restores only the content that was reviewed. Any other answer ends this review. */
  async function confirm(path:string,fingerprint:string){
    const reply=await session.restore(path,fingerprint);
    if(reply.state==="error"&&reply.error.code!=="busy"){setAsked(null);refocus.current=true;}
    if(reply.state!=="ok")return reply;
    if(!reply.value)return {state:"ok",value:null} as const;
    // Nothing was restored, so ask about this content instead.
    setAsked({session,path,fingerprint:reply.value.fingerprint});return null;
  }
  return <div className="family-tree-restore"><button ref={again} className="secondary-button" disabled={!!busy} onClick={()=>void run(choose,"Checking and restoring the backup…",check,onRestored)}>Restore a backup</button>
    {elsewhere&&<section ref={review} tabIndex={-1} aria-label="Backup from elsewhere"><h3>This backup is from another workspace or computer</h3>
      <p>Restoring {elsewhere.path.split(/[\\/]/).at(-1)} puts all its families into this workspace, with their names, dates and notes. Nothing is replaced here. The backup and the family tree it came from stay as they are.</p>
      <p>Photos are not in the backup. A linked photo that is not found here can be pointed to its new folder from the person's profile.</p>
      <div className="feedback-actions"><button className="secondary-button" disabled={!!busy} onClick={()=>{setAsked(null);again.current?.focus();}}>Cancel</button><button className="primary-button" disabled={!!busy} onClick={()=>void run(async()=>elsewhere.path,"Restoring the backup…",path=>confirm(path,elsewhere.fingerprint),onRestored)}>Restore it here</button></div></section>}
    {notes}</div>;
}
