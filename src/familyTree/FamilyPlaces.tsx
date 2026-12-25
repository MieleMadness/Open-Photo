import {useEffect,useState} from "react";
import type {FamilyTreeSession} from "./client";
import {dateText} from "./dates";
import type {FamilyPlaces as Places} from "./records";

const count=(value:number,one:string,many:string)=>`${value.toLocaleString()} ${value===1?one:many}`;
/** Where facts and events took place, as written. Nothing is looked up, and similar names stay apart. */
export function FamilyPlaces({session,dataset,version,onPerson}:{session:FamilyTreeSession;dataset:string;version:unknown;onPerson:(id:string)=>void}){
  const [places,setPlaces]=useState<Places|null>(null),[error,setError]=useState("");
  useEffect(()=>{
    let shown=true;
    void session.places(dataset).then(reply=>{if(!shown||reply.state==="dropped")return;if(reply.state==="ok"){setPlaces(reply.value);setError("");}else setError(reply.error.message);});
    return()=>{shown=false;};
  },[session,dataset,version]);
  if(error)return <p role="alert">{error}</p>;
  if(!places)return <p role="status">Reading places…</p>;
  if(!places.places.length)return <p>No places are recorded yet. You can add one to a fact or an event.</p>;
  return <><p>Places are listed as they were written, so different spellings are separate.{places.total>places.places.length&&` Showing the ${places.places.length} with the most records, of ${places.total.toLocaleString()}.`}</p>
    <ul className="family-places">{places.places.map(({place,records,people,first,last})=>{
      const from=first&&dateText(first),to=last&&dateText(last);
      return <li key={place}><strong>{place}</strong><p>{[count(records,"record","records"),from&&(to&&to!==from?`${from} to ${to}`:from)].filter(Boolean).join(" · ")}</p>
        <p>{people.slice(0,12).map((person,index)=><span key={person.id}>{index>0&&", "}<button className="text-button" onClick={()=>onPerson(person.id)}>{person.name}</button></span>)}{people.length>12&&` and ${count(people.length-12,"other","others")}`}</p></li>;})}</ul></>;
}
