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
  go("Folders");press(/Trips/);
  expect(shown()).toEqual(["beach.jpg"]);
  choose("Media type","photo");
  go("Memories");press(/2023 · 2 items/);
  expect(shown()).toEqual(["dog.jpg","clip.mp4"]);
  expect(screen.queryByText(/^Folder:/)).toBeNull();
});

it("opens a folder without the month chosen before it",async()=>{
  await start();
  go("By date");press(/2021/);
  expect(shown()).toEqual(["beach.jpg","cat.jpg"]);
  go("Folders");press(/Pets/);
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
  go("Folders");press(/Pets/);
  expect(grid().scrollTop).toBe(0);
});
