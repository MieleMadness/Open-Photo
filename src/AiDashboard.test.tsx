import {cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {afterEach,expect,it,vi} from "vitest";
import {AiDashboard} from "./AiDashboard";
import type {IndexReport} from "./useAiIndex";
afterEach(cleanup);
const controls={pause:vi.fn(async()=>{}),resume:vi.fn(async()=>{}),cancelRemaining:vi.fn(async()=>{}),queueSkipped:vi.fn(async()=>{})};
const counts={indexed:2,pending:3,failed:1,partial:1,unsupported:4,excluded:0};
const report:IndexReport={counts,folders:[{path:"C:/Pictures",excluded:false,inherited:false,counts}],failures:[],failure_total:1,running:true,error:null,revision:1,generation:1};
it("shows durable file counters and folder exclusions, with inspectable/retryable failures",async()=>{
 const exclude=vi.fn(async()=>{}),retry=vi.fn(async()=>{}),failures=vi.fn(async()=>({items:[{root:"C:/Pictures",path:"C:/Pictures/broken.jpg",service:"ocr",error:"Decode failed",attempted:100}],total:1}));
 render(<AiDashboard controls={controls} report={report} error="" enabled onExclude={exclude} onRetry={retry} onFailures={failures}/>);
 expect(screen.getByText("Indexed").nextSibling?.textContent).toBe("2");fireEvent.click(screen.getByRole("button",{name:"Don't index: C:/Pictures"}));await waitFor(()=>expect(exclude).toHaveBeenCalledWith("C:/Pictures",true));
 fireEvent.click(screen.getByRole("button",{name:/View failures/}));await screen.findByText("C:/Pictures/broken.jpg");expect(failures).toHaveBeenCalledWith("",0);
 fireEvent.click(screen.getByRole("button",{name:"Retry file: C:/Pictures/broken.jpg"}));await waitFor(()=>expect(retry).toHaveBeenCalledWith("C:/Pictures/broken.jpg"));
});
it("keeps off-state retry disabled and explains inherited exclusions",()=>{
 render(<AiDashboard controls={controls} report={{...report,folders:[{...report.folders[0],excluded:true,inherited:true}]}} error="" enabled={false} onExclude={vi.fn()} onRetry={vi.fn()} onFailures={vi.fn()}/>);
 expect((screen.getByRole("button",{name:"Excluded by parent: C:/Pictures"}) as HTMLButtonElement).disabled).toBe(true);
 expect((screen.getByRole("button",{name:"Retry failed files"}) as HTMLButtonElement).disabled).toBe(true);
});
it("explains when media work takes priority over background indexing",()=>{
 render(<AiDashboard controls={controls} report={{...report,media_active:true}} error="" enabled onExclude={vi.fn()} onRetry={vi.fn()} onFailures={vi.fn()}/>);
 expect(screen.getByText(/Indexing continues by itself/)).toBeTruthy();
});
it("does not offer a retry that a pause would ignore",()=>{
 render(<AiDashboard controls={controls} report={{...report,running:false,state:"paused"}} error="" enabled onExclude={vi.fn()} onRetry={vi.fn()} onFailures={vi.fn()}/>);
 expect((screen.getByRole("button",{name:"Retry failed files"}) as HTMLButtonElement).disabled).toBe(true);
});
it("clears a failure list error once the list loads again",async()=>{
 const failures=vi.fn().mockRejectedValueOnce(Error("List unavailable")).mockResolvedValue({items:[],total:0});
 const view=(revision:number)=><AiDashboard controls={controls} report={{...report,revision}} error="" enabled onExclude={vi.fn()} onRetry={vi.fn()} onFailures={failures}/>;
 const {rerender}=render(view(1));fireEvent.click(screen.getByRole("button",{name:/View failures/}));
 await screen.findByText(/List unavailable/);
 rerender(view(2));await waitFor(()=>expect(screen.queryByText(/List unavailable/)).toBeNull());
});
