import {useId} from "react";
import type {PeopleChange} from "./usePeopleWork";

const fileName=(path:string)=>path.split(/[\\/]/).pop()||path;
/** How to recognize someone in the list, also without a name. */
function describe(name:string,change:PeopleChange){
  if(name)return name;
  return change.photo?`Unnamed person in ${fileName(change.photo)}`:"Unnamed person without current photos";
}
/** Merges and hides in this workspace. They stay available for undo after a restart. */
export function PeopleChanges({changes,names,busy,onUndo}:{changes:PeopleChange[];names:Record<string,string>;busy:boolean;onUndo:(change:PeopleChange,message:string)=>void}){
  const id=useId();
  if(!changes.length)return null;
  return <section aria-labelledby={id}><h2 id={id}>Merged and hidden people</h2><p>Undo a merge or show a hidden person again at any time. Names and photos stay as they are.</p><div className="folder-list">{changes.map(change=>{
    const person=describe(change.name||names[change.person_id]||"",change),kept=change.into_name||(change.into_id&&names[change.into_id])||"another unnamed person",label=`${id}-${change.id}`;
    return <div className="settings-card" key={change.id}><div><h3 id={label}>{change.into_id?`${person} merged into ${kept}`:`${person} is hidden`}</h3><p>{change.faces} face{change.faces===1?"":"s"}, {new Date(change.created_unix*1000).toLocaleDateString()}.{change.blocked&&` ${kept} was merged or hidden later. Undo that change first.`}</p>
      <div className="feedback-actions"><button className="secondary-button" aria-describedby={label} disabled={busy||change.blocked} onClick={()=>onUndo(change,change.into_id?`${person} is separate again.`:`${person} is shown again.`)}>{change.into_id?"Undo merge":"Show again"}</button></div></div></div>;
  })}</div></section>;
}
