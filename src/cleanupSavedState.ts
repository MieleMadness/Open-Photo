import {settingsSaveVersion,subscribeSettingChanges} from "./userData";
import {projectSaveState,subscribeProjectSaves} from "./projectSession";
import {editorDraftState,subscribeEditorDrafts} from "./editorDrafts";

export const cleanupSettingKeys:readonly string[]=Object.freeze(["openphoto.workspaces","openphoto.collections","openphoto.ratings","openphoto.duplicateReview","openphoto.ai.optin","openphoto.ai.device","openphoto.peopleNames","openphoto.smartRules"]);
export function cleanupSavedState(){
  const project=projectSaveState();
  const draft=editorDraftState();
  return {settings:settingsSaveVersion(cleanupSettingKeys),projects:project.version,drafts:draft.version,pending:project.pending||draft.pending};
}
export function sameCleanupState(a:ReturnType<typeof cleanupSavedState>,b:ReturnType<typeof cleanupSavedState>){
  return a.settings===b.settings&&a.projects===b.projects&&a.drafts===b.drafts;
}
export function subscribeCleanupState(listener:()=>void){
  const settings=subscribeSettingChanges(key=>{if(cleanupSettingKeys.includes(key))listener();});
  const projects=subscribeProjectSaves(listener);
  const drafts=subscribeEditorDrafts(listener);
  return()=>{settings();projects();drafts();};
}
