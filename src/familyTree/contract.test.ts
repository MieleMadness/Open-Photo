import {beforeEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import commandSource from "../../src-tauri/src/family_tree/commands.rs?raw";
import handlerSource from "../../src-tauri/src/family_tree/command_tests.rs?raw";
import {saveSetting} from "../userData";
import {openFamilyTree,type FamilyTreeSession} from "./client";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));

/** Each native command with its arguments, as Tauri expects them from a view. Tauri adds the app handle itself. */
const native=new Map([...commandSource.matchAll(/#\[tauri::command\]\s*pub async fn (\w+)\(([^)]*)\)/g)].map(([,name,list])=>
  [name,new Map(list.split(",").map(item=>item.trim()).filter(item=>item&&!item.endsWith("tauri::AppHandle")).map(item=>{
    const [key,type]=item.split(/:\s+/);
    return [key.replace(/_(\w)/g,(_,letter:string)=>letter.toUpperCase()),type] as const;
  }))] as const));
const text=(value:unknown)=>typeof value==="string",whole=(value:unknown)=>Number.isSafeInteger(value)&&(value as number)>=0;
const FITS:Record<string,(value:unknown)=>boolean>={
  "String":text,"Option<String>":value=>value===null||text(value),"bool":value=>typeof value==="boolean","usize":whole,
  "Vec<String>":value=>Array.isArray(value)&&value.every(text),
  // Their fields are compared with the native records in records.test.ts.
  "Owner":value=>JSON.stringify(value)==='{"person":"p"}',"Change":value=>(value as {change?:unknown}).change==="merge",
};
type Method=Exclude<keyof FamilyTreeSession,"workspaceId"|"close">;
const calls:{[K in Method]:Parameters<FamilyTreeSession[K]>[]}={
  status:[[]],create:[[]],addDataset:[["Example"]],addPerson:[["d","Avery"]],datasets:[[]],
  people:[["d"],["d",{text:"a",archived:true,offset:200}]],profile:[["d","p"]],graph:[["d"]],sources:[["d"]],
  timeline:[["d"],["d",{person:"p",archived:true,offset:200}]],places:[["d"]],event:[["d","e"]],
  photos:[["d",{person:"p"}],["d",{person:"p"},{archived:true,offset:60}]],photoPeople:[["C:\\Pictures","one.jpg"]],portraits:[["d",["p"]]],
  preview:[["C:\\Pictures","C:\\Pictures\\one.jpg"],["C:\\Pictures","C:\\Pictures\\one.jpg","v"]],
  linkPhoto:[["d",{person:"p"},"C:\\Pictures\\one.jpg"],["d",{person:"p"},"C:\\Pictures\\one.jpg","v"]],relinkPhotos:[["d","C:\\Old\\one.jpg","C:\\New"]],change:[["d",{change:"merge",person:"p",into:"q"}]],
  previewGedcom:[["C:\\one.ged"]],importGedcom:[["C:\\one.ged","f","Example"]],exportGedcom:[["d","C:\\one.ged",true]],
  backup:[["C:\\one.sqlite"]],restore:[["C:\\one.sqlite"],["C:\\one.sqlite","f"]],
};

beforeEach(()=>{vi.mocked(invoke).mockReset().mockRejectedValue(null);saveSetting("openphoto.activeWorkspace","one");});

it("reads every native command, and all of them are ready to be registered",()=>{
  // A command written in another way would otherwise be missed below.
  expect(native.size).toBe(commandSource.split("#[tauri::command]").length-1);
  const listed=[...handlerSource.matchAll(/super::commands::(family_tree_\w+)/g)].map(([,name])=>name);
  expect(listed.sort()).toEqual([...native.keys()].sort());
});

it("sends each native command exactly the arguments it takes",async()=>{
  const tree=openFamilyTree("one"),used=new Set<string>();
  expect(Object.keys(calls).sort()).toEqual(Object.keys(tree).filter(key=>key!=="workspaceId"&&key!=="close").sort());
  for(const [method,variants] of Object.entries(calls))for(const args of variants){
    await (tree[method as Method] as (...args:unknown[])=>Promise<unknown>)(...args);
    const [command,sent]=vi.mocked(invoke).mock.lastCall as [string,Record<string,unknown>],takes=native.get(command);
    expect(takes,`${method} calls ${command}`).toBeDefined();used.add(command);
    expect(Object.keys(sent).sort(),method).toEqual([...takes!.keys()].sort());
    for(const [key,type] of takes!)expect(FITS[type]?.(sent[key]),`${command} ${key}: ${type}`).toBe(true);
    expect(sent.workspace).toBe("one");
  }
  // A command without a caller has no interface test at all.
  expect([...used].sort()).toEqual([...native.keys()].sort());
});
