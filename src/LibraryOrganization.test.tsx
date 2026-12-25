import {act,cleanup,fireEvent,render,screen,waitFor,within} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
vi.hoisted(()=>{(window as unknown as Record<string,unknown>).__TAURI_INTERNALS__={};});
import {invoke} from "@tauri-apps/api/core";
import {save} from "@tauri-apps/plugin-dialog";
import App from "./App";

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn(),convertFileSrc:(path:string)=>path}));
vi.mock("@tauri-apps/api/app",()=>({getVersion:async()=>"0.56.2"}));
vi.mock("@tauri-apps/plugin-dialog",()=>({open:vi.fn(),save:vi.fn()}));
vi.mock("@tauri-apps/api/event",()=>({listen:vi.fn(async()=>()=>{})}));
vi.mock("./PhotoMap",()=>({default:()=>null}));
vi.mock("./VideoExportPanel",()=>({VideoExportPanel:()=>null}));
vi.mock("./ProjectSaveGuard",()=>({ProjectSaveGuard:()=>null}));

const HOME="C:\\Home",EXTRA="C:\\Extra",WORK="C:\\Work";
const file=(root:string,name:string,day:number)=>({path:`${root}\\${name}`,name,extension:"gif",bytes:100,modified_unix:0,capture_local:`2021-06-${day}T12:00:00`});
let libraries:Record<string,ReturnType<typeof file>[]>;
type Handler=(args:Record<string,unknown>)=>unknown;
let native:Record<string,Handler>;
const scan=(root:string,truncated=false)=>({photos:libraries[root],scanned_files:libraries[root].length,truncated,incomplete:truncated,errors:[]});

beforeEach(()=>{
  libraries={[HOME]:[file(HOME,"one.gif",14),file(HOME,"two.gif",13),file(HOME,"three.gif",12)],[EXTRA]:[file(EXTRA,"extra.gif",11)],[WORK]:[file(WORK,"office.gif",10)]};
  native={
    saved_library:args=>scan(args.root as string),
    scan_indexed_with_changes:args=>({scan:scan(args.root as string),changes:{added:0,updated:0,unchanged:0,removed:0,incomplete:false}}),
    preview_image:()=>"data:image/png;base64,preview",
    ai_runtime_status:()=>({directml_compiled:true,directml_available:false,cpu_fallback:true,automatic_policy:"CPU fallback"}),
  };
  localStorage.clear();
  localStorage.setItem("openphoto.workspaces",JSON.stringify([
    {id:"home",name:"Home",root:HOME,roots:[HOME,EXTRA]},{id:"work",name:"Work",root:WORK,roots:[WORK]},{id:"empty",name:"Empty",root:"",roots:[]},
  ]));
  localStorage.setItem("openphoto.activeWorkspace","home");
  vi.spyOn(window,"confirm").mockReturnValue(true);
  vi.stubGlobal("matchMedia",()=>({matches:false,addEventListener:()=>{},removeEventListener:()=>{}}));
  vi.mocked(invoke).mockImplementation(async(command,args)=>native[command]?native[command]((args||{}) as Record<string,unknown>):[]);
});
afterEach(async()=>{cleanup();await act(async()=>{});vi.resetAllMocks();vi.restoreAllMocks();vi.unstubAllGlobals();});

const go=(name:string)=>fireEvent.click(within(screen.getByRole("navigation",{name:"Main navigation"})).getByRole("button",{name}));
const press=(name:string|RegExp)=>fireEvent.click(screen.getByRole("button",{name}));
/** A keyboard user has focus on the control they activate. */
const activate=(element:HTMLElement)=>{element.focus();fireEvent.click(element);};
const choose=(label:string,value:string)=>fireEvent.change(screen.getByLabelText(label),{target:{value}});
const saved=(key:string)=>JSON.parse(localStorage.getItem(`openphoto.${key}`)!);
const pageTitle=()=>screen.getByRole("heading",{level:1});
async function start(){render(<App/>);await screen.findByText("one.gif");await screen.findByText("extra.gif");}

// Ratings
it("keeps its place when rating a photo removes it from the open view",async()=>{
  await start();go("Collections");press(/Media not yet rated/);
  fireEvent.click(screen.getByText("two.gif"));
  const dialog=screen.getByRole("dialog",{name:"File details"}),title=()=>dialog.querySelector(".file-summary strong")!.textContent;
  fireEvent.click(within(dialog).getByRole("button",{name:"Rate 4 stars"}));
  expect(title()).toBe("two.gif");
  const next=within(dialog).getByRole("button",{name:"Next item"}) as HTMLButtonElement;
  expect(next.disabled).toBe(false);
  fireEvent.keyDown(screen.getByRole("dialog",{name:"File details"}),{key:"ArrowRight"});
  expect(title()).toBe("three.gif");
  fireEvent.click(within(dialog).getByRole("button",{name:"Rate 3 stars"}));
  fireEvent.click(within(dialog).getByRole("button",{name:"Previous item"}));
  expect(title()).toBe("one.gif");
});

it("does not jump to the first library item from a photo outside the current view",async()=>{
  await start();choose("Organization filter","rated");
  go("Folders & workspaces");native.find_workspace_duplicates=()=>[{paths:[`${HOME}\\two.gif`,`${EXTRA}\\extra.gif`],bytes:100}];
  press("Find Exact Duplicates");fireEvent.click((await screen.findAllByRole("button",{name:"Preview"}))[0]);
  const dialog=screen.getByRole("dialog",{name:"File details"});
  fireEvent.click(within(dialog).getByRole("button",{name:"Rate 5 stars"}));
  fireEvent.click(within(dialog).getByRole("button",{name:"Close details"}));
  fireEvent.click(screen.getAllByRole("button",{name:"Preview"})[1]);
  fireEvent.keyDown(screen.getByRole("dialog",{name:"File details"}),{key:"ArrowRight"});
  expect(screen.getByRole("dialog",{name:"File details"}).querySelector(".file-summary strong")!.textContent).toBe("extra.gif");
});

// Folders and roots
it.each([["Find Exact Duplicates","No identical files found."],["Find Similar Photos","No visually similar photos found."]])("says when %s finds nothing",async(action,message)=>{
  await start();go("Folders & workspaces");expect(screen.queryByText(message)).toBeNull();
  press(action);expect(await screen.findByText(message)).toBeTruthy();
});

it("lets a preferred copy be unmarked",async()=>{
  const paths=[`${HOME}\\one.gif`,`${EXTRA}\\extra.gif`];native.find_workspace_duplicates=()=>[{paths,bytes:100}];
  await start();go("Folders & workspaces");press("Find Exact Duplicates");
  const keep=(await screen.findAllByRole("button",{name:"Mark to keep"}))[0];
  fireEvent.click(keep);expect(saved("duplicateReview")).toEqual({[paths.join("|")]:paths[0]});
  fireEvent.click(keep);expect(saved("duplicateReview")).toEqual({});
  expect(keep.getAttribute("aria-pressed")).toBe("false");
});

it("names the file for each duplicate review action",async()=>{
  const paths=[`${HOME}\\one.gif`,`${EXTRA}\\extra.gif`];native.find_workspace_duplicates=()=>[{paths,bytes:100}];
  await start();go("Folders & workspaces");press("Find Exact Duplicates");
  for(const name of ["Preview","Mark to keep"])expect((await screen.findAllByRole("button",{name})).map(button=>button.getAttribute("aria-description"))).toEqual(paths);
});

it("drops files that Sync removed from the selection",async()=>{
  await start();press("Select matching");expect(screen.getByText(/^4 selected/)).toBeTruthy();
  libraries[HOME]=libraries[HOME].slice(1);
  press("Sync");
  expect(await screen.findByText(/^3 selected/)).toBeTruthy();
});

it("explains a library that stopped at the file limit",async()=>{
  native.scan_indexed_with_changes=args=>({scan:scan(args.root as string,args.root===HOME),changes:{added:0,updated:0,unchanged:0,removed:0,incomplete:args.root===HOME}});
  await start();expect(screen.queryByText(/more files than one Sync can read/)).toBeNull();
  press("Sync");
  expect(await screen.findByText(/more files than one Sync can read/)).toBeTruthy();
});

it("clears an old folder error when the last folder is removed",async()=>{
  native.saved_library=()=>{throw Error("Drive is offline");};
  render(<App/>);go("Folders & workspaces");await screen.findByText(/Drive is offline/);
  press(`Remove ${HOME} from library`);await screen.findByText(/Drive is offline/);
  press(`Remove ${EXTRA} from library`);
  await screen.findByText(/No folders added/);
  expect(screen.queryByText(/Drive is offline/)).toBeNull();
});

// Workspaces
it("does not show the previous workspace's tag result after switching",async()=>{
  native.bulk_create_tags=()=>({created:3,updated:0,review:0,skipped:0,errors:[]});
  await start();press("Select matching");choose("New XMP tags (comma separated)","Family");press("Add / merge XMP tags");
  await screen.findByText(/^Created \d+ sidecars/);
  choose("Active workspace","work");await screen.findByText("office.gif");
  expect(screen.queryByText(/^Created \d+ sidecars/)).toBeNull();
});

it("does not leave the map reading locations after switching to an empty workspace",async()=>{
  libraries[HOME][0]={...libraries[HOME][0],name:"one.gif",extension:"jpg"};
  native.gps_for_photos=()=>new Promise(()=>{});
  await start();go("Map");await screen.findByText(/Reading embedded GPS locations/);
  choose("Active workspace","empty");await act(async()=>{});go("Map");
  expect(screen.queryByText(/Reading embedded GPS locations/)).toBeNull();
});

// Collections and rules
it("asks before removing a smart collection rule",async()=>{
  localStorage.setItem("openphoto.smartRules",JSON.stringify([{id:"r",workspaceId:"home",name:"Big clips",type:"video",minRating:3,minMB:20}]));
  await start();go("Collections");
  vi.mocked(window.confirm).mockReturnValue(false);
  fireEvent.click(screen.getByTitle("Remove this smart collection rule"));
  expect(window.confirm).toHaveBeenCalledWith(expect.stringContaining("Big clips"));
  expect(screen.getByRole("button",{name:/Big clips/})).toBeTruthy();expect(saved("smartRules")).toHaveLength(1);
});

it.each([["Collections",/No rules yet/],["Collections",/No manual collections yet/],["By date",/No dates to show yet/],["Folders & workspaces",/Add and sync a folder to look for duplicate/]])("explains an empty list in %s: %s",async(view,message)=>{
  await start();choose("Active workspace","empty");await act(async()=>{});
  go(view);expect(screen.getByText(message)).toBeTruthy();
});

// Keyboard focus
it.each<[string,string,()=>HTMLElement]>([
  ["opening a collection","Collections",()=>screen.getByRole("button",{name:/Best/})],
  ["removing a collection","Collections",()=>screen.getByTitle("Remove Best without deleting media")],
  ["removing a rule","Collections",()=>screen.getByTitle("Remove this smart collection rule")],
  ["removing a folder","Folders & workspaces",()=>screen.getByRole("button",{name:`Remove ${EXTRA} from library`})],
])("moves focus to the page title after %s",async(_,view,control)=>{
  localStorage.setItem("openphoto.collections",JSON.stringify([{id:"best",workspaceId:"home",name:"Best",paths:[`${HOME}\\one.gif`]}]));
  localStorage.setItem("openphoto.smartRules",JSON.stringify([{id:"r",workspaceId:"home",name:"Big clips",type:"video",minRating:3,minMB:20}]));
  await start();go(view);activate(control());
  expect(document.activeElement).toBe(pageTitle());await act(async()=>{});
});

it("moves focus to the page title after leaving a collection",async()=>{
  localStorage.setItem("openphoto.collections",JSON.stringify([{id:"best",workspaceId:"home",name:"Best",paths:[`${HOME}\\one.gif`]}]));
  await start();go("Collections");press(/Best/);
  activate(screen.getByRole("button",{name:"Show all media"}));
  expect(document.activeElement).toBe(pageTitle());
});

it("leaves focus on a control that is still on the page",async()=>{
  await start();const library=within(screen.getByRole("navigation",{name:"Main navigation"})).getByRole("button",{name:"Collections"});
  activate(library);expect(document.activeElement).toBe(library);
  go("Library");const sort=screen.getByLabelText("Sort media");sort.focus();choose("Sort media","name");
  expect(document.activeElement).toBe(sort);
});

// Settings
it("checks the health of every folder in the workspace",async()=>{
  native.library_health=args=>({indexed:3,available:2,missing:1,inaccessible:0,modified:0,root:args.root});
  await start();go("Settings");press("Check library health");
  expect(await screen.findByText(/6 indexed · 4 available · 2 missing/)).toBeTruthy();
});

it("keeps the other folders' health results when one cannot be read",async()=>{
  await start();go("Settings");
  native.library_health=args=>{if(args.root===EXTRA)throw Error("Library root is unavailable");return {indexed:3,available:2,missing:1,inaccessible:0,modified:0};};
  press("Check library health");
  expect(await screen.findByText(/3 indexed · 2 available · 1 missing/)).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toContain(EXTRA);
});

it("names every folder in plain words when none can be checked",async()=>{
  await start();go("Settings");
  native.library_health=()=>{throw "The drive is not available.";};
  press("Check library health");
  const alert=await screen.findByRole("alert");
  expect(alert.textContent).toMatch(/^Could not check: /);expect(alert.textContent).toContain(EXTRA);
});

it("does not keep an old backup success message after a cancelled export",async()=>{
  await start();go("Settings");
  vi.mocked(save).mockResolvedValueOnce("D:\\backup.json");press("Export metadata backup");
  await screen.findByText(/backup saved/);
  vi.mocked(save).mockResolvedValueOnce(null);press("Export metadata backup");
  await waitFor(()=>expect(save).toHaveBeenCalledTimes(2));await act(async()=>{});
  expect(screen.queryByText(/backup saved/)).toBeNull();
});

it("reports a failed metadata backup as an alert",async()=>{
  await start();go("Settings");
  native.export_user_data=()=>{throw Error("Disk full");};
  vi.mocked(save).mockResolvedValueOnce("D:\\backup.json");press("Export metadata backup");
  expect((await screen.findByRole("alert")).textContent).toContain("Disk full");
});

it("includes the workspace's own smart collection rules in its backup",async()=>{
  const rule={id:"r",workspaceId:"home",name:"Big clips",type:"video",minRating:3,minMB:20};
  localStorage.setItem("openphoto.smartRules",JSON.stringify([rule,{...rule,id:"other",workspaceId:"work"}]));
  const blobs:Blob[]=[];
  vi.stubGlobal("URL",Object.assign(URL,{createObjectURL:(blob:Blob)=>{blobs.push(blob);return "blob:x";},revokeObjectURL:()=>{}}));
  vi.spyOn(HTMLAnchorElement.prototype,"click").mockImplementation(()=>{});
  await start();go("Settings");press("Export Workspace JSON");
  const text=await new Promise<string>(resolve=>{const reader=new FileReader();reader.onload=()=>resolve(String(reader.result));reader.readAsText(blobs[0]);});
  expect(JSON.parse(text)).toMatchObject({schemaVersion:1,workspace:{id:"home"},smartRules:[rule]});
});

it("clears an old AI file error when the check is repeated successfully",async()=>{
  native.ai_model_status=()=>{throw Error("Model folder is locked");};
  await start();go("Settings");await screen.findByText(/Model folder is locked/);
  native.ai_model_status=()=>[];press("Check installed files");await act(async()=>{});
  expect(screen.queryByText(/Model folder is locked/)).toBeNull();
});

// Changing a collection
const pick=(name:string)=>fireEvent.click(screen.getByText(name).closest("button")!,{ctrlKey:true});
const storeBest=(...names:string[])=>localStorage.setItem("openphoto.collections",JSON.stringify([
  {id:"best",workspaceId:"home",name:"Best",paths:names.map(name=>`${HOME}\\${name}`)},{id:"office",workspaceId:"work",name:"Office",paths:[]},
]));
const submit=(name:string)=>{const dialog=screen.getByRole("dialog");fireEvent.click(within(dialog).getByRole("button",{name}));};

it("adds selected files to an existing collection once",async()=>{
  storeBest("one.gif");await start();pick("one.gif");pick("two.gif");
  press("Add to collection…");
  const options=[...(screen.getByLabelText("Collection") as HTMLSelectElement).options].map(option=>option.value);
  expect(options).toEqual(["best","__new__"]);
  submit("Add");
  await screen.findByText(/Added 1 file to "Best"\. 1 file already there\./);
  expect(saved("collections")[0].paths).toEqual([`${HOME}\\one.gif`,`${HOME}\\two.gif`]);
  expect(saved("collections")[1].paths).toEqual([]);
  press("Add to collection…");submit("Add");
  await screen.findByText(/Nothing to add/);
  expect(saved("collections")[0].paths).toHaveLength(2);
});

it("creates a new collection from the same action",async()=>{
  storeBest("one.gif");await start();pick("three.gif");
  press("Add to collection…");choose("Collection","__new__");submit("Add");
  await act(async()=>{});
  choose("Collection name","Trip");submit("Create");
  await screen.findByText(/Created "Trip" with 1 file/);
  await waitFor(()=>expect(screen.queryByRole("dialog")).toBeNull());
  expect(saved("collections").at(-1)).toMatchObject({workspaceId:"home",name:"Trip",paths:[`${HOME}\\three.gif`]});
});

it("asks for a name straight away when there is no collection yet",async()=>{
  await start();pick("one.gif");press("Add to collection…");
  expect(screen.getByRole("dialog",{name:"Create collection"})).toBeTruthy();
});

it("removes selected files from the open collection only",async()=>{
  storeBest("one.gif","two.gif");await start();pick("three.gif");
  expect(screen.queryByRole("button",{name:"Remove from this collection"})).toBeNull();
  press("Clear selection");go("Collections");press(/^Best/);
  pick("one.gif");press("Remove from this collection");
  await screen.findByText(/Removed 1 file from "Best"/);
  expect(saved("collections")[0].paths).toEqual([`${HOME}\\two.gif`]);
  expect(screen.queryByText("one.gif")).toBeNull();expect(screen.getByText("two.gif")).toBeTruthy();
  expect(screen.queryByText(/1 selected/)).toBeNull();
});

it("renames a collection and keeps its files",async()=>{
  storeBest("one.gif","two.gif");await start();go("Collections");
  press("Rename");
  expect((screen.getByLabelText("Collection name") as HTMLInputElement).value).toBe("Best");
  choose("Collection name","Summer");submit("Rename");
  await screen.findByRole("button",{name:/^Summer · 2 items/});
  expect(saved("collections")[0]).toMatchObject({id:"best",name:"Summer",paths:[`${HOME}\\one.gif`,`${HOME}\\two.gif`]});
});

it("follows the Windows theme again after choosing a fixed one",async()=>{
  let dark=true;const listeners=new Set<()=>void>();
  vi.stubGlobal("matchMedia",()=>({get matches(){return dark;},addEventListener:(_:string,run:()=>void)=>listeners.add(run),removeEventListener:(_:string,run:()=>void)=>listeners.delete(run)}));
  await start();const theme=()=>document.documentElement.dataset.theme;
  expect(screen.getByRole("button",{name:"System"}).getAttribute("aria-pressed")).toBe("true");
  press("Light");expect(theme()).toBe("light");
  press("System");expect(theme()).toBe("dark");expect(localStorage.getItem("openphoto.theme")).toBe("system");
  dark=false;act(()=>listeners.forEach(run=>run()));expect(theme()).toBe("light");
});
