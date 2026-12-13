import {act,cleanup,render,screen,waitFor} from "@testing-library/react";
import {afterEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {deferEditorImages} from "./editorImageQueue";
import {cachedEditorPoster,EditorPoster} from "./EditorPoster";
import {libraryPreviews} from "./previewService";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
afterEach(()=>{cleanup();vi.unstubAllGlobals();vi.resetAllMocks();});
it("limits native poster work, skips queued unmounted items and reuses verified identities",async()=>{
  vi.stubGlobal("IntersectionObserver",undefined);
  const finish:((image:string)=>void)[]=[];
  vi.mocked(invoke).mockImplementation(()=>new Promise<string>(resolve=>finish.push(resolve)));
  const ui=render(<>{[0,1,2,3].map(i=><EditorPoster key={i} root="/media" path={`/media/${i}.mp4`} identity={String(i)}/>)}</>);
  expect(invoke).toHaveBeenCalledTimes(2);ui.unmount();
  await act(async()=>{finish.forEach(resolve=>resolve("data:image/png;base64,poster"));});
  expect(invoke).toHaveBeenCalledTimes(2);
  const cached=render(<EditorPoster root="/media" path="/media/0.mp4" identity="0"/>);
  await act(async()=>{});expect(cached.container.querySelector("img")?.getAttribute("src")).toBe("data:image/png;base64,poster");
  expect(invoke).toHaveBeenCalledTimes(2);expect(screen.queryByText("Loading")).toBeNull();
});

it("samples different timestamps within the trimmed source interval",async()=>{
  vi.stubGlobal("IntersectionObserver",undefined);
  vi.mocked(invoke).mockImplementation(async(command,args)=>{
    if(command==="video_timeline_frame")return "frame:"+String((args as {seconds:number}).seconds);
    return "poster";
  });
  const ui=render(<EditorPoster root="/media" path="/media/timeline.mp4" identity="timeline" filmstrip clipStart={2} clipEnd={6}/>);
  await waitFor(()=>expect(vi.mocked(invoke).mock.calls.filter(([command])=>command==="video_timeline_frame").length).toBeGreaterThanOrEqual(4));
  const samples=vi.mocked(invoke).mock.calls.filter(([command])=>command==="video_timeline_frame").map(([,args])=>(args as {seconds:number}).seconds);
  expect([...new Set(samples)]).toEqual([2.5,3.5,4.5,5.5]);
  expect(ui.container.querySelectorAll(".editor-filmstrip-frames img")).toHaveLength(4);
});

it("adapts the number of video frames to measured clip width with an eight-frame cap",async()=>{
  vi.stubGlobal("IntersectionObserver",undefined);
  let width=170;
  const callbacks:Array<()=>void>=[];
  class FakeResizeObserver{
    constructor(private callback:()=>void){callbacks.push(callback);}
    observe(){} disconnect(){}
  }
  vi.stubGlobal("ResizeObserver",FakeResizeObserver);
  const measure=vi.spyOn(HTMLElement.prototype,"getBoundingClientRect").mockImplementation(()=>({width} as DOMRect));
  vi.mocked(invoke).mockResolvedValue("data:image/png;base64,frame");
  const ui=render(<EditorPoster root="/media" path="/media/adaptive.mp4" identity="adaptive" filmstrip clipStart={0} clipEnd={8}/>);
  await waitFor(()=>expect(ui.container.querySelectorAll(".editor-filmstrip-frames img")).toHaveLength(2));
  width=1200;
  await act(async()=>{callbacks.forEach(callback=>callback());});
  await waitFor(()=>expect(ui.container.querySelectorAll(".editor-filmstrip-frames img")).toHaveLength(8));
  measure.mockRestore();
});

it("drops obsolete frame requests when a clip is removed before the scheduling debounce",async()=>{
  vi.stubGlobal("IntersectionObserver",undefined);
  vi.mocked(invoke).mockResolvedValue("data:image/png;base64,poster");
  const ui=render(<EditorPoster root="/media" path="/media/obsolete.mp4" identity="obsolete" filmstrip clipStart={0} clipEnd={8}/>);
  ui.unmount();
  await act(async()=>{await new Promise(resolve=>setTimeout(resolve,160));});
  expect(vi.mocked(invoke).mock.calls.some(([command])=>command==="video_timeline_frame")).toBe(false);
});

it("shares an in-flight poster until the last timeline or bin subscriber leaves",async()=>{
  vi.stubGlobal("IntersectionObserver",undefined);
  let done!:(image:string)=>void;
  vi.mocked(invoke).mockImplementation(()=>new Promise<string>(resolve=>{done=resolve;}));
  const props={root:"/media",path:"/media/once.mp4",identity:"same"};
  const bin=render(<EditorPoster {...props}/>);
  const clip=render(<EditorPoster {...props} filmstrip/>);
  expect(invoke).toHaveBeenCalledTimes(1);
  bin.unmount();
  await act(async()=>{done("poster");});
  expect(clip.container.querySelector("img")?.getAttribute("src")).toBe("poster");
});

it("delays new decoder jobs during startup and discards clips removed while waiting",async()=>{
  vi.useFakeTimers();
  try{
    vi.stubGlobal("IntersectionObserver",undefined);
    vi.mocked(invoke).mockResolvedValue("image");
    deferEditorImages();
    const props={root:"/media",path:"/media/first.mp4",identity:"first"};
    const bin=render(<EditorPoster {...props}/>);
    const clip=render(<EditorPoster {...props} filmstrip clipStart={1} clipEnd={6}/>);
    await act(async()=>{await vi.advanceTimersByTimeAsync(1000);});
    expect(invoke).not.toHaveBeenCalled();
    deferEditorImages();
    clip.unmount();
    await act(async()=>{await vi.advanceTimersByTimeAsync(1499);});
    expect(invoke).not.toHaveBeenCalled();
    await act(async()=>{await vi.advanceTimersByTimeAsync(1);});
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(bin.container.querySelector("img")?.getAttribute("src")).toBe("image");
  }finally{vi.useRealTimers();}
});

it("shares identical timeline samples and runs one frame extraction at a time",async()=>{
  vi.stubGlobal("IntersectionObserver",undefined);
  const finish:Array<(image:string)=>void>=[];
  vi.mocked(invoke).mockImplementation(async cmd=>cmd==="video_poster"?"poster":new Promise<string>(resolve=>finish.push(resolve)));
  const clip=<EditorPoster root="/media" path="/media/two.mp4" identity="two" filmstrip clipStart={1} clipEnd={9}/>;
  const first=render(clip),second=render(clip);
  await waitFor(()=>expect(finish.length).toBe(1));
  await act(async()=>{await new Promise(resolve=>setTimeout(resolve,150));});
  for(let i=0;i<4;i++){
    expect(finish.length).toBe(i+1);
    await act(async()=>{finish[i]("image"+i);});
  }
  for(const item of [first,second])expect([...item.container.querySelectorAll("img")].map(img=>img.getAttribute("src"))).toEqual(["image0","image1","image2","image3"]);
  expect(invoke).toHaveBeenCalledTimes(5);
});

it("opens a verified library poster in the bin and timeline without launching a decoder",async()=>{
  vi.stubGlobal("IntersectionObserver",undefined);
  vi.mocked(invoke).mockResolvedValue("verified");
  const root="/album",path="/album/sunset.mp4",identity="c".repeat(64);
  libraryPreviews.subscribe({root,path,sourceVersion:"source-v1:42:23:1:"+identity,bytes:42,modified:23,kind:"video",maxEdge:480},vi.fn(),"grid");
  await act(async()=>{});
  expect(cachedEditorPoster(root,path,identity)).toBe("verified");
  const props={root,path,identity};
  const ui=render(<><EditorPoster {...props}/><EditorPoster {...props} filmstrip/></>);
  expect(ui.container.querySelectorAll('img[src="verified"]')).toHaveLength(5);
  expect(invoke).toHaveBeenCalledTimes(1);
  expect(cachedEditorPoster(root,path,"d".repeat(64))).toBeUndefined();
});
