import {act,cleanup,fireEvent,render,screen} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {save} from "@tauri-apps/plugin-dialog";
import {PhotoEditor} from "./PhotoEditor";
import {centeredCrop,history,initial,photoOptions,start} from "./photoEdits";
import {editorDraftState} from "./editorDrafts";

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
vi.mock("@tauri-apps/plugin-dialog",()=>({save:vi.fn()}));
const preview={width:800,height:400,source_width:800,source_height:400,data_uri:"data:image/png;base64,fixture"};
const advance=()=>act(async()=>{await vi.advanceTimersByTimeAsync(500);});
const button=(name:string)=>screen.getByRole("button",{name}) as HTMLButtonElement;
const brightness=()=>screen.getByRole("slider",{name:"Brightness"}) as HTMLInputElement;
function mount(){
  const guard={current:null} as {current:null|(()=>boolean)};
  render(<PhotoEditor root="root" path="one" name="trip.jpg" guard={guard}>Original image</PhotoEditor>);
  return guard;
}
beforeEach(()=>{vi.useFakeTimers();vi.mocked(invoke).mockResolvedValue(preview);});
afterEach(()=>{cleanup();vi.useRealTimers();vi.resetAllMocks();vi.restoreAllMocks();});
it("groups a drag into one undo step, handles branching and validates crop and resize",()=>{
  const group=Symbol();
  const edits=history(history(start,{patch:{brightness:5},group}),{patch:{brightness:36},group});
  const undo=history(edits,"undo");
  expect(undo.now).toEqual(initial);
  expect(history(undo,"redo").now.brightness).toBe(36);
  expect(history(undo,{patch:{hueRotate:2}}).future).toHaveLength(0);
  expect(centeredCrop(preview,90,1)?.cropTop).toBe(25);
  expect(centeredCrop(preview,0,1)?.cropLeft).toBe(25);
  expect(centeredCrop(preview,0,0.1)).toBeNull();
  expect(photoOptions({...initial,width:"2e3"})).toMatch(/whole/);
  expect(photoOptions({...initial,width:"20000",height:"6000"})).toMatch(/megapixels/);
  expect(photoOptions({...initial,cropLeft:45,cropRight:45})).toMatch(/10%/);
});
it("serializes slow previews, drops superseded renders and blocks stale exports",async()=>{
  let resolve!:(value:typeof preview)=>void;
  vi.mocked(invoke).mockReturnValueOnce(new Promise(done=>{resolve=done;}));
  mount();await advance();
  for(const value of [8,12]){fireEvent.change(brightness(),{target:{value}});await advance();}
  expect(invoke).toHaveBeenCalledOnce();
  expect(button("Save edited copy").disabled).toBe(true);
  await act(async()=>resolve({...preview,width:400}));
  expect(invoke).toHaveBeenCalledTimes(2);
  expect(invoke).toHaveBeenLastCalledWith("preview_edited_photo",expect.objectContaining({options:expect.objectContaining({brightness:12})}));
  expect(screen.getByText(/800 × 400/)).toBeTruthy();
  fireEvent.click(button("Show original"));
  expect(screen.getByText("Original image")).toBeTruthy();
  fireEvent.keyDown(brightness(),{ctrlKey:true,key:"z"});
  expect(brightness().value).toBe("8");
  fireEvent.keyDown(brightness(),{ctrlKey:true,key:"y"});
  expect(brightness().value).toBe("12");
  fireEvent.click(button("Reset Brightness"));
  expect(brightness().value).toBe("0");
});
it("guards unsaved edits, handles dialog failure, and exports the previewed settings",async()=>{
  const confirm=vi.spyOn(window,"confirm").mockReturnValue(false);
  const guard=mount();await advance();
  fireEvent.click(button("Export"));
  const width=screen.getByRole("textbox",{name:"Width (px)"});
  fireEvent.change(width,{target:{value:"0"}});
  expect(button("Save edited copy").disabled).toBe(true);
  expect(guard.current?.()).toBe(false);
  expect(editorDraftState().pending).toBe(true);
  fireEvent.change(width,{target:{value:"600"}});await advance();
  vi.mocked(save).mockRejectedValueOnce(new Error("Dialog failed")).mockResolvedValueOnce("new.jpg");
  await act(async()=>fireEvent.click(button("Save edited copy")));
  expect(screen.getByRole("alert").textContent).toContain("Dialog failed");
  vi.mocked(invoke).mockResolvedValueOnce({width:600,height:300,path:"new.jpg",bytes:1024,preserved_modified_time:true});
  await act(async()=>fireEvent.click(button("Save edited copy")));
  expect(invoke).toHaveBeenLastCalledWith("export_edited_copy",expect.objectContaining({destination:"new.jpg",options:expect.objectContaining({resizeWidth:600,jpegQuality:92,preserveModifiedTime:true})}));
  expect(guard.current?.()).toBe(true);
  expect(confirm).toHaveBeenCalledOnce();
  expect(editorDraftState().pending).toBe(false);
});
it("can retry native render errors without changing the draft",async()=>{
  vi.mocked(invoke).mockRejectedValueOnce(new Error("preview unavailable"));
  mount();await advance();
  expect(button("Save edited copy").disabled).toBe(true);
  fireEvent.click(button("Retry preview"));await advance();
  expect(button("Save edited copy").disabled).toBe(false);
});

it("skips native renders when browsing quickly",async()=>{
  mount();
  await act(async()=>{await vi.advanceTimersByTimeAsync(300);});
  cleanup();
  await advance();
  expect(invoke).not.toHaveBeenCalled();
});

it("keeps long drags off the native queue and replaces the temporary filter with the settled preview",async()=>{
  mount();await advance();
  const slider=brightness();
  fireEvent.pointerDown(slider);
  for(const value of [3,20,37]){
    fireEvent.change(slider,{target:{value}});
    await advance();
    expect(invoke).toHaveBeenCalledOnce();
    expect(screen.getByRole("img").style.filter).toContain("url(");
    expect(button("Save edited copy").disabled).toBe(true);
  }
  fireEvent.pointerUp(slider);
  await advance();
  expect(invoke).toHaveBeenCalledTimes(2);
  expect(invoke).toHaveBeenLastCalledWith("preview_edited_photo",expect.objectContaining({options:expect.objectContaining({brightness:37})}));
  expect(screen.getByRole("img").style.filter).toBe("");
  expect(button("Save edited copy").disabled).toBe(false);
  fireEvent.click(button("Undo photo edit"));
  expect(brightness().value).toBe("0");
});
it("settles on pointer cancellation and skips unchanged export-only options",async()=>{
  mount();await advance();
  fireEvent.pointerDown(brightness());
  fireEvent.change(brightness(),{target:{value:21}});
  fireEvent.pointerCancel(brightness());await advance();
  expect(invoke).toHaveBeenCalledTimes(2);
  fireEvent.click(button("Export"));
  fireEvent.change(screen.getByRole("slider",{name:"JPEG quality"}),{target:{value:81}});
  await advance();
  expect(invoke).toHaveBeenCalledTimes(2);
});
