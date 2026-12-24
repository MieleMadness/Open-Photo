import {useEffect,useLayoutEffect,useRef,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {trackProjectWork} from "./projectSession";
import {useEditorDraft} from "./editorDrafts";
import {readStageInspection,type StageInspection} from "./xmpStageInspection";

function recoveryRequest<T=unknown>(command:string,args:Record<string,unknown>){return trackProjectWork(()=>invoke<T>(command,args));}
type Review={id:number;path:string;state:string;original:string|null;candidate:string;candidate_hash:string;original_hash:string|null;integrity_error?:string|null;backup_name?:string|null};
type ReviewSummary=Pick<Review,"id"|"path"|"state"|"candidate_hash">;
type ReviewPage={items:ReviewSummary[];next_before:number|null};
type StagingInventory={entries:{name:string;kind:string;bytes:number|null;error:string|null}[];truncated:boolean;error:string|null};
type Snapshot={current:string|null;fingerprint:string;can_apply:boolean;reason:string|null;observation:string;backup_name:string|null;candidate_hash:string;operation_state?:string;can_restore?:boolean;recovery_original?:{name:string;status:string;error:string|null}|null;staging?:StagingInventory|null};
const stagingKinds:Record<string,string>={file:"File — contents not checked",directory:"Folder — not searched",link:"Link — not followed",other:"Other entry — not checked",unavailable:"Entry could not be inspected"};
const inspectionLabels={matches_record:"Identity and proposed bytes matched during this check",different:"Current bytes or length differ",unavailable:"Could not check this file",record_mismatch:"Recorded bindings differ — contents not read",not_checked:"Contents not checked — read limit"};
const intentLabels={consistent:"Original save details match the retained journal",different:"Original save details conflict — file not opened",not_recorded:"Original save details were not recorded for this older attempt"};
const pending=(row:ReviewSummary)=>row.state==="prepared"||row.state==="review_required";
const interrupted=(row:ReviewSummary)=>row.state==="applying"||row.state==="backed_up"||row.state==="restoring";
export function XmpRecovery({workspace,refresh,onChanged}:{workspace:string;refresh:number;onChanged?:()=>void}){
  const [rows,setRows]=useState<ReviewSummary[]>([]),[selected,setSelected]=useState<ReviewSummary|null>(null),[record,setRecord]=useState<Review|null>(null),[snapshot,setSnapshot]=useState<Snapshot|null>(null);
  const [busy,setBusy]=useState(false),[error,setError]=useState(""),[loading,setLoading]=useState(true),[revision,setRevision]=useState(0),[history,setHistory]=useState(false),[confirmed,setConfirmed]=useState(false),[message,setMessage]=useState("");
  const [stageInspection,setStageInspection]=useState<StageInspection|null>(null),[checkingStages,setCheckingStages]=useState(false);
  const generation=useRef(0);
  const setReviewPending=useEditorDraft();
  useLayoutEffect(()=>{setReviewPending(selected!==null);},[selected,setReviewPending]);
  const section=useRef<HTMLElement>(null),heading=useRef<HTMLHeadingElement>(null),focusPage=useRef<string|null>(null);
  const scope=JSON.stringify([workspace,refresh,revision,history]);
  const [paging,setPaging]=useState<{scope:string;cursors:(number|null)[]}>({scope:"",cursors:[null]});
  const cursors=paging.scope===scope?paging.cursors:[null],before=cursors[cursors.length-1];
  const [nextBefore,setNextBefore]=useState<number|null>(null);
  useEffect(()=>{setMessage("");setHistory(false)},[workspace]);
  useEffect(()=>{
    const token=++generation.current;setStageInspection(null);setCheckingStages(false);setRows([]);setNextBefore(null);setSelected(null);setRecord(null);setSnapshot(null);setConfirmed(false);setError("");setLoading(true);setBusy(false);
    recoveryRequest<ReviewPage>("xmp_review_page",{workspace,history,before}).then(value=>{if(generation.current===token){setRows(value.items);setNextBefore(value.next_before)}}).catch(cause=>{if(generation.current===token)setError(String(cause))}).finally(()=>{if(generation.current===token)setLoading(false)});
    return()=>{generation.current++};
  },[workspace,refresh,revision,history,before]);
  useEffect(()=>{if(!loading&&focusPage.current){if(focusPage.current===scope)heading.current?.focus();focusPage.current=null}},[loading,scope]);
  /** Finishing a review removes its buttons. Keep keyboard focus here unless the user has moved on. */
  function keepFocus(){if(document.activeElement===document.body||section.current?.contains(document.activeElement))heading.current?.focus();}
  function turnPage(older:boolean){
    if(busy||loading||(older?nextBefore===null:cursors.length===1))return;
    focusPage.current=scope;setPaging({scope,cursors:older?[...cursors,nextBefore]:cursors.slice(0,-1)});
  }
  async function inspect(row:ReviewSummary){
    const token=++generation.current;setStageInspection(null);setCheckingStages(false);setSelected(row);setRecord(null);setSnapshot(null);setConfirmed(false);setError("");setMessage("");setBusy(true);
    try{
      const saved=await recoveryRequest<Review>("xmp_review_record",{workspace,id:row.id});
      if(token!==generation.current)return;
      if(saved.id!==row.id||saved.path!==row.path||saved.candidate_hash!==row.candidate_hash)throw new Error("The proposal changed. Refresh saved changes before reviewing again.");
      setRecord(saved);setSelected(saved);
      const value=await recoveryRequest<Snapshot>("xmp_review_snapshot",{workspace,id:row.id});
      if(token!==generation.current)return;
      if(value.candidate_hash!==saved.candidate_hash)throw new Error("The proposal changed. Refresh saved changes before reviewing again.");
      setSnapshot(value);setSelected({...saved,state:value.operation_state||saved.state});
    }
    catch(cause){if(token===generation.current)setError(String(cause))}
    finally{if(token===generation.current)setBusy(false)}
  }
  async function decide(row:ReviewSummary,decision:"kept_external"|"cancelled"){
    if(busy||(decision==="kept_external"&&!snapshot?.fingerprint))return;
    const token=generation.current;setBusy(true);setError("");
    try{await recoveryRequest("xmp_review_decide",{workspace,id:row.id,decision,fingerprint:decision==="cancelled"?row.candidate_hash:snapshot!.fingerprint});if(token===generation.current){setMessage(decision==="cancelled"?"Proposal cancelled. All files and saved snapshots were kept.":"Current sidecar kept. Saved snapshots were retained.");setRevision(n=>n+1);if(decision==="kept_external")onChanged?.()}}
    catch(cause){if(token===generation.current){setError(String(cause));setSnapshot(null);setConfirmed(false)}}
    finally{if(token===generation.current){setBusy(false);keepFocus()}}
  }
  async function apply(){
    if(!selected||!snapshot?.can_apply||!confirmed||busy)return;
    const token=generation.current;setBusy(true);setError("");
    try{const value=await recoveryRequest<{state:string;backup_name:string|null}>("xmp_review_apply",{workspace,id:selected.id,fingerprint:snapshot.fingerprint,candidateHash:selected.candidate_hash});if(token===generation.current){setMessage(value.backup_name?"Reviewed changes applied. The previous sidecar was kept as a recovery original.":"Reviewed sidecar created. No existing file was overwritten.");setRevision(n=>n+1);onChanged?.()}}
    catch(cause){if(token===generation.current){setError(String(cause));setSnapshot(null);setConfirmed(false)}}
    finally{if(token===generation.current){setBusy(false);keepFocus()}}
  }
  async function restore(){
    if(!selected||!snapshot?.can_restore||!confirmed||busy)return;
    const token=generation.current;setBusy(true);setError("");
    try{await recoveryRequest("xmp_review_restore",{workspace,id:selected.id,fingerprint:snapshot.fingerprint,candidateHash:selected.candidate_hash});if(token===generation.current){setMessage("Saved original restored. Both versions remain in saved history.");setRevision(n=>n+1);onChanged?.()}}
    catch(cause){if(token===generation.current){setError(String(cause));setSnapshot(null);setConfirmed(false)}}
    finally{if(token===generation.current){setBusy(false);keepFocus()}}
  }
  async function inspectStages(){
    if(!record||busy)return;
    const token=generation.current;setBusy(true);setCheckingStages(true);setConfirmed(false);setStageInspection(null);setError("");
    try{
      const value=await recoveryRequest<StageInspection>("xmp_review_stage_inspect",{workspace,id:record.id,candidateHash:record.candidate_hash});
      if(token===generation.current)setStageInspection(readStageInspection(value,record.id,record.candidate_hash,new TextEncoder().encode(record.candidate).length));
    }catch(cause){if(token===generation.current){setError(String(cause));setSnapshot(null)}}
    finally{if(token===generation.current){setBusy(false);setCheckingStages(false)}}
  }
  /** A first save that stopped before publishing left nothing to restore or keep. It can be applied again or cancelled. */
  const unpublished=selected?.state==="applying"&&record?.original===null&&!record.backup_name&&snapshot?.observation==="missing";
  return <section ref={section} className="xmp-recovery" aria-labelledby="xmp-recovery-title">
    <h2 id="xmp-recovery-title" ref={heading} tabIndex={-1}>XMP changes to review</h2>
    <p>Compare the current sidecar with the proposed version before applying. Open-Photo keeps the previous version and refuses to overwrite a competing file.</p>
    <label><input type="checkbox" checked={history} disabled={busy} onChange={event=>setHistory(event.target.checked)}/> Show completed saves and decisions</label>
    {loading&&<p role="status">Loading saved changes…</p>}
    {message&&<p role="status">{message}</p>}
    {error&&<p role="alert" className="error">{error}</p>}
    {!loading&&!rows.length&&!error&&<p>{cursors.length>1?"No changes remain on this page. Refresh saved changes to see the latest records.":history?"No saved XMP operations.":"No pending XMP changes."}</p>}
    <button className="secondary-button" disabled={busy||loading} onClick={()=>setRevision(n=>n+1)}>Refresh saved changes</button>
    <ul>{rows.map(row=><li key={row.id}><span className="break-anywhere">{row.path}</span><small> · {pending(row)?"Pending review":interrupted(row)?"Interrupted save — inspect recovery files":row.state==="published"||row.state==="applied"?"Saved":row.state==="restored"?"Original restored":row.state==="cancelled"?"Cancelled":"Current version kept"}</small> <button className="secondary-button" disabled={busy} onClick={()=>void inspect(row)}>{pending(row)?"Review external changes":"Inspect saved versions"}</button>{pending(row)&&selected?.id!==row.id&&<button className="secondary-button" disabled={busy} onClick={()=>void decide(row,"cancelled")}>Cancel proposed change</button>}</li>)}</ul>
    {(cursors.length>1||nextBefore!==null)&&<nav className="feedback-actions xmp-review-pages" aria-label="XMP review pages">
      <button className="secondary-button" disabled={busy||loading||cursors.length===1} onClick={()=>turnPage(false)}>Newer changes</button>
      {!loading&&<p role="status">Page {cursors.length} · {rows.length} {history?"saved operations":"pending changes"}</p>}
      <button className="secondary-button" disabled={busy||loading||nextBefore===null} onClick={()=>turnPage(true)}>Older changes</button>
    </nav>}
    {selected&&<div className="xmp-review-detail" aria-busy={busy}>
      <h3 className="break-anywhere">Review {selected.path.split(/[\\/]/).at(-1)}</h3>
      {busy&&!record&&<p role="status">Reading saved versions…</p>}
      {busy&&record&&!snapshot&&<p role="status">Verifying the original media and current sidecar…</p>}
      {record?.integrity_error&&<p role="alert" className="error">{record.integrity_error}</p>}
      {record&&!snapshot&&!busy&&<p className="xmp-review-unavailable">Saved versions are available for inspection. The current file could not be verified, so Apply, restoration and Keep current version remain unavailable.</p>}
      {!snapshot&&record?.backup_name&&<p className="break-anywhere">Recorded recovery original name: {record.backup_name}</p>}
      {snapshot&&<>
        <p>{snapshot.observation==="missing"?"The sidecar is currently missing. Nothing will be restored automatically.":snapshot.observation==="matches_saved"?"The current sidecar matches the saved candidate.":snapshot.observation==="changed"?"The current sidecar differs from the saved candidate.":snapshot.observation==="inaccessible"?"The current file is unavailable. Stored versions are still retained.":"Current file inspected."}</p>
        {snapshot.reason&&<p className="results-note">{snapshot.reason}</p>}
        {snapshot.backup_name&&<p className="break-anywhere">Recorded recovery original name: {snapshot.backup_name}</p>}
        {snapshot.recovery_original&&<p>{selected.state==="restored"?"The original was restored; its recorded recovery name is retained for reference.":snapshot.recovery_original.status==="verified"?"The saved original’s identity and contents match the recovery record.":`Saved original unavailable: ${snapshot.recovery_original.error||"It could not be verified."}`}</p>}
      </>}
      {record&&<>
        <div className="xmp-review-versions"><section><h4>Current sidecar</h4><pre>{snapshot?snapshot.observation==="inaccessible"?"Unable to read the current sidecar.":snapshot.current??"No sidecar currently exists.":busy?"Verification in progress…":"The current version could not be verified."}</pre></section><section><h4>{record.integrity_error?"Unverified stored proposal":"Proposed version"}</h4><pre>{record.candidate}</pre></section></div>
        <details open={snapshot?.can_restore||undefined}><summary>Original snapshot</summary><pre>{record.original??"This operation began without an existing sidecar."}</pre></details>
      </>}
      {snapshot?.staging&&<details className="xmp-stage-files">
        <summary>Possible staging files</summary>
        <p>These names may belong to this save. Their contents and ownership have not been checked. Nothing listed here is applied or deleted automatically.</p>
        {snapshot.staging.truncated&&<p>Only part of this folder was checked. More matching files may exist.</p>}
        {snapshot.staging.error&&<p className="break-anywhere">{snapshot.staging.error}</p>}
        {!snapshot.staging.entries.length&&!snapshot.staging.truncated&&!snapshot.staging.error&&<p>No matching filenames were seen in this check.</p>}
        <ul>{snapshot.staging.entries.map((entry,index)=><li key={`${entry.name}-${index}`}>
          <span className="break-anywhere">{entry.name}</span><span> · {stagingKinds[entry.kind]||"Unverified entry"}{typeof entry.bytes==="number"?` · ${entry.bytes.toLocaleString()} bytes`:""}</span>
          {entry.error&&<p className="break-anywhere">{entry.error}</p>}
        </li>)}</ul>
      </details>}
      {record&&snapshot&&<div className="xmp-stage-check">
        <p>Check saved creation records against current temporary files. This reads files only when you request it. Historical ownership remains unproven.</p>
        <button className="secondary-button" disabled={busy||!!record.integrity_error} onClick={()=>void inspectStages()}>Check recorded temporary files</button>
      </div>}
      {checkingStages&&<p role="status">Checking recorded temporary files…</p>}
      {stageInspection&&<section aria-label="Temporary-file check">
        <h4>Temporary-file check</h4>
        <p>A match describes the file observed during this check. It does not prove historical ownership. This check does not apply, restore or delete files.</p>
        {stageInspection.limited&&<p>Only part of the recorded files could be checked within the limits. Unchecked files are still preserved.</p>}
        {!stageInspection.entries.length&&<p>No creation records were saved for this operation.</p>}
        <ul>{stageInspection.entries.map(entry=><li key={entry.name}><span className="break-anywhere">{entry.name}</span> · {inspectionLabels[entry.status]}<p className="results-note">{intentLabels[entry.intent]}</p>{entry.error&&<p className="break-anywhere">{entry.error}</p>}</li>)}</ul>
      </section>}
      {snapshot&&<>
        {unpublished&&<p>The save stopped before a sidecar was created. Apply the proposed version again or cancel it.</p>}
        {(pending(selected)||unpublished)&&<>
          {snapshot.can_apply&&!record?.integrity_error&&<><label><input type="checkbox" checked={confirmed} disabled={busy} onChange={event=>setConfirmed(event.target.checked)}/> I reviewed the current and proposed versions.</label><div><button className="primary-button" disabled={busy||!confirmed} onClick={()=>void apply()}>Apply reviewed changes</button></div></>}
          {!unpublished&&<div className="feedback-actions"><button className="secondary-button" disabled={busy||!snapshot.fingerprint} onClick={()=>void decide(selected,"kept_external")}>Keep external version</button></div>}
        </>}
        {interrupted(selected)&&!unpublished&&<><p>The save was interrupted. Keeping the current version records your choice and retains every recovery snapshot and file.</p><button className="secondary-button" disabled={busy||!snapshot.fingerprint||snapshot.current===null} onClick={()=>void decide(selected,"kept_external")}>Keep current version</button></>}
        {snapshot.can_restore&&(interrupted(selected)||selected.state==="applied")&&<><p>The sidecar path is empty. You can explicitly restore the verified original; any file created there in the meantime will be kept instead.</p><label><input type="checkbox" checked={confirmed} disabled={busy} onChange={event=>setConfirmed(event.target.checked)}/> I reviewed the saved original and want to restore it.</label><div><button className="primary-button" disabled={busy||!confirmed} onClick={()=>void restore()}>Restore saved original</button></div></>}
      </>}
      {!snapshot&&!busy&&<button className="secondary-button" onClick={()=>void inspect(selected)}>{record?"Read current version again":"Read saved versions again"}</button>}
      {(pending(selected)||unpublished)&&<button className="secondary-button" disabled={busy} onClick={()=>void decide(selected,"cancelled")}>Cancel proposed change</button>}
      <button className="secondary-button" disabled={busy} onClick={()=>{keepFocus();generation.current++;setStageInspection(null);setCheckingStages(false);setSelected(null);setRecord(null);setSnapshot(null);setConfirmed(false)}}>Close review</button>
    </div>}
  </section>
}
