import {expect,it} from "vitest";
import sample from "./records.sample.json";
import schema from "../../src-tauri/src/family_tree/profiles.sql?raw";
import {isDatasets,isEvent,isGedcomExport,isGedcomPreview,isPeople,isPlaces,isProfile,isSources,isTimeline,type Change} from "./records";

it.each([["profile",isProfile,sample.profile,60],["event",isEvent,sample.event,15],["timeline",isTimeline,sample.timeline,15],["places",isPlaces,sample.places,8],["GEDCOM preview",isGedcomPreview,sample.gedcom_preview,11],["GEDCOM export",isGedcomExport,sample.gedcom_export,7]] as const)("accepts the %s that the native tests produce and refuses any missing field",(_,valid,answer,fields)=>{
  expect(valid(answer)).toBe(true);
  let checked=0;
  const drop=(node:unknown)=>{
    if(!node||typeof node!=="object")return;
    if(Array.isArray(node)){node.forEach(drop);return;}
    const fields=node as Record<string,unknown>;
    for(const key of Object.keys(fields)){
      const value=fields[key];delete fields[key];
      // A date without an end is normal. Every other field is always sent.
      if(key!=="end"){expect(valid(copy),key).toBe(false);checked++;}
      fields[key]=value;drop(value);
    }
  };
  const copy=structuredClone(answer);drop(copy);
  expect(copy).toEqual(answer);expect(checked).toBeGreaterThan(fields);
});

it("accepts that a record is not there",()=>{expect(isProfile(null)).toBe(true);expect(isEvent(null)).toBe(true);expect(isTimeline(null)).toBe(false);});

it("checks lists before a view uses them",()=>{
  expect(isDatasets([{id:"d",name:"Family"}])).toBe(true);
  expect(isDatasets([{id:"d"}])).toBe(false);
  expect(isPeople({total:1,people:[{id:"p",name:"Avery"}]})).toBe(true);
  expect(isPeople({people:[]})).toBe(false);
  expect(isSources([{id:"s",title:"Book",detail:"",archived:false,revision:1}])).toBe(true);
  expect(isSources([{id:"s",title:"Book"}])).toBe(false);
});

it("uses the words that the database accepts",()=>{
  // Records keep their literal types here, so an unknown word fails the type check.
  const changes:Change[]=[
    ...(["birth","married","nickname","religious","other"] as const).map(kind=>({change:"name" as const,person:"p",kind,value:"N",certainty:"unknown" as const})),
    ...(["birth","death","burial","residence","migration","occupation","education","other"] as const).map(kind=>({change:"fact" as const,person:"p",kind,date:null,place:"",detail:"",certainty:"certain" as const})),
    ...(["biological","adoptive","guardian","step"] as const).map(kind=>({change:"parent_link" as const,parent:"p",child:"c",kind,started:null,ended:null,detail:"",certainty:"probable" as const})),
    ...(["marriage","partnership"] as const).map(kind=>({change:"partnership" as const,people:["p","q"] as [string,string],kind,started:null,ended:null,ending:"none" as const,detail:"",certainty:"disputed" as const})),
  ];
  const tables={name:"person_names",fact:"person_facts",parent_link:"parent_links",partnership:"partnerships"};
  for(const [change,table] of Object.entries(tables)){
    const ddl=schema.slice(schema.indexOf(`CREATE TABLE ${table} (`));
    const words=/kind IN \(([^)]*)\)/.exec(ddl)?.[1].split(",").map(word=>word.trim().replaceAll("'",""));
    expect(changes.flatMap(item=>item.change===change&&"kind" in item?[item.kind]:[])).toEqual(words);
  }
});
