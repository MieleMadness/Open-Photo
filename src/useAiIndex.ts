import {useCallback,useEffect,useRef,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {flushSettings} from "./userData";
import {trackProjectWork} from "./projectSession";
export type IndexCounts={indexed:number;pending:number;failed:number;partial:number;unsupported:number;excluded:number};
export type IndexReport={counts:IndexCounts;folders:{path:string;excluded:boolean;inherited:boolean;note?:string|null;counts:IndexCounts}[];failures:{root:string;path:string;service:string;error:string;attempted:number|null}[];failure_total:number;running:boolean;media_active?:boolean;error:string|null;revision:number;generation:number};
export function useAiIndex({workspace,enabled,device,snapshot,desktop,onProgress,deferReports=false}:{deferReports?:boolean;workspace:string;enabled:boolean;device:string;snapshot:unknown;desktop:boolean;onProgress:()=>void}){
 const [pollError,setPollError]=useState("");
 const [report,setReport]=useState<{workspace:string;value:IndexReport}|null>(null),[error,setError]=useState("");
 const workScope=useRef(0),pollDelay=useRef(1500),deferredWorkspace=useRef("");
 const applied=useRef({workspace:"",generation:-1,revision:-1,running:false,checkedAt:0});
 const latest=useRef(workspace),progress=useRef(onProgress),version=useRef(-1);latest.current=workspace;progress.current=onProgress;
 const readReport=useCallback(async(passive:boolean)=>{
  if(!desktop||!workspace)return;
  const last=applied.current;
  // Bound reuse even if a worker spends a long time loading a model.
  const reuse=passive&&last.workspace===workspace&&last.running&&performance.now()-last.checkedAt<12000;
  const args=reuse?{workspaceId:workspace,known:{generation:last.generation,revision:last.revision}}:{workspaceId:workspace};
  const value=await invoke<IndexReport|{unchanged:true;media_active:boolean}>("ai_index_report",args);
  if(latest.current!==workspace||!value||typeof value!=="object")return;
  if("unchanged" in value){
   if(!reuse||applied.current!==last)return;
   setPollError("");
   setReport(old=>old?.workspace===workspace&&old.value.generation===last.generation&&old.value.revision===last.revision&&old.value.media_active!==value.media_active
    ?{workspace,value:{...old.value,media_active:value.media_active}}:old);
   return;
  }
  if(!Array.isArray(value.folders))return;
  const current=applied.current;
  if(current.workspace===workspace&&(value.generation<current.generation||value.generation===current.generation&&value.revision<current.revision))return;
  applied.current={workspace,generation:value.generation,revision:value.revision,running:value.running,checkedAt:performance.now()};
  pollDelay.current=value.running?1500:8000;
  setPollError("");setReport({workspace,value});
  if(value.revision!==version.current){version.current=value.revision;progress.current();}
 },[workspace,desktop]);
 const refresh=useCallback(()=>readReport(false),[readReport]);
 useEffect(()=>{if(!desktop)return;let active=true;workScope.current++;setError("");
  void trackProjectWork(async()=>{
   const results=await Promise.allSettled([invoke("pause_ai_index"),flushSettings(["openphoto.workspaces","openphoto.ai.optin","openphoto.ai.device"])]);
   for(const result of results)if(result.status==="rejected")throw result.reason;
   if(active)await invoke("configure_ai_index",{workspaceId:workspace,enabled:enabled&&!!snapshot,device});
   if(active)await refresh();
  }).catch(e=>{if(active)setError(String(e));});
  return()=>{active=false;workScope.current++;};
 },[workspace,enabled,device,snapshot,desktop,refresh]);
 useEffect(()=>{
  if(!desktop||!workspace)return;
  // The editor does not display index totals. Leave the worker and explicit
  // refreshes alone, then catch up once when the library becomes visible.
  if(deferReports){deferredWorkspace.current=workspace;return;}
  const resume=deferredWorkspace.current===workspace;
  deferredWorkspace.current="";
  let active=true,timer:ReturnType<typeof setTimeout>|undefined;
  const schedule=()=>{timer=setTimeout(()=>void poll(true),pollDelay.current);};
  const poll=async(passive:boolean)=>{
   try{await readReport(passive);}catch(e){if(active)setPollError(String(e));}
   if(active)schedule();
  };
  // Configuration already fetches the first report. Keep a fallback if it fails.
  pollDelay.current=1500;
  if(resume)void poll(false);
  else schedule();
  return()=>{active=false;clearTimeout(timer);};
 },[workspace,desktop,readReport,deferReports]);
 function exclude(folder:string,excluded:boolean){const scope=workScope.current;return trackProjectWork(async()=>{await invoke("ai_index_exclude",{workspaceId:workspace,folder,excluded});if(scope!==workScope.current)return;await refresh();if(scope===workScope.current)progress.current();});}
 function retry(path?:string){const scope=workScope.current;return trackProjectWork(async()=>{await invoke("retry_ai_index",{workspaceId:workspace,path:path||null});if(scope===workScope.current)await refresh();});}
 async function failures(query:string,offset:number){const value=await invoke<IndexReport>("ai_index_report",{workspaceId:workspace,failureQuery:query,failureOffset:offset});return {items:value.failures,total:value.failure_total};}
 return {failures,report:report?.workspace===workspace?report.value:null,error:error||pollError,exclude,retry,refresh};
}

export function isAiExcluded(path:string,folders:IndexReport["folders"]|undefined){const normalize=(value:string)=>value.replace(/\\/g,"/").replace(/^\/\/\?\//,"").replace(/\/$/,"").toLocaleLowerCase();const value=normalize(path);return !!folders?.some(folder=>folder.excluded&&(value===normalize(folder.path)||value.startsWith(normalize(folder.path)+"/")));}
