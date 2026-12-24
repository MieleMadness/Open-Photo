import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {afterEach,beforeEach,describe,expect,it,vi} from "vitest";
import {AiProgress} from "./AiProgressPanel";
import {approximateTime,speed,stateMessage,timeLeft,type ServiceProgress} from "./aiProgress";
import type {IndexReport} from "./useAiIndex";

const service=(name:string,values:Partial<ServiceProgress>={}):ServiceProgress=>({service:name,pending:0,indexed:0,failed:0,blocked:0,skipped:0,milliseconds_per_item:null,...values});
const counts={indexed:40,pending:60,failed:0,partial:0,unsupported:0,excluded:0,skipped:0};
const report:IndexReport={counts,folders:[],failures:[],failure_total:0,running:true,state:"running",error:null,revision:1,generation:1,
 activity:{service:"semantic",device:"gpu"},eta_seconds:null,eta_complete:false,
 progress:[service("ocr",{pending:100}),service("semantic",{pending:50,indexed:45,failed:5,milliseconds_per_item:600})]};
const controls={pause:vi.fn(async()=>{}),resume:vi.fn(async()=>{}),cancelRemaining:vi.fn(async()=>{}),queueSkipped:vi.fn(async()=>{})};
beforeEach(()=>{for(const control of Object.values(controls))control.mockReset().mockResolvedValue(undefined);});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
const show=(changes:Partial<IndexReport>={},enabled=true)=><AiProgress report={{...report,...changes}} enabled={enabled} controls={controls}/>;
const button=(name:string|RegExp)=>screen.getByRole("button",{name}) as HTMLButtonElement;

describe("wording",()=>{
 it("rounds estimates",()=>{
  expect(approximateTime(119)).toBe("Less than 2 minutes left");
  expect(approximateTime(130)).toBe("About 5 minutes left");
  expect(approximateTime(38*60)).toBe("About 40 minutes left");
  expect(approximateTime(59*60)).toBe("About 1 hour left");
  expect(approximateTime(100*60)).toBe("About 1.5 hours left");
  expect(approximateTime(25*3600)).toBe("More than a day left");
 });
 it("gives a total only when every service has a measured speed",()=>{
  expect(timeLeft(report,"running")).toBe("Photo search: less than 2 minutes left");
  expect(timeLeft({...report,eta_seconds:3600},"running")).toMatch(/^Photo search/);
  expect(timeLeft({...report,eta_seconds:3600,eta_complete:true},"running")).toBe("About 1 hour left");
  expect(timeLeft({...report,progress:[service("semantic",{pending:5})]},"running")).toBe("Estimating time left…");
  expect(timeLeft(report,"paused")).toBe("");
 });
 it("shows speeds that fit the work",()=>{
  expect(speed(service("semantic",{milliseconds_per_item:600}))).toBe("1.7 per second");
  expect(speed(service("semantic",{milliseconds_per_item:12000}))).toBe("5 per minute");
  expect(speed(service("semantic",{milliseconds_per_item:90000}))).toBe("Less than 1 per minute");
  expect(speed(service("video",{milliseconds_per_item:600}))).toBe("");
 });
 it("counts one file as one file",()=>{
  expect(stateMessage({...report,counts:{...counts,pending:1}},"waiting")).toBe("1 file waiting to be indexed.");
 });
});

it("shows the active service, its progress and device, and pauses",async()=>{
 render(show());
 const bar=screen.getByRole("progressbar",{name:"Photo search"}) as HTMLProgressElement;
 expect([bar.value,bar.max]).toEqual([50,100]);
 expect(screen.getByText("50 of 100")).toBeTruthy();
 expect(screen.getByText("Photo search is using the GPU.")).toBeTruthy();
 expect(screen.getAllByRole("listitem").map(item=>item.querySelector("strong")!.textContent)).toEqual(["Photo search","Text in photos"]);
 fireEvent.click(button("Pause"));
 await waitFor(()=>expect(controls.pause).toHaveBeenCalledTimes(1));
});
it("keeps one main button, so focus survives Pause and Resume",async()=>{
 const {rerender}=render(show());const main=button("Pause");main.focus();
 rerender(show({state:"stopping"}));
 expect(document.activeElement).toBe(main);expect(main.getAttribute("aria-disabled")).toBe("true");
 fireEvent.click(main);expect(controls.pause).not.toHaveBeenCalled();expect(controls.resume).not.toHaveBeenCalled();
 rerender(show({state:"paused",running:false}));
 expect(document.activeElement).toBe(main);expect(screen.getByRole("status").textContent).toBe("Paused. 60 files left. Finished results are kept.");
 fireEvent.click(button("Resume"));await waitFor(()=>expect(controls.resume).toHaveBeenCalledTimes(1));
});
it("skips the remaining files only after a confirmation",async()=>{
 render(show());fireEvent.click(button("Cancel remaining…"));
 expect(screen.getByText("Skip the remaining 60 files?")).toBeTruthy();
 expect(document.activeElement).toBe(button("Keep indexing"));
 fireEvent.click(button("Keep indexing"));expect(controls.cancelRemaining).not.toHaveBeenCalled();
 fireEvent.click(button("Cancel remaining…"));fireEvent.click(button("Skip remaining"));
 await waitFor(()=>expect(controls.cancelRemaining).toHaveBeenCalledTimes(1));
 await waitFor(()=>expect(document.activeElement).toBe(screen.getByRole("status")));
});
it("offers skipped files again, also when everything else is finished",async()=>{
 render(show({state:"finished",running:false,activity:null,counts:{...counts,pending:0,skipped:60},progress:[]}));
 expect(screen.getByText("Skipped").nextSibling?.textContent).toBe("60");
 expect(screen.queryByRole("button",{name:"Pause"})).toBeNull();
 fireEvent.click(button("Index skipped files"));await waitFor(()=>expect(controls.queueSkipped).toHaveBeenCalledTimes(1));
});
it("says when a change was not saved and allows another try",async()=>{
 controls.pause.mockRejectedValueOnce(Error("Database is locked"));
 render(show());fireEvent.click(button("Pause"));
 expect((await screen.findByRole("alert")).textContent).toContain("Database is locked");
 expect(button("Pause").getAttribute("aria-disabled")).toBe("false");
 fireEvent.click(button("Pause"));await waitFor(()=>expect(screen.queryByRole("alert")).toBeNull());
});
it("ignores a second press while the first is being saved",async()=>{
 let finish=()=>{};controls.pause.mockImplementationOnce(()=>new Promise<void>(resolve=>{finish=resolve;}));
 render(show());fireEvent.click(button("Pause"));fireEvent.click(button("Pause"));
 expect(controls.pause).toHaveBeenCalledTimes(1);await act(async()=>finish());
});
it("holds an estimate steady but replaces it when the work changes",()=>{
 let now=1000;vi.spyOn(performance,"now").mockImplementation(()=>now);
 const eta=(eta_seconds:number,changes:Partial<IndexReport>={})=>show({eta_seconds,eta_complete:true,...changes});
 const {rerender}=render(eta(3600));
 now+=5000;rerender(eta(1800));expect(screen.getByText("About 1 hour left")).toBeTruthy();
 now+=30000;rerender(eta(1800));expect(screen.getByText("About 30 minutes left")).toBeTruthy();
 now+=1000;rerender(eta(7200,{activity:{service:"semantic",device:"cpu"}}));expect(screen.getByText("About 2 hours left")).toBeTruthy();
});
it("explains a GPU problem and what is searchable already",()=>{
 render(show({gpu_problem:"device removed",activity:{service:"semantic",device:"cpu"}}));
 expect(screen.getByText(/so photo search uses the CPU/)).toBeTruthy();
 expect(screen.getByText("Photo search is using the CPU.")).toBeTruthy();
 expect(screen.getByText(/already search 45 photos/)).toBeTruthy();
});
it("offers no controls while Local AI is off",()=>{
 render(show({},false));expect(screen.queryAllByRole("button")).toHaveLength(0);
 expect(screen.getByRole("status").textContent).toContain("Local AI is off");
});
