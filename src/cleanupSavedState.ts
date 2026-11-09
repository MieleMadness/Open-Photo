import {settingsSaveVersion,subscribeSettingChanges} from "./userData";
import {projectSaveState,subscribeProjectSaves} from "./projectSession";

export const cleanupSettingKeys:readonly string[]=Object.freeze(["openphoto.workspaces","openphoto.collections"]);
export function cleanupSavedState(){
  const project=projectSaveState();
  return {settings:settingsSaveVersion(cleanupSettingKeys),projects:project.version,pending:project.pending};
}
export function sameCleanupState(a:ReturnType<typeof cleanupSavedState>,b:ReturnType<typeof cleanupSavedState>){
  return a.settings===b.settings&&a.projects===b.projects;
}
export function subscribeCleanupState(listener:()=>void){
  const settings=subscribeSettingChanges(key=>{if(cleanupSettingKeys.includes(key))listener();});
  const projects=subscribeProjectSaves(listener);
  return()=>{settings();projects();};
}
