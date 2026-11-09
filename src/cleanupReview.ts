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
export async function reviewCleanup(workspaceId:string,selection:CleanupSelection[]):Promise<CleanupReview>{
  if(!workspaceId||selection.length<1||selection.length>20)throw new Error("Select 1–20 library files to review.");
  const identity = (item:CleanupSelection|CleanupItem)=>JSON.stringify([item.root,item.path]);
  const expected = new Set(selection.map(identity));
  if(expected.size!==selection.length)throw new Error("Select each library file only once.");
  await flushSettings(["openphoto.workspaces"]);
  const report = await invoke<CleanupReview>("review_library_recycle",{workspaceId,selection});
  if(!report||report.read_only!==true||!Array.isArray(report.items)||report.items.length!==selection.length||!strings(report.limitations)){
    throw new Error("The review is incomplete. Close it and select the files again.");
  }
  for(const item of report.items){
    if(!item||!expected.delete(identity(item))||!statuses.has(item.status)||!strings(item.notes)||!Array.isArray(item.related)||item.related.some(r=>!r||typeof r.path!=="string"||!["xmp_candidate","live_asset_id_match"].includes(r.kind))){
      throw new Error("The review no longer matches this selection. Refresh the review.");
    }
  }
  return report;
}
