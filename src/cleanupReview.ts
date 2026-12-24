import {invoke} from "@tauri-apps/api/core";
import {flushSettings} from "./userData";
import {cleanupSavedState,cleanupSettingKeys,sameCleanupState,subscribeCleanupState} from "./cleanupSavedState";
import {validStageName} from "./xmpStageInspection";

export type CleanupSelection = {root:string;path:string;expected_source_version:string};
export type CleanupItem = {
  root:string;path:string;status:"current"|"changed"|"unavailable"|"unverified";
  notes:string[];related:{path:string;kind:RelatedKind}[];
};
/** Codes are stable for callers; messages are plain text for people. */
export type CleanupBlocker = {code:string;message:string};
const relatedKinds = ["xmp_candidate","xmp_shared_candidate","live_asset_id_match","live_stem_match","raw_jpeg_match","aae_sidecar","hard_link"] as const;
export type RelatedKind = typeof relatedKinds[number];
export type SavedReference={kind:"ai_cache"|"ai_job"|"ai_exclusion"|"global_rating"|"global_rating_history"|"global_keep"|"global_keep_history"|"global_comparison"|"global_comparison_history"|"xmp_stage_creation"|"xmp_folder_identity"|"xmp_source_identity"|"xmp_source_hash"|"xmp_folder_binding"|"xmp_operation"|"workspace_folder"|"collection"|"project"|"project_history"|"legacy_project"|"legacy_project_history"|"legacy_sequence"|"legacy_sequence_history"|"workspace_history"|"collection_history"|"transition_base"|"transition_draft"|"transition_revision";workspace_id:string|null;workspace_name:string|null;name:string;id:string;revision:number|null;history_id:number|null;source_snapshot?:string|null};
export type CleanupImpact={complete:false;items:{root:string;path:string;references:SavedReference[]}[];limitations:string[]};
export type CleanupAliasPath = {root:string;path:string};
export type CleanupReview = {read_only:true;blocked:boolean;blockers:CleanupBlocker[];selected_aliases:CleanupAliasPath[][];items:CleanupItem[];limitations:string[];impact:CleanupImpact};
const statuses = new Set(["current","changed","unavailable","unverified"]);
const strings = (value:unknown):value is string[] => Array.isArray(value)&&value.every(v=>typeof v==="string");
function validAiFolder(value:string){
  return value.length<=4096&&!value.includes(String.fromCharCode(0))&&/^(?:[a-z]:[\\/]|\\\\|\/\/)/i.test(value)&&!value.replaceAll("\\","/").split("/").some(part=>part==="."||part==="..");
}
const positive=(value:unknown)=>value===null||(typeof value==="number"&&Number.isSafeInteger(value)&&value>0);
/** A report that omits or contradicts its blocked state must never read as clear. */
function validBlockers(report:CleanupReview){
  if(typeof report.blocked!=="boolean"||!Array.isArray(report.blockers)||report.blockers.length>64||report.blocked!==report.blockers.length>0)return false;
  const codes=new Set<string>();
  return report.blockers.every(blocker=>{
    if(!blocker||typeof blocker.code!=="string"||!/^[a-z][a-z0-9_]{0,63}$/.test(blocker.code)||typeof blocker.message!=="string"||!blocker.message.trim()||codes.has(blocker.code))return false;
    codes.add(blocker.code);return true;
  });
}
function validAliases(report:CleanupReview){
  if(!Array.isArray(report.selected_aliases)||report.selected_aliases.length>10)return false;
  const current=new Set(report.items.filter(item=>item.status==="current").map(item=>JSON.stringify([item.root,item.path])));
  const seen=new Set<string>();
  return report.selected_aliases.every(group=>Array.isArray(group)&&group.length>=2&&group.length<=20&&group.every(item=>{
    if(!item||typeof item.root!=="string"||typeof item.path!=="string")return false;
    const key=JSON.stringify([item.root,item.path]);
    if(!current.has(key)||seen.has(key))return false;
    seen.add(key);return true;
  }));
}
function validImpact(impact:CleanupImpact,selection:CleanupSelection[],sources:CleanupItem[]){
  if(!impact||impact.complete!==false||!strings(impact.limitations)||!Array.isArray(impact.items)||impact.items.length!==selection.length)return false;
  const expected=new Set(selection.map(item=>JSON.stringify([item.root,item.path])));
  let count=0;
  return impact.items.every(item=>item&&expected.delete(JSON.stringify([item.root,item.path]))&&Array.isArray(item.references)&&item.references.every(ref=>{
    count++;
    return count<=256&&ref&&["ai_cache","ai_job","ai_exclusion","global_rating","global_rating_history","global_keep","global_keep_history","global_comparison","global_comparison_history","xmp_stage_creation","xmp_folder_identity","xmp_source_identity","xmp_source_hash","xmp_folder_binding","xmp_operation","workspace_folder","collection","project","project_history","legacy_project","legacy_project_history","legacy_sequence","legacy_sequence_history","workspace_history","collection_history","transition_base","transition_draft","transition_revision"].includes(ref.kind)&&((ref.kind==="ai_cache"||ref.kind.startsWith("legacy_")||ref.kind.startsWith("global_"))?ref.workspace_id===null&&ref.workspace_name===null:typeof ref.workspace_id==="string"&&!!ref.workspace_id)&&typeof ref.id==="string"&&!!ref.id&&typeof ref.name==="string"&&!!ref.name&&(ref.workspace_name===null||typeof ref.workspace_name==="string")&&(!["xmp_stage_creation","xmp_operation","xmp_source_hash","xmp_source_identity"].includes(ref.kind)||(ref.revision===null&&/^[1-9][0-9]{0,15}$/.test(ref.id)&&Number.isSafeInteger(Number(ref.id))))&&(!["xmp_folder_binding","xmp_folder_identity"].includes(ref.kind)||(ref.revision===null&&ref.id.length<=4096))&&(!["xmp_source_hash","xmp_source_identity","xmp_folder_identity"].includes(ref.kind)||sources.some(source=>source.root===item.root&&source.path===item.path&&source.status==="current"))&&(ref.kind!=="xmp_stage_creation"||validStageName(ref.name,ref.id))&&(ref.kind.startsWith("global_")?(ref.revision===null&&/^[a-f0-9]{64}$/.test(ref.id)):true)&&(!["ai_job","ai_cache"].includes(ref.kind)||(ref.revision===null&&/^[a-f0-9]{64}$/.test(ref.id)))&&(ref.kind!=="ai_exclusion"||(ref.revision===null&&validAiFolder(ref.id)))&&positive(ref.revision)&&positive(ref.history_id)&&(ref.kind.endsWith("_history")?ref.history_id!==null:ref.history_id===null)&&(ref.kind.startsWith("transition_")?sources.some(source=>source.root===item.root&&source.path===item.path&&source.status==="current")&&typeof ref.source_snapshot==="string"&&/^[a-f0-9]{64}$/i.test(ref.source_snapshot)&&(ref.kind==="transition_base"?ref.revision===null:ref.revision!==null):ref.source_snapshot==null);
  }));
}

/** Reject mismatched/partial responses rather than displaying them against another selection. */
export async function reviewCleanup(workspaceId:string,selection:CleanupSelection[],signal?:AbortSignal):Promise<CleanupReview>{
  if(!workspaceId||selection.length<1||selection.length>20)throw new Error("Select 1–20 library files to review.");
  const identity = (item:CleanupSelection|CleanupItem)=>JSON.stringify([item.root,item.path]);
  const expected = new Set(selection.map(identity));
  if(expected.size!==selection.length)throw new Error("Select each library file only once.");
  const saved=cleanupSavedState();
  let jobId:string|null=null;
  let cancellation:Promise<unknown>|null=null;
  const check=()=>{
    if(signal?.aborted)throw new Error("Cleanup review cancelled.");
    const current=cleanupSavedState();
    if(current.pending)throw new Error("Finish unsaved fields and resolve pending saves before reviewing cleanup.");
    if(!sameCleanupState(saved,current))throw new Error("Saved work changed. Check the cleanup review again.");
  };
  const cancel=()=>{
    if(jobId&&!cancellation)cancellation=invoke("cancel_library_recycle_review",{jobId}).catch(()=>{});
    return cancellation;
  };
  const stop=subscribeCleanupState(()=>{if(!sameCleanupState(saved,cleanupSavedState()))void cancel();});
  signal?.addEventListener("abort",cancel,{once:true});
  try{
    check();
    await flushSettings(cleanupSettingKeys);
    check();
    const reservation=await invoke<unknown>("start_library_recycle_review");
    if(typeof reservation!=="string"||!reservation||reservation.length>128)throw new Error("Cleanup review worker is unavailable. Retry the review.");
    jobId=reservation;
    check();
    const report = await invoke<CleanupReview>("review_library_recycle",{workspaceId,selection,jobId});
    check();
    if(!report||report.read_only!==true||!Array.isArray(report.items)||report.items.length!==selection.length||!strings(report.limitations)){
      throw new Error("The review is incomplete. Close it and select the files again.");
    }
    if(!validBlockers(report))throw new Error("The review does not say whether its evidence is blocked. Refresh the review.");
    for(const item of report.items){
      if(!item||!expected.delete(identity(item))||!statuses.has(item.status)||!strings(item.notes)||!Array.isArray(item.related)||item.related.some(r=>!r||typeof r.path!=="string"||!relatedKinds.includes(r.kind))){
        throw new Error("The review no longer matches this selection. Refresh the review.");
      }
    }
    if(!validAliases(report))throw new Error("The selected alias report is incomplete or invalid. Refresh the review.");
    if(!validImpact(report.impact,selection,report.items))throw new Error("The saved reference inventory is incomplete or invalid. Refresh the review.");
    return report;
  }finally{
    stop();
    signal?.removeEventListener("abort",cancel);
    // Also release a reservation if IPC failed before the native worker claimed it.
    // Cancellation is best effort; native admission keeps a finishing worker exclusive.
    await cancel();
    check();
  }
}
