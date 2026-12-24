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
// One column in jsdom: 180px tiles, a 58px caption and an 18px gap.
const ROW=256;
/** Forty items, newest first by number. Names run the other way. Every tenth is a video. */
const files=(root:string)=>Array.from({length:40},(_,index)=>{
  const extension=index%10===5?"mp4":"jpg",name=`${root===HOME?"home":"work"}-${String(99-index)}.${extension}`;
  return {path:`${root}\\${index<20?"First":"Second"}\\${name}`,name,extension,bytes:100+index,modified_unix:0,
    capture_local:`${2023-Math.floor(index/20)}-06-15T12:${String(59-index).padStart(2,"0")}:00`};
});
const nameAt=(index:number)=>files(HOME)[index].name;
let libraries:Record<string,ReturnType<typeof files>>;

beforeEach(()=>{
  libraries={[HOME]:files(HOME),[WORK]:files(WORK)};
  vi.spyOn(HTMLMediaElement.prototype,"pause").mockImplementation(()=>{});vi.spyOn(HTMLMediaElement.prototype,"load").mockImplementation(()=>{});
  localStorage.clear();
  localStorage.setItem("openphoto.workspaces",JSON.stringify([
    {id:"home",name:"Home",root:HOME,roots:[HOME]},{id:"work",name:"Work",root:WORK,roots:[WORK]},
  ]));
  localStorage.setItem("openphoto.activeWorkspace","home");
  localStorage.setItem("openphoto.collections",JSON.stringify([{id:"best",workspaceId:"home",name:"Best",paths:[libraries[HOME][2].path]}]));
  localStorage.setItem("openphoto.smartRules",JSON.stringify([{id:"big",workspaceId:"home",name:"Any photo",minRating:0,type:"photo",minMB:0}]));
  localStorage.setItem("openphoto.ratings",JSON.stringify(Object.fromEntries([30,3,17].map(index=>[libraries[HOME][index].path,5]))));
  vi.stubGlobal("matchMedia",()=>({matches:false,addEventListener:()=>{},removeEventListener:()=>{}}));
  vi.mocked(invoke).mockImplementation(async(command,args)=>{
    const photos=libraries[(args as {root:string}|undefined)?.root||""];
    const scan={photos,scanned_files:photos?.length,truncated:false,incomplete:false,errors:[]};
    if(command==="saved_library")return scan;
    if(command==="scan_indexed_with_changes")return {scan,changes:{added:0,updated:0,unchanged:0,removed:0,incomplete:false}};
    if(command==="xmp_review_page")return {items:[],next_before:null};
    if(command==="read_managed_tags")return [{path:libraries[HOME][1].path,tags:["Trips"]}];
    if(command==="preview_image"||command==="video_poster")return "data:image/png;base64,preview";
    if(command==="ai_runtime_status")return {directml_compiled:true,directml_available:false,cpu_fallback:true,automatic_policy:"CPU fallback"};
    return [];
  });
});
afterEach(async()=>{cleanup();await act(async()=>{});vi.resetAllMocks();vi.restoreAllMocks();vi.unstubAllGlobals();});

const grid=()=>document.querySelector<HTMLElement>(".photo-grid,.file-list")!;
const go=(name:string)=>fireEvent.click(within(screen.getByRole("navigation",{name:"Main navigation"})).getByRole("button",{name}));
const press=(name:string|RegExp)=>fireEvent.click(screen.getByRole("button",{name}));
const choose=(label:string,value:string)=>fireEvent.change(screen.getByLabelText(label),{target:{value}});
const scrollTo=(top:number)=>{grid().scrollTop=top;fireEvent.scroll(grid());};
const sort=()=>(screen.getByLabelText("Sort media") as HTMLSelectElement).value;
const names=()=>[...document.querySelectorAll(".tile-name")].map(item=>item.textContent);
async function start(){render(<App/>);await screen.findByText(nameAt(0));}
/** Item 12 is at the top, 40px into its row. */
async function startAtItem12(){await start();scrollTo(12*ROW+40);}

const filters:[string,()=>void|Promise<unknown>,()=>void][]=[
  ["month",()=>{go("By date");press(/2022/);},()=>press("Show all months")],
  ["year",()=>{go("By date");press("Memories");press(/2022 · 20 items/);},()=>press("Show all years")],
  ["folder",()=>{go("Folders & workspaces");press(/Second/);},()=>press("Show all folders")],
  ["tag",async()=>{go("Tags");fireEvent.click(await screen.findByRole("button",{name:/Trips/}));},()=>press("Show all tags")],
  ["collection",()=>{go("Collections");press(/Best/);},()=>press("Show all media")],
  ["rule",()=>{go("Collections");press(/Any photo/);},()=>press("Show all media")],
  ["search",()=>choose("Search library","home-70"),()=>press("Clear search")],
  ["person",()=>choose("Search library",'person:"Alex"'),()=>press("Clear search")],
  ["media type",()=>choose("Media type","video"),()=>choose("Media type","all")],
];
it.each(filters)("returns to the same place after clearing a %s filter",async(_,apply,clear)=>{
  await startAtItem12();
  await apply();
  expect(grid().scrollTop).toBe(0);
  scrollTo(90);clear();
  expect(grid().scrollTop).toBe(12*ROW+40);
  expect(screen.getByText(nameAt(12))).toBeTruthy();
});
it("keeps the first place through a chain of filters",async()=>{
  await startAtItem12();
  go("By date");press(/2022/);scrollTo(500);
  choose("Media type","video");
  go("Folders & workspaces");press(/First/);scrollTo(300);
  choose("Search library","home");
  press("Show all folders");
  expect(grid().scrollTop).toBe(0);
  press("Clear search");
  expect(grid().scrollTop).toBe(12*ROW+40);
});
it("starts from the new place when the library was scrolled between filters",async()=>{
  await startAtItem12();
  choose("Media type","video");choose("Media type","all");
  scrollTo(20*ROW);
  choose("Media type","photo");choose("Media type","all");
  expect(grid().scrollTop).toBe(20*ROW);
});
it("uses the next item when Sync removed the one at the top",async()=>{
  await startAtItem12();
  choose("Media type","photo");
  libraries[HOME]=libraries[HOME].filter((_,index)=>index!==12&&index!==3);
  press("Sync");
  await waitFor(()=>expect(screen.getByText("38 media files",{exact:false})).toBeTruthy());
  choose("Media type","all");
  // Item 13 follows it and is now two places earlier.
  expect(grid().scrollTop).toBe(11*ROW);
  expect(screen.getByText(nameAt(13))).toBeTruthy();
});
it("finds the item again after the sort, thumbnail size or view changed",async()=>{
  await start();scrollTo(12*ROW);
  choose("Media type","photo");choose("Sort media","oldest");choose("Media type","all");
  expect(grid().scrollTop).toBe(27*ROW);
  choose("Media type","photo");choose("Thumbnail size","240");choose("Media type","all");
  expect(grid().scrollTop).toBe(27*(240+76));
  choose("Media type","photo");press("List view");choose("Media type","all");
  expect(grid().scrollTop).toBe(27*64);
});
it("does not carry a place to another workspace",async()=>{
  await startAtItem12();
  choose("Media type","video");
  choose("Active workspace","work");
  await screen.findByText("work-99.jpg");
  expect(grid().scrollTop).toBe(0);
  choose("Media type","video");choose("Media type","all");
  expect(grid().scrollTop).toBe(0);
});
it("keeps the place after leaving a filtered library and after clearing it",async()=>{
  await startAtItem12();
  choose("Media type","photo");scrollTo(90);
  go("People");go("Library");
  expect(grid().scrollTop).toBe(90);
  choose("Media type","all");
  go("People");go("Library");
  expect(grid().scrollTop).toBe(12*ROW+40);
});

it("keeps the browsing order for a search that only filters",async()=>{
  await start();
  choose("Search library","rating:5");
  expect(sort()).toBe("newest");
  await waitFor(()=>expect(names()).toEqual([3,17,30].map(nameAt)));
  expect((screen.getByRole("option",{name:"Relevance"}) as HTMLOptionElement).disabled).toBe(true);
  choose("Sort media","oldest");
  choose("Search library","is:favorite");
  expect(sort()).toBe("oldest");
  await waitFor(()=>expect(names()).toEqual([30,17,3].map(nameAt)));
});
it("uses relevance once a search has words, and the browsing order again without them",async()=>{
  await start();
  choose("Sort media","name");
  choose("Search library","rating:5");expect(sort()).toBe("name");
  choose("Search library","rating:5 home");expect(sort()).toBe("relevance");
  choose("Search library","rating:5");expect(sort()).toBe("name");
  choose("Search library","home");expect(sort()).toBe("relevance");
  choose("Search library","");expect(sort()).toBe("name");
});
it("keeps a sort chosen during the search",async()=>{
  await start();
  choose("Search library","rating:5");choose("Sort media","oldest");
  choose("Search library","rating:5 home");expect(sort()).toBe("oldest");
  choose("Sort media","relevance");
  choose("Search library","rating:5");expect(sort()).toBe("newest");
  choose("Search library","rating:5 home");expect(sort()).toBe("relevance");
  choose("Sort media","smallest");
  choose("Search library","home");expect(sort()).toBe("smallest");
});
