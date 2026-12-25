import {useEffect,useId,useRef,useState} from "react";
import {Info,ChevronRight,Images,Layers3,Monitor,Moon,PanelLeftClose,PanelLeftOpen,Sun,type LucideIcon} from "lucide-react";
import type {Workspace} from "./libraryWorkspace";
import {readSetting,saveSetting} from "./userData";

type Item<T extends string>={id:T;title:string;icon:LucideIcon;group?:string};
/** Items show under their group, in the order given. Items without a group stay at the bottom. */
type Props<T extends string>={items:Item<T>[];view:T;onNavigate:(view:T)=>void;workspaces:Workspace[];workspace:string;onWorkspace:(id:string)=>void;onCreateWorkspace:()=>void;theme:string;onTheme:(theme:"light"|"dark"|"system")=>void;version:string;onVault?:()=>void};
/** Width is an explicit app preference. Compact rows never stretch with the window height. */
export function AppSidebar<T extends string>({items,view,onNavigate,workspaces,workspace,onWorkspace,onCreateWorkspace,theme,onTheme,version,onVault}:Props<T>){
  const [collapsed,setCollapsed]=useState(()=>readSetting("openphoto.sidebarCollapsed")==="true");
  useEffect(()=>saveSetting("openphoto.sidebarCollapsed",String(collapsed)),[collapsed]);
  const clicks=useRef({count:0,time:0});
  function versionClick(){const now=Date.now();clicks.current={count:now-clicks.current.time<=800?clicks.current.count+1:1,time:now};if(clicks.current.count>=3){clicks.current.count=0;onVault?.();}}
  const versionText=version?`v${version} preview`:"Development preview";
  const versionButton=!onVault?(collapsed?<span className="vault-version-collapsed" role="img" aria-label={`Open-Photo ${versionText}`} title={versionText}><Info size={18}/></span>:<span>{versionText}</span>):<button type="button" className={collapsed?"icon-button vault-version-collapsed":"vault-version"} aria-label="Open-Photo version; press Enter for private vault" title={collapsed?`${version?`v${version}`:"Development preview"} · Private vault: Enter or triple-click`:"Private vault: Enter or triple-click"} onClick={versionClick} onKeyDown={event=>{if(event.key==="Enter"||event.key===" "){event.preventDefault();clicks.current.count=0;onVault?.();}}}>{collapsed?<Info size={18}/>:version?`v${version} preview`:"Development preview"}</button>;
  const workspaceName=workspaces.find(w=>w.id===workspace)?.name||"Select a workspace";
  const labelId=useId(),groups=[...new Set(items.flatMap(item=>item.group||[]))],bottom=items.filter(item=>!item.group);
  const entry=({id,title,icon:Icon}:Item<T>)=><button key={id} className={view===id?"nav-button active":"nav-button"} onClick={()=>onNavigate(id)} title={title} aria-label={title} aria-current={view===id?"page":undefined}><Icon size={18}/><span className="nav-label">{title}</span>{view===id&&<ChevronRight size={16} className="nav-chevron"/>}</button>;
  return <aside className="sidebar" data-collapsed={collapsed} aria-label="Application sidebar">
    <div className="sidebar-header"><div className="brand" aria-label="Open-Photo"><div className="brand-mark"><Images size={23}/></div><div className="brand-copy"><strong>Open-Photo</strong><small>YOUR PHOTO LIBRARY</small></div></div>
      <button className="icon-button sidebar-toggle" aria-label={collapsed?"Expand menu":"Collapse menu"} title={collapsed?"Expand menu":"Collapse menu"} aria-expanded={!collapsed} aria-controls="app-navigation" onClick={()=>setCollapsed(value=>!value)}>{collapsed?<PanelLeftOpen size={20}/>:<PanelLeftClose size={20}/>}</button>
    </div>
    <div className="sidebar-workspace" title={`Workspace: ${workspaceName}`}><label><span className="workspace-label">Workspace</span><span className="workspace-picker"><Layers3 className="workspace-picker-icon" size={20} aria-hidden="true"/><select className="workspace-select" aria-label="Active workspace" value={workspace} onChange={event=>event.target.value==="__new__"?onCreateWorkspace():onWorkspace(event.target.value)}><option value="" disabled>Select a workspace</option>{workspaces.map(w=><option key={w.id} value={w.id}>{w.name}</option>)}<option value="__new__">+ Add new workspace…</option></select></span></label></div>
    <nav id="app-navigation" className="sidebar-nav" aria-label="Main navigation">
      <div className="nav-groups">{groups.map((group,index)=><div key={group} className="nav-group" role="group" aria-labelledby={`${labelId}-${index}`}><span id={`${labelId}-${index}`} className="sidebar-label nav-group-label">{group}</span>{items.filter(item=>item.group===group).map(entry)}</div>)}</div>
      {bottom.length>0&&<div className="nav-group nav-bottom" role="group" aria-label="Folders and settings">{bottom.map(entry)}</div>}
    </nav>
    <div className="sidebar-theme" role="group" aria-label="Appearance"><span className="sidebar-label">APPEARANCE</span><div className="theme-options sidebar-theme-options">{([{id:"light",label:"Light",Icon:Sun},{id:"dark",label:"Dark",Icon:Moon},{id:"system",label:"System",hint:"Follow the Windows setting",Icon:Monitor}] as {id:"light"|"dark"|"system";label:string;hint?:string;Icon:LucideIcon}[]).map(({id,label,hint,Icon})=><button key={id} className={theme===id?"theme-option selected":"theme-option"} onClick={()=>onTheme(id)} title={hint||label} aria-label={label} aria-pressed={theme===id}><Icon size={16}/><span className="theme-label">{label}</span></button>)}</div></div>
    {collapsed?versionButton:<div className="sidebar-footer">Open-Photo {versionButton}</div>}
  </aside>;
}
