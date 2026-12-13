import {Star,X} from "lucide-react";

export function uniqueTags(input:string) {
  return [...new Set(input.split(",").map(value=>value.trim()).filter(Boolean))];
}

export function TagEntry({value,update,busy,apply}:{value:string;update:(value:string)=>void;busy:boolean;apply:()=>void}) {
  const tags=uniqueTags(value);
  return <>
    <input aria-label="New XMP tags (comma separated)" placeholder="Tags separated by commas" value={value}
      onChange={event=>update(event.target.value)}
      onKeyDown={event=>{
        if(event.key==="Enter"&&!event.nativeEvent.isComposing&&tags.length&&!busy){
          event.preventDefault();
          apply();
        }
      }}/>
    {value.length>0&&<button type="button" className="secondary-button" title="Tag input is kept for reuse. Clear it before checking cleanup." onClick={()=>update("")}>Clear tag input</button>}
    <button className="primary-button" disabled={!tags.length||busy} onClick={apply}>{busy?"Writing…":"Add / merge XMP tags"}</button>
    {tags.length>0&&<div className="tag-preview" role="group" aria-label="Tags to apply">
      {tags.map(tag=><button key={tag} aria-label={"Remove pending tag "+tag}
        onClick={()=>update(tags.filter(item=>item!==tag).join(", "))}><span>{tag}</span><X size={14}/></button>)}
    </div>}
  </>;
}

export function Rating({value,rate}:{value:number;rate:(value:number)=>void}) {
  return <div className="rating-control rating-stars" role="group" aria-label="Photo rating" onKeyDown={event=>{
    if(event.ctrlKey||event.altKey||event.metaKey||!/^\d$/.test(event.key)||Number(event.key)>5)return;
    event.preventDefault();event.stopPropagation();
    if(Number(event.key)!==value)rate(Number(event.key));
  }}>
    <strong>Rating</strong>
    {[1,2,3,4,5].map(star=><button key={star} className="icon-button" aria-label={"Rate "+star+" stars"}
      title={"Rate "+star+" of 5 · Press "+star} aria-pressed={value===star} onClick={()=>rate(star)}>
      <Star size={20} fill={value>=star?"currentColor":"none"}/>
    </button>)}
    <button className="secondary-button" title="Clear rating · Press 0" disabled={!value} onClick={()=>rate(0)}>Clear rating</button>
  </div>;
}
