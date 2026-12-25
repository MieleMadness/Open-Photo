import {expect,it} from "vitest";
import type {FamilyDate,Graph} from "./records";
import {familyStatistics} from "./statistics";

const date=(start:string,qualifier:FamilyDate["qualifier"]="exact"):FamilyDate=>({qualifier,start});
const person=(id:string,born:FamilyDate|null=null,died:FamilyDate|null=null)=>({id,name:id,born,died});
const link=(parent:string,child:string,kind:Graph["parents"][number]["kind"]="biological")=>({parent,child,kind,certainty:"certain" as const});

it("reports nothing it does not know",()=>{
  expect(familyStatistics({people:[],parents:[],couples:[]})).toEqual({people:0,couples:0,generations:0,unusable:0,earliest:null,lifespans:null,children:null});
  expect(familyStatistics({people:[person("a",date("1900"))],parents:[],couples:[]})).toMatchObject({people:1,generations:1,lifespans:null,unusable:0,earliest:1900});
});

it("measures lifespans only from usable dates",()=>{
  const result=familyStatistics({parents:[],couples:[],people:[
    person("full",date("1900-06-15"),date("1950-06-14")),person("birthday",date("1900-06-15"),date("1950-06-15")),
    person("months",date("1900-06"),date("1950-05-31")),person("years",date("1900","about"),date("1960")),
    person("limit",date("1900","before"),date("1950")),person("range",date("1900"),{...date("1950","between"),end:"1960"}),person("reversed",date("1950"),date("1900")),
  ]});
  expect(result.lifespans).toEqual({people:4,average:(49+50+49+60)/4,shortest:49,longest:60});expect(result.unusable).toBe(3);
});

it("counts each person, couple and child once",()=>{
  const result=familyStatistics({people:["a","b","c","d","e"].map(id=>person(id)),
    parents:[link("a","c"),link("a","c","adoptive"),link("b","c"),link("a","d"),link("c","e"),link("a","e","guardian"),link("gone","e")],
    couples:[{people:["a","b"],kind:"marriage",ended:true},{people:["b","a"],kind:"partnership",ended:false},{people:["a","gone"],kind:"marriage",ended:false}]});
  expect(result).toMatchObject({people:5,couples:1,generations:3,children:{parents:3,average:4/3}});
});

it("follows the longest line in a large family",()=>{
  const people=Array.from({length:10_000},(_,index)=>person(`p${index}`));
  const parents=people.slice(1).map((_,index)=>link(`p${index}`,`p${index+1}`));
  expect(familyStatistics({people,parents:[...parents,link("p0","p9999")],couples:[]}).generations).toBe(10_000);
});
