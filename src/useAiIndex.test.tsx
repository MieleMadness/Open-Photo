import {act,cleanup,renderHook,waitFor} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {flushSettings} from "./userData";
import {useAiIndex,isAiExcluded,type IndexReport} from "./useAiIndex";
import {projectSaveState} from "./projectSession";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));vi.mock("./userData",()=>({flushSettings:vi.fn(async()=>{})}));
const report:IndexReport={counts:{indexed:1,pending:0,failed:0,partial:0,unsupported:0,excluded:0},folders:[],failures:[],failure_total:0,running:false,error:null,revision:1,generation:1};
const initial={workspace:"one",enabled:true,device:"cpu",snapshot:{},desktop:true,onProgress:()=>{}};
beforeEach(()=>{vi.mocked(invoke).mockImplementation(async cmd=>cmd==="ai_index_report"?report:undefined);});afterEach(()=>{cleanup();vi.resetAllMocks();});
it("pauses before waiting for settings and starts only after durable ownership is ready",async()=>{
 let finish:()=>void=()=>{};vi.mocked(flushSettings).mockImplementation(()=>new Promise(resolve=>{finish=resolve}));
 renderHook(()=>useAiIndex(initial));expect(invoke).toHaveBeenCalledWith("pause_ai_index");expect(vi.mocked(invoke).mock.calls.some(([c])=>c==="configure_ai_index")).toBe(false);
 await act(async()=>finish());await waitFor(()=>expect(invoke).toHaveBeenCalledWith("configure_ai_index",{workspaceId:"one",enabled:true,device:"cpu"}));
});
it("pauses immediately when disabled even if saving preferences fails",async()=>{
 vi.mocked(flushSettings).mockRejectedValue(Error("Settings unavailable"));const {result}=renderHook(()=>useAiIndex({...initial,enabled:false}));await waitFor(()=>expect(result.current.error).toContain("Settings unavailable"));expect(invoke).toHaveBeenCalledWith("pause_ai_index");expect(vi.mocked(invoke).mock.calls.some(([c])=>c==="configure_ai_index")).toBe(false);
});
it("normalizes Windows and Unicode paths without confusing neighboring folder names",()=>{
 const folders=[{path:"C:/ФОТО/Секрет",excluded:true,inherited:false,counts:report.counts}];expect(isAiExcluded("\\\\?\\c:\\фото\\секрет\\one.jpg",folders)).toBe(true);expect(isAiExcluded("C:/ФОТО/Секрет-other/one.jpg",folders)).toBe(false);
});
it("retains configuration work after unmount until both pause and settings work exit",async()=>{
  let pause!:()=>void;vi.mocked(invoke).mockImplementation(async cmd=>cmd==="pause_ai_index"?new Promise<void>(resolve=>{pause=resolve}):cmd==="ai_index_report"?report:undefined);
  vi.mocked(flushSettings).mockRejectedValue(Error("Settings unavailable"));
  const view=renderHook(()=>useAiIndex(initial));expect(projectSaveState().pending).toBe(true);view.unmount();await act(async()=>{});expect(projectSaveState().pending).toBe(true);
  await act(async()=>{pause();});await waitFor(()=>expect(projectSaveState().pending).toBe(false));
  expect(vi.mocked(invoke).mock.calls.some(([cmd])=>cmd==="configure_ai_index")).toBe(false);
});
it("refuses configuration after a failed pause without dropping an outstanding settings write",async()=>{
  let save!:()=>void;vi.mocked(flushSettings).mockImplementation(()=>new Promise<void>(resolve=>{save=resolve}));
  vi.mocked(invoke).mockImplementation(async cmd=>{if(cmd==="pause_ai_index")throw Error("Pause unavailable");return cmd==="ai_index_report"?report:undefined;});
  const {result}=renderHook(()=>useAiIndex(initial));await act(async()=>{});expect(projectSaveState().pending).toBe(true);
  await act(async()=>save());await waitFor(()=>expect(result.current.error).toContain("Pause unavailable"));expect(projectSaveState().pending).toBe(false);
  expect(vi.mocked(invoke).mock.calls.some(([cmd])=>cmd==="configure_ai_index")).toBe(false);
});
it("does not classify passive report polling as a mutation",async()=>{
  const {result}=renderHook(()=>useAiIndex(initial));await waitFor(()=>expect(projectSaveState().pending).toBe(false));
  const before=projectSaveState().version;await act(async()=>{await result.current.refresh();});
  expect(projectSaveState().version).toBe(before);expect(projectSaveState().pending).toBe(false);
});
it("fetches once on configuration, backs off when idle and resumes active polling",async()=>{
 vi.useFakeTimers();
 try{
  let reads=0;
  vi.mocked(invoke).mockImplementation(async cmd=>cmd==="ai_index_report"?{...report,running:++reads>=3}:undefined);
  const hook=renderHook(()=>useAiIndex(initial));
  await act(async()=>{await vi.advanceTimersByTimeAsync(0);});
  expect(reads).toBe(1);
  await act(async()=>{await vi.advanceTimersByTimeAsync(1500);});
  expect(reads).toBe(2);
  await act(async()=>{await vi.advanceTimersByTimeAsync(7999);});
  expect(reads).toBe(2);
  await act(async()=>{await vi.advanceTimersByTimeAsync(1501);});
  expect(reads).toBe(4);
  hook.unmount();
  await vi.advanceTimersByTimeAsync(8000);
  expect(reads).toBe(4);
 }finally{vi.useRealTimers();}
});
it("reuses counts during long encodes, updates playback status and bounds the reuse window",async()=>{
 vi.useFakeTimers();
 try{
  const progress=vi.fn(),full=vi.fn(),cheap=vi.fn();
  let now=0;
  vi.spyOn(performance,"now").mockImplementation(()=>now);
  vi.mocked(invoke).mockImplementation(async(cmd,args)=>{
   if(cmd!=="ai_index_report")return;
   if(args&&"known" in args){cheap(args.known);return {unchanged:true,media_active:true};}
   full();return {...report,running:true,media_active:false};
  });
  const hook=renderHook(()=>useAiIndex({...initial,onProgress:progress}));
  await act(async()=>{await vi.advanceTimersByTimeAsync(0);});
  const counts=hook.result.current.report?.counts;
  expect(full).toHaveBeenCalledOnce();
  now=1500;
  await act(async()=>{await vi.advanceTimersByTimeAsync(1500);});
  expect(cheap).toHaveBeenCalledWith({generation:1,revision:1});
  expect(hook.result.current.report?.media_active).toBe(true);
  expect(hook.result.current.report?.counts).toBe(counts);
  expect(progress).toHaveBeenCalledOnce();
  now=12000;
  await act(async()=>{await vi.advanceTimersByTimeAsync(1500);});
  expect(full).toHaveBeenCalledTimes(2);
  await act(async()=>{await hook.result.current.refresh();});
  expect(full).toHaveBeenCalledTimes(3);
  hook.unmount();
 }finally{vi.restoreAllMocks();vi.useRealTimers();}
});
it("does not count an idle library again until something changes or two minutes pass",async()=>{
 vi.useFakeTimers();
 try{
  let now=0,revision=1;
  const full=vi.fn(),cheap=vi.fn();
  vi.spyOn(performance,"now").mockImplementation(()=>now);
  vi.mocked(invoke).mockImplementation(async(cmd,args)=>{
   if(cmd!=="ai_index_report")return;
   if(args&&"known" in args&&(args.known as {revision:number}).revision===revision){cheap();return {unchanged:true,media_active:false,state:"paused",activity:null};}
   full();return {...report,state:"paused",revision};
  });
  const advance=async(time:number)=>{now+=time;await act(async()=>{await vi.advanceTimersByTimeAsync(time);});};
  const hook=renderHook(()=>useAiIndex(initial));
  await advance(0);
  expect(full).toHaveBeenCalledOnce();
  await advance(60000);
  expect(full).toHaveBeenCalledOnce();
  expect(cheap.mock.calls.length).toBeGreaterThan(5);
  expect(hook.result.current.report?.state).toBe("paused");
  revision=2;
  await advance(8000);
  expect(full).toHaveBeenCalledTimes(2);
  expect(hook.result.current.report?.revision).toBe(2);
  await advance(136000);
  expect(full).toHaveBeenCalledTimes(3);
  hook.unmount();
 }finally{vi.restoreAllMocks();vi.useRealTimers();}
});

it("skips hidden editor polls without pausing AI and catches up immediately on return",async()=>{
  vi.useFakeTimers();
  try{
    let revision=1;
    const progress=vi.fn();
    vi.mocked(invoke).mockImplementation(async cmd=>cmd==="ai_index_report"?{...report,running:true,revision}:undefined);
    const calls=(name:string)=>vi.mocked(invoke).mock.calls.filter(([cmd])=>cmd===name);
    const hook=renderHook((deferReports:boolean)=>useAiIndex({...initial,onProgress:progress,deferReports}),{initialProps:false});
    await act(async()=>{await vi.advanceTimersByTimeAsync(0);});
    expect(calls("ai_index_report")).toHaveLength(1);
    hook.rerender(true);
    revision=2;
    await act(async()=>{await vi.advanceTimersByTimeAsync(180000);});
    expect(calls("ai_index_report")).toHaveLength(1);
    await act(async()=>{await hook.result.current.refresh();});
    expect(hook.result.current.report?.revision).toBe(2);
    revision=3;
    hook.rerender(false);
    await act(async()=>{await vi.advanceTimersByTimeAsync(0);});
    expect(calls("ai_index_report")).toHaveLength(3);
    expect(calls("ai_index_report")[2][1]).toEqual({workspaceId:"one"});
    expect(hook.result.current.report?.revision).toBe(3);
    await act(async()=>{await vi.advanceTimersByTimeAsync(1500);});
    expect(calls("ai_index_report")).toHaveLength(4);
    expect(calls("configure_ai_index")).toHaveLength(1);
    expect(calls("pause_ai_index")).toHaveLength(1);
    hook.unmount();
  }finally{vi.useRealTimers();}
});
it("saves pause, resume, cancel and requeue for the open workspace, then reads the new state",async()=>{
 const {result}=renderHook(()=>useAiIndex(initial));await waitFor(()=>expect(result.current.report).not.toBeNull());
 vi.mocked(invoke).mockClear();
 for(const [run,command,args] of [
  [()=>result.current.controls.pause(),"set_ai_index_paused",{workspaceId:"one",paused:true}],
  [()=>result.current.controls.resume(),"set_ai_index_paused",{workspaceId:"one",paused:false}],
  [()=>result.current.controls.cancelRemaining(),"cancel_ai_index_remaining",{workspaceId:"one"}],
  [()=>result.current.controls.queueSkipped(),"queue_skipped_ai_index",{workspaceId:"one"}],
 ] as const){
  await act(run);expect(invoke).toHaveBeenCalledWith(command,args);
  expect(vi.mocked(invoke).mock.lastCall).toEqual(["ai_index_report",{workspaceId:"one"}]);
 }
});
it("refuses a retry while paused instead of appearing to do nothing",async()=>{
 vi.mocked(invoke).mockImplementation(async cmd=>cmd==="ai_index_report"?{...report,state:"paused"}:undefined);
 const {result}=renderHook(()=>useAiIndex(initial));await waitFor(()=>expect(result.current.report?.state).toBe("paused"));
 await expect(result.current.retry("a.jpg")).rejects.toThrow("Indexing is paused");
 expect(vi.mocked(invoke).mock.calls.some(([cmd])=>cmd==="retry_ai_index")).toBe(false);
});
