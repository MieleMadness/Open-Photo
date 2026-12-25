/** Typed access to the native Family Tree commands for one showing of one workspace. */
import {invoke} from "@tauri-apps/api/core";
import {trackProjectWork} from "../projectSession";
import {flushSettings,readSetting,subscribeSettingChanges} from "../userData";
import {isDatasets,isEvent,isGedcomExport,isGedcomPreview,isGraph,isPeople,isPhotos,isMoved,isPlaces,isPortraits,isPreview,isProfile,isShown,isSources,isTimeline,type Change,type PhotoOwner} from "./records";

const ACTIVE="openphoto.activeWorkspace";
// Matches `Code` in src-tauri/src/family_tree/error.rs.
const CODES=["workspace_changed","workspace_unavailable","no_tree","tree_exists","newer_database","unreadable_database","recovery_files","busy","invalid_record","record_changed","invalid_snapshot","destination_unavailable","failed"] as const;
/** `settings_unsaved` is raised here, before a request is sent. */
export type FamilyTreeErrorCode=typeof CODES[number]|"settings_unsaved";
export type FamilyTreeError={code:FamilyTreeErrorCode;message:string};
/**
 * `dropped` means the reply no longer belongs to this view, so show nothing. It does
 * not undo a write that finished before the switch; ask again when the tree is reopened.
 */
export type FamilyTreeReply<T>={state:"ok";value:T}|{state:"error";error:FamilyTreeError}|{state:"dropped"};

const FAILED:FamilyTreeError={code:"failed",message:"Family Tree could not finish this request."};
const UNSAVED:FamilyTreeError={code:"settings_unsaved",message:"The workspace selection is not saved yet. Save settings again, then reopen Family Tree."};
const DROPPED={state:"dropped"} as const;
const record=(value:unknown):value is Record<string,unknown>=>!!value&&typeof value==="object"&&!Array.isArray(value);
const isBoolean=(value:unknown):value is boolean=>typeof value==="boolean";
const isId=(value:unknown):value is string=>typeof value==="string"&&!!value;
const isNothing=(value:unknown):value is null=>value===null;
/** Stands for the exact content of a backup from elsewhere, as it was checked for this workspace. */
export type BackupReview={fingerprint:string};
const isRestored=(value:unknown):value is BackupReview|null=>value===null||(record(value)&&isId(value.fingerprint));

/** Only the native error shape is shown. Other rejections can contain a local path. */
function nativeError(error:unknown):FamilyTreeError{
  if(!record(error)||typeof error.message!=="string")return FAILED;
  const code=CODES.find(item=>item===error.code);
  return code?{code,message:error.message}:FAILED;
}

/**
 * Open one session each time a view shows a workspace, and close it on cleanup.
 * Selecting another workspace also ends the session for good, so returning to the
 * first workspace needs a new session and cannot revive an earlier reply.
 */
export function openFamilyTree(workspaceId:string){
  let open=true,issued=0,answered=0;
  const unsubscribe=subscribeSettingChanges(key=>{if(key===ACTIVE&&readSetting(ACTIVE)!==workspaceId)close();});
  function close(){open=false;unsubscribe();}
  // Also covers a session opened for a workspace that was never selected.
  const showing=()=>open&&readSetting(ACTIVE)===workspaceId;

  async function request<T>(command:string,args:Record<string,unknown>,valid:(value:unknown)=>value is T,latest=false):Promise<FamilyTreeReply<T>>{
    if(!open)return DROPPED;
    const order=++issued;
    // An older status must not replace what a later request already established.
    const current=()=>showing()&&!(latest&&order<answered);
    const fail=(error:FamilyTreeError):FamilyTreeReply<T>=>current()?{state:"error",error}:DROPPED;
    return trackProjectWork(async()=>{
      // A view's effects run before the app queues the new selection for saving.
      await Promise.resolve();
      try{await flushSettings([ACTIVE,"openphoto.workspaces"]);}
      catch{return fail(UNSAVED);}
      if(!showing())return DROPPED;
      let reply:unknown;
      try{reply=await invoke<unknown>(command,{workspace:workspaceId,...args});}
      catch(error){
        if(record(error)&&typeof error.workspace==="string"&&error.workspace!==workspaceId)return DROPPED;
        return fail(nativeError(error));
      }
      if(!current())return DROPPED;
      if(!record(reply)||typeof reply.workspace!=="string")return fail(FAILED);
      if(reply.workspace!==workspaceId)return DROPPED;
      if(!valid(reply.value))return fail(FAILED);
      answered=Math.max(answered,order);
      return {state:"ok",value:reply.value};
    });
  }

  return {
    workspaceId,
    close,
    /** Whether this workspace has a tree. A late status yields to any newer answer. */
    status:()=>request("family_tree_status",{},isBoolean,true),
    create:()=>request("family_tree_create",{},isNothing),
    addDataset:(name:string)=>request("family_tree_add_dataset",{name},isId),
    addPerson:(dataset:string,name:string)=>request("family_tree_add_person",{dataset,name},isId),
    datasets:()=>request("family_tree_datasets",{},isDatasets),
    /** Up to 200 people by name. Pass the number already shown to continue. */
    people:(dataset:string,{text="",archived=false,offset=0}={})=>request("family_tree_people",{dataset,text,archived,offset},isPeople),
    /** `null` when this dataset has no such person. */
    profile:(dataset:string,person:string)=>request("family_tree_profile",{dataset,person},isProfile),
    graph:(dataset:string)=>request("family_tree_graph",{dataset},isGraph),
    sources:(dataset:string)=>request("family_tree_sources",{dataset},isSources),
    /** Up to 200 entries by date, for one person or the family. `archived` lists removed events. */
    timeline:(dataset:string,{person,archived=false,offset=0}:{person?:string;archived?:boolean;offset?:number}={})=>request("family_tree_timeline",{dataset,person:person??null,archived,offset},isTimeline),
    /** Up to 500 places, those with the most records first. */
    places:(dataset:string)=>request("family_tree_places",{dataset},isPlaces),
    /** `null` when this dataset has no such event. */
    event:(dataset:string,event:string)=>request("family_tree_event",{dataset,event},isEvent),
    /** Up to 60 linked photos and videos. Looking at them changes no link. */
    photos:(dataset:string,owner:PhotoOwner,{archived=false,offset=0}={})=>request("family_tree_photos",{dataset,owner,archived,offset},isPhotos),
    /** Empty when nobody is linked, or when there is no family tree. */
    photoPeople:(root:string,path:string)=>request("family_tree_photo_people",{root,path},isShown),
    /** Whoever has no portrait is not in the answer. */
    portraits:(dataset:string,people:string[])=>request("family_tree_portraits",{dataset,people},isPortraits),
    /** One file that an answer named, checked again. `version` is the confirmed one of a link. */
    preview:(folder:string,path:string,version?:string)=>request("family_tree_preview",{folder,path,version:version??null},isPreview),
    /** Links one chosen file, or confirms its current content. With the version that a preview showed, any other content is refused. */
    linkPhoto:(dataset:string,owner:PhotoOwner,file:string,shown?:string)=>request("family_tree_link_photo",{dataset,owner,file,shown:shown??null},isId),
    /** The answer is the ID of the saved record. */
    /** `file` is a linked file that was not found, and `to` the folder it is in now. */
    relinkPhotos:(dataset:string,file:string,to:string)=>request("family_tree_relink_photos",{dataset,file,to},isMoved),
    change:(dataset:string,change:Change)=>request("family_tree_change",{dataset,change},isId),
    /** What the file would add and leave out. Nothing is saved. */
    previewGedcom:(source:string)=>request("family_tree_gedcom_preview",{source},isGedcomPreview),
    /** Refused when the file is not the one that was previewed. The answer is the new family's ID. */
    importGedcom:(source:string,fingerprint:string,name:string)=>request("family_tree_gedcom_import",{source,fingerprint,name},isId),
    /** `withhold` hides everyone without a recorded death or burial. */
    exportGedcom:(dataset:string,destination:string,withhold:boolean)=>request("family_tree_gedcom_export",{dataset,destination,withhold},isGedcomExport),
    backup:(destination:string)=>request("family_tree_backup",{destination},isNothing),
    /** `null` when restored. A review asks for a confirmation first; pass its fingerprint after that. */
    restore:(source:string,reviewed?:string)=>request("family_tree_restore",{source,reviewed:reviewed??null},isRestored),
  };
}
export type FamilyTreeSession=ReturnType<typeof openFamilyTree>;
