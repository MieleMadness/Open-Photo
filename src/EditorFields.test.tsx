import {StrictMode,useState} from "react";
import {cleanup,fireEvent,render,screen} from "@testing-library/react";
import {afterEach,expect,it,vi} from "vitest";
import {NumberField} from "./EditorFields";
import {editorDraftState,subscribeEditorDrafts} from "./editorDrafts";

afterEach(()=>{cleanup();expect(editorDraftState().pending).toBe(false);});
function field(value=2,onCommit:(value:number)=>string|void=vi.fn(),label="Duration"){
  return <NumberField label={label} value={value} min={1} max={10} onCommit={onCommit}/>;
}
it("observes typing immediately without committing, and releases when restored",()=>{
  const commit=vi.fn();render(field(2,commit));const input=screen.getByRole("spinbutton");
  const before=editorDraftState().version;
  fireEvent.change(input,{target:{value:"3"}});
  expect(editorDraftState().pending).toBe(true);expect(commit).not.toHaveBeenCalled();
  fireEvent.change(input,{target:{value:"2"}});
  expect(editorDraftState().pending).toBe(false);expect(editorDraftState().version).toBeGreaterThan(before);
});
it.each(["","0","11","2.5"])("keeps invalid draft %j blocked after blur",value=>{
  const commit=vi.fn();render(field(2,commit));const input=screen.getByRole("spinbutton");
  fireEvent.change(input,{target:{value}});fireEvent.blur(input);
  expect(editorDraftState().pending).toBe(true);expect(input.getAttribute("aria-invalid")).toBe("true");expect(commit).not.toHaveBeenCalled();
});
it("retains a rejected commit and clears only after a successful retry",()=>{
  const commit=vi.fn().mockReturnValueOnce("Project changed; try again").mockReturnValue(undefined);
  render(field(2,commit));const input=screen.getByRole("spinbutton");
  fireEvent.change(input,{target:{value:"3"}});fireEvent.blur(input);
  expect(editorDraftState().pending).toBe(true);expect(screen.getByRole("alert").textContent).toContain("Project changed");
  fireEvent.blur(input);expect(editorDraftState().pending).toBe(false);expect(commit).toHaveBeenCalledTimes(2);
});
it("accepts a valid commit without inventing additional commits",()=>{
  const commit=vi.fn();function Example(){const [value,setValue]=useState(2);return field(value,number=>{commit(number);setValue(number);});}
  render(<Example/>);const input=screen.getByRole("spinbutton");
  fireEvent.change(input,{target:{value:"3"}});fireEvent.blur(input);
  expect(editorDraftState().pending).toBe(false);expect(commit).toHaveBeenCalledExactlyOnceWith(3);expect((input as HTMLInputElement).value).toBe("3");
});
it("external undo replaces the draft and clears its blocker",()=>{
  const {rerender}=render(field());const input=screen.getByRole("spinbutton");
  fireEvent.change(input,{target:{value:"99"}});fireEvent.blur(input);
  rerender(field(4));expect(editorDraftState().pending).toBe(false);expect((input as HTMLInputElement).value).toBe("4");expect(screen.queryByRole("alert")).toBeNull();
});
it("keeps independent hidden fields blocked until each is resolved or unmounted",()=>{
  const {rerender}=render(<>{field(2,vi.fn(),"Clip")}<div hidden>{field(2,vi.fn(),"Canvas")}</div></>);
  fireEvent.change(screen.getByLabelText("Clip"),{target:{value:"3"}});fireEvent.change(screen.getByLabelText("Canvas"),{target:{value:"4"}});
  fireEvent.change(screen.getByLabelText("Clip"),{target:{value:"2"}});expect(editorDraftState().pending).toBe(true);
  rerender(field(2,vi.fn(),"Clip"));expect(editorDraftState().pending).toBe(false);
});
it("releases on unmount and works after Strict Mode effect cleanup",()=>{
  const {unmount}=render(<StrictMode>{field()}</StrictMode>);
  fireEvent.change(screen.getByRole("spinbutton"),{target:{value:"3"}});expect(editorDraftState().pending).toBe(true);
  unmount();expect(editorDraftState().pending).toBe(false);
});
it("does not let an observer interrupt typing or retain a released draft",()=>{
  const stop=subscribeEditorDrafts(()=>{throw Error("Synthetic observer failure");});
  try{render(field());fireEvent.change(screen.getByRole("spinbutton"),{target:{value:"3"}});expect(editorDraftState().pending).toBe(true);cleanup();expect(editorDraftState().pending).toBe(false);}finally{stop();}
});
