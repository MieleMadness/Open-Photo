import {StrictMode,useState} from "react";
import {act,cleanup,fireEvent,render,screen} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {TaskForm} from "./Ui";
import {editorDraftState} from "./editorDrafts";
import {projectSaveState} from "./projectSession";
import {reviewCleanup,type CleanupReview} from "./cleanupReview";
import {LibraryCleanupReview} from "./LibraryCleanupReview";
import {NumberField} from "./EditorFields";

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
const selected=[{root:"C:\\Pictures",path:"C:\\Pictures\\one.jpg",expected_source_version:"source-v1:fixture"}];
const fields=[{name:"name",label:"Collection name",value:"Album"}];
const report=():CleanupReview=>({read_only:true,blocked:false,blockers:[],selected_aliases:[],items:selected.map(item=>({...item,status:"current",notes:[],related:[]})),impact:{complete:false,items:selected.map(item=>({...item,references:[]})),limitations:["Incomplete"]},limitations:["Advisory"]});
let finishTasks:(()=>void)[]=[];
function deferred<T>(fallback:T){let resolve!:(value:T)=>void,reject!:(error:unknown)=>void;const promise=new Promise<T>((yes,no)=>{resolve=yes;reject=no;});finishTasks.push(()=>resolve(fallback));return {promise,resolve,reject};}
function submit(){fireEvent.submit(screen.getByLabelText("Collection name").closest("form")!);}
beforeEach(()=>{finishTasks=[];vi.mocked(invoke).mockReset();let id=0;vi.mocked(invoke).mockImplementation(async name=>name==="start_library_recycle_review"?`form-job-${++id}`:name==="review_library_recycle"?report():undefined);});
afterEach(async()=>{cleanup();await act(async()=>{finishTasks.forEach(finish=>finish());});expect(editorDraftState().pending).toBe(false);expect(projectSaveState().pending).toBe(false);});

it("blocks cleanup for an open pristine organizational form without submitting or reserving work",async()=>{
  const save=vi.fn();render(<TaskForm title="Create collection" fields={fields} onSubmit={save} onClose={()=>{}}/>);
  await expect(reviewCleanup("one",selected)).rejects.toThrow(/Finish unsaved fields/);
  expect(save).not.toHaveBeenCalled();expect(invoke).not.toHaveBeenCalled();expect((screen.getByLabelText("Collection name") as HTMLInputElement).value).toBe("Album");
});
it("keeps an invalid organizational draft blocked with its original input intact",async()=>{
  const save=vi.fn();render(<TaskForm title="Create collection" fields={fields} onSubmit={save} onClose={()=>{}}/>);
  fireEvent.change(screen.getByLabelText("Collection name"),{target:{value:"   "}});submit();
  expect(screen.getByRole("alert")).toBeTruthy();expect(save).not.toHaveBeenCalled();
  await expect(reviewCleanup("one",selected)).rejects.toThrow(/Finish unsaved fields/);expect(invoke).not.toHaveBeenCalled();
});
it("releases cancelled forms without committing and allows a later explicit cleanup check",async()=>{
  const save=vi.fn();function View(){const [open,setOpen]=useState(true);return open?<TaskForm title="Create collection" fields={fields} onSubmit={save} onClose={()=>setOpen(false)}/>:null;}
  render(<View/>);fireEvent.click(screen.getByRole("button",{name:"Cancel"}));
  expect(editorDraftState().pending).toBe(false);expect(save).not.toHaveBeenCalled();expect(invoke).not.toHaveBeenCalled();
  await expect(reviewCleanup("one",selected)).resolves.toMatchObject({read_only:true});
});
it("submits cleaned values once and retains another field's independent blocker",async()=>{
  const save=vi.fn();function View(){const [open,setOpen]=useState(true);return <><NumberField label="Clip duration" value={2} min={1} max={10} onCommit={()=>{}}/>{open&&<TaskForm title="Create collection" fields={fields} onSubmit={save} onClose={()=>setOpen(false)}/>}</>;}
  render(<View/>);fireEvent.change(screen.getByLabelText("Clip duration"),{target:{value:"99"}});
  fireEvent.change(screen.getByLabelText("Collection name"),{target:{value:"  New album  "}});await act(async()=>{submit();});
  expect(save).toHaveBeenCalledExactlyOnceWith({name:"New album"});expect(screen.queryByRole("dialog")).toBeNull();expect(editorDraftState().pending).toBe(true);
  await expect(reviewCleanup("one",selected)).rejects.toThrow(/Finish unsaved fields/);
});
it("retains pending submit work after an external unmount and suppresses its stale close callback",async()=>{
  const reply=deferred<void>(undefined),close=vi.fn(),save=vi.fn(()=>reply.promise);
  const {unmount}=render(<TaskForm title="Create collection" fields={fields} onSubmit={save} onClose={close}/>);submit();
  expect(projectSaveState().pending).toBe(true);unmount();expect(editorDraftState().pending).toBe(false);
  await expect(reviewCleanup("one",selected)).rejects.toThrow(/Finish unsaved fields/);
  await act(async()=>{reply.resolve();});expect(projectSaveState().pending).toBe(false);expect(close).not.toHaveBeenCalled();expect(save).toHaveBeenCalledOnce();
});
it("suppresses a late error from an unmounted form without disturbing its replacement",async()=>{
  const reply=deferred<void>(undefined),oldClose=vi.fn();
  const {rerender}=render(<TaskForm key="old" title="Old collection" fields={fields} onSubmit={()=>reply.promise} onClose={oldClose}/>);submit();
  rerender(<TaskForm key="new" title="New collection" fields={fields} onSubmit={()=>{}} onClose={()=>{}}/>);
  await act(async()=>{reply.reject(Error("Old form failure"));});
  expect(screen.queryByText("Old form failure")).toBeNull();expect(screen.getByRole("dialog",{name:"New collection"})).toBeTruthy();expect(oldClose).not.toHaveBeenCalled();expect(editorDraftState().pending).toBe(true);
});
it("retains failed submissions for explicit retry, even without a field change",async()=>{
  const save=vi.fn().mockRejectedValueOnce(Error("Storage unavailable")).mockResolvedValue(undefined);
  function View(){const [open,setOpen]=useState(true);return open?<TaskForm title="Create collection" fields={fields} onSubmit={save} onClose={()=>setOpen(false)}/>:null;}
  render(<View/>);submit();await screen.findByText(/Storage unavailable/);
  expect(editorDraftState().pending).toBe(true);expect(projectSaveState().pending).toBe(false);expect(save).toHaveBeenCalledOnce();
  await expect(reviewCleanup("one",selected)).rejects.toThrow(/Finish unsaved fields/);
  await act(async()=>{submit();});expect(screen.queryByRole("dialog")).toBeNull();expect(save).toHaveBeenCalledTimes(2);expect(editorDraftState().pending).toBe(false);
});
it("rejects a late cleanup reply after a form opens and closes during review",async()=>{
  const reply=deferred(report()),normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((name,args)=>name==="review_library_recycle"?reply.promise:normal(name,args));
  const work=reviewCleanup("one",selected),rejected=expect(work).rejects.toThrow(/Saved work changed/);await act(async()=>{});
  const {unmount}=render(<TaskForm title="Create collection" fields={fields} onSubmit={()=>{}} onClose={()=>{}}/>);unmount();
  expect(editorDraftState().pending).toBe(false);expect(invoke).toHaveBeenCalledWith("cancel_library_recycle_review",expect.anything());
  reply.resolve(report());await rejected;
});
it("hides a completed report on form opening and requires explicit refresh after closing",async()=>{
  const snapshot={};function View({form}:{form:boolean}){return <><LibraryCleanupReview workspaceId="one" selection={selected} snapshot={snapshot} scope="one"/>{form&&<TaskForm title="Create collection" fields={fields} onSubmit={()=>{}} onClose={()=>{}}/>}</>;}
  const view=render(<View form={false}/>);fireEvent.click(screen.getByRole("button",{name:"Review cleanup…"}));fireEvent.click(screen.getByRole("button",{name:"Check selected files"}));await screen.findByText("Matches saved snapshot");
  view.rerender(<View form/>);expect(screen.queryByText("Matches saved snapshot")).toBeNull();expect(screen.getByText(/Finish or close unsaved forms and fields/)).toBeTruthy();
  view.rerender(<View form={false}/>);expect(screen.queryByText("Matches saved snapshot")).toBeNull();expect((screen.getByRole("button",{name:"Check selected files"}) as HTMLButtonElement).disabled).toBe(false);
  expect(vi.mocked(invoke).mock.calls.filter(([name])=>name==="review_library_recycle")).toHaveLength(1);
  fireEvent.click(screen.getByRole("button",{name:"Check selected files"}));await screen.findByText("Matches saved snapshot");
});
it("keeps independent open forms blocked until every form is unmounted",()=>{
  function View({first}:{first:boolean}){return <>{first&&<TaskForm key="first" title="First form" fields={fields} onSubmit={()=>{}} onClose={()=>{}}/>}<TaskForm key="second" title="Second form" fields={fields} onSubmit={()=>{}} onClose={()=>{}}/></>;}
  const view=render(<View first/>);view.rerender(<View first={false}/>);expect(editorDraftState().pending).toBe(true);view.unmount();expect(editorDraftState().pending).toBe(false);
});
it("keeps open forms observed through Strict Mode setup and releases on unmount",()=>{
  const view=render(<StrictMode><TaskForm title="Create collection" fields={fields} onSubmit={()=>{}} onClose={()=>{}}/></StrictMode>);
  expect(editorDraftState().pending).toBe(true);view.unmount();expect(editorDraftState().pending).toBe(false);expect(invoke).not.toHaveBeenCalled();
});
