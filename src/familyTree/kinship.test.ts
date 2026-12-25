import {expect,it} from "vitest";
import {kinship,kinshipText,relationName} from "./kinship";
import {indexFamily} from "./layout";
import type {Certainty,ParentKind} from "./records";

const family=(links:string,couples="")=>{
  const parents=links.split(" ").filter(Boolean).map(text=>{const [pair,kind="biological",certainty="certain"]=text.split(":"),[parent,child]=pair.split(">");return {parent,child,kind:kind as ParentKind,certainty:certainty as Certainty};});
  const pairs=couples.split(" ").filter(Boolean).map(text=>({people:text.replace("!","").split("+") as [string,string],kind:"marriage" as const,ended:text.includes("!")}));
  const ids=[...new Set([...parents.flatMap(link=>[link.parent,link.child]),...pairs.flatMap(pair=>pair.people)])];
  return indexFamily({people:ids.map(id=>({id,name:id.toUpperCase(),born:null,died:null})),parents,couples:pairs});
};
const relations=(index:ReturnType<typeof family>,one:string,other:string)=>kinship(index,one,other).blood.map(kin=>kin.relation);

it("names every distance in both directions",()=>{
  const cases:[number,number,string][]=[[0,1,"child"],[0,2,"grandchild"],[0,4,"great-great-grandchild"],[1,0,"parent"],[3,0,"great-grandparent"],[7,0,"5× great-grandparent"],
    [1,1,"sibling"],[2,1,"aunt or uncle"],[3,1,"great-aunt or great-uncle"],[1,2,"niece or nephew"],[1,3,"great-niece or great-nephew"],
    [2,2,"first cousin"],[2,3,"first cousin once removed"],[3,2,"first cousin once removed"],[3,3,"second cousin"],[5,3,"second cousin twice removed"],[13,13,"12th cousin"]];
  for(const [up,down,name] of cases)expect(relationName(up,down)).toBe(name);
});

it("finds cousins through both shared grandparents as one answer",()=>{
  const index=family("g>m h>m g>n h>n m>a n>b b>c");
  const [cousin,...rest]=kinship(index,"a","b").blood;
  expect(rest).toEqual([]);expect(cousin.relation).toBe("first cousin");
  expect(cousin.shared.sort()).toEqual(["g","h"]);expect(cousin.path).toEqual(["a","m","g","n","b"]);
  expect(relations(index,"a","c")).toEqual(["first cousin once removed"]);expect(relations(index,"c","a")).toEqual(["first cousin once removed"]);
  expect(relations(index,"a","n")).toEqual(["aunt or uncle"]);expect(relations(index,"n","a")).toEqual(["niece or nephew"]);
  // The grandparents' own ancestors would only repeat this answer.
  expect(relations(family("x>g g>m g>n m>a n>b"),"a","b")).toEqual(["first cousin"]);
});

it("does not call someone a half-sibling when a parent may simply be missing",()=>{
  expect(relations(family("p>a q>a p>b q>b"),"a","b")).toEqual(["sibling"]);
  expect(relations(family("p>a q>a p>b r>b"),"a","b")).toEqual(["half-sibling"]);
  expect(relations(family("p>a q>a p>b"),"a","b")).toEqual(["sibling or half-sibling"]);
});

it("reports every separate path when lines meet more than once",()=>{
  // B is a sibling of A's parent and also descends from A's great-grandparent on the other side.
  const index=family("g>p g>b p>a q>a z>y y>q z>x x>b");
  expect(relations(index,"a","b")).toEqual(["aunt or uncle","first cousin once removed"]);
  // Two brothers and two sisters: their children are cousins twice.
  expect(relations(family("g>m k>n g>r k>s m>a n>a r>b s>b"),"a","b")).toEqual(["first cousin","first cousin"]);
});

it("keeps adoption visible and leaves guardians and step-parents out of descent",()=>{
  const index=family("g>p p>a:adoptive g>u t>a:step w>a:guardian");
  expect(kinship(index,"a","g").blood[0]).toMatchObject({relation:"grandparent",adoptive:true});
  expect(kinshipText(index,"a","u")).toEqual(["U is an aunt or uncle of A, by adoption, through G."]);
  expect(relations(index,"a","t")).toEqual([]);expect(kinshipText(index,"a","w")).toEqual(["No recorded link connects A and W."]);
});

it("explains partners and relatives by marriage",()=>{
  const index=family("p>s p>a","s+x a+y!");
  expect(kinshipText(index,"s","x")).toEqual(["X is a partner of S."]);expect(kinshipText(index,"a","y")).toEqual(["Y is a former partner of A."]);
  expect(kinshipText(index,"x","p")).toEqual(["P is a parent of S, a partner of X."]);
  expect(kinshipText(index,"a","x")).toEqual(["X is a partner of S, who is a sibling or half-sibling of A."]);
  expect(kinshipText(index,"a","a")).toEqual(["A is the same person."]);
});

it("names the links on the way that are not certain",()=>{
  const index=family("g>m h>m:biological:disputed g>n h>n m>a:adoptive:uncertain n>b n>c:biological:probable z>b:step:disputed","b+x");
  const warning=(one:string,other:string)=>kinshipText(index,one,other).find(line=>line.startsWith("This depends"));
  expect(warning("a","b")).toBe("This depends on links that are not certain: M, parent of A (uncertain); H, parent of M (disputed).");
  expect(warning("h","m")).toBe("This depends on a link that is not certain: H, parent of M (disputed).");
  expect(warning("b","c")).toBeUndefined();
  // The doubt stays when the relationship runs through a partner.
  expect(warning("x","m")).toContain("H, parent of M");
});

it("answers quickly in a large family and says when it stopped early",()=>{
  const links=Array.from({length:9_999},(_,index)=>`p${Math.floor(index/2)}>p${index+1}`).join(" "),large=family(links);
  const start=performance.now();
  expect(relations(large,"p9998","p9999")).toHaveLength(1);
  // Every generation has two parents who share both parents, which doubles the lines each time.
  const woven=family(Array.from({length:30},(_,row)=>`a${row+1}>a${row} b${row+1}>a${row} a${row+1}>b${row} b${row+1}>b${row}`).join(" "));
  expect(kinship(woven,"a0","b0").complete).toBe(false);
  expect(performance.now()-start).toBeLessThan(5000);
});
