import {useLayoutEffect,useRef,useState,type KeyboardEvent,type MouseEvent} from "react";
import {createPortal} from "react-dom";
import {invoke} from "@tauri-apps/api/core";
import {FolderOpen} from "lucide-react";
import {useScopedTask} from "./useScopedTask";
import {flushSettings} from "./userData";
import {revealMenuPosition} from "./revealMenuPosition";
import "./fileRevealMenu.css";

type Target={scope:string;root:string;path:string;trigger:HTMLButtonElement;x:number;y:number};

/** One contextual action for both virtualized library layouts. Never change selection. */
export function useFileRevealMenu(workspaceId:string,scope:string,enabled:boolean){
  const [target,setTarget]=useState<Target|null>(null);
  const panel=useRef<HTMLDivElement>(null);
  const action=useRef<HTMLButtonElement>(null);
  const task=useScopedTask<void>(scope);
  const active=enabled&&target?.scope===scope?target:null;
  // Clear old menu intent even if the user later returns to the same scope.
  useLayoutEffect(()=>{setTarget(null);},[scope,enabled]);
  function dismiss(restore:boolean){
    setTarget(null);
    if(restore&&active?.trigger.isConnected)active.trigger.focus({preventScroll:true});
  }
  // Filtering or virtualization can remove the button without changing scope.
  useLayoutEffect(()=>{
    if(active&&!active.trigger.isConnected)setTarget(null);
  });
  useLayoutEffect(()=>{
    if(!active?.trigger.isConnected)return;
    const element=panel.current;
    if(!element)return;
    const rect=element.getBoundingClientRect();
    const position=revealMenuPosition(active.x,active.y,rect.width,rect.height,window.innerWidth,window.innerHeight);
    element.style.left=`${position.left}px`;
    element.style.top=`${position.top}px`;
    action.current?.focus({preventScroll:true});
    const outside=(event:Event)=>{if(!element.contains(event.target as Node))setTarget(null);};
    const close=()=>setTarget(null);
    document.addEventListener("pointerdown",outside,true);
    document.addEventListener("focusin",outside,true);
    const onScroll=(event:Event)=>{if(!(event.target instanceof Node)||!element.contains(event.target))close();};
    window.addEventListener("scroll",onScroll,true);
    window.addEventListener("resize",close);
    window.addEventListener("blur",close);
    return()=>{
      document.removeEventListener("pointerdown",outside,true);
      document.removeEventListener("focusin",outside,true);
      window.removeEventListener("scroll",onScroll,true);
      window.removeEventListener("resize",close);
      window.removeEventListener("blur",close);
    };
  },[active]);
  function bindings(root:string,path:string){
    const available=enabled&&!!workspaceId&&!!root&&!!path;
    function open(trigger:HTMLButtonElement,x:number,y:number){
      if(available&&!task.busy)setTarget({scope,root,path,trigger,x,y});
    }
    return {
      "aria-haspopup":available?"menu" as const:undefined,
      "aria-expanded":available?active?.root===root&&active?.path===path:undefined,
      onContextMenu:(event:MouseEvent<HTMLButtonElement>)=>{
        if(!available)return;
        event.preventDefault();event.stopPropagation();
        const rect=event.currentTarget.getBoundingClientRect();
        const keyboardAnchor=event.clientX===0&&event.clientY===0;
        open(event.currentTarget,keyboardAnchor?rect.left:event.clientX,keyboardAnchor?rect.bottom:event.clientY);
      },
      onKeyDown:(event:KeyboardEvent<HTMLButtonElement>)=>{
        if(!available||!(event.key==="ContextMenu"||(event.shiftKey&&event.key==="F10")))return;
        event.preventDefault();event.stopPropagation();
        const rect=event.currentTarget.getBoundingClientRect();
        open(event.currentTarget,rect.left,rect.bottom);
      }
    };
  }
  const menu=active?createPortal(<div className="file-reveal-menu" ref={panel} role="menu" aria-label="Media actions" onKeyDown={event=>{
    if(event.key==="Escape"){event.preventDefault();event.stopPropagation();dismiss(true);}
    else if(event.key==="Tab"){dismiss(true);}
    else if(["ArrowUp","ArrowDown","Home","End"].includes(event.key)){event.preventDefault();action.current?.focus();}
  }}><button ref={action} type="button" role="menuitem" tabIndex={-1} disabled={task.busy} onClick={()=>{
    if(!active.trigger.isConnected){dismiss(false);return;}
    const {root,path,trigger}=active;
    dismiss(true);
    void task.run(async isCurrent=>{
      await flushSettings(["openphoto.activeWorkspace","openphoto.workspaces"]);
      if(!isCurrent()||!trigger.isConnected)return;
      await invoke<void>("reveal_file_location",{workspaceId,root,path});
    });
  }}><FolderOpen aria-hidden="true" size={17}/>Open File Location</button></div>,document.body):null;
  return {bindings,menu,error:task.error};
}
