/** A small in-memory Family Tree for interface tests. It follows the native answers, not the native rules. */
import type {FamilyTreeReply,FamilyTreeSession} from "./client";
import type {Change,Citation,Dataset,FactKind,FamilyDate,FamilyEvent,Graph,LinkedPhoto,Listed,PhotoOwner,PhotoState,Profile,Source,TimelineEntry} from "./records";

type Stored={id:string;revision:number;archived:boolean;[key:string]:unknown};
export function fakeTree(){
  let exists=false,count=0;
  const datasets:Dataset[]=[],people:Stored[]=[],rows:Record<string,Stored[]>={name:[],fact:[],parent_link:[],partnership:[],source:[],citation:[],photo:[],event:[],event_citation:[],event_photo:[]},merges=new Map<string,string>(),portraits=new Map<string,string|null>();
  /** What the native code would find on disk, by path. */
  const files=new Map<string,PhotoState>();
  /** The content there, by path, when a test changes it. */
  const contents=new Map<string,string>(),content=(path:string)=>contents.get(path)??"source-v1:1:2:3:a";
  const exported:{destination:string;withhold:boolean}[]=[];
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
    if(value.change==="portrait"){portraits.set(value.person,value.photo);return ok(value.person);}
    if(value.change==="participant"){const event=rows.event.find(item=>item.id===value.event.id)!,list=event.people as string[];event.people=value.present?[...list,value.person]:list.filter(item=>item!==value.person);event.revision++;return ok(event.id);}
    const table=value.change==="citation"&&value.record==="event"?rows.event_citation:value.change==="archive"?(value.record==="person"?people:rows[value.record]):value.change==="person"?people:rows[value.change];
    const {change:_kind,edit,...fields}=value as Change&{edit?:{id:string;revision:number}};
    const known=edit&&table.find(item=>item.id===edit.id&&item.revision===edit.revision);
    if(edit&&!known)return Promise.resolve({state:"error",error:{code:"record_changed",message:"This record changed since it was opened."}});
    if(known){Object.assign(known,value.change==="archive"?{archived:value.archived}:fields,{revision:known.revision+1});return ok(known.id);}
    const added={...fields,id:id(value.change),revision:1,archived:false};table.push(added);return ok(added.id);
  }
  const shown=()=>people.filter(person=>!person.archived&&!merges.has(person.id));
  const graph=():Graph=>({
    people:shown().map(person=>{const date=(kind:string)=>(rows.fact.find(item=>item.person===person.id&&item.kind===kind&&!item.archived)?.date??null) as null;return {...listed(person.id),born:date("birth"),died:date("death")};}),
    parents:rows.parent_link.filter(item=>!item.archived).map(item=>({parent:listed(item.parent).id,child:listed(item.child).id,kind:item.kind as "biological",certainty:item.certainty as "certain"})),
    couples:rows.partnership.filter(item=>!item.archived).map(item=>({people:(item.people as string[]).map(one=>listed(one).id) as [string,string],kind:item.kind as "marriage",ended:item.ending!=="none"})),
  });
  const ownerOf=(owner:PhotoOwner):["photo"|"event_photo",string]=>"person" in owner?["photo",owner.person]:["event_photo",owner.event];
  const event=(key:string)=>{const item=rows.event.find(one=>one.id===key);return item?structuredClone({...item,people:(item.people as string[]).map(one=>({id:one,shown:listed(one)})),citations:rows.event_citation.filter(one=>one.target===key).map(one=>({...one,title:rows.source.find(source=>source.id===one.source)!.title}))}) as unknown as FamilyEvent:null;};
  function timeline(person:string|undefined,archived:boolean):TimelineEntry[]{
    const own=person&&(merges.get(person)??person),at=(item:TimelineEntry)=>item.started?.start??"9999";
    const facts=archived?[]:rows.fact.filter(item=>!item.archived).map(item=>({id:item.id,record:"fact" as const,kind:item.kind as FactKind,title:"",started:item.date as FamilyDate|null,ended:null,place:item.place as string,people:[listed(item.person)]}));
    const couples=archived?[]:rows.partnership.filter(item=>!item.archived).map(item=>({id:item.id,record:"partnership" as const,kind:item.kind as "marriage",title:"",started:item.started as FamilyDate|null,ended:item.ended as FamilyDate|null,place:"",people:(item.people as string[]).map(listed)}));
    const events=rows.event.filter(item=>item.archived===archived).map(item=>({id:item.id,record:"event" as const,kind:item.kind as "story",title:item.title as string,started:item.started as FamilyDate|null,ended:item.ended as FamilyDate|null,place:item.place as string,people:(item.people as string[]).map(listed)}));
    return [...facts,...couples,...events].filter(item=>!own||item.people.some(one=>one.id===own)).sort((a,b)=>at(a).localeCompare(at(b)));
  }
  const session=(workspaceId:string):FamilyTreeSession=>({
    workspaceId,close(){},status:()=>ok(exists),create:()=>{exists=true;return ok(null);},
    addDataset:name=>{const item={id:id("dataset"),name};datasets.push(item);return ok(item.id);},
    addPerson:(_,name)=>{const item={id:id("person"),name,biography:"",archived:false,revision:1};people.push(item);return ok(item.id);},
    datasets:()=>ok([...datasets]),
    people:(_,{text="",archived=false}={})=>{const list=(archived?people.filter(person=>person.archived):shown()).filter(person=>(person.name as string).toLowerCase().includes(text.toLowerCase())).map(person=>({id:person.id,name:person.name as string}));return ok({total:list.length,people:list});},
    profile:(_,key)=>ok(structuredClone(profile(key))),graph:()=>ok(graph()),sources:()=>ok(structuredClone(rows.source) as unknown as Source[]),
    timeline:(_,{person,archived=false,offset=0}={})=>{const list=timeline(person,archived);return ok({total:list.length,entries:list.slice(offset,offset+200)});},
    event:(_,key)=>ok(event(key)),
    places:()=>{const all=new Map<string,{place:string;records:number;people:Listed[];first:FamilyDate|null;last:FamilyDate|null}>();for(const item of timeline(undefined,false)){if(!item.place)continue;const known=all.get(item.place)??{place:item.place,records:0,people:[],first:null,last:null};known.records++;for(const one of item.people)if(!known.people.some(other=>other.id===one.id))known.people.push(one);known.first??=item.started;known.last=item.started??known.last;all.set(item.place,known);}return ok({total:all.size,places:[...all.values()]});},
    photos:(_,owner,{archived=false,offset=0}={})=>{const [table,key]=ownerOf(owner),own=merges.get(key)??key,all=rows[table].filter(item=>item.archived===archived&&(merges.get(item.owner as string)??item.owner)===own).map(item=>({...item,state:files.get(item.path as string)??"available"})) as unknown as LinkedPhoto[];return ok({total:all.length,photos:all.slice(offset,offset+60)});},
    photoPeople:()=>ok([]),
    portraits:(_,wanted)=>ok(wanted.flatMap(person=>{const item=rows.photo.find(one=>one.id===portraits.get(person)&&!one.archived);return item?[{person,photo:{...item,state:files.get(item.path as string)??"available"} as unknown as LinkedPhoto}]:[];})),
    preview:(_,path,version)=>(files.get(path)??"available")!=="available"||(version&&version!==content(path))?Promise.resolve({state:"error",error:{code:"invalid_record",message:"This file cannot be shown."}}):ok({version:content(path),image:`data:image/png;base64,${btoa(content(path))}`}),
    linkPhoto:(_,owner,file,shown)=>{
      const [table,key]=ownerOf(owner);
      if(shown&&shown!==content(file))return Promise.resolve({state:"error",error:{code:"record_changed",message:"This is no longer the file that was shown, so it was not linked. Check it again."}});
      if(!file.startsWith("C:\\Pictures\\"))return Promise.resolve({state:"error",error:{code:"invalid_record",message:"Choose a photo or video in one of this workspace's folders."}});
      files.set(file,"available");
      const known=rows[table].find(item=>item.owner===key&&item.path===file);
      if(known){known.archived=false;known.revision++;return ok(known.id);}
      const added={id:id("photo"),owner:key,folder:"C:\\Pictures",path:file,version:content(file),archived:false,revision:1};rows[table].push(added);return ok(added.id);
    },
    relinkPhotos:(_,file,to)=>{
      if(!to.startsWith("C:\\Pictures\\"))return Promise.resolve({state:"error",error:{code:"invalid_record",message:"Choose a folder inside this workspace. If it is not there yet, add it to the workspace first."}});
      // Only the asked file is found.
      const lost=[...rows.photo,...rows.event_photo].filter(item=>files.get(item.path as string)==="missing"),same=to.endsWith("Empty")?[]:lost.filter(item=>item.path===file);
      for(const item of same){item.path=to+"\\"+file.split("\\").at(-1);item.revision++;}
      return ok({moved:same.length,not_found:lost.length-same.length,kept:0});
    },
    previewGedcom:source=>source.endsWith("bad.ged")?Promise.resolve({state:"error",error:{code:"invalid_record",message:"This is not a complete GEDCOM file."}}):ok({fingerprint:"f1",people:1,couples:0,parents:2,facts:3,events:0,sources:1,assumed:1,private:1,left_out:[{item:"INDI.SEX",count:1},{item:"INDI._ODD",count:2}]}),
    importGedcom:(_,fingerprint,name)=>{if(fingerprint!=="f1")throw Error("not previewed");const item={id:id("dataset"),name};datasets.push(item);people.push({id:id("person"),name:"Imported person",biography:"",archived:false,revision:1});return ok(item.id);},
    exportGedcom:(_,destination,withhold)=>{exported.push({destination,withhold});return ok({people:shown().length,families:0,events:0,sources:0,withheld:withhold?1:0,left_out:[]});},
    change,backup:()=>ok(null),restore:()=>ok(null),
  });
  return {session,changes,refuse,files,contents,exported};
}
