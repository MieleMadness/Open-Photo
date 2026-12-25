import {useMemo,useState} from "react";

export type MonthStart={key:string;year:number;month:number;index:number;fileDates:boolean};
type Dated={capture_local?:string|null};

/** Where each month starts in a list sorted by date. */
export function monthStarts<T extends Dated>(items:readonly T[],dateOf:(item:T)=>Date):MonthStart[]{
  const starts:MonthStart[]=[];
  items.forEach((item,index)=>{
    const date=dateOf(item),year=date.getFullYear(),month=date.getMonth(),key=`${year}-${month+1}`;
    const last=starts.at(-1);
    if(last?.key===key){if(item.capture_local)last.fileDates=false;}
    else starts.push({key,year,month,index,fileDates:!item.capture_local});
  });
  return starts;
}
/** The month of the last item in the top row, so a month that starts partway through a row still counts. */
export function monthAt(starts:readonly MonthStart[],top:number,rowHeight:number,columns:number):MonthStart|undefined{
  const last=(Math.round(top/rowHeight)+1)*columns-1;
  let low=0,high=starts.length-1;
  while(low<high){const middle=Math.ceil((low+high)/2);if(starts[middle].index<=last)low=middle;else high=middle-1;}
  return starts[low];
}

/** Shows the month at the top of the library and scrolls to another one. Filters stay as they are. */
export function LibraryMonths<T extends Dated>({items,dateOf,host,scrollTop,rowHeight,columns}:{
  items:readonly T[];dateOf:(item:T)=>Date;host:HTMLElement|null;scrollTop:number;rowHeight:number;columns:number;
}){
  const starts=useMemo(()=>monthStarts(items,dateOf),[items,dateOf]);
  const options=useMemo(()=>starts.map(({key,year,month,fileDates})=><option key={key} value={key}>{new Date(year,month,1).toLocaleDateString(undefined,{year:"numeric",month:"long"})}{fileDates?" · file date":""}</option>),[starts]);
  // The end of the list cannot scroll to the top. Keep showing the chosen month until the user scrolls.
  const [chosen,setChosen]=useState<{key:string;top:number;starts:MonthStart[];layout:string}|null>(null);
  if(starts.length<2)return null;
  const layout=`${rowHeight}:${columns}`;
  const current=chosen&&chosen.starts===starts&&chosen.layout===layout&&Math.abs(chosen.top-scrollTop)<=1?chosen.key:monthAt(starts,scrollTop,rowHeight,columns)?.key;
  return <label className="sort-control library-months">Go to <select aria-label="Go to month" value={current} disabled={!host} onChange={event=>{
    const start=starts.find(item=>item.key===event.target.value);
    if(!start||!host)return;
    host.scrollTop=Math.floor(start.index/columns)*rowHeight;
    setChosen({key:start.key,top:host.scrollTop,starts,layout});
  }}>{options}</select></label>;
}
