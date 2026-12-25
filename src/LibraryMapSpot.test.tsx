import {act,cleanup,fireEvent,render,screen,within} from "@testing-library/react";
import {afterEach,expect,it,vi} from "vitest";
vi.hoisted(()=>{(window as unknown as Record<string,unknown>).__TAURI_INTERNALS__={};});
import {invoke} from "@tauri-apps/api/core";
import App from "./App";

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn(),convertFileSrc:(path:string)=>path}));
vi.mock("@tauri-apps/api/app",()=>({getVersion:async()=>"0.56.2"}));
vi.mock("@tauri-apps/plugin-dialog",()=>({open:vi.fn(),save:vi.fn()}));
vi.mock("@tauri-apps/api/event",()=>({listen:vi.fn(async()=>()=>{})}));
vi.mock("./PhotoMap",()=>({default:({points,onChoose}:{points:{path:string}[];onChoose:(path:string,paths?:string[])=>void})=><button onClick={()=>onChoose(points[0].path,points.map(point=>point.path))}>Spot</button>}));
vi.mock("./VideoExportPanel",()=>({VideoExportPanel:()=>null}));
vi.mock("./ProjectSaveGuard",()=>({ProjectSaveGuard:()=>null}));
afterEach(async()=>{cleanup();await act(async()=>{});vi.unstubAllGlobals();});

it("moves through everything at a map spot, not through the whole library",async()=>{
  const ROOT="C:\\Home",photos=["a","b","c","d"].map((name,index)=>({path:`${ROOT}\\${name}.jpg`,name:`${name}.jpg`,extension:"jpg",bytes:1,modified_unix:1000-index}));
  localStorage.clear();
  localStorage.setItem("openphoto.workspaces",JSON.stringify([{id:"home",name:"Home",root:ROOT,roots:[ROOT]}]));localStorage.setItem("openphoto.activeWorkspace","home");
  vi.stubGlobal("matchMedia",()=>({matches:false,addEventListener:()=>{},removeEventListener:()=>{}}));
  vi.mocked(invoke).mockImplementation(async command=>command==="saved_library"?{photos,scanned_files:4,truncated:false,incomplete:false,errors:[]}:
    command==="gps_for_photos"?[photos[1],photos[3]].map(({path})=>({path,lat:1,lon:1})):command==="preview_image"?"data:image/png;base64,preview":
    command==="ai_runtime_status"?{directml_compiled:true,directml_available:false,cpu_fallback:true,automatic_policy:"CPU fallback"}:[]);
  render(<App/>);await screen.findByText("a.jpg");
  fireEvent.click(within(screen.getByRole("navigation",{name:"Main navigation"})).getByRole("button",{name:"Map"}));
  fireEvent.click(await screen.findByRole("button",{name:"Spot"}));
  const dialog=screen.getByRole("dialog",{name:"File details"}),title=()=>dialog.querySelector(".file-summary strong")!.textContent,button=(name:string)=>within(dialog).getByRole("button",{name}) as HTMLButtonElement;
  expect(title()).toBe("b.jpg");expect(button("Previous item").disabled).toBe(true);
  fireEvent.click(button("Next item"));expect(title()).toBe("d.jpg");expect(button("Next item").disabled).toBe(true);
});
