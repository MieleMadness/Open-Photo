import {StrictMode} from "react";
import {act,cleanup,renderHook} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {flushSettings,saveSetting} from "./userData";
import {projectSaveState} from "./projectSession";
import {peopleNamesKey,usePeopleWork} from "./usePeopleWork";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
vi.mock("./userData",()=>({flushSettings:vi.fn(async()=>{}),saveSetting:vi.fn()}));
const groups=[{id:"p",name:"Saved"}],status={faces:1};
let finish:(()=>void)[]=[];
function deferred<T>(fallback:T){let resolve!:(value:T)=>void,reject!:(error:unknown)=>void;const promise=new Promise<T>((yes,no)=>{resolve=yes;reject=no;});finish.push(()=>resolve(fallback));return {promise,resolve,reject};}
function options(){return {scope:"one",workspaceId:"one",generation:{current:0},roots:["C:/Photos"],desktop:true,enabled:true,names:{older:"Earlier"} as Record<string,string>,onGroups:vi.fn(),onNames:vi.fn(),onNamed:vi.fn(),onChanges:vi.fn(),onError:vi.fn()};}
beforeEach(()=>{finish=[];vi.mocked(flushSettings).mockResolvedValue();vi.mocked(invoke).mockImplementation(async command=>command==="ai_people_groups"?groups:command==="ai_face_index_status"?status:undefined);});
afterEach(async()=>{cleanup();finish.forEach(done=>done());await act(async()=>{});vi.resetAllMocks();expect(projectSaveState().pending).toBe(false);});
it("observes grouping through both responses and publishes bound roots/names",async()=>{
  const reply=deferred(groups),opts=options();vi.mocked(invoke).mockImplementation(async command=>command==="ai_people_groups"?reply.promise:status);
  const view=renderHook(()=>usePeopleWork(opts));let work!:Promise<void>;act(()=>{work=view.result.current.refresh();});expect(projectSaveState().pending).toBe(true);
  await act(async()=>{});expect(invoke).toHaveBeenCalledWith("ai_people_groups",{workspaceId:opts.workspaceId,roots:opts.roots,legacyNames:opts.names});await act(async()=>{reply.resolve(groups);await work;});expect(opts.onGroups).toHaveBeenCalledWith(groups,status);expect(saveSetting).not.toHaveBeenCalled();
});
it("waits for saved workspace policy and drops grouping if its scope changes during the wait",async()=>{
  const saved=deferred<void>(undefined),opts=options();vi.mocked(flushSettings).mockReturnValue(saved.promise);
  const view=renderHook(props=>usePeopleWork(props),{initialProps:opts});let work!:Promise<void>;
  act(()=>{work=view.result.current.refresh();});await act(async()=>{});
  expect(flushSettings).toHaveBeenCalledWith(["openphoto.activeWorkspace","openphoto.workspaces","openphoto.ai.optin"]);
  expect(invoke).not.toHaveBeenCalled();view.rerender({...opts,scope:"two",workspaceId:"two"});
  await act(async()=>{saved.resolve();await work;});expect(invoke).not.toHaveBeenCalled();
});
it.each(["group","status"])("a failed %s response retains its pending sibling after unmount",async failure=>{
  const sibling=deferred<unknown>(failure==="group"?status:groups),opts=options();vi.mocked(invoke).mockImplementation(async cmd=>{if((cmd==="ai_people_groups")===(failure==="group"))throw Error("Unavailable");return sibling.promise;});
  const view=renderHook(()=>usePeopleWork(opts));let work!:Promise<void>;act(()=>{work=view.result.current.refresh();});await act(async()=>{});view.unmount();expect(projectSaveState().pending).toBe(true);await act(async()=>{sibling.resolve(undefined);await work;});expect(opts.onGroups).not.toHaveBeenCalled();expect(opts.onError).not.toHaveBeenCalledWith("Error: Unavailable");
});
it("reports current failures only after all grouping responses exit",async()=>{
  const sibling=deferred(status),opts=options();vi.mocked(invoke).mockImplementation(async cmd=>{if(cmd==="ai_people_groups")throw Error("Grouping failed");return sibling.promise;});
  const view=renderHook(()=>usePeopleWork(opts));let work!:Promise<void>;act(()=>{work=view.result.current.refresh();});await act(async()=>{});expect(opts.onError).not.toHaveBeenCalledWith("Error: Grouping failed");await act(async()=>{sibling.resolve(status);await work;});expect(opts.onError).toHaveBeenLastCalledWith("Error: Grouping failed");
});
it.each(["scope","generation","unmount"])("suppresses stale grouping results and errors after %s changes",async change=>{
  const reply=deferred(groups),opts=options();vi.mocked(invoke).mockImplementation(async cmd=>cmd==="ai_people_groups"?reply.promise:status);
  const view=renderHook(props=>usePeopleWork(props),{initialProps:opts});let work!:Promise<void>;act(()=>{work=view.result.current.refresh();});
  if(change==="scope")view.rerender({...opts,scope:"two",roots:["D:/Other"]});else if(change==="generation")opts.generation.current++;else view.unmount();
  await act(async()=>{reply.resolve(groups);await work;});expect(opts.onGroups).not.toHaveBeenCalled();
});
it("publishes only the latest refresh while observing both mutations",async()=>{
  const older=deferred(groups),opts=options();let count=0;vi.mocked(invoke).mockImplementation(async cmd=>cmd==="ai_people_groups"?(++count===1?older.promise:[{id:"new"}]):status);
  const view=renderHook(()=>usePeopleWork(opts));let first!:Promise<void>,second!:Promise<void>;act(()=>{first=view.result.current.refresh();});await act(async()=>{});act(()=>{second=view.result.current.refresh();});expect(projectSaveState().pending).toBe(true);await act(async()=>{older.resolve(groups);await first;await second;});expect(opts.onGroups).toHaveBeenCalledTimes(1);expect(opts.onGroups).toHaveBeenCalledWith([{id:"new"}],status);
});
it("tracks a rename through its immediately queued compatibility save",async()=>{
  const saved=deferred<void>(undefined),opts=options();vi.mocked(flushSettings).mockReturnValue(saved.promise);const view=renderHook(()=>usePeopleWork(opts));let work!:Promise<void>;act(()=>{work=view.result.current.name("p","New");});await act(async()=>{});
  expect(saveSetting).toHaveBeenCalledWith(peopleNamesKey,JSON.stringify({older:"Earlier",p:"New"}));expect(opts.onNames).toHaveBeenCalledWith({older:"Earlier",p:"New"});expect(projectSaveState().pending).toBe(true);view.unmount();await act(async()=>{saved.resolve();await work;});expect(opts.onNamed).not.toHaveBeenCalled();expect(flushSettings).toHaveBeenCalledWith([peopleNamesKey]);
});
it.each(["scope","generation","unmount"])("keeps an issued rename observed but suppresses stale follow-up saves after %s",async change=>{
  const reply=deferred<void>(undefined),opts=options();vi.mocked(invoke).mockImplementation(async()=>reply.promise);const view=renderHook(props=>usePeopleWork(props),{initialProps:opts});let work!:Promise<void>;act(()=>{work=view.result.current.name("p","New");});await act(async()=>{});
  if(change==="scope")view.rerender({...opts,scope:"two"});else if(change==="generation")opts.generation.current++;else view.unmount();expect(projectSaveState().pending).toBe(true);await act(async()=>{reply.resolve();await work;});expect(saveSetting).not.toHaveBeenCalled();expect(opts.onNamed).not.toHaveBeenCalled();
});
it("serializes renames and merges compatibility names without losing an earlier person",async()=>{
  const first=deferred<void>(undefined),opts=options();let calls=0;vi.mocked(invoke).mockImplementation(async()=>++calls===1?first.promise:undefined);const view=renderHook(()=>usePeopleWork(opts));let a!:Promise<void>,b!:Promise<void>;act(()=>{a=view.result.current.name("p","First");b=view.result.current.name("q","Second");});await act(async()=>{});expect(invoke).toHaveBeenCalledTimes(1);await act(async()=>{first.resolve();await a;await b;});expect(saveSetting).toHaveBeenLastCalledWith(peopleNamesKey,JSON.stringify({older:"Earlier",p:"First",q:"Second"}));expect(opts.onNamed).toHaveBeenLastCalledWith("q","Second");
});
it("drops queued old-scope renames and continues after a failed earlier rename",async()=>{
  const first=deferred<void>(undefined),opts=options();let calls=0;vi.mocked(invoke).mockImplementation(async()=>++calls===1?first.promise:undefined);const view=renderHook(props=>usePeopleWork(props),{initialProps:opts});let a!:Promise<void>,b!:Promise<void>;act(()=>{a=view.result.current.name("p","First");b=view.result.current.name("q","Second");});const failed=expect(a).rejects.toThrow("Rename failed");await act(async()=>{});view.rerender({...opts,scope:"two"});await act(async()=>{first.reject(Error("Rename failed"));await failed;await b;});expect(invoke).toHaveBeenCalledTimes(1);expect(saveSetting).not.toHaveBeenCalled();
});
it.each(["native","settings"])("propagates %s rename failure without publishing a completed name",async failure=>{
  const opts=options();if(failure==="native")vi.mocked(invoke).mockRejectedValue(Error("Rename failed"));else vi.mocked(flushSettings).mockRejectedValue(Error("Names save failed"));const view=renderHook(()=>usePeopleWork(opts));await act(async()=>{await expect(view.result.current.name("p","New")).rejects.toThrow(/failed/);});expect(opts.onNamed).not.toHaveBeenCalled();expect(opts.onError).toHaveBeenLastCalledWith(expect.stringContaining("failed"));if(failure==="native")expect(saveSetting).not.toHaveBeenCalled();
});
it("waits for grouping to exit before renaming and discards the older group reply",async()=>{
  const reply=deferred(groups),opts=options();vi.mocked(invoke).mockImplementation(async cmd=>cmd==="ai_people_groups"?reply.promise:cmd==="ai_face_index_status"?status:undefined);const view=renderHook(()=>usePeopleWork(opts));let refresh!:Promise<void>,rename!:Promise<void>;act(()=>{refresh=view.result.current.refresh();});await act(async()=>{});act(()=>{rename=view.result.current.name("p","New");});await act(async()=>{});expect(vi.mocked(invoke).mock.calls.some(([cmd])=>cmd==="ai_name_person")).toBe(false);await act(async()=>{reply.resolve(groups);await refresh;await rename;});expect(opts.onNamed).toHaveBeenCalledWith("p","New");expect(opts.onGroups).not.toHaveBeenCalled();
});
it("refreshes with newly saved names after a preceding rename and coalesces queued refreshes",async()=>{
  const renamed=deferred<void>(undefined),opts=options();vi.mocked(invoke).mockImplementation(async cmd=>cmd==="ai_name_person"?renamed.promise:cmd==="ai_people_groups"?groups:status);const view=renderHook(()=>usePeopleWork(opts));let name!:Promise<void>,a!:Promise<void>,b!:Promise<void>;act(()=>{name=view.result.current.name("p","New");a=view.result.current.refresh();b=view.result.current.refresh();});await act(async()=>{});expect(vi.mocked(invoke).mock.calls.some(([cmd])=>cmd==="ai_people_groups")).toBe(false);await act(async()=>{renamed.resolve();await name;await a;await b;});expect(invoke).toHaveBeenCalledWith("ai_people_groups",{workspaceId:opts.workspaceId,roots:opts.roots,legacyNames:{older:"Earlier",p:"New"}});expect(vi.mocked(invoke).mock.calls.filter(([cmd])=>cmd==="ai_people_groups")).toHaveLength(1);
});
it("keeps retry/follow-up refresh work continuous and skips stale follow-ups",async()=>{
  const retry=deferred<void>(undefined),opts=options(),view=renderHook(props=>usePeopleWork(props),{initialProps:opts});let work!:Promise<void>;act(()=>{work=view.result.current.refreshAfter(()=>retry.promise);});expect(projectSaveState().pending).toBe(true);view.rerender({...opts,scope:"two"});await act(async()=>{retry.resolve();await work;});expect(invoke).not.toHaveBeenCalled();
});
it.each([{enabled:false},{desktop:false},{roots:[] as string[]}])("issues no requests when People is unavailable %j",async overrides=>{
  const opts={...options(),...overrides},view=renderHook(()=>usePeopleWork(opts));await act(async()=>{await view.result.current.refresh();await view.result.current.refreshAfter(async()=>{});await expect(view.result.current.name("p","Name")).rejects.toThrow("unavailable");});expect(invoke).not.toHaveBeenCalled();expect(saveSetting).not.toHaveBeenCalled();
});
it("mounts under StrictMode without starting work or rewriting names",async()=>{renderHook(()=>usePeopleWork(options()),{wrapper:StrictMode});await act(async()=>{});expect(invoke).not.toHaveBeenCalled();expect(saveSetting).not.toHaveBeenCalled();});
const saved=[{id:7,person_id:"p",name:"Saved",into_id:null,into_name:"",created_unix:1,faces:1,photo:"C:/Photos/a.jpg",blocked:false}];
it.each([
  [{kind:"merge",personId:"p",intoId:"q"},"ai_merge_people",{workspaceId:"one",roots:["C:/Photos"],personId:"p",intoId:"q"}],
  [{kind:"hide",personId:"p"},"ai_hide_person",{workspaceId:"one",roots:["C:/Photos"],personId:"p"}],
  [{kind:"undo",changeId:7},"ai_undo_people_change",{workspaceId:"one",changeId:7}],
] as const)("saves %j for this workspace, then shows the new groups and history",async(action,command,args)=>{
  const opts=options();vi.mocked(invoke).mockImplementation(async cmd=>cmd==="ai_people_groups"?groups:cmd==="ai_face_index_status"?status:cmd==="ai_people_changes"?saved:undefined);
  const view=renderHook(()=>usePeopleWork(opts));await act(async()=>{await view.result.current.change(action);});
  expect(vi.mocked(invoke).mock.calls.map(([cmd])=>cmd)).toEqual([command,"ai_people_groups","ai_face_index_status","ai_people_changes"]);
  expect(vi.mocked(invoke).mock.calls[0]).toEqual([command,args]);expect(opts.onChanges).toHaveBeenCalledWith(saved);expect(saveSetting).not.toHaveBeenCalled();
});
it("rejects a refused change without refreshing or changing the shown people",async()=>{
  const opts=options();vi.mocked(invoke).mockRejectedValue(Error("Undo that change first"));const view=renderHook(()=>usePeopleWork(opts));
  await act(async()=>{await expect(view.result.current.change({kind:"undo",changeId:7})).rejects.toThrow("Undo that change first");});expect(invoke).toHaveBeenCalledTimes(1);expect(opts.onGroups).not.toHaveBeenCalled();
});
it("does not send a queued change to another workspace or while Local AI is off",async()=>{
  const flush=deferred<void>(undefined),opts=options();vi.mocked(flushSettings).mockReturnValue(flush.promise);const view=renderHook(props=>usePeopleWork(props),{initialProps:opts});
  let work!:Promise<void>;act(()=>{work=view.result.current.change({kind:"hide",personId:"p"});});const refused=expect(work).rejects.toThrow("library changed");await act(async()=>{});view.rerender({...opts,scope:"two",workspaceId:"two"});
  await act(async()=>{flush.resolve();await refused;});view.rerender({...opts,scope:"three",enabled:false});await expect(view.result.current.change({kind:"hide",personId:"p"})).rejects.toThrow("unavailable");expect(invoke).not.toHaveBeenCalled();
});
it("keeps the groups when only the history cannot be read",async()=>{
  const opts=options();vi.mocked(invoke).mockImplementation(async cmd=>{if(cmd==="ai_people_changes")throw Error("History failed");return cmd==="ai_people_groups"?groups:status;});
  const view=renderHook(()=>usePeopleWork(opts));await act(async()=>{await view.result.current.refresh();});expect(opts.onGroups).toHaveBeenCalledWith(groups,status);expect(opts.onError).toHaveBeenLastCalledWith("Error: History failed");
});
