import {useCallback,useEffect,useMemo,useRef,useState,type ReactNode} from "react";
import {ErrorNotice,TaskForm} from "../Ui";
import {PageHeading} from "../PageHeading";
import {openFamilyTree,type FamilyTreeReply,type FamilyTreeSession} from "./client";
import {DATE_HELP,dateEntry,dateText,readDate} from "./dates";
import {FamilyFiles} from "./FamilyFiles";
import {FamilyBackup,FamilyRestore} from "./FamilyBackup";
import {FamilyPhotos} from "./FamilyPhotos";
import {FamilyPlaces} from "./FamilyPlaces";
import {FamilyTimeline,type EventActions} from "./FamilyTimeline";
import {FamilyTreeView} from "./FamilyTreeView";
import {kinshipText} from "./kinship";
import {indexFamily} from "./layout";
import type {Certainty,Change,Citation,Cited,Dataset,Edit,Ending,EventKind,Fact,FactKind,FamilyDate,FamilyEvent,Graph,NameKind,ParentKind,ParentLink,PartnerKind,Partnership,PersonName,Profile,RecordKind,Source} from "./records";
import {familyStatistics} from "./statistics";
import {CERTAINTY,EVENT,FACT} from "./words";
import "./familyTree.css";

type Form=Omit<Parameters<typeof TaskForm>[0],"onClose">;
type Option={value:string;label:string};
const options=<T extends string>(words:Record<T,string>)=>Object.entries(words).map(([value,label])=>({value,label:label as string}));
const NAME:Record<NameKind,string>={birth:"Birth name",married:"Married name",nickname:"Nickname",religious:"Religious name",other:"Other name"};
const PARENT:Record<ParentKind,string>={biological:"Biological",adoptive:"Adoptive",guardian:"Guardian",step:"Step"};
const PARTNER:Record<PartnerKind,string>={marriage:"Marriage",partnership:"Partnership"};
const ENDING:Record<Ending,string>={none:"Current or not known to have ended",unknown:"Ended, reason unknown",divorce:"Divorce",annulment:"Annulment",separation:"Separation",death:"Death"};
const NEW="new";

/** Forms show a thrown text as it is. */
function typedDate(label:string,text:string):FamilyDate|null{
  const date=readDate(text);
  if(date===undefined)throw `${label} is not a date. ${DATE_HELP}`;
  return date;
}
const editOf=(record?:{id:string;revision:number}):{edit?:Edit}=>record?{edit:{id:record.id,revision:record.revision}}:{};
const certainty=(value:Certainty="unknown")=>({name:"certainty",label:"How sure is this?",value,options:options(CERTAINTY)});
const dateField=(name:string,label:string,value:FamilyDate|null=null)=>({name,label,value:dateEntry(value),required:false,maxLength:60,hint:DATE_HELP});
const detail=(value="")=>({name:"detail",label:"Notes",value,required:false,rows:3,maxLength:2000});

type PageProps={workspace:string;/** The workspace's folders, only while face recognition is turned on. */recognitionRoots?:string[]};
/** The Family Tree of one workspace. A switch starts afresh, so nobody from the earlier one stays on screen. */
export function FamilyTreePage(props:PageProps){return <WorkspaceTree key={props.workspace} {...props}/>;}

function WorkspaceTree({workspace,recognitionRoots}:PageProps){
  const session=useRef<FamilyTreeSession|null>(null);
  const [exists,setExists]=useState<boolean|null>(null),[datasets,setDatasets]=useState<Dataset[]>([]),[dataset,setDataset]=useState("");
  const [graph,setGraph]=useState<Graph|null>(null),[sources,setSources]=useState<Source[]>([]),[focus,setFocus]=useState(""),[profile,setProfile]=useState<Profile|null>(null);
  const [error,setError]=useState(""),[message,setMessage]=useState(""),[form,setForm]=useState<Form|null>(null),[search,setSearch]=useState(""),[opened,setOpened]=useState(false);
  const panel=useRef<HTMLElement>(null);

  /** `undefined` means there is nothing to show, because it failed or no longer belongs here. */
  function take<T>(reply:FamilyTreeReply<T>):T|undefined{
    if(reply.state==="ok")return reply.value;
    if(reply.state==="error")setError(reply.error.message);
    return undefined;
  }
  const load=useCallback(async()=>{
    const tree=session.current;if(!tree)return;
    setError("");
    const found=take(await tree.status());if(found===undefined)return;
    setExists(found);if(!found)return;
    const list=take(await tree.datasets());if(!list)return;
    setDatasets(list);setDataset(old=>list.some(item=>item.id===old)?old:list[0]?.id??"");
  },[]);
  useEffect(()=>{
    const tree=openFamilyTree(workspace);session.current=tree;void load();
    return()=>{tree.close();if(session.current===tree)session.current=null;};
  },[workspace,load]);

  const latest=useRef(0);
  /** Reads the family again and shows `person`, or whoever was shown before. */
  const refresh=useCallback(async(family:string,person?:string)=>{
    const tree=session.current,turn=++latest.current;if(!tree||!family)return;
    const [people,books]=await Promise.all([tree.graph(family),tree.sources(family)]);
    if(turn!==latest.current)return;
    const next=take(people),titles=take(books);if(!next||!titles)return;
    setGraph(next);setSources(titles);
    setFocus(old=>[person,old].find(id=>id&&next.people.some(item=>item.id===id))??next.people[0]?.id??"");
  },[]);
  useEffect(()=>{setGraph(null);setProfile(null);setFocus("");void refresh(dataset);},[dataset,refresh]);
  useEffect(()=>{
    let shown=true;setProfile(old=>old?.person.id===focus?old:null);
    if(focus&&dataset)void session.current?.profile(dataset,focus).then(reply=>{if(!shown)return;const next=take(reply);if(next!==undefined)setProfile(next);});
    return()=>{shown=false;};
  },[focus,dataset,graph]);
  useEffect(()=>{if(opened&&profile){setOpened(false);panel.current?.focus();}},[opened,profile]);

  /** Saves one change. A refusal is thrown, so an open form keeps what was typed. */
  async function save(change:Change):Promise<string>{
    const reply=await session.current?.change(dataset,change);
    if(reply?.state==="ok")return reply.value;
    throw reply?.state==="error"?reply.error.message:"The workspace changed. Reopen Family Tree.";
  }
  async function done(text:string,person?:string){setError("");setMessage(text);await refresh(dataset,person);}
  async function direct(change:Change,text:string,person?:string){
    try{await save(change);await done(text,person);}catch(cause){setMessage("");setError(String(cause));}
  }
  async function create(call:(tree:FamilyTreeSession)=>Promise<FamilyTreeReply<unknown>>):Promise<string>{
    const reply=session.current?await call(session.current):undefined;
    if(reply?.state==="ok")return String(reply.value??"");
    throw reply?.state==="error"?reply.error.message:"The workspace changed. Reopen Family Tree.";
  }

  const [portraitTurn,setPortraitTurn]=useState(0);
  const loadPortraits=useCallback(async(wanted:string[])=>{
    const reply=await session.current?.portraits(dataset,wanted);
    return reply?.state==="ok"?new Map(reply.value.map(item=>[item.person,item.photo])):undefined;
  },[dataset,graph,portraitTurn]); // eslint-disable-line react-hooks/exhaustive-deps
  const people=useMemo(()=>[...graph?.people??[]].sort((a,b)=>a.name.localeCompare(b.name)),[graph]);
  const [found,setFound]=useState<{text:string;total:number;people:{id:string;name:string}[]}|null>(null);
  useEffect(()=>{
    const text=search.trim();if(!text||!dataset){setFound(null);return;}
    let shown=true;const timer=setTimeout(()=>{void session.current?.people(dataset,{text}).then(reply=>{const result=shown?take(reply):undefined;if(result)setFound({text,...result});});},150);
    return()=>{shown=false;clearTimeout(timer);};
  },[search,dataset,graph]);

  const others=(id:string):Option[]=>people.filter(person=>person.id!==id).map(person=>({value:person.id,label:person.name}));
  function addFamily(){setForm({title:"Add a family",fields:[{name:"name",label:"Family name"}],submitLabel:"Add",onSubmit:async({name})=>{const id=await create(tree=>tree.addDataset(name));setMessage(`${name} added.`);await load();setDataset(id);}});}
  function addPerson(){setForm({title:"Add a person",fields:[{name:"name",label:"Name"}],submitLabel:"Add",onSubmit:async({name})=>{const id=await create(tree=>tree.addPerson(dataset,name));await done(`${name} added.`,id);}});}
  async function start(){
    setError("");
    try{await create(tree=>tree.create());await load();}catch(cause){setError(String(cause));}
  }

  /** Links someone from the tree, or adds a new person first. */
  function relative(title:string,person:string,fields:Form["fields"],link:(other:string,values:Record<string,string>)=>Promise<unknown>){
    const known=others(person);let added="";
    setForm({title,submitLabel:"Add",fields:[{name:"person",label:"Person",value:NEW,options:[{value:NEW,label:"Someone new"},...known]},{name:"name",label:"Name, if someone new",required:false},...fields],onSubmit:async values=>{
      if(values.person===NEW&&!values.name)throw "Enter a name, or choose someone from this family tree.";
      // A second try after a refused link must not add the same person twice.
      const other=values.person!==NEW?values.person:added||(added=await create(tree=>tree.addPerson(dataset,values.name)));
      try{await link(other,values);}catch(cause){if(added)await refresh(dataset);throw cause;}
      await done("Relative added.");
    }});
  }
  const parentFields=(link?:ParentLink)=>[{name:"kind",label:"Relationship",value:link?.kind??"biological",options:options(PARENT)},dateField("started","From",link?.started),dateField("ended","Until",link?.ended),certainty(link?.certainty),detail(link?.detail)];
  const parentChange=(parent:string,child:string,values:Record<string,string>,link?:ParentLink):Change=>({change:"parent_link",...editOf(link),parent,child,kind:values.kind as ParentKind,started:typedDate("From",values.started),ended:typedDate("Until",values.ended),detail:values.detail,certainty:values.certainty as Certainty});
  const coupleFields=(couple?:Partnership)=>[{name:"kind",label:"Relationship",value:couple?.kind??"marriage",options:options(PARTNER)},dateField("started","From",couple?.started),{name:"ending",label:"Ending",value:couple?.ending??"none",options:options(ENDING)},dateField("ended","Until",couple?.ended),certainty(couple?.certainty),detail(couple?.detail)];
  const coupleChange=(pair:[string,string],values:Record<string,string>,couple?:Partnership):Change=>{
    const ended=typedDate("Until",values.ended);
    if(ended&&values.ending==="none")throw "Choose how it ended, or clear the end date.";
    return {change:"partnership",...editOf(couple),people:pair,kind:values.kind as PartnerKind,started:typedDate("From",values.started),ended,ending:values.ending as Ending,detail:values.detail,certainty:values.certainty as Certainty};
  };
  function editName(person:string,name?:PersonName){setForm({title:name?"Edit name":"Add another name",fields:[{name:"value",label:"Name",value:name?.value},{name:"kind",label:"Kind",value:name?.kind??"birth",options:options(NAME)},certainty(name?.certainty)],onSubmit:async values=>{await save({change:"name",...editOf(name),person,kind:values.kind as NameKind,value:values.value,certainty:values.certainty as Certainty});await done("Name saved.");}});}
  function editFact(person:string,fact?:Fact){setForm({title:fact?"Edit fact":"Add a fact",fields:[{name:"kind",label:"Kind",value:fact?.kind??"birth",options:options(FACT)},dateField("date","Date",fact?.date),{name:"place",label:"Place",value:fact?.place,required:false,maxLength:300},certainty(fact?.certainty),detail(fact?.detail)],onSubmit:async values=>{await save({change:"fact",...editOf(fact),person,kind:values.kind as FactKind,date:typedDate("Date",values.date),place:values.place,detail:values.detail,certainty:values.certainty as Certainty});await done("Fact saved.");}});}
  function cite(record:Cited,target:string){
    const usable=sources.filter(source=>!source.archived);let added="";
    setForm({title:"Add a source",submitLabel:"Add",fields:[{name:"source",label:"Source",value:usable[0]?.id??NEW,options:[...usable.map(source=>({value:source.id,label:source.title})),{value:NEW,label:"A new source"}]},{name:"title",label:"Title, if a new source",required:false,maxLength:300},{name:"detail",label:"Where in the source",required:false,maxLength:2000,hint:"For example a page or record number."}],onSubmit:async values=>{
      if(values.source===NEW&&!values.title)throw "Enter a title, or choose a source.";
      const source=values.source!==NEW?values.source:added||(added=await save({change:"source",title:values.title,detail:""}));
      await save({change:"citation",source,record,target,detail:values.detail});await done("Source added.");
    }});
  }
  function editEvent(event?:FamilyEvent,first?:string){
    const start=first??people[0]?.id;
    setForm({title:event?"Edit event":"Add an event",description:"Snapshots include this text without encryption. Leave out health details and anything others should not read.",submitLabel:event?"Save":"Add",fields:[
      {name:"title",label:"Title",value:event?.title},{name:"kind",label:"Kind",value:event?.kind??"story",options:options(EVENT)},
      ...(event||first?[]:[{name:"person",label:"First person",value:start,options:people.map(person=>({value:person.id,label:person.name}))}]),
      dateField("started","From",event?.started),dateField("ended","Until",event?.ended),{name:"place",label:"Place",value:event?.place,required:false,maxLength:300},certainty(event?.certainty),
      {name:"detail",label:"Story",value:event?.detail,required:false,rows:8,maxLength:20000}],
    onSubmit:async values=>{
      await save({change:"event",...editOf(event),kind:values.kind as EventKind,title:values.title,started:typedDate("From",values.started),ended:typedDate("Until",values.ended),place:values.place,detail:values.detail,certainty:values.certainty as Certainty,...(event?{}:{people:[first??values.person]})});
      await done("Event saved.");
    }});
  }
  const eventActions:EventActions={
    add:first=>editEvent(undefined,first),edit:event=>editEvent(event),
    addPerson:event=>{
      const present=new Set(event.people.map(one=>one.shown.id)),known=people.filter(person=>!present.has(person.id)).map(person=>({value:person.id,label:person.name}));
      if(!known.length){setMessage("Everyone in this family is already part of this event.");return;}
      setForm({title:`Add someone to ${event.title}`,submitLabel:"Add",fields:[{name:"person",label:"Person",value:known[0].value,options:known}],onSubmit:async values=>{await save({change:"participant",event:{id:event.id,revision:event.revision},person:values.person,present:true});await done("Event saved.");}});
    },
    removePerson:(event,person,name)=>void direct({change:"participant",event:{id:event.id,revision:event.revision},person,present:false},`${name} is no longer part of ${event.title}.`),
    addSource:event=>cite("event",event.id),
    removeSource:citation=>void direct({change:"archive",record:"event_citation",edit:{id:citation.id,revision:citation.revision},archived:true},"Source removed from this event."),
    archive:async(event,archived)=>{const reply=await session.current?.event(dataset,event.id),saved=reply&&take(reply);if(saved)await archive("event",saved,archived,event.title);},
  };
  const archive=(record:RecordKind,item:{id:string;revision:number},archived:boolean,label:string)=>direct({change:"archive",record,edit:{id:item.id,revision:item.revision},archived},archived?`${label} removed. You can restore it under Removed.`:`${label} restored.`);

  const heading=(actions?:ReactNode)=><PageHeading eyebrow="FAMILY TREE" title="Family Tree" description="Record your relatives, how they are related and where you learned it." actions={actions}/>;
  const problem=error&&<ErrorNotice title="Family Tree needs attention" error={error}><button className="secondary-button" onClick={()=>void load().then(()=>refresh(dataset))}>Reload</button></ErrorNotice>;
  const dialog=form&&<TaskForm {...form} onClose={()=>setForm(null)}/>;
  if(exists===null)return <>{heading()}{problem||<p role="status">Opening Family Tree…</p>}</>;
  if(!exists)return <>{heading()}{problem}<section className="settings-card family-tree-start"><h2>Start a family tree</h2><p>It is kept on this computer for this workspace only. It does not use names or faces from People, and your photos are not changed.</p><button className="primary-button" onClick={()=>void start()}>Start a family tree</button>{session.current&&<FamilyRestore session={session.current} onRestored={()=>void load()}/>}</section></>;

  const person=profile?.person,removed=profile?[...profile.names.map(item=>({record:"name" as const,item,label:item.value})),...profile.facts.map(item=>({record:"fact" as const,item,label:FACT[item.kind]})),
    ...[...profile.parents,...profile.children].map(item=>({record:"parent_link" as const,item,label:`Link to ${item.relative.name}`})),...profile.partnerships.map(item=>({record:"partnership" as const,item,label:`${PARTNER[item.kind]} with ${item.relative.name}`}))].filter(({item})=>item.archived):[];
  const row=(record:"name"|"fact"|"parent_link"|"partnership",item:{id:string;revision:number;certainty:Certainty;citations:Citation[]},title:ReactNode,label:string,lines:(string|false|null|undefined)[],edit:()=>void)=><li key={item.id}>
    <div><strong>{title}</strong>{lines.filter(Boolean).map((line,index)=><p key={index}>{line}</p>)}{item.certainty!=="unknown"&&<p>Certainty: {CERTAINTY[item.certainty].toLowerCase()}</p>}
      {item.citations.filter(citation=>!citation.archived).map(citation=><p key={citation.id} className="family-tree-source">Source: {citation.title}{citation.detail&&`, ${citation.detail}`} <button className="text-button" aria-label={`Remove source ${citation.title} from ${label}`} onClick={()=>void direct({change:"archive",record:"citation",edit:{id:citation.id,revision:citation.revision},archived:true},"Source removed from this record.")}>Remove</button></p>)}</div>
    <div className="family-tree-actions"><button className="text-button" aria-label={`Edit ${label}`} onClick={edit}>Edit</button><button className="text-button" aria-label={`Add source to ${label}`} onClick={()=>cite(record,item.id)}>Add source</button><button className="text-button" aria-label={`Remove ${label}`} onClick={()=>void archive(record,item,true,label)}>Remove</button></div></li>;
  const period=(item:{started:FamilyDate|null;ended:FamilyDate|null})=>[item.started&&`From ${dateText(item.started)}`,item.ended&&`until ${dateText(item.ended)}`].filter(Boolean).join(" ");
  const go=(id:string,name:string)=><button className="text-button" onClick={()=>setFocus(id)}>{name}</button>;
  const group=(title:string,items:ReactNode[],add:string,onAdd:()=>void)=><section><header><h3>{title}</h3><button className="text-button" onClick={onAdd}>{add}</button></header>{items.length>0&&<ul>{items}</ul>}</section>;
  const links=(items:ParentLink[],role:"Parent"|"Child")=>items.filter(item=>!item.archived).map(item=>row("parent_link",item,go(item.relative.id,item.relative.name),`${role.toLowerCase()} ${item.relative.name}`,[PARENT[item.kind],period(item),item.detail],()=>setForm({title:`Edit link to ${item.relative.name}`,fields:parentFields(item),onSubmit:async values=>{await save(parentChange(item.parent,item.child,values,item));await done("Link saved.");}})));

  return <>{heading(<div className="feedback-actions">{datasets.length>1&&<label className="family-tree-family">Family <select value={dataset} onChange={event=>setDataset(event.target.value)}>{datasets.map(item=><option key={item.id} value={item.id}>{item.name}</option>)}</select></label>}<button className="secondary-button" onClick={addFamily}>Add a family</button>{dataset&&<button className="primary-button" onClick={addPerson}>Add a person</button>}</div>)}
    {problem}<p className="family-tree-status" role="status">{message}</p>
    {!datasets.length?<p>Add a family to begin. You can keep several families apart in one tree.</p>:graph&&!people.length?<p>Add the first person. You can then add their parents, partners and children.</p>:null}
    {people.length>0&&<div className="family-tree-page">
      <div className="family-tree-main">
        <div className="family-tree-search"><label>Find a person <input type="search" value={search} onChange={event=>setSearch(event.target.value)}/></label>
          {found&&<div><p role="status">{found.total?`${found.total} ${found.total===1?"person":"people"} found${found.total>found.people.length?`, showing the first ${found.people.length}`:""}`:`Nobody found for “${found.text}”`}</p>{found.people.length>0&&<ul>{found.people.map(item=><li key={item.id}><button className="text-button" onClick={()=>{setFocus(item.id);setSearch("");}}>{item.name}</button></li>)}</ul>}</div>}</div>
        {graph&&focus&&<FamilyTreeView graph={graph} focus={focus} onFocus={setFocus} onOpen={()=>setOpened(true)} session={session.current} loadPortraits={loadPortraits}/>}
      </div>
      {profile&&person&&<aside ref={panel} tabIndex={-1} className="family-tree-profile" aria-label={`Profile of ${person.name}`}>
        <header><h2>{person.name}</h2><button className="text-button" onClick={()=>setForm({title:"Edit person",fields:[{name:"name",label:"Name",value:person.name},{name:"biography",label:"Biography",value:person.biography,required:false,rows:8,maxLength:20000}],onSubmit:async values=>{await save({change:"person",...editOf(person) as {edit:Edit},name:values.name,biography:values.biography});await done("Person saved.");}})}>Edit</button></header>
        {person.biography&&<p className="family-tree-biography">{person.biography}</p>}
        {group("Other names",profile.names.filter(item=>!item.archived).map(item=>row("name",item,item.value,`name ${item.value}`,[NAME[item.kind]],()=>editName(item.person,item))),"Add a name",()=>editName(person.id))}
        {group("Facts",profile.facts.filter(item=>!item.archived).map(item=>row("fact",item,FACT[item.kind],FACT[item.kind].toLowerCase(),[item.date&&dateText(item.date),item.place,item.detail],()=>editFact(item.person,item))),"Add a fact",()=>editFact(person.id))}
        {group("Parents",links(profile.parents,"Parent"),"Add a parent",()=>relative(`Add a parent of ${person.name}`,person.id,parentFields(),(other,values)=>save(parentChange(other,person.id,values))))}
        {group("Partners",profile.partnerships.filter(item=>!item.archived).map(item=>row("partnership",item,go(item.relative.id,item.relative.name),`partner ${item.relative.name}`,[PARTNER[item.kind],period(item),item.ending!=="none"&&ENDING[item.ending],item.detail],()=>setForm({title:`Edit ${PARTNER[item.kind].toLowerCase()} with ${item.relative.name}`,fields:coupleFields(item),onSubmit:async values=>{await save(coupleChange(item.people,values,item));await done("Relationship saved.");}}))),"Add a partner",()=>relative(`Add a partner of ${person.name}`,person.id,coupleFields(),(other,values)=>save(coupleChange([person.id,other],values))))}
        {group("Children",links(profile.children,"Child"),"Add a child",()=>relative(`Add a child of ${person.name}`,person.id,parentFields(),(other,values)=>save(parentChange(person.id,other,values))))}
        {session.current&&<FamilyPhotos key={`photos ${person.id} ${profile.merged.map(item=>item.id).join(" ")}`} session={session.current} dataset={dataset} owner={{person:person.id}} name={person.name} merged={new Map(profile.merged.map(item=>[item.id,item.name]))} onPortrait={()=>setPortraitTurn(turn=>turn+1)} recognised={recognitionRoots&&{workspace,roots:recognitionRoots}}/>}
        {session.current&&<FamilyTimeline key={`timeline ${person.id}`} session={session.current} dataset={dataset} person={{id:person.id,name:person.name}} version={graph} onPerson={setFocus} actions={eventActions}/>}
        {graph&&people.length>1&&<Related key={person.id} graph={graph} person={person.id} name={person.name} others={others(person.id)}/>}
        {profile.merged.length>0&&<section><header><h3>Merged into {person.name}</h3></header><ul>{profile.merged.map(item=><li key={item.id}><div><strong>{item.name}</strong>{item.biography&&<p>{item.biography}</p>}</div><div className="family-tree-actions"><button className="text-button" aria-label={`Undo merge of ${item.name}`} onClick={()=>void direct({change:"unmerge",person:item.id},`${item.name} is separate again.`)}>Undo merge</button></div></li>)}</ul></section>}
        {removed.length>0&&<details><summary>Removed records ({removed.length})</summary><ul>{removed.map(({record,item,label})=><li key={item.id}><span>{label}</span><button className="text-button" aria-label={`Restore ${label}`} onClick={()=>void archive(record,item,false,label)}>Restore</button></li>)}</ul></details>}
        <div className="feedback-actions">{people.length>1&&<button className="secondary-button" onClick={()=>setForm({title:`Merge ${person.name} into someone else`,description:"Use this when two entries are the same person. Every name, fact and source is kept, and you can undo it.",submitLabel:"Merge",fields:[{name:"into",label:"Keep",value:others(person.id)[0].value,options:others(person.id)}],onSubmit:async({into})=>{await save({change:"merge",person:person.id,into});await done(`${person.name} was merged. Undo it in the profile that was kept.`,into);}})}>Merge duplicate</button>}
          <button className="secondary-button" onClick={()=>void direct({change:"archive",record:"person",edit:{id:person.id,revision:person.revision},archived:true},`${person.name} archived. Nothing was deleted.`)}>Archive person</button></div>
      </aside>}
    </div>}
    {session.current&&people.length>0&&<FamilyWide key={dataset} title={`Timeline of ${datasets.find(item=>item.id===dataset)?.name??""}`}><FamilyTimeline session={session.current} dataset={dataset} version={graph} onPerson={setFocus} actions={eventActions}/></FamilyWide>}
    {session.current&&people.length>0&&<FamilyWide key={`places ${dataset}`} title="Places"><FamilyPlaces session={session.current} dataset={dataset} version={graph} onPerson={setFocus}/></FamilyWide>}
    {graph&&people.length>0&&<Numbers graph={graph}/>}
    {session.current&&<FamilyBackup session={session.current}/>}
    {session.current&&<FamilyFiles session={session.current} family={people.length>0?datasets.find(item=>item.id===dataset):undefined} onImported={async(id,name)=>{setMessage(`${name} imported.`);await load();setDataset(id);}}/>}
    <Archived session={session} dataset={dataset} version={graph} onRestore={async(id)=>{const reply=await session.current?.profile(dataset,id);const item=reply&&take(reply);if(item)await direct({change:"archive",record:"person",edit:{id,revision:item.person.revision},archived:false},`${item.person.name} restored.`,id);}}/>
    {dialog}</>;
}

/** Answers from the recorded links only. */
function Related({graph,person,name,others}:{graph:Graph;person:string;name:string;others:Option[]}){
  const [other,setOther]=useState(""),index=useMemo(()=>indexFamily(graph),[graph]);
  const lines=useMemo(()=>index.people.has(other)&&index.people.has(person)?kinshipText(index,person,other):[],[index,person,other]);
  return <section><header><h3>Relationship</h3></header><label className="family-tree-related">How is {name} related to <select value={other} onChange={event=>setOther(event.target.value)}><option value="">Choose a person</option>{others.map(option=><option key={option.value} value={option.value}>{option.label}</option>)}</select></label>
    <div role="status">{lines.map(line=><p key={line}>{line}</p>)}</div></section>;
}

/** Reads what covers the whole family only once it is opened. */
function FamilyWide({title,children}:{title:string;children:ReactNode}){
  const [open,setOpen]=useState(false);
  return <details className="family-tree-archived" onToggle={event=>{if(event.target===event.currentTarget)setOpen(event.currentTarget.open);}}><summary>{title}</summary>{open&&children}</details>;
}

const round=(value:number)=>value.toLocaleString(undefined,{maximumFractionDigits:1});
/** Counts from the recorded links and dates. */
function Numbers({graph}:{graph:Graph}){
  const facts=useMemo(()=>familyStatistics(graph),[graph]),{lifespans,children}=facts;
  const rows:[string,string][]=[["People",round(facts.people)],["Couples",round(facts.couples)],["Generations in the longest line",round(facts.generations)]];
  if(facts.earliest!==null)rows.push(["Earliest recorded birth",String(facts.earliest)]);
  if(children)rows.push(["Children per parent, on average",`${round(children.average)}, from ${round(children.parents)} ${children.parents===1?"parent":"parents"}`]);
  if(lifespans)rows.push(["Age at death, on average",`${round(lifespans.average)} years, from ${round(lifespans.people)} ${lifespans.people===1?"person":"people"}`],["Youngest and oldest at death",`${lifespans.shortest} and ${lifespans.longest} years`]);
  return <details className="family-tree-archived"><summary>Family in numbers</summary><dl>{rows.map(([term,value])=><div key={term}><dt>{term}</dt><dd>{value}</dd></div>)}</dl>
    <p>Only recorded dates and links count. Ages can be one year too high when only a year is known.{facts.unusable>0&&` ${facts.unusable} ${facts.unusable===1?"person is":"people are"} left out because a date is a range or a limit, or the dates are out of order.`}</p></details>;
}

function Archived({session,dataset,version,onRestore}:{session:{current:FamilyTreeSession|null};dataset:string;version:unknown;onRestore:(id:string)=>Promise<void>}){
  const [list,setList]=useState<{id:string;name:string}[]>([]);
  useEffect(()=>{
    let shown=true;setList([]);
    if(dataset&&version)void session.current?.people(dataset,{archived:true}).then(reply=>{if(shown&&reply.state==="ok")setList(reply.value.people);});
    return()=>{shown=false;};
  },[session,dataset,version]);
  return list.length?<details className="family-tree-archived"><summary>Archived people ({list.length})</summary><ul>{list.map(person=><li key={person.id}><span>{person.name}</span><button className="text-button" aria-label={`Restore ${person.name}`} onClick={()=>void onRestore(person.id)}>Restore</button></li>)}</ul></details>:null;
}
