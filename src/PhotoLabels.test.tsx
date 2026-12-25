import {act,cleanup,render,screen} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {PhotoLabels} from "./PhotoLabels";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
const view=(path="a.jpg",options:{people?:boolean;refresh?:number}={})=><dl><PhotoLabels root="C:/R" path={path} workspace="home" people={options.people??true} refresh={options.refresh??0}/></dl>;
const rows=()=>[...document.querySelectorAll("dt")].map(term=>[term.textContent,term.nextElementSibling!.textContent]);
beforeEach(()=>{vi.mocked(invoke).mockImplementation(async(command,args)=>{const input=args as {paths:string[];path:string};
  return command==="read_managed_tags"?[{path:input.paths[0],tags:["Places/Florida","Trips"]}]:["Ann","Ben"];});});
afterEach(()=>{cleanup();vi.resetAllMocks();});

it("lists the tags and named people of the open file",async()=>{
  render(view());await screen.findByText("Tags");
  expect(rows()).toEqual([["Tags","Places/Florida, Trips"],["People","Ann, Ben"]]);
  expect(invoke).toHaveBeenCalledWith("read_managed_tags",{root:"C:/R",paths:["a.jpg"]});
  expect(invoke).toHaveBeenCalledWith("ai_photo_people",{root:"C:/R",path:"a.jpg",workspaceId:"home"});
});
it("does not ask for people while Local AI is off, and shows no empty rows",async()=>{
  vi.mocked(invoke).mockResolvedValue([]);render(view("a.jpg",{people:false}));await act(async()=>{});
  expect(rows()).toEqual([]);expect(vi.mocked(invoke).mock.calls.map(call=>call[0])).toEqual(["read_managed_tags"]);
});
it("keeps one result when the other cannot be read",async()=>{
  vi.mocked(invoke).mockImplementation(async command=>{if(command==="read_managed_tags")return [{path:"a.jpg",tags:["Trips"]}];throw Error("busy");});
  render(view());await screen.findByText("Tags");expect(rows()).toEqual([["Tags","Trips"],["People","Could not be read"]]);
});
it("never shows a previous file's labels or a late answer",async()=>{
  const waiting:Record<string,(value:unknown)=>void>={};
  vi.mocked(invoke).mockImplementation((command,args)=>command==="read_managed_tags"?new Promise(resolve=>{const path=(args as {paths:string[]}).paths[0];waiting[path]=tag=>resolve([{path,tags:[tag]}]);}):Promise.resolve([]));
  const {rerender}=render(view("a.jpg"));rerender(view("b.jpg"));
  await act(async()=>waiting["a.jpg"]("from a"));expect(rows()).toEqual([]);
  await act(async()=>waiting["b.jpg"]("from b"));expect(rows()).toEqual([["Tags","from b"]]);
  rerender(view("c.jpg"));expect(rows()).toEqual([]);
});
it("reads again after tags change",async()=>{
  const {rerender}=render(view());await screen.findByText("Tags");
  vi.mocked(invoke).mockImplementation(async command=>command==="read_managed_tags"?[{path:"a.jpg",tags:["New"]}]:["Anna"]);
  rerender(view("a.jpg",{refresh:1}));await screen.findByText("New");expect(rows()).toEqual([["Tags","New"],["People","Anna"]]);
});
