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

const ROOT="C:\\Home";
const photos=Array.from({length:80},(_,index)=>({path:`${ROOT}\\photo-${index}.jpg`,name:`photo-${index}.jpg`,extension:"jpg",bytes:100,modified_unix:1}));
const face=(index:number)=>({root:ROOT,path:photos[index].path,face_index:0,x:1,y:1,width:1,height:1,score:.9});
const models=["faces","face_embedder"].map(kind=>({kind,installed:true,compatible:true,bytes:1,sha256:null,expected_sha256:""}));
type Group={id:string;name:string;members:ReturnType<typeof face>[]};
let groups:Group[]=[];

beforeEach(()=>{
  groups=[{id:"one",name:"Ann",members:photos.map((_,index)=>face(index))},{id:"two",name:"",members:[face(3)]}];
  localStorage.clear();
  localStorage.setItem("openphoto.workspaces",JSON.stringify([{id:"home",name:"Home",root:ROOT,roots:[ROOT]}]));
  localStorage.setItem("openphoto.activeWorkspace","home");
  localStorage.setItem("openphoto.ai.optin","true");
  vi.stubGlobal("matchMedia",()=>({matches:false,addEventListener:()=>{},removeEventListener:()=>{}}));
  vi.mocked(invoke).mockImplementation(async(command,args)=>{
    if(command==="saved_library")return {photos,scanned_files:photos.length,truncated:false,incomplete:false,errors:[]};
    if(command==="preview_image")return "data:image/png;base64,preview";
    if(command==="ai_model_status")return models;
    if(command==="ai_runtime_status")return {directml_compiled:true,directml_available:false,cpu_fallback:true,automatic_policy:"CPU fallback"};
    if(command==="ai_people_groups")return groups;
    if(command==="ai_face_index_status")return {faces:81,indexed_images:80};
    if(command==="ai_name_person"){const {id,name}=args as {id:string;name:string};groups=groups.map(group=>group.id===id?{...group,name}:group);return undefined;}
    if(command==="search_workspace_evidence"){
      const wanted=(args as {request:{personQuery:string}}).request.personQuery;
      const evidence=groups.filter(group=>group.name&&group.name.toLowerCase().includes(wanted)).flatMap(group=>group.members.slice(0,1).map(member=>({root:ROOT,path:member.path,modified_unix:1,kind:"person",text:group.name,score:1,timestamp_seconds:null})));
      return {evidence,warnings:[],cancelled:false};
    }
    return [];
  });
});
afterEach(async()=>{cleanup();await act(async()=>{});vi.resetAllMocks();vi.restoreAllMocks();vi.unstubAllGlobals();});

const go=(name:string)=>fireEvent.click(within(screen.getByRole("navigation",{name:"Main navigation"})).getByRole("button",{name}));
const card=async(name:string)=>(await screen.findByRole("heading",{name})).closest<HTMLElement>(".settings-card")!;
const faces=(element:HTMLElement)=>within(element).getAllByRole("button",{name:/face confidence/});
async function start(){render(<App/>);await screen.findByText("photo-0.jpg");}

it("opens every face in a large group",async()=>{
  await start();go("People");
  const ann=await card("Ann");
  expect(faces(ann)).toHaveLength(12);
  expect(within(ann).getByText("Showing 12 of 80 faces.")).toBeTruthy();
  const more=()=>within(ann).queryByRole("button",{name:"Show more faces"});
  fireEvent.click(more()!);expect(faces(ann)).toHaveLength(60);
  fireEvent.click(more()!);expect(faces(ann)).toHaveLength(80);
  expect(more()).toBeNull();
  // The button has gone, so keyboard focus moves to the first newly listed face.
  expect(document.activeElement).toBe(faces(ann)[60]);
});

it("tells assistive technology which person each naming button is for",async()=>{
  await start();go("People");await card("Ann");
  expect(screen.getByRole("button",{name:"Name person",description:"Ann"})).toBeTruthy();
  expect(screen.getByRole("button",{name:"Name person",description:"Suggested person 2"})).toBeTruthy();
});

it("points to the available action when Local AI is on but nobody is grouped",async()=>{
  groups=[];await start();go("People");
  await screen.findByRole("heading",{name:"No suggested people groups yet"});
  expect(screen.queryByText(/Turn on Local AI/)).toBeNull();
});

it("updates an open person search after that person is renamed",async()=>{
  await start();
  fireEvent.change(screen.getByLabelText("Search library"),{target:{value:"person:ann"}});
  await screen.findByText("1 matching item");
  go("People");
  fireEvent.click(within(await card("Ann")).getByRole("button",{name:"Name person"}));
  // Leave time for the group refresh to finish so only the rename can change the search.
  await act(async()=>{await new Promise(resolve=>setTimeout(resolve,600));});
  fireEvent.change(screen.getByLabelText("Person name (leave blank to remove)"),{target:{value:"Beth"}});
  fireEvent.click(screen.getByRole("button",{name:"Save name"}));
  await screen.findByRole("heading",{name:"Beth"});
  go("Library");
  await waitFor(()=>expect(screen.getByText("0 matching items")).toBeTruthy(),{timeout:2000});
});

it("asks before removing a manual collection and names each removal",async()=>{
  localStorage.setItem("openphoto.collections",JSON.stringify([{id:"best",workspaceId:"home",name:"Best",paths:[photos[0].path]}]));
  const confirm=vi.spyOn(window,"confirm").mockReturnValue(false);
  await start();go("Collections");
  const remove=screen.getByRole("button",{name:"Remove",description:"Remove Best without deleting media"});
  fireEvent.click(remove);
  expect(confirm).toHaveBeenCalledWith(expect.stringContaining("Best"));
  expect(screen.getByRole("button",{name:/Best/})).toBeTruthy();
  confirm.mockReturnValue(true);fireEvent.click(remove);
  expect(screen.queryByRole("button",{name:/Best/})).toBeNull();
});

const nav=(name:string)=>within(screen.getByRole("dialog",{name:"File details"})).getByRole("button",{name}) as HTMLButtonElement;
const title=()=>screen.getByRole("dialog",{name:"File details"}).querySelector(".file-summary strong")!.textContent;

it("shows only this person's photos, also without a name or when another name contains it",async()=>{
  groups=[{id:"one",name:"Ann",members:[face(3),face(5)]},{id:"two",name:"Anna",members:[face(7)]},{id:"three",name:"",members:[face(9),{...face(9),face_index:1}]}];
  await start();go("People");
  fireEvent.click(within(await card("Ann")).getByRole("button",{name:"Show photos"}));
  expect(screen.getByText("Person: Ann")).toBeTruthy();expect(screen.getByText("2 items")).toBeTruthy();
  expect(screen.queryByText("photo-7.jpg")).toBeNull();
  go("People");const unnamed=await card("Suggested person 3");
  expect(within(unnamed).getByText("2 faces in 1 photo.")).toBeTruthy();
  fireEvent.click(within(unnamed).getByRole("button",{name:"Show photos"}));
  expect(screen.getByText("photo-9.jpg")).toBeTruthy();expect(screen.queryByText("photo-3.jpg")).toBeNull();
  fireEvent.click(screen.getByRole("button",{name:"Show all media"}));
  expect(screen.getByText("80 items")).toBeTruthy();expect(screen.queryByText(/^Person:/)).toBeNull();
});

it("moves through the person's photos in the viewer, then through the library again",async()=>{
  groups=[{id:"one",name:"Ann",members:[face(3),face(40),face(5)]}];
  await start();go("People");
  fireEvent.click(faces(await card("Ann"))[0]);expect(title()).toBe("photo-3.jpg");
  expect(nav("Previous item").disabled).toBe(true);
  fireEvent.click(nav("Next item"));expect(title()).toBe("photo-40.jpg");
  fireEvent.click(nav("Next item"));expect(title()).toBe("photo-5.jpg");expect(nav("Next item").disabled).toBe(true);
  fireEvent.keyDown(screen.getByRole("dialog",{name:"File details"}),{key:"Escape"});
  await waitFor(()=>expect(screen.queryByRole("dialog",{name:"File details"})).toBeNull());
  go("Library");fireEvent.click(screen.getByText("photo-0.jpg"));
  fireEvent.click(nav("Next item"));expect(title()).not.toBe("photo-40.jpg");expect(nav("Next item").disabled).toBe(false);
});

it("drops the person view when Local AI is turned off",async()=>{
  await start();go("People");fireEvent.click(within(await card("Suggested person 2")).getByRole("button",{name:"Show photos"}));
  expect(screen.getByText("1 item")).toBeTruthy();
  go("Settings");fireEvent.click(screen.getByRole("switch",{name:/Local AI/i}));go("Library");
  expect(screen.queryByText(/^Person:/)).toBeNull();expect(screen.getByText("80 items")).toBeTruthy();
});

it("shows a photo's tags and named people in File Details, without the names while Local AI is off",async()=>{
  const native=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(command,args)=>command==="read_managed_tags"?[{path:photos[0].path,tags:["Trips"]}]:command==="ai_photo_people"?["Ann"]:native(command,args));
  await start();fireEvent.click(screen.getByText("photo-0.jpg"));
  const row=(name:string)=>within(screen.getByRole("dialog",{name:"File details"})).queryByText(name,{selector:"dt"})?.nextElementSibling?.textContent;
  await waitFor(()=>expect(row("Tags")).toBe("Trips"));expect(row("People")).toBe("Ann");
  cleanup();localStorage.setItem("openphoto.ai.optin","false");vi.mocked(invoke).mockClear();
  await start();fireEvent.click(screen.getByText("photo-0.jpg"));
  await waitFor(()=>expect(row("Tags")).toBe("Trips"));expect(row("People")).toBeUndefined();
  expect(vi.mocked(invoke).mock.calls.some(call=>call[0]==="ai_photo_people")).toBe(false);
});
