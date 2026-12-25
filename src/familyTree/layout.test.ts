import {expect,it} from "vitest";
import {dateEntry,dateText,lifeYears,readDate} from "./dates";
import {CARD,CARD_LIMIT,indexFamily,layoutTree,type TreeLayout} from "./layout";
import type {FamilyDate,Graph,ParentKind} from "./records";

const person=(id:string,born?:string)=>({id,name:`Person ${id}`,born:born?{qualifier:"exact" as const,start:born}:null,died:null});
const graph=(ids:string[],parents:[string,string,ParentKind?][],couples:[string,string,boolean?][]=[]):Graph=>({
  people:ids.map(id=>person(id)),parents:parents.map(([parent,child,kind="biological"])=>({parent,child,kind,certainty:"certain" as const})),
  couples:couples.map(([one,other,ended=false])=>({people:[one,other],kind:"marriage",ended})),
});
const tree=(value:Graph,focus:string,generations=3,biological=false)=>layoutTree(indexFamily(value,biological),focus,{generations})!;
const ids=(layout:TreeLayout,generation:number)=>layout.cards.filter(card=>card.generation===generation).sort((a,b)=>a.x-b.x).map(card=>card.person.id);

function check(layout:TreeLayout){
  const keys=new Set(layout.cards.map(card=>card.key));
  expect(keys.size).toBe(layout.cards.length);
  expect(new Set(layout.lines.map(line=>line.key)).size).toBe(layout.lines.length);
  expect(layout.lines.every(line=>keys.has(line.from)&&keys.has(line.to))).toBe(true);
  const rows=new Map<number,number[]>();
  for(const card of layout.cards){
    expect(card.x).toBeGreaterThanOrEqual(0);expect(card.x+CARD.width).toBeLessThanOrEqual(layout.width+.001);
    expect(card.y+CARD.height).toBeLessThanOrEqual(layout.height+.001);
    rows.set(card.y,[...rows.get(card.y)??[],card.x]);
  }
  for(const row of rows.values()){row.sort((a,b)=>a-b);row.forEach((x,index)=>{if(index)expect(x-row[index-1]).toBeGreaterThanOrEqual(CARD.width+CARD.gapX-.001);});}
}

it("puts ancestors above and partners and descendants below in order",()=>{
  const family=graph(["f","m","d","gm","gd","w","x","c1","c2","g"],[["m","f"],["d","f"],["gm","m"],["gd","m"],["f","c1"],["w","c1"],["f","c2","adoptive"],["c2","g"]],[["f","x",true],["f","w"]]);
  const layout=tree(family,"f");check(layout);
  expect([-2,-1,0,1,2].map(generation=>ids(layout,generation))).toEqual([["gd","gm"],["d","m"],["f","w","x"],["c1","c2"],["g"]]);
  // The other parent beside them is joined to the child as well.
  expect(layout.lines.filter(line=>line.to==="f/c1").map(line=>line.from).sort()).toEqual(["f","f+w"]);
  expect(layout.lines.find(line=>line.to==="f/c2")?.kind).toBe("adoptive");
  expect(layout.lines.filter(line=>line.kind==="couple").map(line=>line.ended)).toEqual([false,true]);
});

it("shows only the chosen number of generations and says when more exist",()=>{
  const line=graph(["a","b","c","d","e"],[["a","b"],["b","c"],["c","d"],["d","e"]]);
  const near=tree(line,"c",1);check(near);
  expect(near.cards.map(card=>[card.person.id,card.more])).toEqual([["c",false],["b",true],["d",true]]);
  expect(tree(line,"c",2).cards.some(card=>card.more)).toBe(false);
  expect(layoutTree(indexFamily(line),"missing",{generations:2})).toBeNull();
});

it("filters to biological lines",()=>{
  const family=graph(["c","b","a","s","g"],[["b","c"],["a","c","adoptive"],["s","c","step"],["g","c","guardian"]]);
  expect(ids(tree(family,"c"),-1).sort()).toEqual(["a","b","g","s"]);
  expect(ids(tree(family,"c",3,true),-1)).toEqual(["b"]);
});

it("expands someone reached by two lines only once",()=>{
  // Cousins who married: their shared grandparent stands above both.
  const layout=tree(graph(["root","old","p","q","m","n","child"],[["old","root"],["root","p"],["root","q"],["p","m"],["q","n"],["m","child"],["n","child"]]),"child",5);
  check(layout);
  const roots=layout.cards.filter(card=>card.person.id==="root");
  expect(roots.map(card=>card.repeat).sort()).toEqual([false,true]);
  expect(layout.cards.filter(card=>card.person.id==="old")).toHaveLength(1);
});

it("keeps a parent above a grown child who became their guardian, and stops at loops",()=>{
  const cared=graph(["parent","child"],[["parent","child"],["child","parent","guardian"]]);
  expect(ids(tree(cared,"child"),-1)).toEqual(["parent"]);expect(ids(tree(cared,"child"),1)).toEqual([]);
  // Two people who were each other's guardian must not repeat forever.
  const mutual=tree(graph(["a","b"],[["a","b","guardian"],["b","a","guardian"]]),"a",8);
  check(mutual);expect(mutual.cards.length).toBeLessThan(8);
});

it("never overlaps cards in large and uneven families",()=>{
  let seed=7;const random=(limit:number)=>{seed=(seed*48271)%2147483647;return seed%limit;};
  for(let round=0;round<40;round++){
    const names=Array.from({length:120},(_,index)=>`p${index}`),links:[string,string,ParentKind?][]=[],couples:[string,string,boolean?][]=[];
    for(let child=1;child<120;child++)for(const parent of new Set([random(child),random(child)]))links.push([names[parent],names[child],(["biological","adoptive","step"] as const)[random(3)]]);
    for(let count=0;count<50;count++){const one=random(120),other=random(120);if(one!==other)couples.push([names[Math.min(one,other)],names[Math.max(one,other)],random(2)===1]);}
    check(tree(graph(names,links,couples),names[random(120)],1+random(6)));
  }
});

it("limits a very wide family and keeps the nearest relatives",()=>{
  const names=Array.from({length:10_000},(_,index)=>`p${index}`),links=names.slice(1).map((child,index):[string,string]=>[names[Math.floor(index/3)],child]);
  const start=performance.now(),layout=tree(graph(names,links),"p0",8);
  check(layout);expect(performance.now()-start).toBeLessThan(3000);
  expect(layout.cards.length).toBeLessThanOrEqual(CARD_LIMIT);
  expect(ids(layout,1)).toHaveLength(3);expect(layout.cards.some(card=>card.more)).toBe(true);
});

it("writes dates without inventing what is unknown",()=>{
  const cases:[FamilyDate,string][]=[
    [{qualifier:"exact",start:"1890"},"1890"],[{qualifier:"about",start:"1890-05"},"about May 1890"],
    [{qualifier:"before",start:"0987-02-03"},"before 3 February 987"],[{qualifier:"between",start:"1890",end:"1895-06"},"between 1890 and June 1895"],
  ];
  for(const [date,text] of cases){expect(dateText(date)).toBe(text);expect(readDate(dateEntry(date))).toEqual(date);}
  expect(readDate("  ")).toBeNull();expect(dateEntry(null)).toBe("");expect(readDate(" About  1890 ")).toEqual({qualifier:"about",start:"1890"});
  for(const text of ["189","May 1890","between 1890","1890 and 1891","about"])expect(readDate(text)).toBeUndefined();
  const born=cases[1][0],died=cases[3][0];
  expect(lifeYears({...person("a"),born,died})).toBe("c. 1890 – 1890/1895");
  expect(lifeYears({...person("a"),born})).toBe("Born c. 1890");expect(lifeYears({...person("a"),died:cases[2][0]})).toBe("Died before 987");
  expect(lifeYears(person("a"))).toBe("");
});
