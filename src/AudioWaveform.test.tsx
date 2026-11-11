import {StrictMode} from "react";
import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {AudioWaveform} from "./AudioWaveform";
import {projectSaveState} from "./projectSession";

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
let releases:(()=>void)[]=[];
function deferred<T>(fallback:T){let resolve!:(value:T)=>void,reject!:(error:unknown)=>void;const promise=new Promise<T>((yes,no)=>{resolve=yes;reject=no;});releases.push(()=>resolve(fallback));return {promise,resolve,reject};}
const peaks=Array.from({length:64},()=>50);
const props={workspaceId:"workspace",projectId:"project",assetId:"sound",revision:2,sourceIn:0,duration:10,trackStart:0,playhead:0,onSeek:()=>{},ready:true};
beforeEach(()=>{releases=[];});
afterEach(async()=>{cleanup();releases.forEach(finish=>finish());await act(async()=>{});expect(projectSaveState().pending).toBe(false);vi.resetAllMocks();});
function measurements(...values:unknown[]){let index=0,job=0;vi.mocked(invoke).mockImplementation(async command=>{
  if(command==="start_audio_waveform")return `job-${++job}`;
  if(command==="cancel_audio_waveform")return;
  return await values[Math.min(index++,values.length-1)];
});}


it("shows measured waveform peaks and seeks on the global project timeline",async()=>{
  measurements(Array.from({length:64},(_,index)=>index%2?45:80));
  const seek=vi.fn();
  render(<AudioWaveform workspaceId="workspace" projectId="project" assetId="sound"
    revision={2} sourceIn={3} duration={20} trackStart={10} playhead={12}
    onSeek={seek} ready/>);
  const slider=await screen.findByRole("slider",{name:"Seek project using audio waveform"});
  await waitFor(()=>expect(document.querySelectorAll(".sequence-waveform-peak")).toHaveLength(64));
  expect((slider as HTMLInputElement).value).toBe("2");
  fireEvent.change(slider,{target:{value:"4.25"}});
  expect(seek).toHaveBeenCalledWith(14.25);
  expect(invoke).toHaveBeenCalledWith("workspace_audio_waveform",{
    jobId:"job-1",workspaceId:"workspace",id:"project",assetId:"sound",expectedRevision:2,
    sourceInSeconds:3,durationSeconds:20
  });
});
it("does not request inaccessible audio files",()=>{
  render(<AudioWaveform workspaceId="workspace" projectId="project" assetId="sound"
    revision={2} sourceIn={0} duration={10} trackStart={0} playhead={0}
    onSeek={vi.fn()} ready={false}/>);
  expect(screen.getByText("Relink this file to view its waveform.")).toBeTruthy();
  expect(invoke).not.toHaveBeenCalled();
});

it.each([
  ["wrong count",Array.from({length:63},()=>35)],
  ["non-finite peak",Array.from({length:64},(_,index)=>index===12?Number.NaN:35)],
  ["negative peak",Array.from({length:64},(_,index)=>index===12?-1:35)],
  ["peak above 100",Array.from({length:64},(_,index)=>index===12?101:35)],
  ["non-array response",null],
])("does not render %s from native waveform measurements",async(_caseName,invalidPeaks)=>{
  measurements(invalidPeaks);
  render(<AudioWaveform workspaceId="workspace" projectId="project" assetId="sound"
    revision={2} sourceIn={0} duration={10} trackStart={0} playhead={0}
    onSeek={vi.fn()} ready/>);
  expect(await screen.findByText("Waveform unavailable — audio editing still works.")).toBeTruthy();
  expect(screen.queryByRole("slider")).toBeNull();
  expect(document.querySelectorAll(".sequence-waveform-peak")).toHaveLength(0);
});

it("ignores a stale native response after the audio source changes",async()=>{
  let completeFirst:(value:number[])=>void=()=>{};
  measurements(new Promise<number[]>(resolve=>{completeFirst=resolve;}),Array.from({length:64},()=>80));
  const props={workspaceId:"workspace",projectId:"project",revision:2,sourceIn:0,duration:10,trackStart:0,playhead:0,onSeek:vi.fn(),ready:true};
  const {rerender}=render(<AudioWaveform {...props} assetId="first"/>);
  await waitFor(()=>expect(vi.mocked(invoke).mock.calls.some(([cmd])=>cmd==="workspace_audio_waveform")).toBe(true));
  rerender(<AudioWaveform {...props} assetId="second"/>);
  await screen.findByRole("slider");
  completeFirst(Array.from({length:63},()=>40));
  await waitFor(()=>expect(screen.queryByText("Waveform unavailable — audio editing still works.")).toBeNull());
  expect(document.querySelectorAll(".sequence-waveform-peak")).toHaveLength(64);
});

it("seeks beyond two minutes and cancels its native job on unmount",async()=>{
 measurements(Array.from({length:64},()=>50));const seek=vi.fn();const {unmount}=render(<AudioWaveform workspaceId="workspace" projectId="project" assetId="sound" revision={2} sourceIn={0} duration={600} trackStart={10} playhead={400} onSeek={seek} ready/>);
 const slider=await screen.findByRole("slider");expect(slider.getAttribute("max")).toBe("600");expect((slider as HTMLInputElement).value).toBe("390");fireEvent.change(slider,{target:{value:"500"}});expect(seek).toHaveBeenCalledWith(510);expect(screen.queryByText(/First 120/)).toBeNull();unmount();expect(invoke).toHaveBeenCalledWith("cancel_audio_waveform",{jobId:"job-1"});
});
it("cancels a late start response without launching obsolete decode",async()=>{
 let complete!:(id:string)=>void;vi.mocked(invoke).mockImplementation(async command=>command==="start_audio_waveform"?new Promise<string>(resolve=>{complete=resolve;}):undefined);const {unmount}=render(<AudioWaveform workspaceId="workspace" projectId="project" assetId="sound" revision={2} sourceIn={0} duration={10} trackStart={0} playhead={0} onSeek={()=>{}} ready/>);unmount();complete("late-job");await waitFor(()=>expect(invoke).toHaveBeenCalledWith("cancel_audio_waveform",{jobId:"late-job"}));expect(vi.mocked(invoke).mock.calls.some(([cmd])=>cmd==="workspace_audio_waveform")).toBe(false);
});
it("retries a failed measurement without changing the edit",async()=>{
 measurements(null,Array.from({length:64},()=>50));render(<AudioWaveform workspaceId="workspace" projectId="project" assetId="sound" revision={2} sourceIn={0} duration={10} trackStart={0} playhead={0} onSeek={()=>{}} ready/>);fireEvent.click(await screen.findByRole("button",{name:"Retry waveform"}));await screen.findByRole("slider");
});
it("retains measurement observation after cancellation acknowledgement and unmount",async()=>{
  const measured=deferred(peaks),cancelled=deferred<void>(undefined);vi.mocked(invoke).mockImplementation(async command=>command==="start_audio_waveform"?"job":command==="cancel_audio_waveform"?cancelled.promise:measured.promise);
  const view=render(<AudioWaveform {...props}/>);await waitFor(()=>expect(invoke).toHaveBeenCalledWith("workspace_audio_waveform",expect.objectContaining({jobId:"job"})));view.unmount();
  await act(async()=>cancelled.resolve());expect(projectSaveState().pending).toBe(true);await act(async()=>measured.resolve(peaks));expect(projectSaveState().pending).toBe(false);
});
it("retains a pending cancellation response after measurement exits and sends cancellation once",async()=>{
  const measured=deferred(peaks),cancelled=deferred<void>(undefined);vi.mocked(invoke).mockImplementation(async command=>command==="start_audio_waveform"?"job":command==="cancel_audio_waveform"?cancelled.promise:measured.promise);
  const view=render(<AudioWaveform {...props}/>);await waitFor(()=>expect(vi.mocked(invoke).mock.calls.some(([c])=>c==="workspace_audio_waveform")).toBe(true));view.unmount();await act(async()=>measured.reject(Error("cancelled")));expect(projectSaveState().pending).toBe(true);
  expect(vi.mocked(invoke).mock.calls.filter(([c])=>c==="cancel_audio_waveform")).toHaveLength(1);await act(async()=>cancelled.resolve());expect(projectSaveState().pending).toBe(false);
});
it("observes a late reservation until its cancellation exits without obsolete measurement",async()=>{
  const started=deferred("late"),cancelled=deferred<void>(undefined);vi.mocked(invoke).mockImplementation(async command=>command==="start_audio_waveform"?started.promise:cancelled.promise);
  const view=render(<AudioWaveform {...props}/>);expect(projectSaveState().pending).toBe(true);view.unmount();await act(async()=>started.resolve("late"));expect(invoke).toHaveBeenCalledWith("cancel_audio_waveform",{jobId:"late"});expect(projectSaveState().pending).toBe(true);expect(vi.mocked(invoke).mock.calls.some(([c])=>c==="workspace_audio_waveform")).toBe(false);
  await act(async()=>cancelled.resolve());expect(projectSaveState().pending).toBe(false);
});
it("does not release a pending measurement when cancellation fails",async()=>{
  const measured=deferred(peaks);vi.mocked(invoke).mockImplementation(async command=>{if(command==="start_audio_waveform")return "job";if(command==="cancel_audio_waveform")throw Error("IPC unavailable");return measured.promise;});
  const view=render(<AudioWaveform {...props}/>);await waitFor(()=>expect(vi.mocked(invoke).mock.calls.some(([c])=>c==="workspace_audio_waveform")).toBe(true));view.unmount();await act(async()=>{});expect(projectSaveState().pending).toBe(true);await act(async()=>measured.resolve(peaks));expect(projectSaveState().pending).toBe(false);
});
it("shows measurement failure while cancellation remains pending and retry owns a new job",async()=>{
  const cancelled=deferred<void>(undefined);let job=0;vi.mocked(invoke).mockImplementation(async command=>{if(command==="start_audio_waveform")return `job-${++job}`;if(command==="cancel_audio_waveform")return job===1?cancelled.promise:undefined;if(job===1)throw Error("Decode failed");return peaks;});
  render(<AudioWaveform {...props}/>);fireEvent.click(await screen.findByRole("button",{name:"Retry waveform"}));await screen.findByRole("slider");expect(projectSaveState().pending).toBe(true);expect(vi.mocked(invoke).mock.calls.filter(([c])=>c==="cancel_audio_waveform")).toHaveLength(1);
  await act(async()=>cancelled.resolve());expect(projectSaveState().pending).toBe(false);expect(invoke).toHaveBeenCalledWith("workspace_audio_waveform",expect.objectContaining({jobId:"job-2"}));
});
it.each(["workspaceId","projectId","assetId","revision","sourceIn","duration"] as const)("keeps the original %s request observed while a replacement becomes visible",async field=>{
  const old=deferred(peaks);let job=0;vi.mocked(invoke).mockImplementation(async command=>command==="start_audio_waveform"?`job-${++job}`:command==="cancel_audio_waveform"?undefined:job===1?old.promise:Array.from({length:64},()=>80));
  const view=render(<AudioWaveform {...props}/>);await waitFor(()=>expect(vi.mocked(invoke).mock.calls.some(([c])=>c==="workspace_audio_waveform")).toBe(true));const next={...props,[field]:typeof props[field]==="string"?"replacement":props[field]+1};view.rerender(<AudioWaveform {...next}/>);await screen.findByRole("slider");expect(projectSaveState().pending).toBe(true);await act(async()=>old.resolve(Array.from({length:63},()=>0)));expect(projectSaveState().pending).toBe(false);expect(screen.queryByText(/Waveform unavailable/)).toBeNull();expect(document.querySelectorAll(".sequence-waveform-peak")).toHaveLength(64);
});
it("does not start a new measurement or work epoch when only the playhead changes",async()=>{
  measurements(peaks);const view=render(<AudioWaveform {...props}/>);await screen.findByRole("slider");await act(async()=>{});const version=projectSaveState().version;view.rerender(<AudioWaveform {...props} playhead={5}/>);expect(projectSaveState().version).toBe(version);expect(projectSaveState().pending).toBe(false);expect(vi.mocked(invoke).mock.calls.filter(([c])=>c==="workspace_audio_waveform")).toHaveLength(1);
});
it.each(["",null,{},"x".repeat(129)])("refuses malformed reservation %j without using it to cancel or measure",async receipt=>{
  vi.mocked(invoke).mockResolvedValue(receipt);render(<AudioWaveform {...props}/>);await screen.findByText("Waveform unavailable — audio editing still works.");await act(async()=>{});expect(projectSaveState().pending).toBe(false);expect(invoke).toHaveBeenCalledTimes(1);
});
it("releases observation when reservation fails before any job is issued",async()=>{
  vi.mocked(invoke).mockRejectedValue(Error("Reservation failed"));render(<AudioWaveform {...props}/>);await screen.findByText(/Waveform unavailable/);await act(async()=>{});expect(projectSaveState().pending).toBe(false);expect(invoke).toHaveBeenCalledTimes(1);
});
it("keeps StrictMode's obsolete reservation observed until its cancellation exits",async()=>{
  const first=deferred("old-job"),cancelled=deferred<void>(undefined);let start=0;vi.mocked(invoke).mockImplementation(async command=>command==="start_audio_waveform"?(++start===1?first.promise:"new-job"):command==="cancel_audio_waveform"?cancelled.promise:peaks);
  render(<StrictMode><AudioWaveform {...props}/></StrictMode>);await screen.findByRole("slider");expect(projectSaveState().pending).toBe(true);await act(async()=>first.resolve("old-job"));expect(invoke).toHaveBeenCalledWith("cancel_audio_waveform",{jobId:"old-job"});expect(vi.mocked(invoke).mock.calls.filter(([c])=>c==="workspace_audio_waveform")).toHaveLength(1);await act(async()=>cancelled.resolve());expect(projectSaveState().pending).toBe(false);
});
