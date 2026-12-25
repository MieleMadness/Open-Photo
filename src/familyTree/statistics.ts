/** Counts and lifespans from what is recorded. Merged people are already one person in a graph. */
import type {FamilyDate,Graph} from "./records";

export type Statistics={
  people:number;couples:number;
  /** The longest recorded line of biological or adoptive descent, in generations. */
  generations:number;
  /** Years between the birth and death of people for whom both are recorded well enough. */
  lifespans:{people:number;average:number;shortest:number;longest:number}|null;
  /** People with both dates, where one is only a limit or a range, or where the order is wrong. */
  unusable:number;
  /** Average children of people with at least one recorded child. */
  children:{parents:number;average:number}|null;
  earliest:number|null;
};

const usable=(date:FamilyDate)=>date.qualifier==="exact"||date.qualifier==="about";
/** Whole years. With only a year on one side, the answer can be one too high. */
function yearsBetween(from:string,to:string){
  const years=Number(to.slice(0,4))-Number(from.slice(0,4)),length=Math.min(from.length,to.length);
  return length>4&&to.slice(4,length)<from.slice(4,length)?years-1:years;
}
const average=(values:number[])=>values.reduce((sum,value)=>sum+value,0)/values.length;

export function familyStatistics(graph:Graph):Statistics{
  const known=new Set(graph.people.map(person=>person.id)),lifespans:number[]=[];let unusable=0,earliest:number|null=null;
  for(const {born,died} of graph.people){
    if(born&&usable(born))earliest=Math.min(earliest??Infinity,Number(born.start.slice(0,4)));
    if(!born||!died)continue;
    const years=usable(born)&&usable(died)?yearsBetween(born.start,died.start):-1;
    if(years<0)unusable++;else lifespans.push(years);
  }
  const children=new Map<string,Set<string>>(),waiting=new Map<string,number>();
  for(const {parent,child,kind} of graph.parents){
    if((kind!=="biological"&&kind!=="adoptive")||!known.has(parent)||!known.has(child))continue;
    const own=children.get(parent)??new Set();
    // One parent can be recorded as both biological and adoptive.
    if(!own.has(child))waiting.set(child,(waiting.get(child)??0)+1);
    children.set(parent,own.add(child));
  }
  // Each person follows the last of their parents. Native checks keep loops out.
  let row=[...known].filter(id=>!waiting.has(id)),generations=0;
  while(row.length){
    generations++;const next:string[]=[];
    for(const id of row)for(const child of children.get(id)??[]){const left=waiting.get(child)!-1;waiting.set(child,left);if(!left)next.push(child);}
    row=next;
  }
  const couples=new Set(graph.couples.filter(({people})=>people.every(id=>known.has(id))).map(({people})=>[...people].sort().join(" ")));
  return {people:known.size,couples:couples.size,generations,unusable,earliest,
    lifespans:lifespans.length?{people:lifespans.length,average:average(lifespans),shortest:lifespans.reduce((a,b)=>Math.min(a,b)),longest:lifespans.reduce((a,b)=>Math.max(a,b))}:null,
    children:children.size?{parents:children.size,average:average([...children.values()].map(own=>own.size))}:null};
}
