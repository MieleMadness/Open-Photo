/** A small in-memory Family Tree for interface tests. It follows the native answers, not the native rules. */
import type {FamilyTreeReply,FamilyTreeSession} from "./client";
import type {Change,Citation,Dataset,Graph,LinkedPhoto,Listed,PhotoState,Profile,Source} from "./records";

type Stored={id:string;revision:number;archived:boolean;[key:string]:unknown};
export function fakeTree(){
  let exists=false,count=0;
  const datasets:Dataset[]=[],people:Stored[]=[],rows:Record<string,Stored[]>={name:[],fact:[],parent_link:[],partnership:[],source:[],citation:[],photo:[]},merges=new Map<string,string>();
  /** What the native code would find on disk, by path. */
  const files=new Map<string,PhotoState>();
  const changes:Change[]=[],refuse:{message?:string}={};
  const ok=<T,>(value:T):Promise<FamilyTreeReply<T>>=>Promise.resolve({state:"ok",value});
  const id=(kind:string)=>`${kind}${++count}`;
  const listed=(key:unknown):Listed=>{const item=people.find(person=>person.id===(merges.get(key as string)??key))!;return {id:item.id,name:item.name as string};};
  const cited=(target:string)=>rows.citation.filter(item=>item.target===target).map(item=>({...item,title:rows.source.find(source=>source.id===item.source)!.title})) as unknown as Citation[];
  function profile(key:string):Profile|null{
    const own=merges.get(key)??key,person=people.find(item=>item.id===own);if(!person)return null;
    const members=[own,...[...merges].filter(([,kept])=>kept===own).map(([merged])=>merged)],mine=(value:unknown)=>members.includes(value as string);
    const list=(kind:string,test:(item:Stored)=>boolean,other?:(item:Stored)=>unknown)=>rows[kind].filter(test).map(item=>({...item,citations:cited(item.id),...(other&&{relative:listed(other(item))})}));
    return {person,merged:people.filter(item=>item.id!==own&&mine(item.id)),names:list("name",item=>mine(item.person)),facts:list("fact",item=>mine(item.person)),
      parents:list("parent_link",item=>mine(item.child),item=>item.parent),children:list("parent_link",item=>mine(item.parent),item=>item.child),
      partnerships:list("partnership",item=>(item.people as string[]).some(mine),item=>(item.people as string[]).find(one=>!mine(one)))} as unknown as Profile;
  }
  function change(_:string,value:Change):Promise<FamilyTreeReply<string>>{
    changes.push(value);
    if(refuse.message)return Promise.resolve({state:"error",error:{code:"invalid_record",message:refuse.message}});
    if(value.change==="merge"){merges.set(value.person,value.into);return ok(value.into);}
    if(value.change==="unmerge"){merges.delete(value.person);return ok(value.person);}
    const table=value.change==="archive"?(value.record==="person"?people:rows[value.record]):value.change==="person"?people:rows[value.change];
    const {change:_kind,edit,...fields}=value as Change&{edit?:{id:string;revision:number}};
    const known=edit&&table.find(item=>item.id===edit.id&&item.revision===edit.revision);
    if(edit&&!known)return Promise.resolve({state:"error",error:{code:"record_changed",message:"This record changed since it was opened."}});
    if(known){Object.assign(known,value.change==="archive"?{archived:value.archived}:fields,{revision:known.revision+1});return ok(known.id);}
    const added={...fields,id:id(value.change),revision:1,archived:false};table.push(added);return ok(added.id);
  }
  const shown=()=>people.filter(person=>!person.archived&&!merges.has(person.id));
  const graph=():Graph=>({
    people:shown().map(person=>{const date=(kind:string)=>(rows.fact.find(item=>item.person===person.id&&item.kind===kind&&!item.archived)?.date??null) as null;return {...listed(person.id),born:date("birth"),died:date("death")};}),
    parents:rows.parent_link.filter(item=>!item.archived).map(item=>({parent:listed(item.parent).id,child:listed(item.child).id,kind:item.kind as "biological"})),
    couples:rows.partnership.filter(item=>!item.archived).map(item=>({people:(item.people as string[]).map(one=>listed(one).id) as [string,string],kind:item.kind as "marriage",ended:item.ending!=="none"})),
  });
  const session=(workspaceId:string):FamilyTreeSession=>({
    workspaceId,close(){},status:()=>ok(exists),create:()=>{exists=true;return ok(null);},
    addDataset:name=>{const item={id:id("dataset"),name};datasets.push(item);return ok(item.id);},
    addPerson:(_,name)=>{const item={id:id("person"),name,biography:"",archived:false,revision:1};people.push(item);return ok(item.id);},
    datasets:()=>ok([...datasets]),
    people:(_,{text="",archived=false}={})=>{const list=(archived?people.filter(person=>person.archived):shown()).filter(person=>(person.name as string).toLowerCase().includes(text.toLowerCase())).map(person=>({id:person.id,name:person.name as string}));return ok({total:list.length,people:list});},
    profile:(_,key)=>ok(structuredClone(profile(key))),graph:()=>ok(graph()),sources:()=>ok(structuredClone(rows.source) as unknown as Source[]),
    photos:(_,person,{archived=false,offset=0}={})=>{const own=merges.get(person)??person,all=rows.photo.filter(item=>item.archived===archived&&(merges.get(item.person as string)??item.person)===own).map(item=>({...item,state:files.get(item.path as string)??"available"})) as unknown as LinkedPhoto[];return ok({total:all.length,photos:all.slice(offset,offset+60)});},
    linkPhoto:(_,person,file)=>{
      if(!file.startsWith("C:\\Pictures\\"))return Promise.resolve({state:"error",error:{code:"invalid_record",message:"Choose a photo or video in one of this workspace's folders."}});
      files.set(file,"available");
      const known=rows.photo.find(item=>item.person===person&&item.path===file);
      if(known){known.archived=false;known.revision++;return ok(known.id);}
      const added={id:id("photo"),person,folder:"C:\\Pictures",path:file,version:"source-v1:1:2:3:a",archived:false,revision:1};rows.photo.push(added);return ok(added.id);
    },
    change,backup:()=>ok(null),restore:()=>ok(null),
  });
  return {session,changes,refuse,files};
}
