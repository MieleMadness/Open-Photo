import {cleanup,fireEvent,render,screen,waitFor,within} from "@testing-library/react";
import {useState} from "react";
import {afterEach,expect,it,vi} from "vitest";
import {fakeTree} from "./fakeTree";
import {FamilyTreeView} from "./FamilyTreeView";
import type {Graph} from "./records";

afterEach(cleanup);
const person=(id:string,name:string,born:string|null=null)=>({id,name,born:born?{qualifier:"about" as const,start:born}:null,died:null});
const graph:Graph={
  people:[person("a","Avery Example","1920"),person("p","Pat Example","1890"),person("q","Quinn Example"),person("c","Casey Example"),person("d","Drew Example"),person("s","Sam Example")],
  parents:[{parent:"p",child:"a",kind:"biological",certainty:"certain"},{parent:"q",child:"a",kind:"adoptive",certainty:"certain"},{parent:"a",child:"c",kind:"biological",certainty:"certain"},{parent:"a",child:"d",kind:"biological",certainty:"certain"}],
  couples:[{people:["a","s"],kind:"marriage",ended:false}],
};
function Shown({onOpen=()=>{}}:{onOpen?:(person:string)=>void}){
  const [focus,setFocus]=useState("a");
  return <FamilyTreeView graph={graph} focus={focus} onFocus={setFocus} onOpen={onOpen}/>;
}
const card=(name:RegExp)=>screen.getByRole("button",{name});
const names=()=>within(screen.getByRole("group",{name:/^Relatives of/})).getAllByRole("button").map(button=>button.getAttribute("aria-label")!.split(" ")[0]).sort();

it("describes each person, their dates and their place in the tree",()=>{
  render(<Shown/>);
  expect(card(/^Avery Example, born about 1920, chosen person$/).getAttribute("aria-current")).toBe("true");
  expect(card(/^Pat Example, born about 1890, 1 generation above$/)).toBeTruthy();
  expect(card(/^Quinn Example, adoptive link, 1 generation above$/)).toBeTruthy();
  expect(card(/^Sam Example, partner$/)).toBeTruthy();
  expect(card(/^Casey Example, 1 generation below$/)).toBeTruthy();
});

it("redraws around another person, keeps the keyboard there and opens a profile",()=>{
  const onOpen=vi.fn();render(<Shown onOpen={onOpen}/>);
  fireEvent.click(card(/^Pat/));
  expect(names()).toEqual(["Avery","Casey","Drew","Pat","Sam"]);
  expect(document.activeElement).toBe(card(/^Pat.*chosen person$/));expect(onOpen).not.toHaveBeenCalled();
  fireEvent.click(card(/^Pat/));expect(onOpen).toHaveBeenCalledWith("p");
});

it("moves between relatives with the arrow keys through one Tab stop",()=>{
  render(<Shown/>);
  const press=(key:string)=>fireEvent.keyDown(document.activeElement!,{key});
  card(/^Avery/).focus();
  press("ArrowDown");expect(document.activeElement).toBe(card(/^Casey/));
  press("ArrowRight");expect(document.activeElement).toBe(card(/^Drew/));
  press("ArrowRight");expect(document.activeElement).toBe(card(/^Drew/));
  press("ArrowUp");expect(document.activeElement).toBe(card(/^Avery/));
  press("ArrowUp");expect(document.activeElement).toBe(card(/^Pat/));
  expect(screen.getAllByRole("button").filter(button=>button.hasAttribute("data-card")&&button.tabIndex===0)).toEqual([card(/^Pat/)]);
  press("Home");expect(document.activeElement).toBe(card(/^Avery/));
});

it("changes generations, the biological filter and the zoom",()=>{
  render(<Shown/>);
  fireEvent.click(screen.getByLabelText("Biological only"));expect(names()).not.toContain("Quinn");
  fireEvent.click(card(/^Pat/));
  fireEvent.change(screen.getByLabelText("Generations"),{target:{value:"1"}});
  expect(names()).toEqual(["Avery","Pat","Sam"]);expect(card(/^Avery.*has more relatives$/)).toBeTruthy();
  const zoom=screen.getByLabelText("Zoom");
  fireEvent.click(screen.getByRole("button",{name:"Zoom in"}));expect(zoom.textContent).toBe("125%");
  fireEvent.keyDown(card(/^Pat/),{key:"-"});expect(zoom.textContent).toBe("100%");
  for(let count=0;count<12;count++)fireEvent.click(screen.getByRole("button",{name:"Zoom out"}));
  expect(zoom.textContent).toBe("20%");expect(screen.getByRole<HTMLButtonElement>("button",{name:"Zoom out"}).disabled).toBe(true);
  fireEvent.click(screen.getByRole("button",{name:"Back to Pat Example"}));expect(zoom.textContent).toBe("100%");
});

it("says when the chosen person is not in the tree",()=>{
  render(<FamilyTreeView graph={graph} focus="gone" onFocus={()=>{}} onOpen={()=>{}}/>);
  expect(screen.getByRole("status").textContent).toContain("This person is not in the tree.");
});

it("shows a portrait only while its file still matches, and keeps the initials",async()=>{
  const photo=(state:"available"|"changed")=>({id:"l",owner:"a",folder:"C:\\Pictures",path:"C:\\Pictures\\one.jpg",version:"source-v1:1:2:3:a",state,archived:false,revision:1});
  const loadPortraits=vi.fn(async()=>new Map([["a",photo("available")],["p",photo("changed")]]));
  const session=fakeTree().session("one"),preview=vi.spyOn(session,"preview"),view=(load:()=>Promise<ReadonlyMap<string,ReturnType<typeof photo>>|undefined>)=><FamilyTreeView graph={graph} focus="a" onFocus={()=>{}} onOpen={()=>{}} session={session} loadPortraits={load}/>;
  const shown=render(view(loadPortraits));
  await waitFor(()=>expect(card(/^Avery Example/).querySelector("img")).toBeTruthy());
  // The page's own preview is asked for exactly the confirmed content.
  expect(preview.mock.calls).toEqual([["C:\\Pictures","C:\\Pictures\\one.jpg","source-v1:1:2:3:a"]]);
  expect(card(/^Avery Example/).textContent).toContain("AE");expect(card(/^Pat Example/).querySelector("img,.photo-fallback")).toBeNull();
  expect(loadPortraits.mock.calls).toEqual([[expect.arrayContaining(["a","p","q","c","d","s"])]]);
  // An answer that was withheld, for example after a folder was excluded, leaves no portrait.
  shown.rerender(view(async()=>undefined));
  await waitFor(()=>expect(card(/^Avery Example/).querySelector("img,.photo-fallback")).toBeNull());
});
