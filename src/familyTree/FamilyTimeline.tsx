import {useCallback,useEffect,useRef,useState,type ReactNode} from "react";
import type {FamilyTreeSession} from "./client";
import {dateText} from "./dates";
import {FamilyPhotos} from "./FamilyPhotos";
import type {Citation,FactKind,FamilyDate,FamilyEvent,Listed,PartnerKind,TimelineEntry} from "./records";
import {CERTAINTY,EVENT,FACT} from "./words";

const PARTNER:Record<PartnerKind,string>={marriage:"Married",partnership:"Partners"};
const list=(names:string[])=>names.length>1?`${names.slice(0,-1).join(", ")} and ${names.at(-1)}`:names[0]??"";
export const period=(started:FamilyDate|null,ended:FamilyDate|null)=>started&&ended?`${dateText(started)} to ${dateText(ended)}`:started?dateText(started):ended?`until ${dateText(ended)}`:"";

export type EventActions={
  add:(person?:string)=>void;edit:(event:FamilyEvent)=>void;
  addPerson:(event:FamilyEvent)=>void;removePerson:(event:FamilyEvent,person:string,name:string)=>void;
  addSource:(event:FamilyEvent)=>void;removeSource:(citation:Citation)=>void;
  archive:(event:{id:string;title:string},archived:boolean)=>void;
};
type Props={session:FamilyTreeSession;dataset:string;/** Leave it out for the whole family. */person?:Listed;/** Changes whenever the records were read again. */version:unknown;onPerson:(id:string)=>void;actions:EventActions};

/** Events with facts and partnerships, earliest first. Give it a `key` of the person or family. */
export function FamilyTimeline({session,dataset,person,version,onPerson,actions}:Props){
  const [entries,setEntries]=useState<TimelineEntry[]|null>(null),[total,setTotal]=useState(0),[removed,setRemoved]=useState<TimelineEntry[]>([]);
  const [error,setError]=useState(""),[opened,setOpened]=useState("");
  const turn=useRef(0),shown=useRef(0),id=person?.id;
  const load=useCallback(async(count:number)=>{
    const own=++turn.current,read:TimelineEntry[]=[];let all=0;
    const gone=session.timeline(dataset,{person:id,archived:true});
    do{
      const reply=await session.timeline(dataset,{person:id,offset:read.length});
      if(own!==turn.current||reply.state==="dropped")return;
      if(reply.state==="error"){setError(reply.error.message);return;}
      all=reply.value.total;read.push(...reply.value.entries);
      if(!reply.value.entries.length)break;
    }while(read.length<Math.min(count,all));
    const old=await gone;if(own!==turn.current)return;
    setError("");setEntries(read);setTotal(all);shown.current=read.length;if(old.state==="ok")setRemoved(old.value.entries);
  },[session,dataset,id]);
  useEffect(()=>{void load(shown.current);},[load,version]);
  useEffect(()=>()=>{turn.current++;},[]);

  const title=(entry:TimelineEntry):ReactNode=>{
    const names=entry.people.map(one=>one.name);
    if(entry.record==="event")return entry.title;
    if(entry.record==="partnership")return `${PARTNER[entry.kind as PartnerKind]}: ${list(names)}`;
    return `${FACT[entry.kind as FactKind]}${person?"":`: ${list(names)}`}`;
  };
  return <section aria-label={person?`Timeline of ${person.name}`:"Family timeline"}><header><h3>Timeline</h3><button className="text-button" onClick={()=>actions.add(id)}>Add an event</button></header>
    {error&&<p role="alert">{error}</p>}
    {entries&&(entries.length?<ol className="family-timeline">{entries.map(entry=><li key={`${entry.record} ${entry.id}`}>
      <p className="family-timeline-date">{period(entry.started,entry.ended)||"No date"}</p>
      <div>{entry.record==="event"?<button className="text-button" aria-expanded={opened===entry.id} onClick={()=>setOpened(opened===entry.id?"":entry.id)}>{title(entry)}</button>:<strong>{title(entry)}</strong>}
        {entry.place&&<p>{entry.place}</p>}
        {entry.record==="event"&&opened!==entry.id&&<p>{EVENT[entry.kind as keyof typeof EVENT]} with {list(entry.people.map(one=>one.name))}</p>}
        {entry.record==="event"&&opened===entry.id&&<EventDetails session={session} dataset={dataset} id={entry.id} version={version} onPerson={onPerson} actions={actions}/>}</div></li>)}</ol>:<p>Nothing is recorded yet. Facts, partnerships and events appear here by date.</p>)}
    {entries&&entries.length<total&&<button className="secondary-button" onClick={()=>void load(entries.length+1)}>Show more ({total-entries.length} left)</button>}
    {removed.length>0&&<details><summary>Removed events ({removed.length})</summary><ul>{removed.map(entry=><li key={entry.id}><span>{entry.title}</span><button className="text-button" aria-label={`Restore ${entry.title}`} onClick={()=>actions.archive(entry,false)}>Restore</button></li>)}</ul></details>}
  </section>;
}

function EventDetails({session,dataset,id,version,onPerson,actions}:{session:FamilyTreeSession;dataset:string;id:string;version:unknown;onPerson:(id:string)=>void;actions:EventActions}){
  const [event,setEvent]=useState<FamilyEvent|null>(null),[error,setError]=useState("");
  useEffect(()=>{
    let shown=true;
    void session.event(dataset,id).then(reply=>{if(!shown)return;if(reply.state==="ok"){setError("");setEvent(reply.value);}else if(reply.state==="error")setError(reply.error.message);});
    return()=>{shown=false;};
  },[session,dataset,id,version]);
  if(error)return <p role="alert">{error}</p>;
  if(!event)return <p role="status">Opening…</p>;
  return <div className="family-event">
    <p>{EVENT[event.kind]}{event.certainty!=="unknown"&&`. Certainty: ${CERTAINTY[event.certainty].toLowerCase()}`}</p>
    {event.detail&&<p className="family-tree-biography">{event.detail}</p>}
    <ul aria-label="People">{event.people.map(one=><li key={one.id}><button className="text-button" onClick={()=>onPerson(one.shown.id)}>{one.shown.name}</button>{event.people.length>1&&<button className="text-button" aria-label={`Take ${one.shown.name} out of ${event.title}`} onClick={()=>actions.removePerson(event,one.id,one.shown.name)}>Take out</button>}</li>)}</ul>
    {event.citations.filter(item=>!item.archived).map(item=><p key={item.id}>Source: {item.title}{item.detail&&`, ${item.detail}`} <button className="text-button" aria-label={`Remove source ${item.title} from ${event.title}`} onClick={()=>actions.removeSource(item)}>Remove</button></p>)}
    <div className="family-tree-actions"><button className="text-button" aria-label={`Edit ${event.title}`} onClick={()=>actions.edit(event)}>Edit</button><button className="text-button" aria-label={`Add someone to ${event.title}`} onClick={()=>actions.addPerson(event)}>Add someone</button>
      <button className="text-button" aria-label={`Add source to ${event.title}`} onClick={()=>actions.addSource(event)}>Add source</button><button className="text-button" aria-label={`Remove ${event.title}`} onClick={()=>actions.archive(event,true)}>Remove</button></div>
    <FamilyPhotos session={session} dataset={dataset} owner={{event:event.id}} name={event.title}/>
  </div>;
}
