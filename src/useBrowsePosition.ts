import {useEffect,useLayoutEffect,useRef,type UIEvent} from "react";

type Item={path:string};
type Layout={items:readonly Item[];columns:number;rowHeight:number};
/** The item at the top of the list, with the layout it was seen in. No index means the start of the list. */
type Place=Layout&{index:number|null;top:number};

export function placeAt(layout:Layout|null,top:number):Place{
  if(!layout||top<=0||!layout.items.length)return {items:[],columns:1,rowHeight:1,index:null,top:0};
  // A row that is mostly scrolled away no longer reads as the top one.
  const index=Math.min(layout.items.length-1,Math.round(top/layout.rowHeight)*layout.columns);
  return {...layout,index,top};
}
/** Find a remembered item again. If it was removed, use the nearest item that followed or preceded it. */
export function locatePlace(place:Place,{items,columns,rowHeight}:Layout):number{
  if(place.index===null||!items.length)return 0;
  const positions=new Map(items.map((item,index)=>[item.path,index]));
  let index:number|undefined;
  for(let at=place.index;index===undefined&&at<place.items.length;at++)index=positions.get(place.items[at].path);
  for(let at=place.index-1;index===undefined&&at>=0;at--)index=positions.get(place.items[at].path);
  if(index===undefined)return 0;
  if(index===place.index&&columns===place.columns&&rowHeight===place.rowHeight)return place.top;
  return Math.floor(index/columns)*rowHeight;
}

/**
 * Own the library list's scroll position. The list unmounts with the library view and returns to the
 * same place while it shows the same filters and layout. Any other change starts at the top, except
 * that clearing the last filter returns to the item seen before the first one.
 */
export function useBrowsePosition({host,scope,viewKey,filtered,items,columns,rowHeight,onPosition}:Layout&{
  host:HTMLElement|null;scope:string;viewKey:string;filtered:boolean;onPosition:(top:number)=>void;
}){
  const frame=useRef<number|null>(null);
  const state=useRef({
    scope,key:"",top:0,filtered:false,mounted:null as HTMLElement|null,
    /** The unfiltered list as last shown. */
    shown:null as Layout|null,
    /** The place to return to once every filter is cleared. */
    saved:null as Place|null,
    /** The restored place, kept until the user scrolls so late width changes cannot move it. */
    held:null as Place|null,
  });
  useLayoutEffect(()=>{
    const current=state.current;
    if(current.scope!==scope)Object.assign(current,{scope,filtered:false,shown:null,saved:null,held:null});
    if(filtered&&!current.filtered)current.saved??=current.held??placeAt(current.shown,current.top);
    current.filtered=filtered;
    const moved=current.key!==viewKey||current.mounted!==host;
    if(current.key!==viewKey){current.key=viewKey;current.top=0;current.held=null;}
    current.mounted=host;
    if(!host)return;
    if(!filtered){
      if(current.saved){current.held=current.saved;current.saved=null;}
      current.shown={items,columns,rowHeight};
    }
    if(!moved&&!current.held)return;
    if(frame.current!==null){cancelAnimationFrame(frame.current);frame.current=null;}
    host.scrollTop=current.held?locatePlace(current.held,{items,columns,rowHeight}):current.top;
    current.top=host.scrollTop;
    onPosition(current.top);
  },[host,scope,viewKey,filtered,items,columns,rowHeight,onPosition]);
  useEffect(()=>()=>{if(frame.current!==null)cancelAnimationFrame(frame.current);},[]);
  return (event:UIEvent<HTMLElement>)=>{
    const next=event.currentTarget.scrollTop;
    if(Math.abs(next-state.current.top)>1)state.current.held=null;
    state.current.top=next;
    if(frame.current!==null)cancelAnimationFrame(frame.current);
    frame.current=requestAnimationFrame(()=>{frame.current=null;onPosition(next);});
  };
}
