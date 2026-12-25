import {Fragment,useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import type {ManagedTagEntry} from "./useManagedTags";

type Labels={key:string;tags:string[];people:string[];failed:string[]};
/**
 * Tags and named people for one open file, as rows for the File Details list.
 * Refresh only when tags change. Repeating the people lookup during indexing would compete for its lock.
 */
export function PhotoLabels({root,path,workspace,people,refresh}:{root:string;path:string;workspace:string;people:boolean;refresh:number}){
  const key=JSON.stringify([workspace,root,path,people]),[labels,setLabels]=useState<Labels|null>(null);
  useEffect(()=>{
    let active=true;
    void Promise.allSettled([
      invoke<ManagedTagEntry[]>("read_managed_tags",{root,paths:[path]}),
      people?invoke<string[]>("ai_photo_people",{root,path,workspaceId:workspace}):Promise.resolve([]),
    ]).then(([tags,names])=>{
      if(!active)return;
      setLabels({key,
        tags:tags.status==="fulfilled"?tags.value.find(entry=>entry.path===path)?.tags||[]:[],
        people:names.status==="fulfilled"?names.value:[],
        failed:[tags.status==="rejected"?"Tags":"",names.status==="rejected"?"People":""].filter(Boolean)});
    });
    return()=>{active=false;};
  },[key,root,path,workspace,people,refresh]);
  // Never show another file's labels while the new ones load.
  if(!labels||labels.key!==key)return null;
  return <>{labels.tags.length>0&&<><dt>Tags</dt><dd className="break-anywhere">{labels.tags.join(", ")}</dd></>}
    {labels.people.length>0&&<><dt>People</dt><dd className="break-anywhere">{labels.people.join(", ")}</dd></>}
    {labels.failed.map(name=><Fragment key={name}><dt>{name}</dt><dd>Could not be read</dd></Fragment>)}</>;
}
