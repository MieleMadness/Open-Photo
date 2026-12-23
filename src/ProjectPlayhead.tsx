import {createContext,useContext,useImperativeHandle,useRef,useState,type ReactNode,type Ref} from "react";

const Position=createContext(0);
export type ProjectClock={read:()=>number;set:(seconds:number)=>void};

// Keep preview ticks local to the time-dependent controls. The workspace passes
// stable children between ticks, so the media bin and clip rows can stay mounted
// without rebuilding. Seek commands must see the latest time even mid-transition.
export function ProjectPlayhead({clock,children}:{clock:Ref<ProjectClock>;children:ReactNode}){
  const [seconds,setSeconds]=useState(0);
  const current=useRef(0);
  useImperativeHandle(clock,()=>({
    read:()=>current.current,
    set(value:number){current.current=value;setSeconds(value);}
  }),[]);
  return <Position.Provider value={seconds}>{children}</Position.Provider>;
}

export function AtPlayhead({children}:{children:(seconds:number)=>ReactNode}){
  const seconds=useContext(Position);
  return children(seconds);
}
