import {StrictMode} from "react";
import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {IPhoneMotion} from "./IPhoneMedia";
import {VideoPlayer} from "./VideoPlayer";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn(),convertFileSrc:(path:string)=>`asset:${path}`}));
const info={duration_seconds:20,codec:"h264",width:96,height:64,nominal_frame_rate:"30/1",sample_aspect_ratio:"1:1",frame_rate:"30/1",time_base:"1/90000",rotation_degrees:0,hdr:false,color_transfer:null,audio:[],warnings:[]};
let sequence=0;
beforeEach(()=>{vi.spyOn(HTMLMediaElement.prototype,"pause").mockImplementation(()=>{});vi.spyOn(HTMLMediaElement.prototype,"load").mockImplementation(()=>{});
  sequence=0;
  vi.mocked(invoke).mockImplementation(async(command,args)=>{
    if(command==="inspect_video")return info;
    if(command==="video_poster")return "data:image/png;base64,poster";
    if(command==="video_source")return "original.mp4";
    if(command==="start_video_preview")return `job-${++sequence}`;
    if(command==="video_preview_status")return {state:"complete",result:{source:"preview.mp4",proxy:sequence>1,info,filmstrip:[{seconds:5,image:"data:image/jpeg;base64,abc"}],warnings:[]},error:null};
    return undefined;
  });
});
afterEach(async()=>{cleanup();await act(async()=>{});vi.restoreAllMocks();vi.resetAllMocks()});
it("uses only native controls for viewer playback without starting a filmstrip job",async()=>{
 render(<IPhoneMotion autoLoad viewerMode root="library" path="one.mp4" onOpenExternal={()=>{}}/>);
 const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;expect(video.controls).toBe(true);expect(video.preload).toBe("metadata");
 expect(screen.queryByLabelText("Seek video")).toBeNull();expect(screen.queryByLabelText("Video filmstrip")).toBeNull();expect(screen.queryByRole("button",{name:"Play"})).toBeNull();
 expect(vi.mocked(invoke).mock.calls.some(([command])=>command==="start_video_preview")).toBe(false);
});
it("keeps the editor preview focused on native playback and compatibility only",async()=>{
  render(<VideoPlayer autoLoad root="library" path="one.mp4" onOpenExternal={()=>{}} editorMode/>);
  await screen.findByLabelText("Selected video");
  expect(screen.queryByLabelText("Back 5 seconds")).toBeNull();
  expect(screen.queryByLabelText("Forward 5 seconds")).toBeNull();
  expect(screen.queryByLabelText("Seek video")).toBeNull();
  expect(screen.queryByText("Source details & playback options")).toBeNull();
  expect(screen.queryByText("Playback options")).toBeNull();
  expect(screen.getByRole("button",{name:"Compatibility view"})).toBeTruthy();
});
it("keeps normal viewer tools visible and groups them only in the compact editor",async()=>{
  const props={autoLoad:true,root:"library",path:"one.mp4",onOpenExternal:()=>{}};
  const ui=render(<VideoPlayer {...props}/>);const video=await screen.findByLabelText("Selected video");
  expect(screen.queryByText("Playback options")).toBeNull();expect(screen.getByRole("button",{name:"Create compatible preview"})).toBeTruthy();
  ui.rerender(<VideoPlayer {...props} compact/>);
  expect(screen.getByLabelText("Selected video")).toBe(video);
  const options=screen.getByText("Playback options").closest("details")!;expect(options.open).toBe(false);
  expect(screen.getByText("Create compatible preview").closest("details")).toBe(options);
  fireEvent.click(screen.getByText("Playback options"));expect(options.open).toBe(true);
});
it("locks project trim markers during source operations while preserving playback",async()=>{
  const onChange=vi.fn(),selection={start:{ticks:"0",time_base:"1/90000"},end:{ticks:"1800000",time_base:"1/90000"},disabled:true,onChange};
  const ui=render(<VideoPlayer autoLoad root="library" path="one.mp4" onOpenExternal={()=>{}} selection={selection}/>);const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;
  for(const name of ["Set trim start","Set trim end","Reset trim"])expect((screen.getByText(name) as HTMLButtonElement).disabled).toBe(true);
  fireEvent.click(screen.getByText("Set trim start"));expect(onChange).not.toHaveBeenCalled();
  ui.rerender(<VideoPlayer autoLoad root="library" path="one.mp4" onOpenExternal={()=>{}} selection={{...selection,disabled:false}}/>);
  video.currentTime=1;fireEvent.timeUpdate(video);fireEvent.click(screen.getByText("Set trim start"));expect(onChange).toHaveBeenCalledWith({ticks:"90000",time_base:"1/90000"},selection.end);
});
it("pauses and releases a detached source decoder",async()=>{
  const ui=render(<IPhoneMotion autoLoad root="library" path="one.mp4" onOpenExternal={()=>{}}/>);const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;ui.unmount();
  await waitFor(()=>expect(video.getAttribute("src")).toBeNull());expect(HTMLMediaElement.prototype.pause).toHaveBeenCalled();expect(HTMLMediaElement.prototype.load).toHaveBeenCalled();
});
it("loads a selected standalone video without another click and leaves audio playback to the controls",async()=>{
  render(<IPhoneMotion autoLoad root="library" path="one.mp4" onOpenExternal={()=>{}}/>);
  const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;
  expect(video.src).toBe("asset:original.mp4");expect(video.autoplay).toBe(false);
  expect(screen.queryByText("Play Live Photo / video")).toBeNull();
  expect(invoke).toHaveBeenCalledWith("start_video_preview",{root:"library",path:"one.mp4",proxy:false});
  fireEvent.play(video);expect(video.autoplay).toBe(true);
});
it("shows a video poster before playback and keeps it on the player",async()=>{
  render(<IPhoneMotion root="library" path="one.mp4" onOpenExternal={()=>{}}/>);
  expect((await screen.findByAltText("Selected video preview") as HTMLImageElement).src).toBe("data:image/png;base64,poster");
  expect(invoke).toHaveBeenCalledWith("video_poster",{root:"library",path:"one.mp4",maxEdge:640,forPlayer:true});
  fireEvent.click(screen.getByLabelText("Play selected video"));
  const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;
  expect(video.poster).toBe("data:image/png;base64,poster");expect(video.autoplay).toBe(true);
});
it("automatically switches unsupported originals to one compatible preview and reports a proxy failure",async()=>{
  const {video}=await open();video.currentTime=6;fireEvent.timeUpdate(video);
  Object.defineProperty(video,"error",{configurable:true,value:{code:4,message:"Unsupported source format"}});fireEvent.error(video);
  await screen.findByText(/Playing a smaller compatible preview/);
  expect(invoke).toHaveBeenCalledWith("start_video_preview",{root:"library",path:"one.mp4",proxy:true});
  const proxy=screen.getByLabelText("Selected video") as HTMLVideoElement;
  Object.defineProperty(proxy,"duration",{configurable:true,value:20});fireEvent.loadedMetadata(proxy);expect(proxy.currentTime).toBe(6);
  Object.defineProperty(proxy,"error",{configurable:true,value:{code:3,message:"Decoder failed"}});fireEvent.error(proxy);
  expect(await screen.findByText(/compatible preview could not play.*media error 3/)).toBeTruthy();
  expect(vi.mocked(invoke).mock.calls.filter(([command])=>command==="start_video_preview")).toHaveLength(2);
});
it("reports streaming failures without starting a codec conversion",async()=>{
  const {video}=await open();Object.defineProperty(video,"error",{configurable:true,value:{code:2,message:"Stream read failed"}});fireEvent.error(video);
  expect(await screen.findByText(/original video could not play.*media error 2/)).toBeTruthy();
  expect(vi.mocked(invoke).mock.calls.filter(([command])=>command==="start_video_preview")).toHaveLength(1);
});
it("uses compatibility when the browser loads audio without a video track",async()=>{
  const {video}=await open();
  Object.defineProperty(video,"videoWidth",{configurable:true,value:0});Object.defineProperty(video,"videoHeight",{configurable:true,value:0});
  fireEvent.loadedData(video);
  await screen.findByText(/Playing a smaller compatible preview/);
  expect(invoke).toHaveBeenCalledWith("start_video_preview",{root:"library",path:"one.mp4",proxy:true});
});
async function open(){
  const view=render(<IPhoneMotion root="library" path="one.mp4" onOpenExternal={()=>{}}/>);
  fireEvent.click(screen.getByText("Play Live Photo / video"));
  const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;
  Object.defineProperty(video,"duration",{configurable:true,value:20});fireEvent.loadedMetadata(video);
  await screen.findByRole("button",{name:"Seek to 00:00:05.000"});
  return {view,video};
}
it("seeks in five-second steps and keeps playback position when changing to a proxy",async()=>{
  const {video}=await open();
  fireEvent.change(screen.getByLabelText("Seek video"),{target:{value:"5"}});
  fireEvent.click(screen.getByLabelText("Forward 5 seconds"));
  expect((screen.getByLabelText("Seek video") as HTMLInputElement).value).toBe("10");
  fireEvent.click(screen.getByLabelText("Back 5 seconds"));
  expect((screen.getByLabelText("Seek video") as HTMLInputElement).value).toBe("5");
  fireEvent.click(screen.getByText("Create compatible preview"));
  await screen.findByText(/Playing a smaller compatible preview/);
  const proxy=screen.getByLabelText("Selected video") as HTMLVideoElement;
  Object.defineProperty(proxy,"duration",{configurable:true,value:20});fireEvent.loadedMetadata(proxy);
  expect(proxy.currentTime).toBe(5);
  expect(video).toBeTruthy();
});
it("limits keyboard shortcuts to the player and resets state when selecting another clip",async()=>{
  const {view}=await open();
  fireEvent.keyDown(screen.getByLabelText("Video playback"),{key:"ArrowRight"});
  expect((screen.getByLabelText("Seek video") as HTMLInputElement).value).toBe("5");
  fireEvent.keyDown(screen.getByLabelText("Video playback"),{key:"ArrowRight",shiftKey:true});
  expect((screen.getByLabelText("Seek video") as HTMLInputElement).value).toBe("15");
  view.rerender(<IPhoneMotion root="library" path="two.mp4" onOpenExternal={()=>{}}/>);
  expect(screen.queryByLabelText("Selected video")).toBeNull();
  expect(invoke).toHaveBeenCalledWith("cancel_video_preview",{id:"job-1"});
});
it("cancels a job returned after the player has closed",async()=>{
  let finish:(id:string)=>void=()=>{};
  vi.mocked(invoke).mockImplementation(async(command)=>{
    if(command==="inspect_video")return info;
    if(command==="video_source")return "original.mp4";
    if(command==="start_video_preview")return new Promise<string>(resolve=>{finish=resolve});
  });
  const view=render(<IPhoneMotion root="library" path="one.mp4" onOpenExternal={()=>{}}/>);
  fireEvent.click(screen.getByText("Play Live Photo / video"));
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith("start_video_preview",{root:"library",path:"one.mp4",proxy:false}));
  view.unmount();await act(async()=>finish("late-job"));
  expect(invoke).toHaveBeenCalledWith("cancel_video_preview",{id:"late-job"});
});
it("keeps original playback available when derivative generation fails",async()=>{
  vi.mocked(invoke).mockImplementation(async(command)=>{
    if(command==="inspect_video")return info;
    if(command==="video_source")return "original.mp4";
    if(command==="start_video_preview")return "failed-job";
    if(command==="video_preview_status")return {state:"failed",error:"Disk full",result:null};
  });
  render(<IPhoneMotion root="library" path="one.mp4" onOpenExternal={()=>{}}/>);
  fireEvent.click(screen.getByText("Play Live Photo / video"));
  expect(await screen.findByText(/Disk full/)).toBeTruthy();
  expect((screen.getByLabelText("Selected video") as HTMLVideoElement).src).toBe("asset:original.mp4");
});
it("does not expose standalone trim controls without an editing project",async()=>{
  await open();
  expect(screen.queryByText("Set trim start")).toBeNull();
  expect(screen.queryByText("Set trim end")).toBeNull();
  expect(screen.queryByText("Preview trim")).toBeNull();
});
it("cancels active generation and ignores a late completed status",async()=>{
  let finish:(value:unknown)=>void=()=>{};
  vi.mocked(invoke).mockImplementation(async(command)=>{
    if(command==="inspect_video")return info;
    if(command==="video_source")return "original.mp4";
    if(command==="start_video_preview")return "active-job";
    if(command==="video_preview_status")return new Promise(resolve=>{finish=resolve});
  });
  render(<IPhoneMotion root="library" path="one.mp4" onOpenExternal={()=>{}}/>);
  fireEvent.click(screen.getByText("Play Live Photo / video"));
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith("video_preview_status",{id:"active-job"}));
  fireEvent.click(screen.getByText("Cancel"));
  await act(async()=>finish({state:"complete",result:{proxy:true,source:"obsolete.mp4",filmstrip:[],warnings:[],info},error:null}));
  expect(invoke).toHaveBeenCalledWith("cancel_video_preview",{id:"active-job"});
  expect((screen.getByLabelText("Selected video") as HTMLVideoElement).src).toBe("asset:original.mp4");
});

it("removes the typed timestamp form in favor of scrubber and skip controls",async()=>{
  await open();
  expect(screen.queryByLabelText("Video seek time")).toBeNull();
  expect(screen.queryByRole("button",{name:"Go to time"})).toBeNull();
  expect(screen.getByLabelText("Back 5 seconds")).toBeTruthy();
  expect(screen.getByLabelText("Forward 5 seconds")).toBeTruthy();
});

it("steps source video by nominal frames without touching project trim marks",async()=>{
  const onChange=vi.fn();
  const selection={start:{ticks:"0",time_base:"1/90000"},end:{ticks:"1800000",time_base:"1/90000"},onChange};
  render(<VideoPlayer root="library" path="one.mp4" autoLoad selection={selection} onOpenExternal={()=>{}}/>);
  const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;
  const next=screen.getByRole("button",{name:"Next frame"}) as HTMLButtonElement;
  await waitFor(()=>expect(next.disabled).toBe(false));
  video.currentTime=1;fireEvent.timeUpdate(video);
  fireEvent.click(next);
  expect(video.currentTime).toBeCloseTo(31/30);
  expect(HTMLMediaElement.prototype.pause).toHaveBeenCalled();
  const section=screen.getByLabelText("Video playback");
  fireEvent.keyDown(section,{key:","});
  expect(video.currentTime).toBeCloseTo(1);
  expect(onChange).not.toHaveBeenCalled();
});

it("uses the project's existing source metadata and avoids hidden thumbnails on the editor path",async()=>{
  render(<VideoPlayer autoLoad editorMode sourceInfo={info} root="library" path="big.mp4" onOpenExternal={()=>{}}/>);
  await screen.findByLabelText("Selected video");
  const commands=vi.mocked(invoke).mock.calls.map(([name])=>name);
  expect(commands).toContain("video_source");
  expect(commands).not.toContain("inspect_video");
  expect(commands).not.toContain("video_poster");
  expect(commands).not.toContain("start_video_preview");
  fireEvent.click(screen.getByRole("button",{name:"Compatibility view"}));
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith("start_video_preview",{root:"library",path:"big.mp4",proxy:true,filmstrip:false}));
});
it("streams an original while inspection is pending and blocks HDR conversion after inspection",async()=>{
  let finish!:(value:unknown)=>void;
  vi.mocked(invoke).mockImplementation(async command=>{
    if(command==="inspect_video")return new Promise(resolve=>{finish=resolve;});
    if(command==="video_source")return "original.mp4";
  });
  render(<VideoPlayer autoLoad viewerMode root="library" path="big.mp4" onOpenExternal={()=>{}}/>);
  expect((await screen.findByLabelText("Selected video") as HTMLVideoElement).src).toBe("asset:original.mp4");
  await act(async()=>finish({...info,hdr:true}));
  expect((screen.getByRole("button",{name:"Compatibility view"}) as HTMLButtonElement).disabled).toBe(true);
});
it("avoids a redundant seek at startup and restores a requested offset",async()=>{
  const {rerender}=render(<VideoPlayer autoLoad viewerMode root="library" path="big.mp4" onOpenExternal={()=>{}}/>);
  const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;
  Object.defineProperty(video,"duration",{value:3600});
  const seek=vi.spyOn(video,"currentTime","set");
  fireEvent.loadedMetadata(video);
  expect(seek).not.toHaveBeenCalled();
  rerender(<VideoPlayer autoLoad viewerMode root="library" path="big.mp4" startAt={1800} onOpenExternal={()=>{}}/>);
  fireEvent.loadedMetadata(video);
  expect(seek).toHaveBeenCalledWith(1800);
});
it("gives startup and seek bursts priority without polling during playback",async()=>{
  let now=100;
  vi.spyOn(performance,"now").mockImplementation(()=>now);
  render(<VideoPlayer autoLoad viewerMode root="library" path="big.mp4" onOpenExternal={()=>{}}/>);
  const video=await screen.findByLabelText("Selected video");
  const calls=()=>vi.mocked(invoke).mock.calls.filter(([cmd])=>cmd==="video_playback_priority").length;
  expect(vi.mocked(invoke).mock.calls.some(([cmd])=>cmd==="video_poster")).toBe(false);
  expect(calls()).toBe(1);
  fireEvent.play(video);fireEvent.waiting(video);fireEvent.seeking(video);
  expect(calls()).toBe(1);
  now+=2000;fireEvent.timeUpdate(video);
  expect(calls()).toBe(1);
  fireEvent.seeking(video);fireEvent.waiting(video);
  expect(calls()).toBe(2);
  now+=2000;fireEvent.play(video);
  expect(calls()).toBe(3);
});
it("reuses a library poster only until the original frame is ready",async()=>{
 render(<IPhoneMotion autoLoad viewerMode cachedPoster="data:image/png;base64,cached" root="library" path="video.mp4" onOpenExternal={()=>{}}/>);
 const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;
 expect(video.poster).toBe("data:image/png;base64,cached");
 Object.defineProperty(video,"videoWidth",{value:3840});
 fireEvent.loadedData(video);
 expect(video.hasAttribute("poster")).toBe(false);
});
it("allows a cancelled viewer load to restart without a separate poster",async()=>{
 let loads=0;
 vi.mocked(invoke).mockImplementation(async cmd=>cmd==="video_source"?(++loads===1?new Promise(()=>{}):"retry.mp4"):undefined);
 render(<IPhoneMotion autoLoad viewerMode root="library" path="video.mp4" onOpenExternal={()=>{}}/>);
 await waitFor(()=>expect(loads).toBe(1));
 fireEvent.click(screen.getByText("Cancel"));
 fireEvent.click(screen.getByText("Retry video preview"));
 expect((await screen.findByLabelText("Selected video") as HTMLVideoElement).src).toBe("asset:retry.mp4");
});
it("skips duplicate original inspection when StrictMode reattaches the player",async()=>{
 render(<StrictMode><IPhoneMotion autoLoad viewerMode root="library" path="large.mp4" onOpenExternal={()=>{}}/></StrictMode>);
 await screen.findByLabelText("Selected video");
 for(const name of ["video_source","inspect_video"]){
   expect(vi.mocked(invoke).mock.calls.filter(([cmd])=>cmd===name)).toHaveLength(1);
 }
});

it("responds to dropped frame bursts without starving indexing or counting seeks",async()=>{
  let now=100,drops=0;
  vi.spyOn(performance,"now").mockImplementation(()=>now);
  render(<VideoPlayer autoLoad editorMode root="library" path="long.mp4" onOpenExternal={()=>{}}/>);
  const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;
  const quality=vi.fn(()=>({droppedVideoFrames:drops}));
  Object.defineProperties(video,{paused:{value:false,configurable:true},getVideoPlaybackQuality:{value:quality}});
  const calls=()=>vi.mocked(invoke).mock.calls.filter(([cmd])=>cmd==="video_playback_priority").length;
  const tick=(ms:number,lost:number)=>{now+=ms;drops=lost;fireEvent.timeUpdate(video);};
  tick(1000,0);tick(100,1);tick(400,1);
  expect(quality).toHaveBeenCalledTimes(2);
  expect(calls()).toBe(1);
  tick(500,3);
  expect(calls()).toBe(2);
  tick(500,4);tick(600,12);
  expect(calls()).toBe(2);
  tick(4000,19); // a long interruption resets observation
  expect(calls()).toBe(2);
  tick(500,21);
  expect(calls()).toBe(3);
  now+=750;fireEvent.seeking(video);
  tick(500,51);tick(500,0);
  expect(calls()).toBe(4);
  Object.defineProperty(video,"paused",{value:true});
  tick(5000,5);tick(600,12);
  expect(calls()).toBe(4);
});

it("keeps metadata preload and responds to one UHD drop with a bounded recovery",async()=>{
  let now=100,drops=0;
  vi.spyOn(performance,"now").mockImplementation(()=>now);
  render(<VideoPlayer autoLoad editorMode root="library" path="portrait.mp4" onOpenExternal={()=>{}}/>);
  const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;
  expect(video.preload).toBe("metadata");
  Object.defineProperties(video,{paused:{value:false,configurable:true},videoWidth:{value:2160},videoHeight:{value:3840},
    getVideoPlaybackQuality:{value:()=>({droppedVideoFrames:drops})}});
  const calls=()=>vi.mocked(invoke).mock.calls.filter(([cmd])=>cmd==="video_playback_priority").length;
  const tick=()=>{now+=550;fireEvent.timeUpdate(video);};
  tick();drops++;tick();
  expect(calls()).toBe(2);
  for(let i=0;i<8;i++){drops++;tick();}
  expect(calls()).toBe(2);
  drops++;tick();drops++;tick();
  expect(calls()).toBe(3);
});

it("uses the live media duration for keyboard seeks without updating native transport props on play",async()=>{
  render(<VideoPlayer autoLoad editorMode root="library" path="movie.mp4" onOpenExternal={()=>{}}/>);
  const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;
  Object.defineProperty(video,"duration",{value:3600,configurable:true});
  fireEvent.loadedMetadata(video);
  fireEvent.play(video);
  expect(video.autoplay).toBe(false);
  fireEvent.keyDown(video,{key:"End"});
  expect(video.currentTime).toBe(3600);
  Object.defineProperty(video,"duration",{value:7200});
  fireEvent.durationChange(video);fireEvent.keyDown(video,{key:"End"});
  expect(video.currentTime).toBe(7200);
  fireEvent.keyDown(video,{key:"Home"});
  expect(video.currentTime).toBe(0);
});
it.each([true,false])("preserves native playback intent when switching previews, playing=%s",async playing=>{
  const fallback=vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async(cmd,args)=>cmd==="video_preview_status"?
    {state:"complete",result:{source:"compat.mp4",proxy:true,info,filmstrip:[],warnings:[]}}:fallback(cmd,args));
  render(<VideoPlayer autoLoad editorMode root="library" path="movie.mp4" onOpenExternal={()=>{}}/>);
  const video=await screen.findByLabelText("Selected video");
  fireEvent.play(video);
  if(!playing)fireEvent.pause(video);
  fireEvent.click(screen.getByRole("button",{name:"Compatibility view"}));
  await waitFor(()=>expect((screen.getByLabelText("Selected video") as HTMLVideoElement).src).toBe("asset:compat.mp4"));
  expect((screen.getByLabelText("Selected video") as HTMLVideoElement).autoplay).toBe(playing);
});

it("gives UHD playback a bounded head start before buffer exhaustion at the selected speed",async()=>{
  let now=100,position=10,end=14;
  vi.spyOn(performance,"now").mockImplementation(()=>now);
  render(<VideoPlayer autoLoad editorMode root="library" path="large.mp4" onOpenExternal={()=>{}}/>);
  const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;
  const ranges={length:2,start:(i:number)=>i===0?0:80,end:(i:number)=>i===0?end:120};
  Object.defineProperties(video,{
    paused:{value:false},duration:{value:120},videoWidth:{value:3840},videoHeight:{value:2160},
    readyState:{value:4},playbackRate:{value:2},currentTime:{get:()=>position},
    buffered:{get:()=>ranges},getVideoPlaybackQuality:{value:undefined},
  });
  const calls=()=>vi.mocked(invoke).mock.calls.filter(([cmd])=>cmd==="video_playback_priority").length;
  const tick=()=>{now+=550;fireEvent.timeUpdate(video);};
  tick();tick();
  expect(calls()).toBe(1);
  end=11.75;tick(); // Less than one second ahead at 2x despite a later range.
  expect(calls()).toBe(2);
  for(let i=0;i<8;i++)tick();
  expect(calls()).toBe(2);
  position=119;
  for(let i=0;i<4;i++)tick();
  expect(calls()).toBe(2);
});

it.each(["continuous","seek","rate","low buffer"])("bounds predictive UHD priority during %s playback",async mode=>{
  let now=100,drops=0,rate=1,ready=4;
  vi.spyOn(performance,"now").mockImplementation(()=>now);
  render(<VideoPlayer autoLoad editorMode root="library" path="long.mp4" onOpenExternal={()=>{}}/>);
  const video=await screen.findByLabelText("Selected video") as HTMLVideoElement;
  Object.defineProperties(video,{
    paused:{value:false},videoWidth:{value:3840},videoHeight:{value:2160},
    readyState:{get:()=>ready},playbackRate:{get:()=>rate},
    getVideoPlaybackQuality:{value:()=>({droppedVideoFrames:drops})},
  });
  const calls=()=>vi.mocked(invoke).mock.calls.filter(([cmd])=>cmd==="video_playback_priority").length;
  const tick=()=>{now+=500;fireEvent.timeUpdate(video);};
  tick();
  for(let i=1;i<=130;i++){
    if([2,66,130].includes(i))drops++;
    tick();
  }
  if(mode==="seek")fireEvent.seeking(video);
  if(mode==="rate")rate=2;
  if(mode==="low buffer")ready=3;
  const before=calls();
  for(let i=0;i<61;i++)tick();
  expect(calls()).toBe(before);
  tick();
  expect(calls()).toBe(before+(mode==="continuous"?1:0));
  const after=calls();
  for(let i=0;i<70;i++)tick();
  expect(calls()).toBe(after);
});
