import {StrictMode} from "react";
import {act,cleanup,fireEvent,render,screen,within} from "@testing-library/react";
import {afterEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {LibraryCleanupReview} from "./LibraryCleanupReview";
import {reviewCleanup,type CleanupReview} from "./cleanupReview";

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
vi.mock("./userData",()=>({flushSettings:vi.fn(async()=>{})}));
const selection=[{root:"C:\\Photos",path:"C:\\Photos\\one.jpg",expected_source_version:"source-v1:one"}];
const report=():CleanupReview=>({read_only:true,items:[{...selection[0],status:"current",notes:[],related:[{path:"C:\\Photos\\one.xmp",kind:"xmp_candidate"},{path:"C:\\Photos\\one.mov",kind:"live_asset_id_match"}]}],limitations:["Windows Recycle Bin execution and undo are not enabled"]});
const props={workspaceId:"one",selection,snapshot:{},scope:"one"};
afterEach(()=>{cleanup();vi.resetAllMocks();});
function open(){fireEvent.click(screen.getByRole("button",{name:"Review cleanup…"}));}
function check(){fireEvent.click(screen.getByRole("button",{name:"Check selected files"}));}

it("requires an explicit read-only check and keeps XMP/Live candidates separate from selected originals",async()=>{
  vi.mocked(invoke).mockResolvedValue(report());
  render(<StrictMode><LibraryCleanupReview {...props}/></StrictMode>);open();
  expect(invoke).not.toHaveBeenCalled();
  expect(within(screen.getByRole("list",{name:"Selected originals"})).getAllByRole("listitem")).toHaveLength(1);
  check();await screen.findByText("Matches saved snapshot");
  expect(invoke).toHaveBeenCalledExactlyOnceWith("review_library_recycle",{workspaceId:"one",selection});
  expect(screen.getByText("2 related candidates — preserved, not selected")).toBeTruthy();
  expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
  expect(screen.queryByRole("button",{name:/recycle|delete|undo/i})).toBeNull();
});
it("refresh clears the previous report and a failed refresh provides an explicit retry",async()=>{
  vi.mocked(invoke).mockResolvedValueOnce(report()).mockRejectedValueOnce("Folder is offline").mockResolvedValueOnce(report());
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText("Matches saved snapshot");
  fireEvent.click(screen.getByRole("button",{name:"Refresh review"}));
  await screen.findByRole("alert");expect(screen.queryByText("Matches saved snapshot")).toBeNull();
  fireEvent.click(screen.getByRole("button",{name:"Retry review"}));await screen.findByText("Matches saved snapshot");
  expect(invoke).toHaveBeenCalledTimes(3);
});
it.each(["scope","snapshot"])("discards pending reports after %s changes",async(field)=>{
  let finish!:(value:CleanupReview)=>void;
  vi.mocked(invoke).mockImplementation(()=>new Promise(resolve=>{finish=resolve}));
  const app=render(<LibraryCleanupReview {...props}/>);open();check();
  await act(async()=>{});
  app.rerender(<LibraryCleanupReview {...props} {...(field==="scope"?{scope:"new-workspace-or-selection"}:{snapshot:{}})}/>);
  expect(screen.queryByRole("dialog")).toBeNull();
  await act(async()=>finish(report()));
  open();expect(screen.queryByText("Matches saved snapshot")).toBeNull();
  expect(screen.getByRole("button",{name:"Check selected files"})).toBeTruthy();
});
it("closing while checking restores focus and a late reply cannot populate a reopened review",async()=>{
  let finish!:(value:CleanupReview)=>void;
  vi.mocked(invoke).mockImplementation(()=>new Promise(resolve=>{finish=resolve}));
  render(<LibraryCleanupReview {...props}/>);
  const trigger=screen.getByRole("button",{name:"Review cleanup…"});trigger.focus();open();check();
  await act(async()=>{});
  fireEvent.keyDown(screen.getByRole("dialog"),{key:"Escape"});expect(document.activeElement).toBe(trigger);
  open();await act(async()=>finish(report()));
  expect(screen.queryByText("Matches saved snapshot")).toBeNull();
});
it("bounds the selection before issuing native work",()=>{
  render(<LibraryCleanupReview {...props} selection={Array.from({length:21},(_,i)=>({...selection[0],path:`C:\\Photos\\${i}.jpg`}))}/>);
  expect((screen.getByRole("button",{name:"Review cleanup…"}) as HTMLButtonElement).disabled).toBe(true);
  expect(screen.getByText(/supports up to 20/)).toBeTruthy();expect(invoke).not.toHaveBeenCalled();
});
it.each(["changed","unavailable","unverified"] as const)("distinguishes the %s result without suggesting removal",async(status)=>{
  const value=report();value.items[0].status=status;vi.mocked(invoke).mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();
  await screen.findByRole("list",{name:"Reviewed originals"});expect(screen.queryByText("Matches saved snapshot")).toBeNull();
});
it.each([
  {...report(),read_only:false},
  {...report(),items:[]},
  {...report(),items:[{...report().items[0],path:"C:\\Other\\foreign.jpg"}]},
  {...report(),items:[{...report().items[0],status:"safe_to_delete"}]},
  {...report(),items:[{...report().items[0],related:[{path:"x",kind:"verified_owner"}]}]},
])("rejects malformed or mismatched native reports",async(value)=>{
  vi.mocked(invoke).mockResolvedValue(value);await expect(reviewCleanup("one",selection)).rejects.toThrow(/review/i);
});
it("rejects duplicate responses and duplicate requests",async()=>{
  const second={...selection[0],path:"C:\\Photos\\two.jpg"};
  vi.mocked(invoke).mockResolvedValue({...report(),items:[report().items[0],report().items[0]]});
  await expect(reviewCleanup("one",[...selection,second])).rejects.toThrow(/selection/);
  vi.mocked(invoke).mockClear();
  await expect(reviewCleanup("one",[...selection,...selection])).rejects.toThrow(/only once/);
  expect(invoke).not.toHaveBeenCalled();
});
