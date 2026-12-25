import {act,cleanup,fireEvent,render,screen} from "@testing-library/react";
import {afterEach,expect,it,vi} from "vitest";
import {FamilyTreeView} from "./FamilyTreeView";
import {CARD,indexFamily,layoutTree} from "./layout";
import {nameLines,SHEET,sheets} from "./PrintChart";
import type {Graph} from "./records";

afterEach(()=>{cleanup();vi.restoreAllMocks();vi.unstubAllGlobals();});
const family=(children:number):Graph=>({
  people:["a",...Array.from({length:children},(_,index)=>`c${index}`)].map(id=>({id,name:`Person ${id}`,born:null,died:null})),
  parents:Array.from({length:children},(_,index)=>({parent:"a",child:`c${index}`,kind:"biological" as const,certainty:"certain" as const})),couples:[],
});
const layout=(children:number)=>layoutTree(indexFamily(family(children)),"a",{generations:2})!;

it("keeps a readable tree on one sheet and spreads a wide one over several",()=>{
  expect(sheets(layout(2))).toEqual([expect.objectContaining({scale:1})]);
  const wide=layout(60),pages=sheets(wide);
  expect(pages.length).toBeGreaterThan(5);
  for(const page of pages){
    expect(page.width*page.scale).toBeLessThanOrEqual(SHEET.width+1e-6);expect(page.height*page.scale).toBeLessThanOrEqual(SHEET.height+1e-6);
    // No sheet is empty.
    expect(wide.cards.some(card=>card.x<=page.x+page.width&&card.x+CARD.width>=page.x&&card.y<=page.y+page.height&&card.y+CARD.height>=page.y)).toBe(true);
  }
  // Every corner of every card is on a sheet.
  for(const card of wide.cards)for(const x of [card.x,card.x+CARD.width])for(const y of [card.y,card.y+CARD.height])
    expect(pages.some(page=>x>=page.x&&x<=page.x+page.width&&y>=page.y&&y<=page.y+page.height)).toBe(true);
});

it("wraps long names and marks one that is cut",()=>{
  expect(nameLines("Avery Example")).toEqual(["Avery Example"]);
  expect(nameLines("Avery Alexandria Montgomery-Example")).toEqual(["Avery Alexandria","Montgomery-Example"]);
  const cut=nameLines("Avery Alexandria Bartholomew Montgomery Example of the Harbor");
  expect(cut).toHaveLength(2);expect(cut[1].endsWith("…")).toBe(true);
  expect(nameLines("例".repeat(15))).toEqual(["例".repeat(11),"例".repeat(4)]);
});

it("draws every shown person, prints once and leaves nothing behind",()=>{
  vi.useFakeTimers();
  const print=vi.fn();vi.stubGlobal("print",print);document.title="Open-Photo";
  render(<FamilyTreeView graph={family(3)} focus="a" onFocus={()=>{}} onOpen={()=>{}}/>);
  fireEvent.click(screen.getByRole("button",{name:"Print this tree"}));
  act(()=>{vi.runAllTimers();});vi.useRealTimers();
  expect(print).toHaveBeenCalledTimes(1);expect(document.title).toBe("Family tree of Person a");
  const sheet=document.querySelector(".family-print")!;
  expect([...sheet.querySelectorAll("text[data-name]")].map(item=>item.textContent).sort()).toEqual(["Person a","Person c0","Person c1","Person c2"]);
  expect(sheet.querySelectorAll("path")).toHaveLength(3);
  act(()=>{window.dispatchEvent(new Event("afterprint"));});
  expect(document.querySelector(".family-print")).toBeNull();expect(document.title).toBe("Open-Photo");
});
