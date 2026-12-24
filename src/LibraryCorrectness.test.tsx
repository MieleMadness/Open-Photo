import {StrictMode} from "react";
import {act,cleanup,fireEvent,render,screen,waitFor,within} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
vi.hoisted(()=>{(window as unknown as Record<string,unknown>).__TAURI_INTERNALS__={};});
import {invoke} from "@tauri-apps/api/core";
import {open} from "@tauri-apps/plugin-dialog";
import App from "./App";
import {saveSetting} from "./userData";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn(),convertFileSrc:(path:string)=>path}));
vi.mock("@tauri-apps/api/app",()=>({getVersion:async()=>"0.56.2"}));
vi.mock("@tauri-apps/plugin-dialog",()=>({open:vi.fn(),save:vi.fn()}));
vi.mock("@tauri-apps/api/event",()=>({listen:vi.fn(async()=>()=>{})}));
vi.mock("./PhotoMap",()=>({default:()=>null}));
vi.mock("./VideoExportPanel",()=>({VideoExportPanel:()=>null}));
vi.mock("./ProjectSaveGuard",()=>({ProjectSaveGuard:()=>null}));
const A="C:\\Media A",B="C:\\Media B",C="C:\\Media C";
const workspace=(roots=[A,B])=>[{id:"library",name:"My library",root:roots[0]||"",roots}];
function scan(root:string,count=1){return {photos:Array.from({length:count},(_,i)=>({path:`${root}\\photo-${i}.jpg`,name:`${root===A?"alpha":root===B?"beta":"gamma"}-${i}.jpg`,extension:"jpg",bytes:100,modified_unix:1700000000})),scanned_files:count,truncated:false,incomplete:false,errors:[]};}
const models=["semantic","semantic_text","semantic_tokenizer","faces","face_embedder","ocr","ocr_recognizer"].map(kind=>({kind,installed:true,compatible:true,bytes:10,sha256:"0".repeat(64),expected_sha256:"0".repeat(64)}));
async function fallback(command:string,args:unknown){
  if(command==="saved_library")return scan((args as {root:string}).root);
  if(command==="scan_indexed_with_changes")return {scan:scan((args as {root:string}).root),changes:{added:1,updated:0,unchanged:0,removed:0,incomplete:false}};
  if(command==="start_library_recycle_review")return "review-app";
  if(command==="preview_image")return "data:image/png;base64,preview";
  if(command==="preview_edited_photo")return {data_uri:"data:image/png;base64,preview",width:100,height:80,source_width:100,source_height:80};
  if(command==="ai_model_status")return models;
  if(command==="ai_runtime_status")return {directml_compiled:true,directml_available:false,cpu_fallback:true,automatic_policy:"CPU fallback"};
  return [];
}
beforeEach(()=>{vi.spyOn(HTMLMediaElement.prototype,"pause").mockImplementation(()=>{});vi.spyOn(HTMLMediaElement.prototype,"load").mockImplementation(()=>{});
  localStorage.clear();localStorage.setItem("openphoto.workspaces",JSON.stringify(workspace()));localStorage.setItem("openphoto.activeWorkspace","library");
  vi.stubGlobal("matchMedia",()=>({matches:false,addEventListener:()=>{},removeEventListener:()=>{}}));
  vi.mocked(invoke).mockImplementation(fallback);
});
afterEach(async()=>{cleanup();await act(async()=>{});vi.resetAllMocks();vi.restoreAllMocks();vi.unstubAllGlobals();});
function openFolders(){fireEvent.click(screen.getByRole("button",{name:"Folders & workspaces"}));}
function createWorkspaceFromFolders(name:string){openFolders();fireEvent.change(screen.getByRole("combobox",{name:"Active workspace"}),{target:{value:"__new__"}});fireEvent.change(screen.getByLabelText("Workspace name"),{target:{value:name}});fireEvent.click(screen.getByRole("button",{name:"Create"}));}

it("keeps late similarity results and indexing errors out of the next photo", async () => {
  localStorage.setItem("openphoto.ai.optin", "true");
  let finish!: (matches: {path: string; score: number}[]) => void;
  let fail!: (error: Error) => void;
  const matches = new Promise<{path: string; score: number}[]>(resolve => { finish = resolve; });
  const retry = new Promise<void>((_, reject) => { fail = reject; });
  vi.mocked(invoke).mockImplementation(async (command, args) => {
    if (command === "ai_find_similar_by_photo") return matches;
    if (command === "retry_ai_index") return retry;
    return fallback(command, args);
  });
  render(<App/>);
  fireEvent.click(await screen.findByText("alpha-0.jpg"));
  const dialog = within(await screen.findByRole("dialog", {name: "File details"}));
  fireEvent.click(await dialog.findByRole("button", {name: "Find AI-similar photos"}));
  fireEvent.click(dialog.getByRole("button", {name: "Retry AI indexing"}));
  expect(invoke).toHaveBeenCalledWith("ai_find_similar_by_photo", {root: A, path: A+"\\photo-0.jpg", limit: 12});
  expect(invoke).toHaveBeenCalledWith("retry_ai_index", {workspaceId: "library", path: A+"\\photo-0.jpg"});
  const next = dialog.getByRole("button", {name: "Next item"}) as HTMLButtonElement;
  fireEvent.click(next.disabled ? dialog.getByRole("button", {name: "Previous item"}) : next);
  await dialog.findByText(B+"\\photo-0.jpg");
  await act(async () => {
    finish([{path: A+"\\old.jpg", score: 0.9}]);
    fail(new Error("old retry error"));
  });
  expect(dialog.queryAllByText(/old.jpg|old retry error|indexed semantic matches/)).toHaveLength(0);
});

it("clears completed similarity results when reopening the same photo", async () => {
  localStorage.setItem("openphoto.ai.optin", "true");
  vi.mocked(invoke).mockImplementation(async (command, args) =>
    command === "ai_find_similar_by_photo" ? [{path: A+"\\match.jpg", score: 0.8}] : fallback(command, args));
  render(<App/>);
  fireEvent.click(await screen.findByText("alpha-0.jpg"));
  const dialog = within(await screen.findByRole("dialog", {name: "File details"}));
  fireEvent.click(await dialog.findByRole("button", {name: "Find AI-similar photos"}));
  await dialog.findByText(/80% .*match.jpg/);
  fireEvent.click(dialog.getByRole("button", {name: "Close details"}));
  fireEvent.click(await screen.findByText("alpha-0.jpg"));
  await screen.findByRole("dialog", {name: "File details"});
  expect(screen.queryByText(/match.jpg/)).toBeNull();
});

it("rescans the photo opened in the viewer using its own folder and source version", async () => {
  localStorage.setItem("openphoto.ai.optin", "true");
  vi.mocked(invoke).mockImplementation(async (command, args) => {
    if (command === "saved_library") {
      const root = (args as {root: string}).root;
      const result = scan(root);
      return {...result, photos: result.photos.map(photo => ({...photo, source_version: `source:${root}`}))};
    }
    if (command === "ai_index_faces_batch") return {indexed_images: 1, faces: 0, errors: []};
    return fallback(command, args);
  });
  render(<App/>);
  fireEvent.click(await screen.findByText("beta-0.jpg"));
  const dialog = within(await screen.findByRole("dialog", {name: "File details"}));
  fireEvent.click(await dialog.findByRole("button", {name: "Rescan for faces"}));
  await dialog.findByText("No faces found in the higher-resolution scan.");
  expect(invoke).toHaveBeenCalledWith("ai_index_faces_batch", {
    root: B, paths: [B+"\\photo-0.jpg"], device: "auto",
    rescan: {workspaceId: "library", sourceVersion: `source:${B}`, findAdditional: true},
  });
});

it("cleanup review sends each selected file's own root and fingerprint, without Sync or XMP writes",async()=>{
 vi.mocked(invoke).mockImplementation(async(command,args)=>{
  if(command==="saved_library"){const parent=(args as {root:string}).root;return {...scan(parent),photos:scan(parent).photos.map(photo=>({...photo,source_version:`source-v1:${parent}`}))};}
  if(command==="review_library_recycle"){
   const selected=(args as {selection:{root:string;path:string}[]}).selection;
   return {read_only:true,blocked:false,blockers:[],selected_aliases:[],impact:{complete:false,items:selected.map(item=>({...item,references:[]})),limitations:["Incomplete"]},items:selected.map(item=>({...item,status:"current",notes:[],related:[]})),limitations:[]};
  }
  return fallback(command,args);
 });
 render(<App/>);await screen.findByText("alpha-0.jpg");await screen.findByText("beta-0.jpg");
 fireEvent.click(screen.getByRole("button",{name:"Select matching"}));
 fireEvent.click(screen.getByRole("button",{name:"Review cleanup…"}));
 fireEvent.click(screen.getByRole("button",{name:"Check selected files"}));
 await screen.findByRole("list",{name:"Reviewed originals"});
 expect(invoke).toHaveBeenCalledWith("review_library_recycle",{workspaceId:"library",jobId:"review-app",selection:[
  {root:A,path:A+"\\photo-0.jpg",expected_source_version:`source-v1:${A}`},
  {root:B,path:B+"\\photo-0.jpg",expected_source_version:`source-v1:${B}`},
 ]});
 expect(vi.mocked(invoke).mock.calls.some(([command])=>command==="scan_indexed_with_changes"||command.includes("write_xmp"))).toBe(false);
});

it("changed source_version refreshes a same-size same-second thumbnail",async()=>{
 const photo={...scan(A).photos[0],path:A+"\\identity.jpg",name:"identity.jpg",source_version:"source-v1:old"};
 localStorage.setItem("openphoto.workspaces",JSON.stringify(workspace([A])));
 vi.mocked(invoke).mockImplementation(async(command,args)=>{
  if(command==="saved_library")return {photos:[photo],scanned_files:1,truncated:false};
  if(command==="scan_indexed_with_changes")return {scan:{photos:[{...photo,source_version:"source-v1:new"}],scanned_files:1,truncated:false},changes:{added:0,updated:1,unchanged:0,removed:0,incomplete:false}};
  return fallback(command,args);
 });
 render(<App/>);await screen.findByText("identity.jpg");
 await waitFor(()=>expect(vi.mocked(invoke).mock.calls.filter(([c,a])=>c==="preview_image"&&(a as {path:string}).path===photo.path)).toHaveLength(1));
 openFolders();fireEvent.click(screen.getByRole("button",{name:"Sync now"}));
 await screen.findByText(/Changes:.*1 updated/);
 fireEvent.click(screen.getByRole("button",{name:"Library"}));
 await screen.findByText("identity.jpg");await act(async()=>{});
 expect(vi.mocked(invoke).mock.calls.filter(([c,a])=>c==="preview_image"&&(a as {path:string}).path===photo.path)).toHaveLength(2);
});
it("duplicate results from an old workspace cannot repopulate the new workspace",async()=>{
 let finish:(value:unknown)=>void=()=>{};
 vi.mocked(invoke).mockImplementation(async(command,args)=>command==="find_workspace_duplicates"?new Promise(resolve=>{finish=resolve}):fallback(command,args));
 localStorage.setItem("openphoto.workspaces",JSON.stringify([...workspace([A]),{id:"second",name:"Second workspace",root:B,roots:[B]}]));
 render(<App/>);await screen.findByText("alpha-0.jpg");openFolders();
 fireEvent.click(screen.getByRole("button",{name:"Find Exact Duplicates"}));
 await waitFor(()=>expect(invoke).toHaveBeenCalledWith("find_workspace_duplicates",expect.anything()));
 fireEvent.change(screen.getByRole("combobox",{name:"Active workspace"}),{target:{value:"second"}});
 await screen.findByText("beta-0.jpg");
 await act(async()=>finish([{paths:[A+"\\photo-0.jpg",B+"\\photo-0.jpg"],bytes:100}]));
 openFolders();
 expect(screen.queryByText(A+"\\photo-0.jpg")).toBeNull();
});
it("root folder selection excludes nested folders",async()=>{
 vi.mocked(invoke).mockImplementation(async(command,args)=>{
  if(command==="saved_library")return {photos:[...scan(A).photos,{...scan(A).photos[0],path:A+"\\Trips\\nested.jpg",name:"nested.jpg"}],scanned_files:2,truncated:false};
  return fallback(command,args);
 });
 localStorage.setItem("openphoto.workspaces",JSON.stringify(workspace([A])));
 render(<App/>);await screen.findByText("nested.jpg");openFolders();
 fireEvent.click(screen.getByRole("button",{name:"(root)"}));
 expect(screen.queryByText("nested.jpg")).toBeNull();
});
it("folder filter excludes a neighboring folder",async()=>{
 vi.mocked(invoke).mockImplementation(async(command,args)=>{
  if(command==="saved_library")return {photos:[{...scan(A).photos[0],path:A+"\\Trips\\one.jpg",name:"one.jpg"},{...scan(A).photos[0],path:A+"\\Trips-old\\other.jpg",name:"other.jpg"}],scanned_files:2,truncated:false};
  return fallback(command,args);
 });
 localStorage.setItem("openphoto.workspaces",JSON.stringify(workspace([A])));
 render(<App/>);await screen.findByText("other.jpg");openFolders();
 fireEvent.click(screen.getByRole("button",{name:"Trips"}));
 expect(screen.queryByText("other.jpg")).toBeNull();
});

it("reveals the right-clicked grid item's original without opening the viewer or changing selection", async () => {
  render(<App />);
  const trigger = await screen.findByRole("button", {name: /beta-0\.jpg/});
  fireEvent.contextMenu(trigger, {clientX: 120, clientY: 100});
  const action = screen.getByRole("menuitem", {name: "Open File Location"});
  expect(document.activeElement).toBe(action);
  fireEvent.click(action);
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("reveal_file_location", {
    workspaceId: "library", root: B, path: B + "\\photo-0.jpg",
  }));
  expect(screen.queryByRole("dialog", {name: "File details"})).toBeNull();
  expect((screen.getByRole("checkbox", {name: "Select beta-0.jpg"}) as HTMLInputElement).checked).toBe(false);
  expect(document.activeElement).toBe(trigger);
});

it("opens the list action by keyboard, restores focus on Escape, and reports an unavailable original", async () => {
  vi.mocked(invoke).mockImplementation(async (command, args) => {
    if (command === "reveal_file_location") throw new Error("Photo not found");
    return fallback(command, args);
  });
  render(<App />);
  await screen.findByRole("button", {name: /alpha-0\.jpg/});
  fireEvent.click(screen.getByRole("button", {name: "List view"}));
  const trigger = screen.getByRole("button", {name: /alpha-0\.jpg/});
  trigger.focus();
  fireEvent.keyDown(trigger, {key: "F10", shiftKey: true});
  const action = screen.getByRole("menuitem", {name: "Open File Location"});
  fireEvent.keyDown(action, {key: "Escape"});
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(trigger);
  expect(invoke).not.toHaveBeenCalledWith("reveal_file_location", expect.anything());
  fireEvent.keyDown(trigger, {key: "ContextMenu"});
  fireEvent.click(screen.getByRole("menuitem", {name: "Open File Location"}));
  await screen.findByText("The file location could not open");
  expect(invoke).toHaveBeenCalledWith("reveal_file_location", {
    workspaceId: "library", root: A, path: A + "\\photo-0.jpg",
  });
});

async function startRevealDuringSettingsSave() {
  let finishSave!: () => void;
  render(<App />);
  const trigger = await screen.findByRole("button", {name: /alpha-0\.jpg/});
  vi.mocked(invoke).mockImplementation(async (command, args) => {
    if (command === "save_user_data" && (args as {key: string}).key === "openphoto.activeWorkspace") {
      return new Promise<void>(resolve => { finishSave = resolve; });
    }
    return fallback(command, args);
  });
  saveSetting("openphoto.activeWorkspace", "library");
  await waitFor(() => expect(finishSave).toBeTypeOf("function"));
  fireEvent.contextMenu(trigger);
  fireEvent.click(screen.getByRole("menuitem", {name: "Open File Location"}));
  expect(invoke).not.toHaveBeenCalledWith("reveal_file_location", expect.anything());
  return finishSave;
}

it("waits for native workspace settings and drops a reveal after leaving the library", async () => {
  const finishSave = await startRevealDuringSettingsSave();
  openFolders();
  await act(async () => finishSave());
  expect(invoke).not.toHaveBeenCalledWith("reveal_file_location", expect.anything());
});

it("dismisses the media menu when focus moves to search without a pointer event", async () => {
  render(<App />);
  const trigger = await screen.findByRole("button", {name: /alpha-0\.jpg/});
  fireEvent.keyDown(trigger, {key: "ContextMenu"});
  expect(document.activeElement).toBe(screen.getByRole("menuitem"));
  const search = screen.getByRole("textbox", {name: "Search library"});
  act(() => search.focus());
  expect(screen.queryByRole("menu")).toBeNull();
  expect(document.activeElement).toBe(search);
  expect(invoke).not.toHaveBeenCalledWith("reveal_file_location", expect.anything());
});

it("drops the menu if a library filter removes its trigger", async () => {
  render(<App />);
  const trigger = await screen.findByRole("button", {name: /alpha-0\.jpg/});
  fireEvent.contextMenu(trigger);
  expect(screen.getByRole("menu")).toBeTruthy();
  fireEvent.change(screen.getByRole("textbox", {name: "Search library"}), {target: {value: "beta"}});
  await waitFor(() => expect(trigger.isConnected).toBe(false));
  expect(screen.queryByRole("menu")).toBeNull();
  expect(invoke).not.toHaveBeenCalledWith("reveal_file_location", expect.anything());
});

it("allows another reveal after changing layouts and returning during a settings save", async () => {
  const finishSave = await startRevealDuringSettingsSave();
  fireEvent.click(screen.getByRole("button", {name: "List view"}));
  fireEvent.click(screen.getByRole("button", {name: "Icon grid"}));
  await act(async () => finishSave());
  expect(invoke).not.toHaveBeenCalledWith("reveal_file_location", expect.anything());
  fireEvent.contextMenu(screen.getByRole("button", {name: /beta-0\.jpg/}));
  fireEvent.click(screen.getByRole("menuitem"));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("reveal_file_location", {
    workspaceId: "library", root: B, path: B + "\\photo-0.jpg",
  }));
});
