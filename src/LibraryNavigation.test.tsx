import {act,cleanup,fireEvent,render,screen,waitFor,within} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
vi.hoisted(()=>{(window as unknown as Record<string,unknown>).__TAURI_INTERNALS__={};});
import {invoke} from "@tauri-apps/api/core";
import App from "./App";

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn(),convertFileSrc:(path:string)=>path}));
vi.mock("@tauri-apps/api/app",()=>({getVersion:async()=>"0.56.2"}));
vi.mock("@tauri-apps/plugin-dialog",()=>({open:vi.fn(),save:vi.fn()}));
vi.mock("@tauri-apps/api/event",()=>({listen:vi.fn(async()=>()=>{})}));
vi.mock("./PhotoMap",()=>({default:()=>null}));
vi.mock("./VideoExportPanel",()=>({VideoExportPanel:()=>null}));
vi.mock("./ProjectSaveGuard",()=>({ProjectSaveGuard:()=>null}));

const HOME="C:\\Home",WORK="C:\\Work";
const file=(root:string,path:string,year:number)=>({
  path:`${root}\\${path}`,name:path.split("\\").at(-1)!,extension:path.split(".").at(-1)!,bytes:100,
  modified_unix:0,capture_local:`${year}-06-15T12:00:00`,
});
const libraries:Record<string,ReturnType<typeof file>[]>={
  [HOME]:[file(HOME,"Trips\\beach.jpg",2021),file(HOME,"Pets\\cat.jpg",2021),file(HOME,"Pets\\dog.jpg",2023),file(HOME,"Pets\\clip.mp4",2023)],
  [WORK]:[file(WORK,"office.jpg",2019)],
};

beforeEach(()=>{
  localStorage.clear();
  localStorage.setItem("openphoto.workspaces",JSON.stringify([
    {id:"home",name:"Home",root:HOME,roots:[HOME]},{id:"work",name:"Work",root:WORK,roots:[WORK]},
  ]));
  localStorage.setItem("openphoto.activeWorkspace","home");
  localStorage.setItem("openphoto.collections",JSON.stringify([
    {id:"best",workspaceId:"home",name:"Best pets",paths:[`${HOME}\\Pets\\cat.jpg`]},
  ]));
  vi.stubGlobal("matchMedia",()=>({matches:false,addEventListener:()=>{},removeEventListener:()=>{}}));
  vi.mocked(invoke).mockImplementation(async(command,args)=>{
    if(command==="saved_library"){
      const photos=libraries[(args as {root:string}).root];
      return {photos,scanned_files:photos.length,truncated:false,incomplete:false,errors:[]};
    }
    if(command==="preview_image")return "data:image/png;base64,preview";
    if(command==="ai_runtime_status")return {directml_compiled:true,directml_available:false,cpu_fallback:true,automatic_policy:"CPU fallback"};
    return [];
  });
});
afterEach(async()=>{cleanup();await act(async()=>{});vi.resetAllMocks();vi.unstubAllGlobals();});

const names=["beach.jpg","cat.jpg","dog.jpg","clip.mp4","office.jpg"];
const shown=()=>names.filter(name=>screen.queryByText(name));
const go=(name:string)=>fireEvent.click(within(screen.getByRole("navigation",{name:"Main navigation"})).getByRole("button",{name}));
const press=(name:string|RegExp)=>fireEvent.click(screen.getByRole("button",{name}));
const choose=(label:string,value:string)=>fireEvent.change(screen.getByLabelText(label),{target:{value}});
async function start(){render(<App/>);await screen.findByText("beach.jpg");}

it("opens a year with every item it counted after a folder and media filter",async()=>{
  await start();
  go("Folders & workspaces");press(/Trips/);
  expect(shown()).toEqual(["beach.jpg"]);
  choose("Media type","photo");
  go("By date");press("Memories");press(/2023 · 2 items/);
  expect(shown()).toEqual(["dog.jpg","clip.mp4"]);
  expect(screen.queryByText(/^Folder:/)).toBeNull();
});

it("opens a folder without the month chosen before it",async()=>{
  await start();
  go("By date");press(/2021/);
  expect(shown()).toEqual(["beach.jpg","cat.jpg"]);
  go("Folders & workspaces");press(/Pets/);
  expect(shown()).toEqual(["cat.jpg","dog.jpg","clip.mp4"]);
  expect(screen.queryByText(/^Timeline month:/)).toBeNull();
});

it("names an open collection and offers a way back to all media",async()=>{
  await start();
  go("Collections");press(/Best pets/);
  expect(shown()).toEqual(["cat.jpg"]);
  const label=screen.getByText("Collection: Best pets");
  fireEvent.click(within(label.parentElement!).getByRole("button",{name:"Show all media"}));
  expect(shown()).toHaveLength(4);
  expect(screen.queryByText("Collection: Best pets")).toBeNull();
});

it("shows the whole library after switching workspaces",async()=>{
  await start();
  go("By date");press(/2021/);
  choose("Search library","cat");choose("Organization filter","rated");
  choose("Active workspace","work");
  await screen.findByText("office.jpg");
  expect((screen.getByLabelText("Search library") as HTMLInputElement).value).toBe("");
  expect((screen.getByLabelText("Organization filter") as HTMLSelectElement).value).toBe("all");
});

it("restores browsing order when a collection replaces a search",async()=>{
  await start();
  choose("Sort media","name");choose("Search library","cat");
  expect((screen.getByLabelText("Sort media") as HTMLSelectElement).value).toBe("relevance");
  go("Collections");press(/Media not yet rated/);
  expect((screen.getByLabelText("Sort media") as HTMLSelectElement).value).toBe("name");
  expect(shown()).toHaveLength(4);
});

it("returns to the same place in the library but starts new views at the top",async()=>{
  await start();
  const grid=()=>document.querySelector<HTMLElement>(".virtual-photo-grid")!;
  grid().scrollTop=120;fireEvent.scroll(grid());
  go("People");go("Library");
  await waitFor(()=>expect(grid().scrollTop).toBe(120));
  choose("Sort media","oldest");
  expect(grid().scrollTop).toBe(0);
  grid().scrollTop=90;fireEvent.scroll(grid());
  go("Folders & workspaces");press(/Pets/);
  expect(grid().scrollTop).toBe(0);
});

function failing(commands:Record<string,()=>Promise<unknown>>){
  const answer=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((command,args)=>commands[command]?.()??answer(command,args));
  vi.spyOn(HTMLMediaElement.prototype,"pause").mockImplementation(()=>{});vi.spyOn(HTMLMediaElement.prototype,"load").mockImplementation(()=>{});
}
const viewer=()=>within(screen.getByRole("dialog",{name:"File details"}));

it("shows a failed Windows player inside the viewer, for that file only",async()=>{
  const reveal=vi.fn();HTMLElement.prototype.scrollIntoView=reveal;
  failing({open_video:()=>Promise.reject("No player is installed")});
  await start();
  fireEvent.click(screen.getByText("clip.mp4"));
  fireEvent.click(viewer().getByRole("button",{name:"Open in Windows player"}));
  expect(await viewer().findByText("The video could not open in the Windows player")).toBeTruthy();
  expect(viewer().getByText("No player is installed")).toBeTruthy();
  expect(reveal).toHaveBeenCalledOnce();
  expect(screen.queryByText("The library could not finish this action")).toBeNull();
  fireEvent.keyDown(screen.getByRole("dialog",{name:"File details"}),{key:"ArrowRight"});
  expect(viewer().getAllByText("dog.jpg").length).toBeGreaterThan(0);
  expect(screen.queryByText("No player is installed")).toBeNull();
  fireEvent.keyDown(screen.getByRole("dialog",{name:"File details"}),{key:"ArrowLeft"});
  expect(viewer().getAllByText("clip.mp4").length).toBeGreaterThan(0);
  expect(screen.queryByText("No player is installed")).toBeNull();
});
it("does not carry an editor failure to the next file",async()=>{
  failing({edit_workspace_video_project:()=>Promise.reject("Project is locked")});
  await start();
  fireEvent.click(screen.getByText("clip.mp4"));
  fireEvent.click(viewer().getByRole("button",{name:"Edit"}));
  expect(await viewer().findByText("The editor could not open")).toBeTruthy();
  fireEvent.keyDown(screen.getByRole("dialog",{name:"File details"}),{key:"ArrowRight"});
  expect(viewer().getAllByText("dog.jpg").length).toBeGreaterThan(0);
  expect(screen.queryByText("The editor could not open")).toBeNull();
});
it("names the file in the library when its player fails after the viewer moved on",async()=>{
  let fail!:(reason:string)=>void;
  failing({open_video:()=>new Promise((_,reject)=>{fail=reject;})});
  await start();
  fireEvent.click(screen.getByText("clip.mp4"));
  fireEvent.click(viewer().getByRole("button",{name:"Open in Windows player"}));
  fireEvent.keyDown(screen.getByRole("dialog",{name:"File details"}),{key:"ArrowRight"});
  await act(async()=>{fail("No player is installed");});
  expect(viewer().queryByText(/No player is installed/)).toBeNull();
  expect(screen.getByText("clip.mp4 could not open in the Windows player: No player is installed")).toBeTruthy();
});

const nav=()=>within(screen.getByRole("navigation",{name:"Main navigation"}));
const current=()=>nav().getAllByRole("button").filter(button=>button.getAttribute("aria-current")==="page").map(button=>button.title);
const dates=()=>within(screen.getByRole("group",{name:"Date view"}));
const pressed=()=>dates().getAllByRole("button").filter(button=>button.getAttribute("aria-pressed")==="true").map(button=>button.textContent?.trim());

it("groups the sidebar by task and names each page after its entry",async()=>{
  await start();
  const groups=nav().getAllByRole("group").map(group=>within(group).getAllByRole("button").map(button=>button.title));
  expect(groups).toEqual([["Library","By date","Map"],["Collections","People","Tags"],["Edits"],["Folders & workspaces","Settings"]]);
  for(const name of ["Browse","Organize","Create"])expect(nav().getByRole("group",{name})).toBeTruthy();
  for(const name of ["By date","Map","Collections","People","Tags","Folders & workspaces","Settings"]){
    go(name);expect(screen.getByRole("heading",{level:1}).textContent).toBe(name);expect(current()).toEqual([name]);
  }
});
it("shows months and memories on the By date page and keeps focus on the switch",async()=>{
  await start();
  go("By date");expect(pressed()).toEqual(["Months"]);
  const memories=dates().getByRole("button",{name:"Memories"});memories.focus();fireEvent.click(memories);
  expect(document.activeElement).toBe(memories);expect(pressed()).toEqual(["Memories"]);expect(current()).toEqual(["By date"]);
  expect(screen.getByText("ON THIS DAY")).toBeTruthy();expect(screen.getByRole("heading",{name:"All years"})).toBeTruthy();
  expect(screen.queryByRole("button",{name:/June 2021/})).toBeNull();
  fireEvent.click(dates().getByRole("button",{name:"Months"}));
  expect(screen.getByText("BY CAPTURE DATE")).toBeTruthy();expect(screen.getByRole("button",{name:/June 2021/})).toBeTruthy();
});
it("opens a memory year in the library and returns to memories from By date",async()=>{
  await start();
  go("By date");press("Memories");press(/2023 · 2 items/);
  expect(shown()).toEqual(["dog.jpg","clip.mp4"]);expect(current()).toEqual(["Library"]);
  press("Show all years");expect(shown()).toHaveLength(4);
  go("By date");expect(pressed()).toEqual(["Memories"]);
  press("This month in past years");expect(screen.getByText("Smart collection: This month in past years")).toBeTruthy();
});
