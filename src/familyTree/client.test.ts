import {afterEach,beforeAll,beforeEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {projectSaveState} from "../projectSession";
import * as userData from "../userData";
import nativeErrors from "../../src-tauri/src/family_tree/error.rs?raw";
import {openFamilyTree} from "./client";
import sample from "./records.sample.json";
// Use the desktop settings path, where saves are queued and awaited.
vi.hoisted(()=>{(window as unknown as Record<string,unknown>).__TAURI_INTERNALS__={};});
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));

type Call={command:string;args:Record<string,string>;resolve:(value:unknown)=>void;reject:(error:unknown)=>void};
let calls:Call[]=[];
const select=(workspace:string)=>userData.saveSetting("openphoto.activeWorkspace",workspace);
const answer=(value:unknown,workspace="one")=>({workspace,value});
const failure=(code:string,workspace="one")=>({workspace,code,message:`Synthetic ${code}`});
const sent=(count:number)=>vi.waitFor(()=>expect(calls).toHaveLength(count));
const dropped={state:"dropped"};

beforeAll(async()=>{vi.mocked(invoke).mockResolvedValueOnce({});await userData.hydrateSettings();});
beforeEach(async()=>{
  calls=[];
  vi.mocked(invoke).mockImplementation((command,args)=>command==="save_user_data"?Promise.resolve():new Promise((resolve,reject)=>{calls.push({command,args:args as Record<string,string>,resolve,reject});}));
  select("one");await userData.flushSettings();vi.mocked(invoke).mockClear();
});
afterEach(()=>{vi.restoreAllMocks();});

it("sends the view's workspace with every command and returns each answer",async()=>{
  const tree=openFamilyTree("one");
  const cases:[()=>Promise<unknown>,string,Record<string,unknown>,unknown][]=[
    [tree.status,"family_tree_status",{},false],
    [tree.create,"family_tree_create",{},null],
    [()=>tree.addDataset("Fictional"),"family_tree_add_dataset",{name:"Fictional"},"dataset-1"],
    [()=>tree.addPerson("dataset-1","Avery"),"family_tree_add_person",{dataset:"dataset-1",name:"Avery"},"person-1"],
    [tree.datasets,"family_tree_datasets",{},[{id:"dataset-1",name:"Fictional"}]],
    [()=>tree.people("dataset-1",{text:"av",offset:200}),"family_tree_people",{dataset:"dataset-1",text:"av",archived:false,offset:200},{total:201,people:[{id:"person-1",name:"Avery"}]}],
    [()=>tree.profile("dataset-1","person-1"),"family_tree_profile",{dataset:"dataset-1",person:"person-1"},sample.profile],
    [()=>tree.graph("dataset-1"),"family_tree_graph",{dataset:"dataset-1"},{people:[{id:"p1",name:"Avery",born:null,died:null}],parents:[],couples:[]}],
    [()=>tree.sources("dataset-1"),"family_tree_sources",{dataset:"dataset-1"},[]],
    [()=>tree.timeline("dataset-1"),"family_tree_timeline",{dataset:"dataset-1",person:null,archived:false,offset:0},sample.timeline],
    [()=>tree.photoPeople("C:\\Pictures","one.jpg"),"family_tree_photo_people",{root:"C:\\Pictures",path:"one.jpg"},[{family:"Example",name:"Avery",dataset:"dataset-1",id:"person-1"}]],
    [()=>tree.portraits("dataset-1",["person-1"]),"family_tree_portraits",{dataset:"dataset-1",people:["person-1"]},[{person:"person-1",photo:{id:"l1",owner:"person-1",folder:"C:\\Pictures",path:"C:\\Pictures\\one.jpg",version:"source-v1:1:2:3:a",state:"available",archived:false,revision:1}}]],
    [()=>tree.places("dataset-1"),"family_tree_places",{dataset:"dataset-1"},sample.places],
    [()=>tree.event("dataset-1","e1"),"family_tree_event",{dataset:"dataset-1",event:"e1"},sample.event],
    [()=>tree.photos("dataset-1",{person:"person-1"},{offset:60}),"family_tree_photos",{dataset:"dataset-1",owner:{person:"person-1"},archived:false,offset:60},{total:61,photos:[{id:"l1",owner:"person-1",folder:"C:\\Pictures",path:"C:\\Pictures\\one.jpg",version:"source-v1:1:2:3:a",state:"changed",archived:false,revision:1}]}],
    [()=>tree.relinkPhotos("dataset-1","C:\\Old\\one.jpg","D:\\New"),"family_tree_relink_photos",{dataset:"dataset-1",file:"C:\\Old\\one.jpg",to:"D:\\New"},{moved:1,not_found:0,kept:0}],
    [()=>tree.linkPhoto("dataset-1",{event:"e1"},"C:\\Pictures\\one.jpg"),"family_tree_link_photo",{dataset:"dataset-1",owner:{event:"e1"},file:"C:\\Pictures\\one.jpg",shown:null},"l1"],
    [()=>tree.linkPhoto("dataset-1",{event:"e1"},"C:\\Pictures\\one.jpg","v1"),"family_tree_link_photo",{dataset:"dataset-1",owner:{event:"e1"},file:"C:\\Pictures\\one.jpg",shown:"v1"},"l1"],
    [()=>tree.preview("C:\\Pictures","C:\\Pictures\\one.jpg","v1"),"family_tree_preview",{folder:"C:\\Pictures",path:"C:\\Pictures\\one.jpg",version:"v1"},{version:"v1",image:"data:image/png;base64,AA=="}],
    [()=>tree.change("dataset-1",{change:"merge",person:"p2",into:"p1"}),"family_tree_change",{dataset:"dataset-1",change:{change:"merge",person:"p2",into:"p1"}},"p1"],
    [()=>tree.backup("Z:\\copy.sqlite"),"family_tree_backup",{destination:"Z:\\copy.sqlite"},null],
    [()=>tree.restore("Z:\\copy.sqlite"),"family_tree_restore",{source:"Z:\\copy.sqlite",reviewed:null},{fingerprint:"a1"}],
    [()=>tree.restore("Z:\\copy.sqlite","a1"),"family_tree_restore",{source:"Z:\\copy.sqlite",reviewed:"a1"},null],
  ];
  for(const [index,[run,command,args,value]] of cases.entries()){
    const reply=run();await sent(index+1);
    expect(calls[index]).toMatchObject({command,args:{workspace:"one",...args}});
    calls[index].resolve(answer(value));
    expect(await reply).toEqual({state:"ok",value});
  }
});

it("serves a view that opens just before the app saves its selection",async()=>{
  const tree=openFamilyTree("two"),reply=tree.status();
  select("two");await sent(1);calls[0].resolve(answer(true,"two"));
  expect(vi.mocked(invoke).mock.calls.map(([command])=>command)).toEqual(["save_user_data","family_tree_status"]);
  expect(await reply).toEqual({state:"ok",value:true});
});

it("drops a late success and a late error after a switch",async()=>{
  const tree=openFamilyTree("one"),success=tree.status(),error=tree.addDataset("Late");
  await sent(2);select("two");
  calls[0].resolve(answer(true));calls[1].reject(failure("busy"));
  expect(await success).toEqual(dropped);expect(await error).toEqual(dropped);
});

it("drops earlier replies after switching away and back, and a new session works",async()=>{
  const old=openFamilyTree("one"),success=old.status(),error=old.create();
  await sent(2);select("two");select("one");
  const fresh=openFamilyTree("one"),current=fresh.status();await sent(3);
  calls[0].resolve(answer(true));calls[1].reject(failure("busy"));calls[2].resolve(answer(false));
  expect(await success).toEqual(dropped);expect(await error).toEqual(dropped);
  expect(await current).toEqual({state:"ok",value:false});
  expect(await old.create()).toEqual(dropped);expect(calls).toHaveLength(3);
});

it("drops replies for a view that closed without a workspace change",async()=>{
  const tree=openFamilyTree("one"),reply=tree.status();await sent(1);
  tree.close();calls[0].resolve(answer(true));
  expect(await reply).toEqual(dropped);
});

it("keeps a session open while other settings or the same selection are saved",async()=>{
  const tree=openFamilyTree("one"),reply=tree.status();await sent(1);
  userData.saveSetting("openphoto.theme","dark");select("one");
  calls[0].resolve(answer(true));
  expect(await reply).toEqual({state:"ok",value:true});
});

it("does not let an older status replace a newer answer",async()=>{
  const tree=openFamilyTree("one"),late=tree.status(),lateError=tree.status(),create=tree.create();
  await sent(3);
  calls[2].resolve(answer(null));expect(await create).toEqual({state:"ok",value:null});
  calls[0].resolve(answer(false));calls[1].reject(failure("busy"));
  expect(await late).toEqual(dropped);expect(await lateError).toEqual(dropped);
});

it("returns both writes to their own callers when they finish out of order",async()=>{
  const tree=openFamilyTree("one"),first=tree.addDataset("First"),second=tree.addDataset("Second");
  await sent(2);
  calls[1].resolve(answer("second-id"));expect(await second).toEqual({state:"ok",value:"second-id"});
  calls[0].resolve(answer("first-id"));expect(await first).toEqual({state:"ok",value:"first-id"});
});

it("drops an answer or error labelled for another workspace",async()=>{
  const tree=openFamilyTree("one"),success=tree.status(),error=tree.create();await sent(2);
  calls[0].resolve(answer(true,"two"));calls[1].reject(failure("no_tree","two"));
  expect(await success).toEqual(dropped);expect(await error).toEqual(dropped);
});

it("keeps every native error code distinct and matches the native list",async()=>{
  const native=nativeErrors.match(/pub enum Code \{([^}]*)\}/)![1];
  const codes=native.split(",").map(name=>name.trim()).filter(Boolean).map(name=>name.replace(/(?!^)[A-Z]/g,letter=>`_${letter}`).toLowerCase());
  expect(codes).toContain("workspace_changed");
  const tree=openFamilyTree("one");
  for(const [index,code] of codes.entries()){
    const reply=tree.create();await sent(index+1);calls[index].reject(failure(code));
    expect(await reply).toEqual({state:"error",error:{code,message:`Synthetic ${code}`}});
  }
});

it("replaces unrecognized rejections and malformed answers without showing their text",async()=>{
  const tree=openFamilyTree("one"),path="Z:\\Private\\tree.sqlite";
  const failed={state:"error",error:{code:"failed",message:"Family Tree could not finish this request."}};
  const rejected=[path,Error(path),{workspace:"one",code:"invented",message:path},null];
  for(const [index,error] of rejected.entries()){
    const reply=tree.create();await sent(index+1);calls[index].reject(error);
    expect(await reply).toEqual(failed);
  }
  for(const [index,value] of [undefined,true,{value:true},answer("yes")].entries()){
    const reply=tree.status();await sent(rejected.length+index+1);calls[rejected.length+index].resolve(value);
    expect(await reply).toEqual(failed);
  }
});

it("waits for the selection to be saved and never sends a request that went stale",async()=>{
  let saved!:()=>void;
  const flush=vi.spyOn(userData,"flushSettings").mockImplementation(()=>new Promise(resolve=>{saved=resolve;}));
  const tree=openFamilyTree("one"),reply=tree.addDataset("Stale");
  // The app queues its save after the view's effects, so the wait starts later.
  expect(flush).not.toHaveBeenCalled();
  await vi.waitFor(()=>expect(flush).toHaveBeenCalledWith(["openphoto.activeWorkspace","openphoto.workspaces"]));
  select("two");saved();
  expect(await reply).toEqual(dropped);expect(calls).toHaveLength(0);
});

it("reports an unsaved selection without sending the request",async()=>{
  vi.spyOn(userData,"flushSettings").mockRejectedValue(Error("Z:\\Private\\user-data.sqlite"));
  expect(await openFamilyTree("one").create()).toMatchObject({state:"error",error:{code:"settings_unsaved",message:expect.not.stringContaining("Private")}});
  expect(calls).toHaveLength(0);
});

it("counts a request as unfinished work until it settles",async()=>{
  const reply=openFamilyTree("one").addDataset("Fictional");await sent(1);
  expect(projectSaveState().pending).toBe(true);
  calls[0].resolve(answer("id"));await reply;
  expect(projectSaveState().pending).toBe(false);
});
