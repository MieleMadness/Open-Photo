import {useState} from "react";
import {act,cleanup,fireEvent,render,screen} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {SequenceAudio} from "./SequenceAudio";
import {SequenceTitles} from "./SequenceTitles";
import {type SequenceProject,type SequenceSession,validSequence} from "./videoSequence";
import {defaultEdits} from "./videoProject";
import {editorDraftState} from "./editorDrafts";
import {reviewCleanup,type CleanupReview} from "./cleanupReview";

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
const selected=[{root:"C:\\Pictures",path:"C:\\Pictures\\photo.jpg",expected_source_version:"source-v1:fixture"}];
const report=():CleanupReview=>({read_only:true,blocked:false,blockers:[],selected_aliases:[],items:selected.map(item=>({...item,status:"current",notes:[],related:[]})),impact:{complete:false,items:selected.map(item=>({...item,references:[]})),limitations:["Incomplete"]},limitations:["Advisory"]});
function fixture():SequenceProject{return {
  schema_version:3,id:"project",title:"Project",frame_rate:30,output:{width:96,height:64,fit:"fit"},
  assets:[{id:"photo",relative_path:"photo.jpg",bytes:100,sha256:"0".repeat(64),media:{kind:"photo",width:96,height:64}}],
  clips:[{id:"clip",asset_id:"photo",source_in:{ticks:"0",time_base:"1/1000000"},source_out:{ticks:"10000000",time_base:"1/1000000"},edits:defaultEdits()}],
  titles:[{id:"title",text:"Saved title",start_seconds:0,end_seconds:3,x_percent:50,y_percent:50}],
  audio_sources:[{id:"song",relative_path:"song.wav",bytes:100,sha256:"1".repeat(64),info:{duration_seconds:10,stream:0,codec:"pcm_s16le",channels:2,sample_rate:48000}}],
  audio_tracks:[{id:"sound",asset_id:"song",start_seconds:1,source_in_seconds:0,duration_seconds:3,gain_percent:100,fade_in_seconds:1,fade_out_seconds:1}],
};}
function setup(kind:"audio"|"titles",initial=fixture()){
  expect(validSequence(initial)).toBe("");const commit=vi.fn();
  function Editor(){const [project,setProject]=useState(initial);const session={history:{present:project},commit:(next:SequenceProject)=>{const error=validSequence(next);if(error)throw Error(error);commit(next);setProject(next);}} as unknown as SequenceSession;
    return kind==="audio"?<SequenceAudio session={session} disabled={false} playhead={0} onImport={()=>{}} onRelink={()=>{}} onSeek={()=>{}} sourceStatuses={[]}/>:<SequenceTitles session={session} disabled={false} playhead={0}/>;
  }
  return {...render(<Editor/>),commit};
}
beforeEach(()=>{vi.mocked(invoke).mockReset();vi.mocked(invoke).mockImplementation(async name=>name==="start_library_recycle_review"?"draft-job":name==="review_library_recycle"?report():undefined);});
afterEach(()=>{cleanup();expect(editorDraftState().pending).toBe(false);});

it.each(["Audio start","Audio source offset","Audio duration","Audio volume","Audio fade in","Audio fade out"])("keeps a blank %s draft without silently saving zero",async label=>{
  const {commit}=setup("audio");const input=screen.getByRole("spinbutton",{name:label});
  fireEvent.change(input,{target:{value:""}});fireEvent.blur(input);
  expect((input as HTMLInputElement).value).toBe("");expect(input.getAttribute("aria-invalid")).toBe("true");
  expect(commit).not.toHaveBeenCalled();expect(editorDraftState().pending).toBe(true);
  await expect(reviewCleanup("one",selected)).rejects.toThrow(/Finish unsaved fields/);expect(invoke).not.toHaveBeenCalled();
});
it.each([
  ["Audio start","9"],["Audio source offset","8"],["Audio duration","1"],
  ["Audio volume","201"],["Audio volume","83.5"],["Audio fade in","3"],["Audio fade out","3"],
])("preserves invalid %s=%s and never submits an invalid model",(label,value)=>{
  const {commit}=setup("audio");const input=screen.getByRole("spinbutton",{name:label});
  fireEvent.change(input,{target:{value}});fireEvent.blur(input);
  expect((input as HTMLInputElement).value).toBe(value);expect(screen.getByRole("alert")).toBeTruthy();expect(commit).not.toHaveBeenCalled();
});
it("commits fractional audio timing once on blur and retains other unfinished fields",()=>{
  const {commit}=setup("audio");const offset=screen.getByLabelText("Audio source offset"),gain=screen.getByLabelText("Audio volume");
  fireEvent.change(gain,{target:{value:"999"}});fireEvent.blur(gain);
  fireEvent.change(offset,{target:{value:"0.123456"}});expect(commit).not.toHaveBeenCalled();fireEvent.blur(offset);
  expect(commit).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({audio_tracks:[expect.objectContaining({source_in_seconds:0.123456,gain_percent:100})]}));
  expect((gain as HTMLInputElement).value).toBe("999");expect(editorDraftState().pending).toBe(true);
  fireEvent.change(gain,{target:{value:"83"}});fireEvent.blur(gain);expect(editorDraftState().pending).toBe(false);expect(commit).toHaveBeenCalledTimes(2);
});
it.each([["Title start","3"],["Title end","0"],["Title end","11"]])("retains invalid title timing %s=%s",(label,value)=>{
  const {commit}=setup("titles");const input=screen.getByRole("spinbutton",{name:label});fireEvent.change(input,{target:{value}});fireEvent.blur(input);
  expect(commit).not.toHaveBeenCalled();expect(editorDraftState().pending).toBe(true);expect(input.getAttribute("aria-invalid")).toBe("true");
});
it("allows native-valid title timing below a centisecond without rounding",()=>{
  const {commit}=setup("titles");const input=screen.getByLabelText("Title end");fireEvent.change(input,{target:{value:"0.005"}});fireEvent.blur(input);
  expect(commit).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({titles:[expect.objectContaining({end_seconds:0.005})]}));expect(editorDraftState().pending).toBe(false);
});
it("keeps unfinished title text blocked through blur and releases on Escape",async()=>{
  const {commit}=setup("titles");const input=screen.getByRole("textbox",{name:"Title text"});
  fireEvent.change(input,{target:{value:""}});fireEvent.blur(input);
  await expect(reviewCleanup("one",selected)).rejects.toThrow(/Finish unsaved fields/);expect(commit).not.toHaveBeenCalled();
  fireEvent.focus(input);fireEvent.keyDown(input,{key:"Escape"});expect((input as HTMLInputElement).value).toBe("Saved title");expect(editorDraftState().pending).toBe(false);
  await expect(reviewCleanup("one",selected)).resolves.toMatchObject({read_only:true});
});
it("invalidates a pending cleanup reply even when title text is cancelled before delivery",async()=>{
  setup("titles");let finish!:(result:CleanupReview)=>void;const normal=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((name,args)=>name==="review_library_recycle"?new Promise(resolve=>{finish=resolve;}):normal(name,args));
  const work=reviewCleanup("one",selected);const rejected=expect(work).rejects.toThrow(/Saved work changed/);await act(async()=>{});
  const input=screen.getByRole("textbox",{name:"Title text"});fireEvent.change(input,{target:{value:"Draft"}});fireEvent.keyDown(input,{key:"Escape"});
  expect(editorDraftState().pending).toBe(false);finish(report());await rejected;
});
