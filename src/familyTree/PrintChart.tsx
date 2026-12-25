import {useEffect} from "react";
import {createPortal} from "react-dom";
import {lifeYears} from "./dates";
import {CARD,linePath,type Card,type TreeLayout} from "./layout";

/** One sheet that fits on both A4 and Letter paper, sideways, in CSS pixels. */
export const SHEET={width:964,height:640} as const;
/** Smaller text than this is hard to read, so the chart continues on more sheets. */
const SMALLEST=.6,TILED=.8;

export type Sheet={x:number;y:number;width:number;height:number;scale:number};
/** The whole chart on one sheet when it stays readable, otherwise a grid of sheets without the empty ones. */
export function sheets(layout:TreeLayout):Sheet[]{
  const one=Math.min(1,SHEET.width/layout.width,SHEET.height/layout.height);
  if(one>=SMALLEST)return [{x:0,y:0,width:layout.width,height:layout.height,scale:one}];
  const width=SHEET.width/TILED,height=SHEET.height/TILED,used=new Map<string,Sheet>();
  // A card on an edge is drawn on every sheet it touches.
  for(const card of layout.cards)for(const right of [0,CARD.width])for(const low of [0,CARD.height]){
    const column=Math.floor((card.x+right)/width),row=Math.floor((card.y+low)/height);
    used.set(`${row} ${column}`,{x:column*width,y:row*height,width,height,scale:TILED});
  }
  return [...used.values()].sort((a,b)=>a.y-b.y||a.x-b.x);
}

const wide=/[\u1100-\u11ff\u2e80-\ua4cf\uac00-\ud7af\uf900-\ufaff\uff00-\uff60]/;
const size=(text:string)=>[...text].reduce((sum,letter)=>sum+(wide.test(letter)?2:1),0);
/** Up to two lines, because a printed name cannot be opened to read the rest. */
export function nameLines(name:string,longest=23):string[]{
  const lines=[""];
  for(let word of name.trim().split(/\s+/)){
    const last=lines[lines.length-1],joined=last?`${last} ${word}`:word;
    if(size(joined)<=longest){lines[lines.length-1]=joined;continue;}
    if(last)lines.push("");
    while(size(word)>longest){
      let part="";for(const letter of word){if(size(part+letter)>longest)break;part+=letter;}
      lines[lines.length-1]=part;lines.push("");word=word.slice(part.length);
    }
    lines[lines.length-1]=word;
  }
  const kept=lines.filter(Boolean);
  return kept.length>2?[kept[0],`${[...kept[1]].slice(0,-1).join("")}…`]:kept;
}

function Person({card,focus}:{card:Card;focus:string}){
  const lines=nameLines(card.person.name),years=lifeYears(card.person)||"Dates unknown",note=[card.repeat&&"Shown twice",card.more&&"More relatives"].filter(Boolean).join(" · ");
  const rows=[...lines,years,...(note&&lines.length<2?[note]:[])],top=card.y+CARD.height/2-(rows.length-1)*9+5;
  return <g><rect x={card.x} y={card.y} width={CARD.width} height={CARD.height} rx={8} data-focus={card.key===focus||undefined}/>
    {rows.map((row,index)=><text key={index} x={card.x+CARD.width/2} y={top+index*18} data-name={index<lines.length||undefined}>{row}</text>)}</g>;
}

/** Draws the shown tree in black on white, opens the print window once, and then goes away. */
export function PrintChart({layout,focus,title,onDone}:{layout:TreeLayout;focus:string;title:string;onDone:()=>void}){
  useEffect(()=>{
    const before=document.title;
    // The print window offers the document's title as the name of a PDF.
    document.title=title;
    window.addEventListener("afterprint",onDone);
    const timer=setTimeout(()=>{try{window.print();}catch{onDone();}});
    return()=>{clearTimeout(timer);window.removeEventListener("afterprint",onDone);document.title=before;};
  },[]); // eslint-disable-line react-hooks/exhaustive-deps
  const pages=sheets(layout),byKey=new Map(layout.cards.map(card=>[card.key,card]));
  return createPortal(<div className="family-print" aria-hidden="true"><style>{"@page{size:landscape;margin:10mm}"}</style>
    {pages.map((sheet,index)=><section key={index}><header>{title}{pages.length>1&&` · Sheet ${index+1} of ${pages.length}, row ${Math.round(sheet.y/sheet.height)+1}, column ${Math.round(sheet.x/sheet.width)+1}`}</header>
      <svg width={sheet.width*sheet.scale} height={sheet.height*sheet.scale} viewBox={`${sheet.x} ${sheet.y} ${sheet.width} ${sheet.height}`}>
        {layout.lines.map(line=><path key={line.key} d={linePath(line,byKey)} data-kind={line.kind} data-ended={line.ended||undefined}/>)}
        {layout.cards.filter(card=>card.x<sheet.x+sheet.width&&card.x+CARD.width>sheet.x&&card.y<sheet.y+sheet.height&&card.y+CARD.height>sheet.y).map(card=><Person key={card.key} card={card} focus={focus}/>)}
      </svg></section>)}</div>,document.body);
}
