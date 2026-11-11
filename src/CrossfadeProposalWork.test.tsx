import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {save} from "@tauri-apps/plugin-dialog";
import {CrossfadeProposalEditor} from "./CrossfadeProposalEditor";
import {SequenceSession,type LoadedSequence} from "./videoSequence";
import {projectSaveState} from "./projectSession";
import {defaultEdits} from "./videoProject";
import type {TransitionState} from "./workspaceTransitions";

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
vi.mock("@tauri-apps/plugin-dialog",()=>({save:vi.fn(),open:vi.fn()}));
vi.mock("./userData",()=>({flushSettings:vi.fn(async()=>{})}));
let releases:(()=>void)[]=[],sources:SequenceSession[]=[];
function deferred<T>(fallback:T){let resolve!:(value:T)=>void,reject!:(error:unknown)=>void;const promise=new Promise<T>((yes,no)=>{resolve=yes;reject=no;});releases.push(()=>resolve(fallback));return {promise,resolve,reject};}
function state():TransitionState{return {project:{revision:1,hash:"a".repeat(64)},revision:0,record:null,stale:false,history:[{revision:3,supported:true}],timing:null,seek:null,portable:"mocked portable project"};}
function props(){
  const loaded:LoadedSequence={project:{schema_version:3,id:"p",title:"Timeline",assets:[{id:"photo",relative_path:"still.jpg",sha256:"1".repeat(64),bytes:5,media:{kind:"photo",width:96,height:64}}],clips:[{id:"clip",asset_id:"photo",source_in:{ticks:"0",time_base:"1/1000000"},source_out:{ticks:"3000000",time_base:"1/1000000"},edits:defaultEdits()}],output:{width:1920,height:1080,fit:"fit"},frame_rate:30},revision:1,sources:[]};
  const session=new SequenceSession("/fixture",loaded,"w");sources.push(session);
  return {session,present:true,disabled:false,flushRef:{current:null},onEdited:vi.fn(),onPresence:vi.fn(),onBusy:vi.fn(),onRecovered:vi.fn(),onPreview:vi.fn(async()=>{}),onExport:vi.fn(async()=>{}),canPreview:false,canExport:false};
}
beforeEach(()=>{releases=[];sources=[];vi.mocked(invoke).mockImplementation(async command=>{
  if(command==="workspace_transition_capabilities")return {rendering:false,reason:"Fixture"};
  if(command==="edit_workspace_video_transitions")return state();
  if(command==="write_transition_proposal_copy")return;
  throw Error(`Unexpected command: ${command}`);
});});
afterEach(async()=>{cleanup();releases.forEach(finish=>finish());await act(async()=>{});sources.forEach(source=>{source.discard();source.release();});expect(projectSaveState().pending).toBe(false);vi.resetAllMocks();});
async function ready(){await screen.findByText("Proposal saved locally · revision 0");await waitFor(()=>expect(projectSaveState().pending).toBe(false));}
it.each([false,true])("observes the %s historical copy chooser continuously through the native write",async historical=>{
  const chosen=deferred<string|null>(null),written=deferred<void>(undefined),normal=vi.mocked(invoke).getMockImplementation()!;vi.mocked(save).mockReturnValue(chosen.promise);vi.mocked(invoke).mockImplementation((command,args)=>command==="write_transition_proposal_copy"?written.promise:normal(command,args));
  const ui=render(<CrossfadeProposalEditor {...props()}/>);await ready();if(historical)fireEvent.change(screen.getByLabelText("Saved crossfade revision"),{target:{value:"3"}});
  fireEvent.click(screen.getByText(historical?"Save historical project copy…":"Save crossfade project copy…"));await waitFor(()=>expect(save).toHaveBeenCalledOnce());expect(projectSaveState().pending).toBe(true);
  await act(async()=>chosen.resolve("/copies/crossfade.json"));await waitFor(()=>expect(invoke).toHaveBeenCalledWith("write_transition_proposal_copy",{document:"mocked portable project",destination:"/copies/crossfade.json"}));ui.unmount();expect(projectSaveState().pending).toBe(true);await act(async()=>written.resolve());expect(projectSaveState().pending).toBe(false);
});
it("keeps a cancelled chooser observed after unmount until it returns",async()=>{
  const chosen=deferred<string|null>(null);vi.mocked(save).mockReturnValue(chosen.promise);const ui=render(<CrossfadeProposalEditor {...props()}/>);await ready();fireEvent.click(screen.getByText("Save crossfade project copy…"));await waitFor(()=>expect(save).toHaveBeenCalledOnce());ui.unmount();expect(projectSaveState().pending).toBe(true);await act(async()=>chosen.resolve(null));expect(projectSaveState().pending).toBe(false);expect(vi.mocked(invoke).mock.calls.some(([c])=>c==="write_transition_proposal_copy")).toBe(false);
});
it("releases failed copy work and allows an explicit retry",async()=>{
  const written=deferred<void>(undefined),normal=vi.mocked(invoke).getMockImplementation()!;let writes=0;vi.mocked(save).mockResolvedValue("/copies/crossfade.json");vi.mocked(invoke).mockImplementation((command,args)=>command==="write_transition_proposal_copy"?(++writes===1?written.promise:Promise.resolve()):normal(command,args));render(<CrossfadeProposalEditor {...props()}/>);await ready();fireEvent.click(screen.getByText("Save crossfade project copy…"));await waitFor(()=>expect(writes).toBe(1));await act(async()=>written.reject(Error("Copy failed")));await screen.findByText(/Copy failed/);expect(projectSaveState().pending).toBe(false);fireEvent.click(screen.getByText("Save crossfade project copy…"));await waitFor(()=>expect(writes).toBe(2));await screen.findByText("Saved the complete timeline and crossfades as a new project file.");expect(projectSaveState().pending).toBe(false);
});
it("deduplicates rapid copy actions while the chooser is pending",async()=>{
  const chosen=deferred<string|null>(null);vi.mocked(save).mockReturnValue(chosen.promise);render(<CrossfadeProposalEditor {...props()}/>);await ready();const button=screen.getByText("Save crossfade project copy…");fireEvent.click(button);fireEvent.click(button);await waitFor(()=>expect(save).toHaveBeenCalledOnce());await act(async()=>chosen.resolve(null));expect(projectSaveState().pending).toBe(false);
});
