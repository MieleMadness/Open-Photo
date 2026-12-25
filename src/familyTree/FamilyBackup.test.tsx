import {cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {open,save} from "@tauri-apps/plugin-dialog";
import {afterEach,expect,it,vi} from "vitest";
import {FamilyBackup,FamilyRestore} from "./FamilyBackup";
import type {FamilyTreeSession} from "./client";
vi.mock("@tauri-apps/plugin-dialog",()=>({open:vi.fn(),save:vi.fn()}));

const ok={state:"ok",value:null} as const,refused={state:"error",error:{code:"tree_exists",message:"This workspace already has a family tree."}} as const;
const asks=(fingerprint:string)=>({state:"ok",value:{fingerprint}});
const backup=vi.fn(),restore=vi.fn(),session={backup,restore} as unknown as FamilyTreeSession;
afterEach(()=>{cleanup();vi.resetAllMocks();});
const press=(name:string)=>fireEvent.click(screen.getByText(name));

it("saves where the person chose, and nothing when they cancel",async()=>{
  render(<FamilyBackup session={session}/>);
  vi.mocked(save).mockResolvedValue(null);press("Save a backup");await waitFor(()=>expect(save).toHaveBeenCalled());
  expect(backup).not.toHaveBeenCalled();
  expect(vi.mocked(save).mock.calls[0][0]?.defaultPath).toMatch(/^Family tree \d{4}-\d\d-\d\d\.sqlite$/);
  vi.mocked(save).mockResolvedValue("D:\\tree.sqlite");backup.mockResolvedValue(ok);press("Save a backup");
  await screen.findByText("Backup saved and checked.");expect(backup).toHaveBeenCalledWith("D:\\tree.sqlite");
});

it("opens the tree after a restore, and explains a refusal",async()=>{
  const onRestored=vi.fn();render(<FamilyRestore session={session} onRestored={onRestored}/>);
  vi.mocked(open).mockResolvedValue("D:\\tree.sqlite");restore.mockResolvedValue(refused);press("Restore a backup");
  expect((await screen.findByRole("alert")).textContent).toBe(refused.error.message);expect(onRestored).not.toHaveBeenCalled();
  restore.mockResolvedValue(ok);press("Restore a backup");await waitFor(()=>expect(onRestored).toHaveBeenCalledTimes(1));
  expect(screen.queryByRole("alert")).toBeNull();
});

it("asks before restoring a backup from elsewhere, and keeps asking after a cancel",async()=>{
  const onRestored=vi.fn();render(<FamilyRestore session={session} onRestored={onRestored}/>);
  vi.mocked(open).mockResolvedValue("D:\\old-pc.sqlite");
  restore.mockImplementation(async(_path:string,reviewed?:string)=>reviewed?ok:asks("a1"));
  press("Restore a backup");await waitFor(()=>expect(document.activeElement).toBe(screen.getByRole("region",{name:"Backup from elsewhere"})));
  press("Cancel");expect(screen.queryByRole("region")).toBeNull();expect(onRestored).not.toHaveBeenCalled();
  press("Restore a backup");await screen.findByRole("region");
  expect(restore.mock.calls).toEqual([["D:\\old-pc.sqlite"],["D:\\old-pc.sqlite"]]);
  press("Restore it here");await waitFor(()=>expect(onRestored).toHaveBeenCalledTimes(1));
  expect(restore).toHaveBeenLastCalledWith("D:\\old-pc.sqlite","a1");
});

it("needs a new review when the backup is no longer the one that was reviewed",async()=>{
  const onRestored=vi.fn();render(<FamilyRestore session={session} onRestored={onRestored}/>);
  vi.mocked(open).mockResolvedValue("D:\\old-pc.sqlite");restore.mockResolvedValueOnce(asks("a1"));
  press("Restore a backup");await screen.findByRole("region");
  restore.mockResolvedValueOnce({state:"error",error:{code:"record_changed",message:"This is not the backup that was reviewed."}});press("Restore it here");
  expect((await screen.findByRole("alert")).textContent).toBe("This is not the backup that was reviewed.");
  // The old confirmation cannot be sent again.
  expect(screen.queryByRole("region")).toBeNull();expect(onRestored).not.toHaveBeenCalled();
  await waitFor(()=>expect(document.activeElement).toBe(screen.getByText("Restore a backup")));
  restore.mockResolvedValueOnce(asks("b2"));press("Restore a backup");await screen.findByRole("region");
  restore.mockResolvedValueOnce(ok);press("Restore it here");await waitFor(()=>expect(onRestored).toHaveBeenCalledTimes(1));
  expect(restore.mock.calls.map(call=>call[1])).toEqual([undefined,"a1",undefined,"b2"]);
});

it("keeps a review through a busy moment, and drops it with its workspace",async()=>{
  const onRestored=vi.fn(),view=render(<FamilyRestore session={session} onRestored={onRestored}/>);
  vi.mocked(open).mockResolvedValue("D:\\old-pc.sqlite");restore.mockResolvedValueOnce(asks("a1"));
  press("Restore a backup");await screen.findByRole("region");
  restore.mockResolvedValueOnce({state:"error",error:{code:"busy",message:"Try again shortly."}});press("Restore it here");
  await screen.findByText("Try again shortly.");expect(screen.getByRole("region")).toBeTruthy();
  view.rerender(<FamilyRestore session={{backup,restore} as unknown as FamilyTreeSession} onRestored={onRestored}/>);
  expect(screen.queryByRole("region")).toBeNull();expect(onRestored).not.toHaveBeenCalled();
});
