import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {XmpRecovery} from "./XmpRecovery";
import {editorDraftState} from "./editorDrafts";
import {projectSaveState} from "./projectSession";
import {reviewCleanup,type CleanupReview} from "./cleanupReview";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
const row={id:7,path:"C:\\Photos\\one.jpg",state:"review_required",original:"original",candidate:"candidate",original_hash:"a",candidate_hash:"b"};
const snapshot={current:"current",fingerprint:"fresh",can_apply:true,can_restore:false,reason:null,observation:"changed",backup_name:null,candidate_hash:"b"};
const selected=[{root:"C:\\Photos",path:row.path,expected_source_version:"source-v1:fixture"}];
const report=():CleanupReview=>({read_only:true,blocked:false,blockers:[],selected_aliases:[],items:selected.map(item=>({...item,status:"current",notes:[],related:[]})),impact:{complete:false,items:selected.map(item=>({...item,references:[]})),limitations:["Incomplete"]},limitations:[]});
let finishTasks:(()=>void)[]=[];
function deferred<T>(fallback:T){let resolve!:(value:T)=>void,reject!:(error:unknown)=>void;const promise=new Promise<T>((yes,no)=>{resolve=yes;reject=no;});finishTasks.push(()=>resolve(fallback));return {promise,resolve,reject};}
async function backend(name:string){
  if(name==="xmp_review_page")return {items:[row],next_before:null};
  if(name==="xmp_review_record")return row;
  if(name==="xmp_review_snapshot")return snapshot;
  if(name==="start_library_recycle_review")return "xmp-cleanup";
  if(name==="review_library_recycle")return report();
  return {state:"applied",backup_name:null};
}
beforeEach(()=>{finishTasks=[];vi.mocked(invoke).mockReset();vi.mocked(invoke).mockImplementation(backend);});
afterEach(async()=>{cleanup();await act(async()=>{finishTasks.forEach(finish=>finish());});expect(editorDraftState().pending).toBe(false);expect(projectSaveState().pending).toBe(false);});
async function inspect(){fireEvent.click(await screen.findByText("Review external changes"));await screen.findByText("current");}

it("blocks during initial page loading and releases after the request exits",async()=>{
  const reply=deferred({items:[row],next_before:null});vi.mocked(invoke).mockImplementation(name=>name==="xmp_review_page"?reply.promise:backend(name));
  render(<XmpRecovery workspace="one" refresh={0}/>);expect(projectSaveState().pending).toBe(true);
  await expect(reviewCleanup("one",selected)).rejects.toThrow(/resolve pending saves/);
  expect(invoke).not.toHaveBeenCalledWith("start_library_recycle_review");
  await act(async()=>{reply.resolve({items:[row],next_before:null});});expect(projectSaveState().pending).toBe(false);
});
it("keeps an inspected proposal blocked after reads settle without applying or deciding it",async()=>{
  render(<XmpRecovery workspace="one" refresh={0}/>);await inspect();expect(projectSaveState().pending).toBe(false);expect(editorDraftState().pending).toBe(true);
  await expect(reviewCleanup("one",selected)).rejects.toThrow(/Finish unsaved fields/);
  expect(vi.mocked(invoke).mock.calls.some(([name])=>["xmp_review_apply","xmp_review_restore","xmp_review_decide"].includes(name))).toBe(false);
  fireEvent.click(screen.getByText("Close review"));expect(editorDraftState().pending).toBe(false);
  await expect(reviewCleanup("one",selected)).resolves.toMatchObject({read_only:true});
});
it.each(["xmp_review_record","xmp_review_snapshot"])("retains %s after unmount until its response exits",async command=>{
  const reply=deferred(command==="xmp_review_record"?row:snapshot);vi.mocked(invoke).mockImplementation(name=>name===command?reply.promise:backend(name));
  const view=render(<XmpRecovery workspace="one" refresh={0}/>);fireEvent.click(await screen.findByText("Review external changes"));
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith(command,expect.anything()));view.unmount();expect(editorDraftState().pending).toBe(false);expect(projectSaveState().pending).toBe(true);
  await act(async()=>{reply.resolve(command==="xmp_review_record"?row:snapshot);});expect(projectSaveState().pending).toBe(false);
});
it("retains an explicit temporary-file read after unmount until its response exits",async()=>{
  const result={id:7,candidate_hash:"b",entries:[],limited:false};const reply=deferred(result);
  vi.mocked(invoke).mockImplementation(name=>name==="xmp_review_stage_inspect"?reply.promise:backend(name));
  const view=render(<XmpRecovery workspace="one" refresh={0}/>);await inspect();
  fireEvent.click(screen.getByText("Check recorded temporary files"));
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith("xmp_review_stage_inspect",{workspace:"one",id:7,candidateHash:"b"}));
  view.unmount();expect(projectSaveState().pending).toBe(true);
  await act(async()=>{reply.resolve(result)});expect(projectSaveState().pending).toBe(false);
});
it.each(["apply","cancel","keep","restore"])("observes confirmed %s work after unmount without changing its binding",async action=>{
  const command=action==="apply"?"xmp_review_apply":action==="restore"?"xmp_review_restore":"xmp_review_decide";
  const reply=deferred({state:"applied",backup_name:null});const changed=vi.fn();
  vi.mocked(invoke).mockImplementation(async name=>{
    if(name===command)return reply.promise;
    if(action==="restore"&&name==="xmp_review_page")return {items:[{...row,state:"backed_up"}],next_before:null};
    if(action==="restore"&&name==="xmp_review_record")return {...row,state:"backed_up"};
    if(action==="keep"&&name==="xmp_review_snapshot")return {...snapshot,can_apply:false};
    if(action==="restore"&&name==="xmp_review_snapshot")return {...snapshot,can_apply:false,can_restore:true,current:null};
    return backend(name);
  });
  const view=render(<XmpRecovery workspace="one" refresh={0} onChanged={changed}/>);
  if(action==="restore"){fireEvent.click(await screen.findByText("Inspect saved versions"));await screen.findByText("Restore saved original");fireEvent.click(screen.getByLabelText("I reviewed the saved original and want to restore it."));fireEvent.click(screen.getByText("Restore saved original"));}
  else{await inspect();if(action==="cancel")fireEvent.click(screen.getByText("Cancel proposed change"));else if(action==="keep")fireEvent.click(screen.getByText("Keep external version"));else{fireEvent.click(screen.getByLabelText("I reviewed the current and proposed versions."));fireEvent.click(screen.getByText("Apply reviewed changes"));}}
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith(command,expect.objectContaining({workspace:"one",id:7,fingerprint:action==="cancel"?"b":"fresh"})));
  view.unmount();expect(projectSaveState().pending).toBe(true);expect(editorDraftState().pending).toBe(false);
  await expect(reviewCleanup("one",selected)).rejects.toThrow(/resolve pending saves/);
  await act(async()=>{reply.resolve({state:"applied",backup_name:null});});expect(projectSaveState().pending).toBe(false);expect(changed).not.toHaveBeenCalled();
});
it("retains the open-review blocker on a rejected apply without retrying",async()=>{
  vi.mocked(invoke).mockImplementation(async name=>{if(name==="xmp_review_apply")throw Error("Sidecar changed");return backend(name);});
  render(<XmpRecovery workspace="one" refresh={0}/>);await inspect();fireEvent.click(screen.getByLabelText("I reviewed the current and proposed versions."));fireEvent.click(screen.getByText("Apply reviewed changes"));
  await screen.findByText("Error: Sidecar changed");expect(projectSaveState().pending).toBe(false);expect(editorDraftState().pending).toBe(true);
  expect(vi.mocked(invoke).mock.calls.filter(([name])=>name==="xmp_review_apply")).toHaveLength(1);
});
it("rejects a cleanup reply after an XMP review opens and closes while it is pending",async()=>{
  const reply=deferred(report());vi.mocked(invoke).mockImplementation(name=>name==="review_library_recycle"?reply.promise:backend(name));
  const view=render(<XmpRecovery workspace="one" refresh={0}/>);await screen.findByText("Review external changes");
  const work=reviewCleanup("one",selected),rejected=expect(work).rejects.toThrow(/Saved work changed/);await act(async()=>{});
  await inspect();fireEvent.click(screen.getByText("Close review"));expect(editorDraftState().pending).toBe(false);
  reply.resolve(report());await rejected;view.unmount();
});
