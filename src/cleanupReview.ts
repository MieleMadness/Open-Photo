import {invoke} from "@tauri-apps/api/core";
import {flushSettings} from "./userData";

export type CleanupSelection = {root:string;path:string;expected_source_version:string};
export type CleanupItem = {
  root:string;path:string;status:"current"|"changed"|"unavailable"|"unverified";
  notes:string[];related:{path:string;kind:"xmp_candidate"|"live_asset_id_match"}[];
};
export type CleanupReview = {read_only:true;items:CleanupItem[];limitations:string[]};
const statuses = new Set(["current","changed","unavailable","unverified"]);
const strings = (value:unknown):value is string[] => Array.isArray(value)&&value.every(v=>typeof v==="string");

/** Reject mismatched/partial responses rather than displaying them against another selection. */
export async function reviewCleanup(workspaceId:string,selection:CleanupSelection[],signal?:AbortSignal):Promise<CleanupReview>{
  if(!workspaceId||selection.length<1||selection.length>20)throw new Error("Select 1–20 library files to review.");
  const identity = (item:CleanupSelection|CleanupItem)=>JSON.stringify([item.root,item.path]);
  const expected = new Set(selection.map(identity));
  if(expected.size!==selection.length)throw new Error("Select each library file only once.");
  let jobId:string|null=null;
  let cancellation:Promise<unknown>|null=null;
  const check=()=>{if(signal?.aborted)throw new Error("Cleanup review cancelled.");};
  const cancel=()=>{
    if(jobId&&!cancellation)cancellation=invoke("cancel_library_recycle_review",{jobId}).catch(()=>{});
    return cancellation;
  };
  signal?.addEventListener("abort",cancel,{once:true});
  try{
    check();
    await flushSettings(["openphoto.workspaces"]);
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
    for(const item of report.items){
      if(!item||!expected.delete(identity(item))||!statuses.has(item.status)||!strings(item.notes)||!Array.isArray(item.related)||item.related.some(r=>!r||typeof r.path!=="string"||!["xmp_candidate","live_asset_id_match"].includes(r.kind))){
        throw new Error("The review no longer matches this selection. Refresh the review.");
      }
    }
    return report;
  }finally{
    signal?.removeEventListener("abort",cancel);
    // Also release a reservation if IPC failed before the native worker claimed it.
    // Cancellation is best effort; native admission keeps a finishing worker exclusive.
    await cancel();
    check();
  }
}
