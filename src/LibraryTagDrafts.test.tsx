import {act,cleanup,fireEvent,render,screen,waitFor,within} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
vi.hoisted(()=>{(window as unknown as Record<string,unknown>).__TAURI_INTERNALS__={};});
import {invoke} from "@tauri-apps/api/core";
import App from "./App";
import {editorDraftState} from "./editorDrafts";
import {projectSaveState} from "./projectSession";
import {reviewCleanup} from "./cleanupReview";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn(),convertFileSrc:(path:string)=>path}));
vi.mock("@tauri-apps/api/app",()=>({getVersion:async()=>"0.56.109"}));
vi.mock("@tauri-apps/plugin-dialog",()=>({open:vi.fn(),save:vi.fn()}));
vi.mock("@tauri-apps/api/event",()=>({listen:vi.fn(async()=>()=>{})}));
vi.mock("./PhotoMap",()=>({default:()=>null}));
vi.mock("./VideoExportPanel",()=>({VideoExportPanel:()=>null}));
vi.mock("./ProjectSaveGuard",()=>({ProjectSaveGuard:()=>null}));
const A="C:\\Media A",B="C:\\Media B",C="C:\\Media C";
let finishTasks:(()=>void)[]=[];
const outcome:{created:number;updated:number;review:number;skipped:number;errors:string[]}={created:1,updated:0,review:0,skipped:0,errors:[]};
function deferred(){let resolve!:(value:typeof outcome)=>void;const promise=new Promise<typeof outcome>(yes=>{resolve=yes;});finishTasks.push(()=>resolve(outcome));return {promise,resolve};}
function count(name:string){return vi.mocked(invoke).mock.calls.filter(([command])=>command===name).length;}
function scan(root:string){return {photos:[{path:root+"\\photo.jpg",name:root===A?"alpha.jpg":root===B?"beta.jpg":"gamma.jpg",extension:"jpg",bytes:100,modified_unix:1700000000,source_version:"source-v1:fixture"}],scanned_files:1,truncated:false,incomplete:false,errors:[]};}
async function fallback(name:string,args:unknown){
  if(name==="saved_library")return scan((args as {root:string}).root);
  if(name==="preview_image")return "data:image/png;base64,preview";
  if(name==="start_library_recycle_review")return "tag-review";
  if(name==="review_library_recycle"){const items=(args as {selection:{root:string;path:string}[]}).selection;return {read_only:true,blocked:false,blockers:[],selected_aliases:[],items:items.map(item=>({...item,status:"current",notes:[],related:[]})),impact:{complete:false,items:items.map(item=>({...item,references:[]})),limitations:["Incomplete"]},limitations:[]};}
  if(name==="bulk_create_tags")return outcome;
  if(name==="ai_model_status")return [];
  if(name==="ai_runtime_status")return {directml_compiled:true,directml_available:false,cpu_fallback:true,automatic_policy:"CPU fallback"};
  return [];
}
beforeEach(()=>{finishTasks=[];vi.mocked(invoke).mockReset();vi.mocked(invoke).mockImplementation(fallback);
  vi.spyOn(HTMLMediaElement.prototype,"pause").mockImplementation(()=>{});vi.spyOn(HTMLMediaElement.prototype,"load").mockImplementation(()=>{});vi.spyOn(window,"confirm").mockReturnValue(true);
  vi.stubGlobal("matchMedia",()=>({matches:false,addEventListener:()=>{},removeEventListener:()=>{}}));
  localStorage.clear();localStorage.setItem("openphoto.workspaces",JSON.stringify([{id:"library",name:"Library one",root:A,roots:[A,B]},{id:"other",name:"Library two",root:C,roots:[C]}]));localStorage.setItem("openphoto.activeWorkspace","library");
});
afterEach(async()=>{cleanup();await act(async()=>{finishTasks.forEach(finish=>finish());});expect(editorDraftState().pending).toBe(false);expect(projectSaveState().pending).toBe(false);vi.restoreAllMocks();vi.unstubAllGlobals();});
async function start(){const view=render(<App/>);await screen.findByText("alpha.jpg");await screen.findByText("beta.jpg");await act(async()=>{});fireEvent.click(screen.getByRole("button",{name:"Select matching"}));return view;}
function input(){return screen.getByRole("textbox",{name:"New XMP tags (comma separated)"});}
function type(value:string){fireEvent.change(input(),{target:{value}});}
function apply(){fireEvent.click(screen.getByRole("button",{name:"Add / merge XMP tags"}));}
function clear(){fireEvent.click(screen.getByRole("button",{name:"Clear tag input"}));}

it.each(["Family","   ",", ,"])("blocks cleanup for reusable tag input %j, and clears only that input",async text=>{
  await start();type(text);fireEvent.click(screen.getByRole("button",{name:"Review cleanup…"}));
  const dialog=screen.getByRole("dialog",{name:"Review library cleanup"});
  expect((within(dialog).getByRole("button",{name:"Check selected files"}) as HTMLButtonElement).disabled).toBe(true);expect(count("start_library_recycle_review")).toBe(0);
  fireEvent.click(within(dialog).getByRole("button",{name:"Close"}));clear();expect((input() as HTMLInputElement).value).toBe("");expect(count("bulk_create_tags")).toBe(0);
  fireEvent.click(screen.getByRole("button",{name:"Review cleanup…"}));fireEvent.click(screen.getByRole("button",{name:"Check selected files"}));await screen.findAllByText("Matches saved snapshot");
});
it("keeps reusable text and its blocker when the selection toolbar is temporarily hidden",async()=>{
  await start();type("Family");fireEvent.click(screen.getByRole("button",{name:"Clear selection"}));expect(screen.queryByRole("textbox",{name:"New XMP tags (comma separated)"})).toBeNull();expect(editorDraftState().pending).toBe(true);
  fireEvent.click(screen.getByRole("button",{name:"Select matching"}));expect((input() as HTMLInputElement).value).toBe("Family");clear();expect(editorDraftState().pending).toBe(false);expect(count("bulk_create_tags")).toBe(0);
});
it("does not submit or discard text when confirmation is declined",async()=>{
  await start();type("Family");vi.mocked(window.confirm).mockReturnValue(false);apply();
  expect(count("bulk_create_tags")).toBe(0);expect((input() as HTMLInputElement).value).toBe("Family");expect(editorDraftState().pending).toBe(true);expect(projectSaveState().pending).toBe(false);
});
it("keeps confirmed writes observable after input clearing and prevents duplicate submission",async()=>{
  const reply=deferred();vi.mocked(invoke).mockImplementation((name,args)=>name==="bulk_create_tags"?reply.promise:fallback(name,args));
  await start();type("Family, Travel");const button=screen.getByRole("button",{name:"Add / merge XMP tags"});fireEvent.click(button);fireEvent.click(button);
  await waitFor(()=>expect(count("bulk_create_tags")).toBeGreaterThan(0));clear();expect(editorDraftState().pending).toBe(false);expect(projectSaveState().pending).toBe(true);
  await expect(reviewCleanup("library",[{root:A,path:A+"\\photo.jpg",expected_source_version:"source-v1:fixture"}])).rejects.toThrow(/resolve pending saves/);
  await act(async()=>{reply.resolve(outcome);});await waitFor(()=>expect(projectSaveState().pending).toBe(false));
  expect(window.confirm).toHaveBeenCalledOnce();expect(count("bulk_create_tags")).toBe(2);
  for(const [,args] of vi.mocked(invoke).mock.calls.filter(([name])=>name==="bulk_create_tags"))expect(args).toEqual(expect.objectContaining({tags:["Family","Travel"]}));
});
it("retains a newer selection and edited tag text when an older batch completes",async()=>{
  const reply=deferred();vi.mocked(invoke).mockImplementation((name,args)=>name==="bulk_create_tags"?reply.promise:fallback(name,args));
  await start();type("Family");apply();await waitFor(()=>expect(count("bulk_create_tags")).toBeGreaterThan(0));
  type("Next batch");fireEvent.click(screen.getByRole("checkbox",{name:"Select beta.jpg"}));
  await act(async()=>{reply.resolve(outcome);});await waitFor(()=>expect(projectSaveState().pending).toBe(false));
  expect(screen.getByText(/1 selected ·/)).toBeTruthy();expect((input() as HTMLInputElement).value).toBe("Next batch");expect(editorDraftState().pending).toBe(true);
  for(const [,args] of vi.mocked(invoke).mock.calls.filter(([name])=>name==="bulk_create_tags"))expect(args).toEqual(expect.objectContaining({tags:["Family"]}));
});
it("keeps input and selection available after an unsuccessful write without retrying automatically",async()=>{
  vi.mocked(invoke).mockImplementation(async(name,args)=>{if(name==="bulk_create_tags")throw Error("Sidecar unavailable");return fallback(name,args);});
  await start();type("Family");apply();await screen.findByText(/Sidecar unavailable/);
  await waitFor(()=>expect(projectSaveState().pending).toBe(false));expect((input() as HTMLInputElement).value).toBe("Family");expect(screen.getByText(/2 selected ·/)).toBeTruthy();expect(count("bulk_create_tags")).toBe(2);
  clear();expect(editorDraftState().pending).toBe(false);expect(count("bulk_create_tags")).toBe(2);
});
it("keeps a confirmed metadata batch observed after App unmount releases its text draft",async()=>{
  const reply=deferred();vi.mocked(invoke).mockImplementation((name,args)=>name==="bulk_create_tags"?reply.promise:fallback(name,args));
  const view=await start();type("Family");apply();await waitFor(()=>expect(count("bulk_create_tags")).toBeGreaterThan(0));view.unmount();
  expect(editorDraftState().pending).toBe(false);expect(projectSaveState().pending).toBe(true);
  await act(async()=>{reply.resolve(outcome);});await waitFor(()=>expect(projectSaveState().pending).toBe(false));
});
it("preserves a new workspace selection while an old workspace's confirmed write exits",async()=>{
  const reply=deferred();vi.mocked(invoke).mockImplementation((name,args)=>name==="bulk_create_tags"?reply.promise:fallback(name,args));
  await start();type("Family");apply();await waitFor(()=>expect(count("bulk_create_tags")).toBeGreaterThan(0));
  fireEvent.click(screen.getByRole("button",{name:"Folders & workspaces"}));fireEvent.change(screen.getByRole("combobox",{name:"Active workspace"}),{target:{value:"other"}});await screen.findByText("gamma.jpg");
  fireEvent.click(screen.getByRole("button",{name:"Select matching"}));clear();expect(projectSaveState().pending).toBe(true);
  await act(async()=>{reply.resolve({...outcome,created:0,errors:["Old workspace failure"]});});await waitFor(()=>expect(projectSaveState().pending).toBe(false));
  expect(screen.getByText(/1 selected ·/)).toBeTruthy();expect((input() as HTMLInputElement).value).toBe("");
  expect(screen.queryByText(/Old workspace failure/)).toBeNull();
  for(const [,args] of vi.mocked(invoke).mock.calls.filter(([name])=>name==="bulk_create_tags"))expect((args as {root:string}).root).not.toBe(C);
});
