import {useEffect,useLayoutEffect,useMemo,useRef,useState,type KeyboardEvent,type PointerEvent} from "react";
import {Crosshair,Maximize,Printer,ZoomIn,ZoomOut} from "lucide-react";
import {dateText,lifeYears} from "./dates";
import type {FamilyTreeSession} from "./client";
import {FamilyThumbnail} from "./FamilyThumbnail";
import {CARD,indexFamily,layoutTree,linePath,type Card,type TreeLayout} from "./layout";
import {PrintChart} from "./PrintChart";
import type {Graph,LinkedPhoto} from "./records";
import "./familyTree.css";

const PAD=32,MIN=.2,MAX=2;
const clamp=(value:number)=>Math.max(MIN,Math.min(MAX,value));
const initials=(name:string)=>{const words=name.trim().split(/\s+/),last=words.length>1?words[words.length-1]:"";return ([...words[0]][0]??"")+([...last][0]??"");};
const KIND={biological:"",adoptive:"Adoptive",step:"Step",guardian:"Guardian"} as const;

function placeText({generation,partner,repeat,more}:Card){
  const count=Math.abs(generation),steps=`${count} generation${count===1?"":"s"} ${generation<0?"above":"below"}`;
  return [partner?(count?`partner, ${steps}`:"partner"):count?steps:"chosen person",repeat&&"also shown elsewhere",more&&"has more relatives"].filter(Boolean).join(", ");
}

/** The nearest card in a direction. Up and down follow the lines between people. */
export function neighbour(layout:TreeLayout,from:Card,key:string):Card|undefined{
  if(key==="ArrowUp"||key==="ArrowDown"){
    const up=key==="ArrowUp",linked=new Set(layout.lines.filter(line=>line.kind!=="couple"&&(up?line.to:line.from)===from.key).map(line=>up?line.from:line.to));
    return layout.cards.filter(card=>linked.has(card.key)).sort((a,b)=>a.x-b.x)[0];
  }
  const side=key==="ArrowRight"?1:key==="ArrowLeft"?-1:0;
  return side?layout.cards.filter(card=>card.generation===from.generation&&(card.x-from.x)*side>0).sort((a,b)=>(a.x-b.x)*side)[0]:undefined;
}

type Props={
  graph:Graph;focus:string;
  /** Redraw the tree around someone else. */
  onFocus:(person:string)=>void;
  /** Open the chosen person's profile. */
  onOpen:(person:string)=>void;
  /** Finds portraits for the people in the drawing. A new function reads them again. */
  /** Shows the portraits it finds. */
  session?:FamilyTreeSession|null;
  loadPortraits?:(people:string[])=>Promise<ReadonlyMap<string,LinkedPhoto>|undefined>;
};

/** Ancestors above and descendants below one person. It only reads the graph it is given. */
export function FamilyTreeView({graph,focus,onFocus,onOpen,session,loadPortraits}:Props){
  const [generations,setGenerations]=useState(3),[biologicalOnly,setBiologicalOnly]=useState(false),[scale,setScale]=useState(1),[printing,setPrinting]=useState(false);
  const [current,setCurrent]=useState(focus),[size,setSize]=useState({width:0,height:0});
  const stage=useRef<HTMLDivElement>(null),drag=useRef<{x:number;y:number;left:number;top:number}|null>(null),moveFocus=useRef(false);
  const index=useMemo(()=>indexFamily(graph,biologicalOnly),[graph,biologicalOnly]);
  const layout=useMemo(()=>layoutTree(index,focus,{generations}),[index,focus,generations]);
  const byKey=useMemo(()=>new Map(layout?.cards.map(card=>[card.key,card])),[layout]);
  const [portraits,setPortraits]=useState<ReadonlyMap<string,LinkedPhoto>>(new Map());
  useEffect(()=>{
    let shown=true;
    if(layout&&loadPortraits)void loadPortraits([...new Set(layout.cards.map(card=>card.person.id))]).then(found=>{if(shown)setPortraits(found??new Map());});
    return()=>{shown=false;};
  },[layout,loadPortraits]);
  // One card takes part in Tab order. It falls back when a redraw removes it.
  const active=byKey.has(current)?current:focus;

  useLayoutEffect(()=>{
    const host=stage.current;if(!host)return;
    const measure=()=>setSize({width:host.clientWidth,height:host.clientHeight});measure();
    const observer=typeof ResizeObserver==="undefined"?null:new ResizeObserver(measure);observer?.observe(host);
    return()=>observer?.disconnect();
  },[]);
  function centre(at=scale){
    const host=stage.current,card=layout?.cards.find(item=>item.key===focus);if(!host||!card)return;
    host.scrollLeft=(PAD+card.x+CARD.width/2)*at-host.clientWidth/2;host.scrollTop=(PAD+card.y+CARD.height/2)*at-host.clientHeight/2;
  }
  // A new person, or more or fewer generations, brings the chosen card back into view.
  useLayoutEffect(()=>{centre();},[layout,size.width>0]);
  useEffect(()=>{
    setCurrent(focus);
    if(moveFocus.current){moveFocus.current=false;cardButton(focus)?.focus({preventScroll:true});}
  },[focus]);
  const cardButton=(key:string)=>[...stage.current?.querySelectorAll<HTMLButtonElement>("[data-card]")??[]].find(button=>button.dataset.card===key);

  /** Keep the middle of the view in place while the size changes. */
  const middle=useRef<{x:number;y:number}|null>(null);
  function zoom(next:number){
    const host=stage.current,value=clamp(next);if(!host||value===scale)return;
    middle.current={x:(host.scrollLeft+host.clientWidth/2)/scale,y:(host.scrollTop+host.clientHeight/2)/scale};setScale(value);
  }
  useLayoutEffect(()=>{
    const host=stage.current,point=middle.current;middle.current=null;if(!host||!point)return;
    host.scrollLeft=point.x*scale-host.clientWidth/2;host.scrollTop=point.y*scale-host.clientHeight/2;
  },[scale]);
  if(!layout)return <p className="family-tree-empty" role="status">This person is not in the tree. They may be archived.</p>;
  const width=layout.width+PAD*2,height=layout.height+PAD*2;
  function fit(){const host=stage.current;if(host)zoom(Math.min(1,host.clientWidth/width,host.clientHeight/height));}
  function reset(){middle.current=null;setScale(1);requestAnimationFrame(()=>centre(1));}

  function choose(card:Card){if(card.person.id===focus)onOpen(focus);else{moveFocus.current=true;onFocus(card.person.id);}}
  function keyDown(event:KeyboardEvent,card:Card){
    if(event.ctrlKey||event.metaKey||event.altKey)return;
    if(event.key==="+"||event.key==="="||event.key==="-"){event.preventDefault();zoom(scale*(event.key==="-"?1/1.25:1.25));return;}
    if(event.key==="0"){event.preventDefault();reset();return;}
    if(!event.key.startsWith("Arrow")&&event.key!=="Home")return;
    event.preventDefault();
    const next=event.key==="Home"?byKey.get(focus):neighbour(layout!,card,event.key);
    if(next){setCurrent(next.key);const button=cardButton(next.key);button?.focus({preventScroll:true});button?.scrollIntoView?.({block:"nearest",inline:"nearest"});}
  }
  function dragStart(event:PointerEvent<HTMLDivElement>){
    const host=stage.current;if(!host||event.button!==0||event.pointerType!=="mouse"||(event.target as Element).closest("button"))return;
    drag.current={x:event.clientX,y:event.clientY,left:host.scrollLeft,top:host.scrollTop};host.setPointerCapture?.(event.pointerId);
  }
  function dragMove(event:PointerEvent<HTMLDivElement>){
    const host=stage.current,start=drag.current;if(!host||!start)return;
    host.scrollLeft=start.left-(event.clientX-start.x);host.scrollTop=start.top-(event.clientY-start.y);
  }
  const chosen=index.people.get(focus)!;
  return <section className="family-tree" aria-label="Family tree">
    <div className="family-tree-tools">
      <label>Generations <select value={generations} onChange={event=>setGenerations(Number(event.target.value))}>{[1,2,3,4,5,6,8].map(count=><option key={count} value={count}>{count}</option>)}</select></label>
      <label><input type="checkbox" checked={biologicalOnly} onChange={event=>setBiologicalOnly(event.target.checked)}/> Biological only</label>
      <div className="family-tree-zoom" role="group" aria-label="Tree size">
        <button type="button" className="icon-button" aria-label="Zoom out" title="Zoom out" disabled={scale<=MIN} onClick={()=>zoom(scale/1.25)}><ZoomOut size={16}/></button>
        <output aria-label="Zoom">{Math.round(scale*100)}%</output>
        <button type="button" className="icon-button" aria-label="Zoom in" title="Zoom in" disabled={scale>=MAX} onClick={()=>zoom(scale*1.25)}><ZoomIn size={16}/></button>
        <button type="button" className="icon-button" aria-label="Fit the whole tree" title="Fit the whole tree" onClick={fit}><Maximize size={16}/></button>
        <button type="button" className="icon-button" aria-label={`Back to ${chosen.name}`} title={`Back to ${chosen.name}`} onClick={reset}><Crosshair size={16}/></button>
        <button type="button" className="icon-button" aria-label="Print this tree" title="Print this tree or save it as a PDF" disabled={printing} onClick={()=>setPrinting(true)}><Printer size={16}/></button>
      </div>
    </div>
    <div ref={stage} className="family-tree-stage" onPointerDown={dragStart} onPointerMove={dragMove} onPointerUp={()=>{drag.current=null;}} onPointerCancel={()=>{drag.current=null;}}>
      <div className="family-tree-sheet" style={{width:width*scale,height:height*scale}}>
        <div className="family-tree-drawing" style={{width,height,transform:`scale(${scale})`}}>
          <svg width={width} height={height} aria-hidden="true"><g transform={`translate(${PAD} ${PAD})`}>{layout.lines.map(line=><path key={line.key} d={linePath(line,byKey)} data-kind={line.kind} data-ended={line.ended||undefined}/>)}</g></svg>
          <div role="group" aria-label={`Relatives of ${chosen.name}`}>{layout.cards.map(card=>{
            const {person}=card,photo=portraits.get(person.id),years=lifeYears(person),own=layout.lines.find(line=>line.kind!=="couple"&&(card.generation<0?line.from:line.to)===card.key);
            const kind=own&&own.kind!=="couple"&&!card.partner?KIND[own.kind]:"",dates=[person.born&&`born ${dateText(person.born)}`,person.died&&`died ${dateText(person.died)}`].filter(Boolean).join(", ");
            return <button type="button" key={card.key} data-card={card.key} className="family-tree-card" data-focus={card.key===focus||undefined} tabIndex={card.key===active?0:-1}
              style={{left:PAD+card.x,top:PAD+card.y,width:CARD.width,height:CARD.height}} title={card.person.id===focus?`Open ${person.name}`:`Show the tree of ${person.name}`}
              aria-current={card.key===focus?"true":undefined} aria-label={[person.name,dates,kind&&`${kind.toLowerCase()} link`,placeText(card)].filter(Boolean).join(", ")}
              onFocus={()=>setCurrent(card.key)} onClick={()=>choose(card)} onKeyDown={event=>keyDown(event,card)}>
              <span className="family-tree-portrait">{initials(person.name)}{session&&photo?.state==="available"&&<FamilyThumbnail session={session} folder={photo.folder} path={photo.path} version={photo.version} name=""/>}</span>
              <span className="family-tree-text"><strong>{person.name}</strong><small>{years||"Dates unknown"}</small>{(kind||card.repeat||card.more)&&<small className="family-tree-note">{[kind,card.repeat&&"Shown twice",card.more&&"More relatives"].filter(Boolean).join(" · ")}</small>}</span>
            </button>;})}</div>
        </div>
      </div>
    </div>
    <p className="family-tree-hint">Choose a person to redraw the tree around them. Choose them again to open their profile. Arrow keys move between relatives.</p>
    {printing&&<PrintChart layout={layout} focus={focus} title={`Family tree of ${chosen.name}`} onDone={()=>setPrinting(false)}/>}
  </section>;
}
