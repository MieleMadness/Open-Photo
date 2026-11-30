import {useCallback,useEffect,useRef} from "react";
import {invoke} from "@tauri-apps/api/core";
import {trackProjectWork} from "./projectSession";
import {flushSettings,saveSetting} from "./userData";

export const peopleNamesKey="openphoto.peopleNames";
type Options<G,S>={scope:string;workspaceId:string;generation:{current:number};desktop:boolean;enabled:boolean;roots:string[];names:Record<string,string>;onGroups:(groups:G[],status:S)=>void;onNames:(names:Record<string,string>)=>void;onNamed:(id:string,name:string)=>void;onError:(message:string)=>void};
/** Observe foreground mutations; never cancel native work or retry failed saves. */
export function usePeopleWork<G,S>(options:Options<G,S>){
  const {scope}=options,latest=useRef(options);latest.current=options;
  const owner=useRef({scope,epoch:0,request:0,mounted:true});
  if(owner.current.scope!==scope){owner.current.scope=scope;owner.current.epoch++;owner.current.request++;}
  const names=useRef(options.names),seenNames=useRef(options.names),workTail=useRef<Promise<void>>(Promise.resolve());
  if(seenNames.current!==options.names){seenNames.current=options.names;names.current=options.names;}
  useEffect(()=>{owner.current.mounted=true;return()=>{owner.current.mounted=false;owner.current.epoch++;owner.current.request++;};},[]);
  const capture=useCallback(()=>{
    const epoch=owner.current.epoch,generation=latest.current.generation.current;
    return()=>owner.current.mounted&&owner.current.scope===scope&&owner.current.epoch===epoch&&latest.current.generation.current===generation;
  },[scope]);
  const allowed=()=>latest.current.desktop&&latest.current.enabled&&latest.current.roots.length>0;
  const enqueue=(work:()=>Promise<void>)=>{
    const previous=workTail.current;
    const pending=trackProjectWork(async()=>{await previous;await work();});
    workTail.current=pending.catch(()=>{});
    return pending;
  };
  const refresh=useCallback(async()=>{
    const current=capture();if(!current()||!allowed())return;
    const request=++owner.current.request,roots=[...latest.current.roots],workspaceId=latest.current.workspaceId;
    await enqueue(async()=>{
      if(!current()||owner.current.request!==request)return;
      latest.current.onError("");
      try{
        await flushSettings(["openphoto.activeWorkspace","openphoto.workspaces","openphoto.ai.optin"]);
        if(!current()||owner.current.request!==request)return;
        const legacyNames={...names.current};
        // A failed status read must not release a still-running grouping mutation.
        const [groups,status]=await Promise.allSettled([invoke<G[]>("ai_people_groups",{workspaceId,roots,legacyNames}),invoke<S>("ai_face_index_status",{roots})]);
        if(!current()||owner.current.request!==request)return;
        if(groups.status==="rejected")throw groups.reason;if(status.status==="rejected")throw status.reason;
        latest.current.onGroups(groups.value,status.value);
      }catch(error){if(current()&&owner.current.request===request)latest.current.onError(String(error));}
    });
  },[capture]);
  const name=useCallback((id:string,value:string)=>{
    const current=capture();
    if(!current()||!allowed())return Promise.reject(Error("People naming is unavailable in this library."));
    owner.current.request++;
    return enqueue(async()=>{
      if(!current())return;
      latest.current.onError("");
      try{
        await invoke("ai_name_person",{id,name:value});
        if(!current())return;
        const updated={...names.current,[id]:value};names.current=updated;
        // Queue the compatibility save inside observed work, before any response exit.
        saveSetting(peopleNamesKey,JSON.stringify(updated));latest.current.onNames(updated);
        await flushSettings([peopleNamesKey]);
        if(current())latest.current.onNamed(id,value);
      }catch(error){if(current())latest.current.onError(String(error));throw error;}
    });
  },[capture]);
  const refreshAfter=useCallback(async(work:()=>Promise<unknown>)=>{
    const current=capture();if(!current()||!allowed())return;
    await trackProjectWork(async()=>{try{await work();if(current())await refresh();}catch(error){if(current())latest.current.onError(String(error));}});
  },[capture,refresh]);
  return {refresh,name,refreshAfter};
}
