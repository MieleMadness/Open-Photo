import {useCallback,useEffect,useRef} from "react";

// Current-window observation only. Never commits, persists or discards a draft.
const drafts=new Set<object>();
const listeners=new Set<()=>void>();
let version=0;
export function editorDraftState(){return {version,pending:drafts.size>0};}
export function subscribeEditorDrafts(listener:()=>void){listeners.add(listener);return()=>{listeners.delete(listener);};}
function update(token:object,pending:boolean){
  if(drafts.has(token)===pending)return;
  if(pending)drafts.add(token);else drafts.delete(token);
  version++;
  listeners.forEach(listener=>{try{listener();}catch{/* Observation cannot interrupt editing. */}});
}
/** Event handlers publish immediately; unmount releases only this component's token. */
export function useEditorDraft(){
  const token=useRef({});
  const setPending=useCallback((pending:boolean)=>update(token.current,pending),[]);
  useEffect(()=>()=>setPending(false),[setPending]);
  return setPending;
}
