import {useEffect,useState} from "react";
import {openFamilyTree} from "./client";
import type {ShownPerson} from "./records";

/**
 * Family members linked to one open file, as a row for the File Details list. They are
 * separate from the names in People. Nothing is shown without a link.
 */
export function FamilyInPhoto({root,path,workspace,refresh=0}:{root:string;path:string;workspace:string;refresh?:number}){
  const key=JSON.stringify([workspace,root,path]),[found,setFound]=useState<{key:string;people:ShownPerson[]|null}|null>(null);
  useEffect(()=>{
    let active=true;const session=openFamilyTree(workspace);
    void session.photoPeople(root,path).then(reply=>{if(active&&reply.state!=="dropped")setFound({key,people:reply.state==="ok"?reply.value:null});});
    return()=>{active=false;session.close();};
  },[key,root,path,workspace,refresh]);
  // Never show another file's people while the new ones load.
  if(!found||found.key!==key||found.people?.length===0)return null;
  const several=new Set(found.people?.map(person=>person.dataset)).size>1;
  return <><dt>Family Tree</dt><dd className="break-anywhere">{found.people?.map(person=>several?`${person.name} (${person.family})`:person.name).join(", ")??"Could not be read"}</dd></>;
}
