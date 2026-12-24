import {cleanup,fireEvent,render,screen,within} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {Images,Settings} from "lucide-react";
import {AppSidebar} from "./AppSidebar";
import {saveSetting} from "./userData";
vi.mock("./userData",()=>({readSetting:(key:string)=>localStorage.getItem(key),saveSetting:vi.fn((key:string,value:string)=>localStorage.setItem(key,value))}));
beforeEach(()=>{localStorage.clear();vi.clearAllMocks();});
afterEach(cleanup);
it("remembers the menu width while keeping workspace, navigation and appearance accessible",()=>{
  const onWorkspace=vi.fn(),onCreateWorkspace=vi.fn(),onNavigate=vi.fn(),onTheme=vi.fn();
  const props={items:[{id:"library",title:"Library",icon:Images},{id:"settings",title:"Settings",icon:Settings}],view:"library",onNavigate,workspaces:[{id:"a",name:"Family",root:"A"},{id:"b",name:"Travel",root:"B"}],workspace:"a",onWorkspace,onCreateWorkspace,theme:"light",onTheme,version:"0.56.12"};
  const first=render(<AppSidebar {...props}/>);
  expect(screen.getByRole("button",{name:"Collapse menu"}).getAttribute("aria-expanded")).toBe("true");
  fireEvent.click(screen.getByRole("button",{name:"Collapse menu"}));
  expect(screen.getByRole("button",{name:"Expand menu"}).getAttribute("aria-expanded")).toBe("false");
  expect(saveSetting).toHaveBeenLastCalledWith("openphoto.sidebarCollapsed","true");
  fireEvent.change(screen.getByRole("combobox",{name:"Active workspace"}),{target:{value:"b"}});expect(onWorkspace).toHaveBeenCalledWith("b");
  fireEvent.change(screen.getByRole("combobox",{name:"Active workspace"}),{target:{value:"__new__"}});expect(onCreateWorkspace).toHaveBeenCalledOnce();
  fireEvent.click(screen.getByRole("button",{name:"Settings"}));expect(onNavigate).toHaveBeenCalledWith("settings");
  fireEvent.click(screen.getByRole("button",{name:"Dark"}));expect(onTheme).toHaveBeenCalledWith("dark");
  expect(screen.getByRole("button",{name:"Library"}).getAttribute("aria-current")).toBe("page");
  first.unmount();render(<AppSidebar {...props}/>);
  expect(screen.getByRole("button",{name:"Expand menu"})).toBeTruthy();
  fireEvent.click(screen.getByRole("button",{name:"Expand menu"}));expect(saveSetting).toHaveBeenLastCalledWith("openphoto.sidebarCollapsed","false");
});

it("opens one vault entry after three version clicks and supports keyboard access in the collapsed rail",()=>{
 const onVault=vi.fn();render(<AppSidebar items={[]} view="library" onNavigate={()=>{}} workspaces={[]} workspace="" onWorkspace={()=>{}} onCreateWorkspace={()=>{}} theme="light" onTheme={()=>{}} version="0.56.89" onVault={onVault}/>);
 const entry=screen.getByRole("button",{name:"Open-Photo version; press Enter for private vault"});fireEvent.click(entry);fireEvent.click(entry);expect(onVault).not.toHaveBeenCalled();fireEvent.click(entry);expect(onVault).toHaveBeenCalledOnce();fireEvent.keyDown(entry,{key:"Enter"});expect(onVault).toHaveBeenCalledTimes(2);fireEvent.click(screen.getByRole("button",{name:"Collapse menu"}));fireEvent.keyDown(screen.getByRole("button",{name:"Open-Photo version; press Enter for private vault"}),{key:" "});expect(onVault).toHaveBeenCalledTimes(3);
});

it("shows a plain version without a vault entry when the vault is not offered",()=>{
 render(<AppSidebar items={[]} view="library" onNavigate={()=>{}} workspaces={[]} workspace="" onWorkspace={()=>{}} onCreateWorkspace={()=>{}} theme="light" onTheme={()=>{}} version="0.56.89"/>);
 expect(screen.getByText("v0.56.89 preview")).toBeTruthy();expect(screen.queryByRole("button",{name:/vault/i})).toBeNull();expect(document.body.innerHTML).not.toMatch(/private vault/i);
 fireEvent.click(screen.getByRole("button",{name:"Collapse menu"}));expect(screen.getByRole("img",{name:"Open-Photo v0.56.89 preview"})).toBeTruthy();expect(document.body.innerHTML).not.toMatch(/private vault/i);
});

it("offers the workspace placeholder only as a label, since choosing it did nothing",()=>{
 const onWorkspace=vi.fn();render(<AppSidebar items={[]} view="library" onNavigate={()=>{}} workspaces={[{id:"a",name:"Family",root:"A"}]} workspace="a" onWorkspace={onWorkspace} onCreateWorkspace={()=>{}} theme="light" onTheme={()=>{}} version="0.56.89"/>);
 expect((screen.getByRole("option",{name:"Select a workspace"}) as HTMLOptionElement).disabled).toBe(true);
});

const grouped=[{id:"library",title:"Library",icon:Images,group:"Browse"},{id:"tags",title:"Tags",icon:Images,group:"Organize"},{id:"map",title:"Map",icon:Images,group:"Browse"},{id:"settings",title:"Settings",icon:Settings}];
const sidebar=(view:string)=><AppSidebar items={grouped} view={view} onNavigate={()=>{}} workspaces={[]} workspace="" onWorkspace={()=>{}} onCreateWorkspace={()=>{}} theme="light" onTheme={()=>{}} version="0.56.89"/>;
it.each([["expanded",false],["collapsed",true]])("groups entries by name and keeps the rest at the bottom when %s",(_,collapse)=>{
 render(sidebar("map"));if(collapse)fireEvent.click(screen.getByRole("button",{name:"Collapse menu"}));
 const nav=within(screen.getByRole("navigation",{name:"Main navigation"}));
 const titles=(group:string)=>within(nav.getByRole("group",{name:group})).getAllByRole("button").map(button=>button.title);
 expect(titles("Browse")).toEqual(["Library","Map"]);expect(titles("Organize")).toEqual(["Tags"]);expect(titles("Folders and settings")).toEqual(["Settings"]);
 expect(nav.getAllByRole("button").map(button=>button.title)).toEqual(["Library","Map","Tags","Settings"]);
 expect(nav.getAllByRole("button").filter(button=>button.getAttribute("aria-current")==="page").map(button=>button.title)).toEqual(["Map"]);
});
