import {useEffect,useRef,useState} from "react";
import {open,save} from "@tauri-apps/plugin-dialog";
import type {FamilyTreeSession} from "./client";

const FILTERS=[{name:"Family Tree backup",extensions:["sqlite"]}];
const today=()=>{const now=new Date(),two=(value:number)=>String(value).padStart(2,"0");return `${now.getFullYear()}-${two(now.getMonth()+1)}-${two(now.getDate())}`;};

/** One file window and one request at a time, with what came of it. */
function useBackupWork(){
  const [busy,setBusy]=useState(""),[error,setError]=useState(""),[message,setMessage]=useState(""),alive=useRef(true);
  useEffect(()=>{alive.current=true;return()=>{alive.current=false;};},[]);
  async function run(ask:()=>Promise<string|null>,text:string,work:(path:string)=>ReturnType<FamilyTreeSession["backup"]>,done:()=>void){
    setError("");setMessage("");
    let path:string|null;
    try{path=await ask();}catch{if(alive.current)setError("The file window could not be opened. Try again.");return;}
    if(!path||!alive.current)return;
    setBusy(text);
    const reply=await work(path);if(!alive.current)return;
    setBusy("");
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
    <p>It can be restored in this workspace when there is no family tree yet. For another program or workspace, export a GEDCOM file.</p>
    <div className="feedback-actions"><button className="secondary-button" disabled={!!busy} onClick={()=>void run(()=>save({title:"Save a Family Tree backup",defaultPath:`Family tree ${today()}.sqlite`,filters:FILTERS}),"Saving and checking the backup…",session.backup,()=>setMessage("Backup saved and checked."))}>Save a backup</button></div>
    {notes}
  </details>;
}

/** For a workspace without a family tree. */
export function FamilyRestore({session,onRestored}:{session:FamilyTreeSession;onRestored:()=>void}){
  const {busy,run,notes}=useBackupWork();
  return <div className="family-tree-restore"><button className="secondary-button" disabled={!!busy} onClick={()=>void run(()=>open({multiple:false,directory:false,title:"Choose a Family Tree backup",filters:FILTERS}),"Checking and restoring the backup…",session.restore,onRestored)}>Restore a backup</button>{notes}</div>;
}
