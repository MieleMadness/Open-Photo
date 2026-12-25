import {act,cleanup,fireEvent,render,renderHook,screen,waitFor} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
vi.hoisted(()=>{(window as unknown as Record<string,unknown>).__TAURI_INTERNALS__={};});
import {invoke} from "@tauri-apps/api/core";
import {flushSettings,readSetting,saveSetting,subscribeSettingChanges} from "./userData";
import {DurableProjectSession,hasUnsavedProjects,projectSaveState,trackProjectWork,subscribeProjectSaves} from "./projectSession";
import {workspaceProject,workspaceProjects,type SequenceSession} from "./videoSequence";
import {loadTransitionDraft,writeTransitionCopy,type TransitionState} from "./workspaceTransitions";
import {reviewCleanup,type CleanupReview} from "./cleanupReview";
import {LibraryCleanupReview} from "./LibraryCleanupReview";
import {cleanupSavedState} from "./cleanupSavedState";
import {useAiIndex} from "./useAiIndex";
import {usePeopleWork} from "./usePeopleWork";
import {useSmartRules} from "./useSmartRules";
import {AudioWaveform} from "./AudioWaveform";
import {NumberField} from "./EditorFields";

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
const selection=[{root:"C:\\Pictures",path:"C:\\Pictures\\one.jpg",expected_source_version:"source-v1:fixture"}];
const report=():CleanupReview=>({read_only:true,blocked:false,blockers:[],selected_aliases:[],items:selection.map(item=>({...item,status:"current",notes:[],related:[]})),impact:{complete:false,items:selection.map(item=>({...item,references:[]})),limitations:["Other processes and raw field drafts remain unchecked"]},limitations:["Read-only advisory"]});
let cleanupTasks:(()=>void)[]=[];
let owners:{discard:()=>void;release:()=>void}[]=[];
function deferred<T>(fallback:T){
  let resolve!:(value:T)=>void,reject!:(error:unknown)=>void;
  const promise=new Promise<T>((yes,no)=>{resolve=yes;reject=no;});
  cleanupTasks.push(()=>resolve(fallback));return {promise,resolve,reject};
}
function session(driver:(value:{title:string},revision:number)=>Promise<number>){
  const owner=new DurableProjectSession("C:\\Other workspace",{project:{title:"Saved"},revision:1},driver,()=>"");owners.push(owner);return owner;
}
function count(command:string){return vi.mocked(invoke).mock.calls.filter(([name])=>name===command).length;}
function open(){fireEvent.click(screen.getByRole("button",{name:"Review cleanup…"}));}
function check(){fireEvent.click(screen.getByRole("button",{name:"Check selected files"}));}
function peopleOptions(){return {scope:"one",workspaceId:"one",generation:{current:0},roots:["C:/Pictures"],desktop:true,enabled:true,names:{},onGroups:()=>{},onNames:()=>{},onNamed:()=>{},onChanges:()=>{},onError:()=>{}};}
it("blocks cleanup until a direct project-copy response exits",async()=>{
  const reply=deferred<void>(undefined),normal=vi.mocked(invoke).getMockImplementation()!;vi.mocked(invoke).mockImplementation((command,args)=>command==="write_transition_proposal_copy"?reply.promise:normal(command,args));
  const work=writeTransitionCopy("mocked portable snapshot","D:/fixture/copy.json");await expect(reviewCleanup("one",selection)).rejects.toThrow(/resolve pending saves/);expect(count("start_library_recycle_review")).toBe(0);reply.resolve();await work;await expect(reviewCleanup("one",selection)).resolves.toMatchObject({read_only:true});
});
it.each(["resolve","reject"] as const)("invalidates an existing cleanup report through a copy that %ss and requires a fresh check",async outcome=>{
  const reply=deferred<void>(undefined),normal=vi.mocked(invoke).getMockImplementation()!;vi.mocked(invoke).mockImplementation((command,args)=>command==="write_transition_proposal_copy"?reply.promise:normal(command,args));render(<LibraryCleanupReview workspaceId="one" selection={selection} snapshot={{}} scope="one"/>);open();check();await screen.findByText("Matches saved snapshot");
  let work!:Promise<void>;act(()=>{work=writeTransitionCopy("mocked portable snapshot","D:/fixture/copy.json");});const settled=work.catch(()=>{});expect(screen.queryByText("Matches saved snapshot")).toBeNull();expect((screen.getByRole("button",{name:"Check selected files"}) as HTMLButtonElement).disabled).toBe(true);
  await act(async()=>{if(outcome==="resolve")reply.resolve();else reply.reject(Error("Copy failed"));await settled;});expect(screen.queryByText("Matches saved snapshot")).toBeNull();expect(screen.getByText(/Saved work changed/)).toBeTruthy();check();await screen.findByText("Matches saved snapshot");
});
it("blocks cleanup after waveform cancellation acknowledgement until measurement exits",async()=>{
  const measured=deferred(Array.from({length:64},()=>50)),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="start_audio_waveform"?"wave-job":command==="workspace_audio_waveform"?measured.promise:command==="cancel_audio_waveform"?undefined:normal(command,args));
  const waveform=render(<AudioWaveform workspaceId="one" projectId="p" assetId="a" revision={1} sourceIn={0} duration={10} ready trackStart={0} playhead={0} onSeek={()=>{}}/>);await waitFor(()=>expect(count("workspace_audio_waveform")).toBe(1));waveform.unmount();await act(async()=>{});
  expect(count("cancel_audio_waveform")).toBe(1);await expect(reviewCleanup("one",selection)).rejects.toThrow(/resolve pending saves/);expect(count("start_library_recycle_review")).toBe(0);
  await act(async()=>measured.resolve(Array.from({length:64},()=>50)));await expect(reviewCleanup("one",selection)).resolves.toMatchObject({read_only:true});
});
it("discards a completed cleanup report when waveform work starts and requires a fresh check",async()=>{
  const measured=deferred(Array.from({length:64},()=>50)),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="start_audio_waveform"?"wave-job":command==="workspace_audio_waveform"?measured.promise:command==="cancel_audio_waveform"?undefined:normal(command,args));
  render(<LibraryCleanupReview workspaceId="one" selection={selection} snapshot={{}} scope="one"/>);open();check();await screen.findByText("Matches saved snapshot");
  render(<AudioWaveform workspaceId="one" projectId="p" assetId="a" revision={1} sourceIn={0} duration={10} ready trackStart={0} playhead={0} onSeek={()=>{}}/>);
  expect(screen.queryByText("Matches saved snapshot")).toBeNull();expect((screen.getByRole("button",{name:"Check selected files"}) as HTMLButtonElement).disabled).toBe(true);await act(async()=>measured.resolve(Array.from({length:64},()=>50)));
  expect(screen.queryByText("Matches saved snapshot")).toBeNull();expect(screen.getByText(/Saved work changed/)).toBeTruthy();check();await screen.findByText("Matches saved snapshot");
});
it("observes smart-rule intent immediately and waits for its queued write after unmount",async()=>{
  const saved=deferred<void>(undefined),normal=vi.mocked(invoke).getMockImplementation()!;vi.mocked(invoke).mockImplementation(async(command,args)=>command==="save_user_data"&&(args as {key:string}).key==="openphoto.smartRules"?saved.promise:normal(command,args));
  const view=renderHook(()=>useSmartRules()),before=cleanupSavedState();act(()=>view.result.current[1](old=>[...old,{id:"s",workspaceId:"one",name:"Rated",minRating:1,type:"all",minMB:0}]));
  expect(cleanupSavedState().settings).not.toBe(before.settings);view.unmount();const review=reviewCleanup("one",selection);await act(async()=>{});expect(count("start_library_recycle_review")).toBe(0);saved.resolve();await expect(review).resolves.toMatchObject({read_only:true});expect(count("save_user_data")).toBe(1);
});
it("blocks cleanup while a failed People status response leaves grouping pending after unmount",async()=>{
  const grouped=deferred<unknown[]>([]),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>{if(command==="ai_people_groups")return grouped.promise;if(command==="ai_face_index_status")throw Error("Status unavailable");return normal(command,args);});
  const view=renderHook(()=>usePeopleWork(peopleOptions()));let work!:Promise<void>;act(()=>{work=view.result.current.refresh();});await act(async()=>{});view.unmount();
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/resolve pending saves/);expect(count("start_library_recycle_review")).toBe(0);expect(projectSaveState().pending).toBe(true);
  await act(async()=>{grouped.resolve([]);await work;});expect(projectSaveState().pending).toBe(false);
});
it("invalidates a completed cleanup report as soon as People grouping begins",async()=>{
  const grouped=deferred<unknown[]>([]),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="ai_people_groups"?grouped.promise:command==="ai_face_index_status"?{faces:0,indexed_images:0}:normal(command,args));
  const people=renderHook(()=>usePeopleWork(peopleOptions()));render(<LibraryCleanupReview workspaceId="one" selection={selection} snapshot={{}} scope="one"/>);open();check();await screen.findByText("Matches saved snapshot");
  let work!:Promise<void>;act(()=>{work=people.result.current.refresh();});expect(screen.queryByText("Matches saved snapshot")).toBeNull();expect((screen.getByRole("button",{name:"Check selected files"}) as HTMLButtonElement).disabled).toBe(true);await act(async()=>{grouped.resolve([]);await work;});
  expect(screen.queryByText("Matches saved snapshot")).toBeNull();expect(screen.getByText(/Saved work changed/)).toBeTruthy();check();await screen.findByText("Matches saved snapshot");
});
beforeEach(async()=>{
  cleanupTasks=[];owners=[];localStorage.clear();vi.mocked(invoke).mockReset();let id=0;
  vi.mocked(invoke).mockImplementation(async(command)=>{
    if(command==="start_library_recycle_review")return `state-job-${++id}`;
    if(command==="review_library_recycle")return report();
    if(command==="save_user_data"||command==="cancel_library_recycle_review")return;
    return [];
  });
  saveSetting("openphoto.workspaces",'[{"id":"one","name":"Library","root":"C:/Pictures"}]');
  saveSetting("openphoto.collections","[]");saveSetting("openphoto.ratings","{}");saveSetting("openphoto.duplicateReview","{}");saveSetting("openphoto.ai.optin","false");saveSetting("openphoto.ai.device","cpu");saveSetting("openphoto.peopleNames","{}");saveSetting("openphoto.smartRules","[]");await flushSettings();vi.mocked(invoke).mockClear();
});
afterEach(async()=>{
  cleanup();owners.forEach(owner=>{owner.discard();owner.release();});
  cleanupTasks.forEach(finish=>finish());await act(async()=>{});await flushSettings().catch(()=>{});
});

it("refuses a failed collection save before reserving native work and preserves the unsaved value",async()=>{
  const normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>{
    if(command==="save_user_data"&&(args as {key:string}).key==="openphoto.collections")throw Error("Collection storage unavailable");
    return normal(command,args);
  });
  const value='[{"id":"album","workspaceId":"one","name":"Unsaved album","paths":[]}]';
  saveSetting("openphoto.collections",value);
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/Collection storage unavailable/);
  expect(readSetting("openphoto.collections")).toBe(value);
  expect(count("save_user_data")).toBe(1);expect(count("start_library_recycle_review")).toBe(0);
});
it("waits for already queued collection writes without re-saving them",async()=>{
  const saved=deferred<void>(undefined),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="save_user_data"?saved.promise:normal(command,args));
  saveSetting("openphoto.collections","[]");const pending=reviewCleanup("one",selection);
  await act(async()=>{});expect(count("start_library_recycle_review")).toBe(0);
  saved.resolve();await expect(pending).resolves.toMatchObject({read_only:true});
  expect(count("save_user_data")).toBe(1);expect(count("review_library_recycle")).toBe(1);
});
it("cancels a report when collection intent changes even if the write finishes before delivery",async()=>{
  const reply=deferred(report()),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="review_library_recycle"?reply.promise:normal(command,args));
  const pending=reviewCleanup("one",selection);await act(async()=>{});
  saveSetting("openphoto.collections",'[{"id":"new","workspaceId":"one","name":"New","paths":[]}]');await flushSettings();
  expect(invoke).toHaveBeenCalledWith("cancel_library_recycle_review",{jobId:"state-job-1"});
  reply.resolve(report());await expect(pending).rejects.toThrow(/Saved work changed/);
});
it("ignores unrelated appearance settings when checking saved-reference stability",async()=>{
  const reply=deferred(report()),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="review_library_recycle"?reply.promise:normal(command,args));
  const pending=reviewCleanup("one",selection);await act(async()=>{});
  saveSetting("openphoto.theme","dark");await flushSettings();
  expect(count("cancel_library_recycle_review")).toBe(0);
  reply.resolve(report());await expect(pending).resolves.toMatchObject({read_only:true});
});
const annotationValues=[
  ["openphoto.smartRules",'[{"id":"rule","workspaceId":"one","name":"Rated","type":"all","minRating":1,"minMB":0}]'],
  ["openphoto.peopleNames",'{"person":"Private name"}'],
  ["openphoto.ai.optin","true"],
  ["openphoto.ai.device","directml"],
  ["openphoto.ratings",'{"C:/Pictures/one.jpg":5}'],
  ["openphoto.duplicateReview",'{"C:/Pictures/one.jpg|C:/Pictures/other.jpg":"C:/Pictures/one.jpg"}'],
] as const;
it.each(annotationValues)("waits for queued %s writes without retrying them",async(key,value)=>{
  const saved=deferred<void>(undefined),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="save_user_data"?saved.promise:normal(command,args));
  saveSetting(key,value);const pending=reviewCleanup("one",selection);await act(async()=>{});
  expect(count("start_library_recycle_review")).toBe(0);saved.resolve();await expect(pending).resolves.toMatchObject({read_only:true});
  expect(count("save_user_data")).toBe(1);expect(readSetting(key)).toBe(value);
});
it.each(annotationValues)("refuses a failed %s save before native review",async(key,value)=>{
  const normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>{if(command==="save_user_data"&&(args as {key:string}).key===key)throw Error("Annotation storage unavailable");return normal(command,args);});
  saveSetting(key,value);await expect(reviewCleanup("one",selection)).rejects.toThrow(/Annotation storage unavailable/);
  expect(count("start_library_recycle_review")).toBe(0);expect(count("save_user_data")).toBe(1);expect(readSetting(key)).toBe(value);
});
it.each(annotationValues)("discards late native reports after %s changes",async(key,value)=>{
  const reply=deferred(report()),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="review_library_recycle"?reply.promise:normal(command,args));
  const pending=reviewCleanup("one",selection);await act(async()=>{});saveSetting(key,value);await flushSettings();reply.resolve(report());
  await expect(pending).rejects.toThrow(/Saved work changed/);expect(invoke).toHaveBeenCalledWith("cancel_library_recycle_review",{jobId:"state-job-1"});
});
it.each(annotationValues)("invalidates a completed review after %s changes",async(key,value)=>{
  render(<LibraryCleanupReview workspaceId="one" selection={selection} snapshot={{}} scope="one"/>);open();check();await screen.findByText("Matches saved snapshot");
  await act(async()=>{saveSetting(key,value);await flushSettings();});
  expect(screen.queryByText("Matches saved snapshot")).toBeNull();expect(screen.getByText(/Saved work changed/)).toBeTruthy();expect(count("review_library_recycle")).toBe(1);
  check();await screen.findByText("Matches saved snapshot");expect(count("review_library_recycle")).toBe(2);
});
it("keeps pending AI configuration visible after its view unmounts",async()=>{
  const configured=deferred<void>(undefined),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="configure_ai_index"?configured.promise:normal(command,args));
  const view=renderHook(()=>useAiIndex({workspace:"one",enabled:false,device:"cpu",snapshot:null,desktop:true,onProgress:()=>{}}));
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith("configure_ai_index",expect.objectContaining({workspaceId:"one"})));
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/resolve pending saves/);view.unmount();expect(projectSaveState().pending).toBe(true);
  await act(async()=>{configured.resolve();});expect(projectSaveState().pending).toBe(false);
});
it.each(["exclude","retry"] as const)("keeps an explicit AI %s request bound and observed after unmount",async action=>{
  const reply=deferred<void>(undefined),normal=vi.mocked(invoke).getMockImplementation()!;
  const command=action==="exclude"?"ai_index_exclude":"retry_ai_index";
  vi.mocked(invoke).mockImplementation(async(name,args)=>name===command?reply.promise:normal(name,args));
  const view=renderHook(()=>useAiIndex({workspace:"one",enabled:false,device:"cpu",snapshot:null,desktop:true,onProgress:()=>{}}));
  await waitFor(()=>expect(projectSaveState().pending).toBe(false));
  const work=action==="exclude"?view.result.current.exclude("C:/Pictures",true):view.result.current.retry("C:/Pictures/one.jpg");
  expect(invoke).toHaveBeenCalledWith(command,expect.objectContaining({workspaceId:"one"}));view.unmount();
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/resolve pending saves/);expect(projectSaveState().pending).toBe(true);
  const calls=count("ai_index_report");await act(async()=>{reply.resolve();await work;});expect(projectSaveState().pending).toBe(false);expect(count("ai_index_report")).toBe(calls);
});
it("cancels a late reservation when relevant settings change before the reservation arrives",async()=>{
  const reservation=deferred("late-state-job"),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="start_library_recycle_review"?reservation.promise:normal(command,args));
  const pending=reviewCleanup("one",selection);await act(async()=>{});
  saveSetting("openphoto.collections","[]");await flushSettings();reservation.resolve("late-state-job");
  await expect(pending).rejects.toThrow(/Saved work changed/);
  expect(count("review_library_recycle")).toBe(0);expect(invoke).toHaveBeenCalledWith("cancel_library_recycle_review",{jobId:"late-state-job"});
});
it("rechecks saved-state stability after the final native acknowledgement",async()=>{
  const acknowledgement=deferred<void>(undefined),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="cancel_library_recycle_review"?acknowledgement.promise:normal(command,args));
  const pending=reviewCleanup("one",selection);await act(async()=>{});
  saveSetting("openphoto.collections","[]");await flushSettings();acknowledgement.resolve();
  await expect(pending).rejects.toThrow(/Saved work changed/);
});
it("blocks pending model saves without flushing, retrying or discarding the project",async()=>{
  const saved=deferred(2),driver=vi.fn(()=>saved.promise),owner=session(driver);
  owner.commit({title:"Pending edit"});
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/Finish unsaved fields/);
  expect(driver).toHaveBeenCalledTimes(1);expect(owner.history.present.title).toBe("Pending edit");
  expect(count("start_library_recycle_review")).toBe(0);
  saved.resolve(2);await owner.flush();await act(async()=>{});
  await expect(reviewCleanup("one",selection)).resolves.toMatchObject({read_only:true});
});
it("retains failed saves after the editor session is released, without automatic retry",async()=>{
  const driver=vi.fn(async()=>{throw Error("Project disk unavailable")}),owner=session(driver);
  owner.commit({title:"Retained edit"});await expect(owner.flush()).rejects.toThrow(/disk unavailable/);owner.release();
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/resolve pending saves/);
  expect(driver).toHaveBeenCalledTimes(1);expect(owner.history.present.title).toBe("Retained edit");expect(count("start_library_recycle_review")).toBe(0);
});
it("keeps an in-flight native save observable after discard removes the session from the old save guard",async()=>{
  const saved=deferred(2),owner=session(()=>saved.promise);owner.commit({title:"In-flight"});owner.discard();owner.release();
  expect(hasUnsavedProjects()).toBe(false);expect(projectSaveState().pending).toBe(true);
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/Finish unsaved fields/);
  saved.resolve(2);await owner.flush();await act(async()=>{});expect(projectSaveState().pending).toBe(false);
});
it("rejects project changes that save completely before a pending native report returns",async()=>{
  const owner=session(async()=>2),reply=deferred(report()),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="review_library_recycle"?reply.promise:normal(command,args));
  const pending=reviewCleanup("one",selection);await act(async()=>{});
  owner.commit({title:"Newer saved edit"});await owner.flush();await act(async()=>{});
  expect(projectSaveState().pending).toBe(false);reply.resolve(report());
  await expect(pending).rejects.toThrow(/Saved work changed/);
  expect(invoke).toHaveBeenCalledWith("cancel_library_recycle_review",{jobId:"state-job-1"});
});
it.each(["project","listing"])("tracks pending workspace %s operations before their native response",async(kind)=>{
  const reply=deferred<unknown>({projects:[],warnings:[]}),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="edit_workspace_video_project"||command==="workspace_video_projects"?reply.promise:normal(command,args));
  const work=kind==="project"?workspaceProject("one",{type:"load",id:"edit"}):workspaceProjects("one");
  expect(projectSaveState().pending).toBe(true);
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/Finish unsaved fields/);
  reply.resolve({projects:[],warnings:[]});await work;expect(projectSaveState().pending).toBe(false);
});
it("tracks transition requests outside a queued model save",async()=>{
  const state:TransitionState={project:{revision:1,hash:"a".repeat(64)},revision:0,record:null,stale:false,history:[],timing:null,seek:null,portable:null};
  const reply=deferred(state),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="edit_workspace_video_transitions"?reply.promise:normal(command,args));
  const source={workspaceId:"one",revision:1,history:{present:{id:"edit"}},flush:async()=>{}} as unknown as SequenceSession;
  const work=loadTransitionDraft(source);expect(projectSaveState().pending).toBe(true);
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/Finish unsaved fields/);
  reply.resolve(state);await work;expect(projectSaveState().pending).toBe(false);
});
it("releases observed work after errors and advances its stability version",async()=>{
  const before=cleanupSavedState();await expect(trackProjectWork(async()=>{throw Error("Synthetic failure");})).rejects.toThrow(/Synthetic failure/);
  const after=cleanupSavedState();expect(after.pending).toBe(false);expect(after.projects).toBeGreaterThan(before.projects);
});
it("keeps save work intact even if a read-only observer fails",async()=>{
  const stopSettings=subscribeSettingChanges(()=>{throw Error("Synthetic observer failure");});
  const stopProjects=subscribeProjectSaves(()=>{throw Error("Synthetic observer failure");});
  try{
    saveSetting("openphoto.collections","[]");await flushSettings();
    expect(count("save_user_data")).toBe(1);
    await expect(trackProjectWork(async()=>"completed")).resolves.toBe("completed");
    expect(projectSaveState().pending).toBe(false);
  }finally{stopSettings();stopProjects();}
});
it("hides a completed report after relevant settings change and requires an explicit fresh check",async()=>{
  render(<LibraryCleanupReview workspaceId="one" selection={selection} snapshot={{}} scope="one"/>);open();check();await screen.findByText("Matches saved snapshot");
  await act(async()=>{saveSetting("openphoto.collections","[]");await flushSettings();});
  expect(screen.queryByText("Matches saved snapshot")).toBeNull();expect(screen.getByText("Saved work changed. Check again to refresh this review.")).toBeTruthy();
  expect(count("review_library_recycle")).toBe(1);check();await screen.findByText("Matches saved snapshot");expect(count("review_library_recycle")).toBe(2);
});
it("shows a pending-work blocker in the dialog and re-enables checks only after that work exits",async()=>{
  const saved=deferred(2),owner=session(()=>saved.promise);owner.commit({title:"Saving"});
  render(<LibraryCleanupReview workspaceId="one" selection={selection} snapshot={{}} scope="one"/>);open();
  expect((screen.getByRole("button",{name:"Check selected files"}) as HTMLButtonElement).disabled).toBe(true);
  expect(screen.getByText(/Finish or close unsaved forms and fields/)).toBeTruthy();expect(count("start_library_recycle_review")).toBe(0);
  await act(async()=>{saved.resolve(2);await owner.flush();});
  expect((screen.getByRole("button",{name:"Check selected files"}) as HTMLButtonElement).disabled).toBe(false);
  expect(count("review_library_recycle")).toBe(0);check();await screen.findByText("Matches saved snapshot");
});
it("blocks review for an unfinished numeric draft without committing it",async()=>{
  const commit=vi.fn();render(<NumberField label="Clip duration" value={2} min={1} max={10} onCommit={commit}/>);
  fireEvent.change(screen.getByRole("spinbutton"),{target:{value:"99"}});fireEvent.blur(screen.getByRole("spinbutton"));
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/Finish unsaved fields/);
  expect(count("start_library_recycle_review")).toBe(0);expect(commit).not.toHaveBeenCalled();
});
it("rejects a late report even after a newly typed draft is restored",async()=>{
  const reply=deferred(report()),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="review_library_recycle"?reply.promise:normal(command,args));
  render(<NumberField label="Clip duration" value={2} min={1} max={10} onCommit={vi.fn()}/>);
  const work=reviewCleanup("one",selection);const rejected=expect(work).rejects.toThrow(/Saved work changed/);await act(async()=>{});
  fireEvent.change(screen.getByRole("spinbutton"),{target:{value:"3"}});fireEvent.change(screen.getByRole("spinbutton"),{target:{value:"2"}});
  expect(cleanupSavedState().pending).toBe(false);expect(count("cancel_library_recycle_review")).toBe(1);
  reply.resolve(report());await rejected;
});
it("hides a finished report on draft intent and requires a fresh check after draft unmount",async()=>{
  const snapshot={};function View({field}:{field:boolean}){return <>{field&&<div hidden><NumberField label="Clip duration" value={2} min={1} max={10} onCommit={vi.fn()}/></div>}<LibraryCleanupReview workspaceId="one" selection={selection} snapshot={snapshot} scope="one"/></>;}
  const view=render(<View field/>);open();check();await screen.findByText("Matches saved snapshot");
  fireEvent.change(screen.getByLabelText("Clip duration"),{target:{value:"3"}});
  expect(screen.queryByText("Matches saved snapshot")).toBeNull();expect((screen.getByRole("button",{name:"Check selected files"}) as HTMLButtonElement).disabled).toBe(true);
  view.rerender(<View field={false}/>);expect((screen.getByRole("button",{name:"Check selected files"}) as HTMLButtonElement).disabled).toBe(false);
  expect(count("review_library_recycle")).toBe(1);check();await screen.findByText("Matches saved snapshot");expect(count("review_library_recycle")).toBe(2);
});
