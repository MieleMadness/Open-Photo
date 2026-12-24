import {useEffect,useLayoutEffect,useRef,useState} from "react";
import {Modal,ErrorNotice} from "./Ui";
import {useScopedTask} from "./useScopedTask";
import {reviewCleanup,type CleanupReview,type CleanupSelection,type RelatedKind} from "./cleanupReview";
import {cleanupSavedState,sameCleanupState,subscribeCleanupState} from "./cleanupSavedState";

const labels={current:"Matches saved snapshot",changed:"Changed — Sync and select again",unavailable:"Unavailable — check the original folder",unverified:"Not verified — separate review needed"};
const referenceLabels={ai_cache:"Saved AI search cache",ai_job:"Saved AI work",ai_exclusion:"Saved AI folder exclusion",global_rating:"Saved rating",global_rating_history:"Earlier rating",global_keep:"Saved preferred-copy choice",global_keep_history:"Earlier preferred-copy choice",global_comparison:"Saved comparison",global_comparison_history:"Earlier comparison",xmp_stage_creation:"Saved XMP temporary-file record",xmp_folder_identity:"Saved XMP folder identity",xmp_source_identity:"Saved XMP identity and hash",xmp_source_hash:"Saved XMP source hash",xmp_folder_binding:"Saved XMP folder coverage",xmp_operation:"Saved XMP journal path",workspace_folder:"Workspace folder",collection:"Collection",project:"Saved project",project_history:"Earlier project save",legacy_project:"Folder-owned project",legacy_project_history:"Earlier folder-owned project save",legacy_sequence:"Folder-owned sequence",legacy_sequence_history:"Earlier folder-owned sequence save",workspace_history:"Earlier workspace folders",collection_history:"Earlier collection",transition_base:"Transition source snapshot",transition_draft:"Current transition draft",transition_revision:"Saved transition revision"};
const relatedLabels:Record<RelatedKind,string>={xmp_candidate:"XMP candidate",xmp_shared_candidate:"XMP candidate shared by same-name files — owner unclear",live_asset_id_match:"Live-image identifier match",live_stem_match:"Live Photo pair by file name — no identifier match",raw_jpeg_match:"RAW and JPEG pair by file name",aae_sidecar:"AAE edit sidecar",hard_link:"Another name for the same file (hard link)"};
type Props={workspaceId:string;selection:CleanupSelection[];snapshot:unknown;scope:string;disabled?:boolean;selectionCount?:number};

/** Scope includes native roots, Sync generation, selected paths and source fingerprints. */
export function LibraryCleanupReview({workspaceId,selection,snapshot,scope,disabled,selectionCount=selection.length}:Props){
  const [open,setOpen]=useState(false);
  const previous=useRef({snapshot,scope});
  const current=previous.current.snapshot===snapshot&&previous.current.scope===scope;
  useLayoutEffect(()=>{
    if(previous.current.snapshot!==snapshot||previous.current.scope!==scope){
      previous.current={snapshot,scope};setOpen(false);
    }
  },[snapshot,scope]);
  const tooMany=selectionCount>20;
  return <>
    <button className="secondary-button" disabled={disabled||tooMany||!selection.length} title={tooMany?"Select up to 20 files per review":"Check selected originals without changing files"} onClick={()=>setOpen(true)}>Review cleanup…</button>
    {tooMany&&<span className="results-note">Cleanup review supports up to 20 files at a time.</span>}
    {open&&current&&<CleanupDialog key={scope} workspaceId={workspaceId} selection={selection} onClose={()=>setOpen(false)}/>}
  </>;
}

function CleanupDialog({workspaceId,selection,onClose}:{workspaceId:string;selection:CleanupSelection[];onClose:()=>void}){
  const task=useScopedTask<CleanupReview>(JSON.stringify([workspaceId,selection]));
  const controller=useRef<AbortController|null>(null);
  const observed=useRef(cleanupSavedState()),reset=useRef(task.reset);reset.current=task.reset;
  const [changed,setChanged]=useState(false),[pending,setPending]=useState(observed.current.pending);
  useEffect(()=>{
    const update=()=>{
      const next=cleanupSavedState();setPending(next.pending);
      if(!sameCleanupState(observed.current,next)){
        observed.current=next;controller.current?.abort();reset.current();setChanged(true);
      }
    };
    const stop=subscribeCleanupState(update);update();return stop;
  },[]);
  useEffect(()=>()=>controller.current?.abort(),[]);
  function run(){
    controller.current?.abort();
    setChanged(false);
    const request=new AbortController();controller.current=request;
    void task.run(()=>reviewCleanup(workspaceId,selection,request.signal));
  }
  const names=selection.map(item=>item.path);
  return <Modal label="Review library cleanup" className="task-dialog cleanup-review" onClose={onClose}>
    <header><h2>Review library cleanup</h2><button data-initial-focus className="secondary-button" onClick={onClose}>Close</button></header>
    <p>Check {selection.length} selected original file{selection.length===1?"":"s"} against the saved library snapshot. No files, XMP sidecars or library records will be changed.</p>
    <p>Removing a folder from Library only removes its reference. Moving originals to Windows Recycle Bin is not enabled.</p>
    <p className="cleanup-caution"><strong>Impact inventory is incomplete.</strong> Saved reference candidates can help you review usage, but unsaved changes, unresolved historical folders, physical aliases and unindexed companions remain unchecked. A matching snapshot does not mean a file is safe to remove.</p>
    <div className="feedback-actions"><button className="secondary-button" disabled={task.busy||pending} onClick={run}>{task.busy?"Checking files…":task.value?"Refresh review":"Check selected files"}</button><span role="status">{pending?"Finish or close unsaved forms and fields, and resolve pending saves before checking cleanup.":changed?"Saved work changed. Check again to refresh this review.":task.busy?"Checking saved work and originals. Close to cancel…":task.value?(task.value.blocked?"Review finished with blocked evidence. Files remain unchanged.":"Read-only review complete. Files remain unchanged."):""}</span></div>
    {task.error&&<ErrorNotice title="Cleanup review could not finish" error={task.error}><button className="secondary-button" disabled={pending} onClick={run}>Retry review</button></ErrorNotice>}
    {!task.value&&<ul className="cleanup-files" aria-label="Selected originals">{names.map(path=><li key={path}>{path}</li>)}</ul>}
    {task.value&&<>
      {task.value.blocked&&<section className="cleanup-caution" aria-label="Blocked evidence"><strong>Some evidence is blocked.</strong> This review could not check everything it normally checks. Resolve these problems, then refresh the review:<ul>{task.value.blockers.map(blocker=><li key={blocker.code}>{blocker.message}</li>)}</ul></section>}
      <ol className="cleanup-files" aria-label="Reviewed originals">{task.value.items.map(item=><li key={JSON.stringify([item.root,item.path])}>
        <strong>{item.path}</strong><p>{labels[item.status]}</p>
        {task.value!.selected_aliases.filter(group=>group.some(alias=>alias.root===item.root&&alias.path===item.path)).map((group,index)=><div key={index}><p>Same file observed in other selected entries:</p><ul>{group.filter(alias=>alias.root!==item.root||alias.path!==item.path).map(alias=><li key={JSON.stringify([alias.root,alias.path])}>{alias.path}<p className="results-note">Library folder: {alias.root}</p></li>)}</ul><p className="results-note">Review the saved candidates under each selected path. Other aliases and their references remain unchecked.</p></div>)}
        <details><summary>{task.value!.impact.items.find(ref=>ref.root===item.root&&ref.path===item.path)!.references.length} saved reference candidates — incomplete inventory</summary><ul>{task.value!.impact.items.find(ref=>ref.root===item.root&&ref.path===item.path)!.references.map((ref,i)=><li key={i}>{referenceLabels[ref.kind]}: <strong>{ref.name}</strong>{ref.kind!=="ai_cache"&&ref.kind!=="workspace_folder"&&ref.kind!=="workspace_history"&&!ref.kind.startsWith("legacy_")&&!ref.kind.startsWith("global_")&&<> · {ref.workspace_name||(ref.kind==="collection_history"?"Workspace name not recorded for this save":"Unavailable or unnamed workspace")}</>}{ref.revision!==null&&` · revision ${ref.revision}`}{ref.kind.startsWith("legacy_")&&ref.kind.endsWith("_history")&&" · current folder candidate"}{ref.kind.startsWith("transition_")&&" · verified content match; original folder unrecorded"}{ref.kind.startsWith("global_")&&" · library-wide saved metadata; ownership and aliases unchecked"}{ref.kind==="ai_cache"&&" · library-wide cache record; current results and ownership unchecked"}{ref.kind==="ai_job"&&" · saved queue state; current results and ownership unchecked"}{ref.kind==="ai_exclusion"&&" · saved folder policy; no media-use or ownership claim"}{ref.kind==="xmp_stage_creation"&&" · creation recorded; current file and ownership unchecked"}{ref.kind==="xmp_folder_identity"&&" · current root observed; historical continuity unproven"}{ref.kind==="xmp_source_identity"&&" · recorded values match; historical identity unproven"}{ref.kind==="xmp_source_hash"&&" · content hash match; copied content may match"}{(ref.kind==="workspace_folder"||ref.kind==="workspace_history"||ref.kind==="xmp_folder_binding"||ref.kind==="xmp_folder_identity"||ref.kind==="ai_exclusion")&&<p>{ref.id}</p>}</li>)}</ul><p className="results-note">These are saved-reference candidates. A zero count does not establish that this original is unused.</p></details>
        {item.notes.length>0&&<ul>{item.notes.map((note,i)=><li key={i}>{note}</li>)}</ul>}
        {item.related.length>0&&<details><summary>{item.related.length} related candidate{item.related.length===1?"":"s"} — preserved, not selected</summary><ul>{item.related.map((related,i)=><li key={i}><span>{relatedLabels[related.kind]}</span>: {related.path}</li>)}</ul></details>}
      </li>)}</ol>
      <details><summary>Review limits and source safety</summary><ul>{task.value.limitations.map((limit,i)=><li key={i}>{limit}</li>)}</ul></details>
      <details><summary>Unchecked references and inventory limits</summary><ul>{task.value.impact.limitations.map((limit,i)=><li key={i}>{limit}</li>)}</ul></details>
    </>}
    <p className="results-note">If originals changed or are missing, close this review, check the folders, use Folders & workspaces → Sync now, and select the files again. Refresh review only repeats these checks; it does not Sync the library.</p>
  </Modal>;
}
