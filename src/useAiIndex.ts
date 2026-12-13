import {useCallback,useEffect,useRef,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {flushSettings} from "./userData";
import {trackProjectWork} from "./projectSession";
export type IndexCounts={indexed:number;pending:number;failed:number;partial:number;unsupported:number;excluded:number};
export type IndexReport={counts:IndexCounts;folders:{path:string;excluded:boolean;inherited:boolean;note?:string|null;counts:IndexCounts}[];failures:{root:string;path:string;service:string;error:string;attempted:number|null}[];failure_total:number;running:boolean;media_active?:boolean;error:string|null;revision:number;generation:number};
export function useAiIndex({workspace,enabled,device,snapshot,desktop,onProgress}:{workspace:string;enabled:boolean;device:string;snapshot:unknown;desktop:boolean;onProgress:()=>void}){
 const [pollError,setPollError]=useState("");
 const [report,setReport]=useState<{workspace:string;value:IndexReport}|null>(null),[error,setError]=useState("");
 const workScope=useRef(0),pollDelay=useRef(1500);
 const applied=useRef({workspace:"",generation:-1,revision:-1});
 const latest=useRef(workspace),progress=useRef(onProgress),version=useRef(-1);latest.current=workspace;progress.current=onProgress;
 const refresh=useCallback(async()=>{if(!desktop||!workspace)return;const value=await invoke<IndexReport>("ai_index_report",{workspaceId:workspace});if(latest.current===workspace&&value&&Array.isArray(value.folders)){if(applied.current.workspace===workspace&&(value.generation<applied.current.generation||value.generation===applied.current.generation&&value.revision<applied.current.revision))return;applied.current={workspace,generation:value.generation,revision:value.revision};pollDelay.current=value.running?1500:8000;setPollError("");setReport({workspace,value});if(value.revision!==version.current){version.current=value.revision;progress.current();}}},[workspace,desktop]);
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
  let active=true,timer:ReturnType<typeof setTimeout>;
  const schedule=()=>{timer=setTimeout(()=>void poll(),pollDelay.current);};
  const poll=async()=>{
   try{await refresh();}catch(e){if(active)setPollError(String(e));}
   if(active)schedule();
  };
  // Configuration already fetches the first report. Keep a fallback if it fails.
  pollDelay.current=1500;
  schedule();
  return()=>{active=false;clearTimeout(timer);};
 },[workspace,desktop,refresh]);
 function exclude(folder:string,excluded:boolean){const scope=workScope.current;return trackProjectWork(async()=>{await invoke("ai_index_exclude",{workspaceId:workspace,folder,excluded});if(scope!==workScope.current)return;await refresh();if(scope===workScope.current)progress.current();});}
 function retry(path?:string){const scope=workScope.current;return trackProjectWork(async()=>{await invoke("retry_ai_index",{workspaceId:workspace,path:path||null});if(scope===workScope.current)await refresh();});}
 async function failures(query:string,offset:number){const value=await invoke<IndexReport>("ai_index_report",{workspaceId:workspace,failureQuery:query,failureOffset:offset});return {items:value.failures,total:value.failure_total};}
 return {failures,report:report?.workspace===workspace?report.value:null,error:error||pollError,exclude,retry,refresh};
}

export function isAiExcluded(path:string,folders:IndexReport["folders"]|undefined){const normalize=(value:string)=>value.replace(/\\/g,"/").replace(/^\/\/\?\//,"").replace(/\/$/,"").toLocaleLowerCase();const value=normalize(path);return !!folders?.some(folder=>folder.excluded&&(value===normalize(folder.path)||value.startsWith(normalize(folder.path)+"/")));}
