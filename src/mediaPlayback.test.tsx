import {StrictMode} from "react";
import {requestEditorImage} from "./editorImageQueue";
import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {afterEach,expect,it,vi} from "vitest";
import {savedVideoVolume,saveVideoVolume,useVideoElement} from "./mediaPlayback";
afterEach(async()=>{cleanup();localStorage.clear();await act(async()=>{});vi.restoreAllMocks();});
function Player(){const [,bind]=useVideoElement();return <video aria-label="Test player" ref={bind} src="local-preview.mp4"/>;}
it("preserves an attached source through StrictMode ref reattachment and releases it after closing",async()=>{
  const pause=vi.spyOn(HTMLMediaElement.prototype,"pause").mockImplementation(()=>{}),load=vi.spyOn(HTMLMediaElement.prototype,"load").mockImplementation(()=>{});
  const ui=render(<StrictMode><Player/></StrictMode>),video=screen.getByLabelText("Test player");
  await act(async()=>{});expect(video.getAttribute("src")).toBe("local-preview.mp4");expect(pause).not.toHaveBeenCalled();
  ui.unmount();await waitFor(()=>expect(video.getAttribute("src")).toBeNull());expect(pause).toHaveBeenCalledOnce();expect(load).toHaveBeenCalledOnce();
});

it("restores the global player volume on a newly mounted video and saves later changes",()=>{
  vi.spyOn(HTMLMediaElement.prototype,"pause").mockImplementation(()=>{});vi.spyOn(HTMLMediaElement.prototype,"load").mockImplementation(()=>{});
  localStorage.setItem("openphoto.videoVolume","0.35");
  render(<Player/>);
  expect((screen.getByLabelText("Test player") as HTMLVideoElement).volume).toBeCloseTo(.35);
  saveVideoVolume(.62);
  expect(localStorage.getItem("openphoto.videoVolume")).toBe("0.62");
});

it("defaults fresh playback to full volume while preserving an explicitly saved zero",()=>{
  localStorage.removeItem("openphoto.videoVolume");expect(savedVideoVolume()).toBe(1);
  localStorage.setItem("openphoto.videoVolume","0");expect(savedVideoVolume()).toBe(0);
});

it("updates an already mounted player when another player changes global volume",()=>{
  vi.spyOn(HTMLMediaElement.prototype,"pause").mockImplementation(()=>{});
  vi.spyOn(HTMLMediaElement.prototype,"load").mockImplementation(()=>{});
  render(<Player/>);
  const video=screen.getByLabelText("Test player") as HTMLVideoElement;
  expect(video.volume).toBe(1);
  act(()=>saveVideoVolume(0.27));
  expect(video.volume).toBeCloseTo(0.27);
  expect(localStorage.getItem("openphoto.videoVolume")).toBe("0.27");
});

it("rejects invalid volume input without corrupting the saved preference",()=>{
  localStorage.setItem("openphoto.videoVolume","0.4");
  saveVideoVolume(NaN);
  saveVideoVolume(Infinity);
  expect(savedVideoVolume()).toBeCloseTo(0.4);
  expect(localStorage.getItem("openphoto.videoVolume")).toBe("0.4");
  saveVideoVolume(2);
  expect(savedVideoVolume()).toBe(1);
  saveVideoVolume(-1);
  expect(savedVideoVolume()).toBe(0);
});

it("leaves timeline extraction queued during playback and resumes on pause or unmount",async()=>{
  vi.spyOn(HTMLMediaElement.prototype,"pause").mockImplementation(()=>{});
  vi.spyOn(HTMLMediaElement.prototype,"load").mockImplementation(()=>{});
  function Preview(){const [,bind]=useVideoElement(true);return <video aria-label="Editor" ref={bind}/>;}
  const ui=render(<StrictMode><Preview/></StrictMode>);
  const video=screen.getByLabelText("Editor");
  const frame=vi.fn(async()=>"frame"),poster=vi.fn(async()=>"still");
  fireEvent.play(video);fireEvent.play(video);
  requestEditorImage("frame1",true,frame,vi.fn());
  requestEditorImage("bin",false,poster,vi.fn());
  await act(async()=>{});
  expect(frame).not.toHaveBeenCalled();
  expect(poster).toHaveBeenCalledOnce();
  fireEvent.pause(video);
  await act(async()=>{});
  expect(frame).toHaveBeenCalledOnce();
  fireEvent.play(video);
  requestEditorImage("frame2",true,frame,vi.fn());
  expect(frame).toHaveBeenCalledOnce();
  ui.unmount();
  await act(async()=>{});
  expect(frame).toHaveBeenCalledTimes(2);
});

it("does not persist or broadcast unchanged volume on startup or mute",()=>{
  const write=vi.spyOn(Storage.prototype,"setItem");
  const dispatch=vi.spyOn(window,"dispatchEvent");
  saveVideoVolume(1);
  expect(write).not.toHaveBeenCalled();
  saveVideoVolume(.42);saveVideoVolume(.42);
  expect(write).toHaveBeenCalledTimes(1);
  expect(dispatch.mock.calls.filter(([event])=>event.type==="openphoto-video-volume")).toHaveLength(1);
});
