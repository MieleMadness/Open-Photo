import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {afterEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {XmpRecovery} from "./XmpRecovery";
import type {StageInspection} from "./xmpStageInspection";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
const row={id:7,path:"C:\\Photos\\one.jpg",state:"review_required",original:"original",candidate:"proposal",original_hash:"b".repeat(64),candidate_hash:"a".repeat(64)};
const snapshot={current:"original",fingerprint:"fresh",can_apply:true,reason:null,observation:"changed",backup_name:null,candidate_hash:row.candidate_hash};
const entry={name:".openphoto-xmp-123-7-456.tmp",status:"matches_record" as const,intent:"not_recorded" as const,bytes:8,sha256:row.candidate_hash,error:null};
const report=():StageInspection=>({id:7,candidate_hash:row.candidate_hash,limited:false,entries:[{...entry}]});
function backend(response:unknown=report()){
  vi.mocked(invoke).mockImplementation(async (cmd)=>{
    if(cmd==="xmp_review_page")return {items:[row],next_before:null};
    if(cmd==="xmp_review_record")return row;
    if(cmd==="xmp_review_snapshot")return snapshot;
    if(cmd==="xmp_review_stage_inspect")return response;
    throw Error("Unexpected command: "+cmd);
  });
}
async function open(){
  const view=render(<XmpRecovery workspace="w" refresh={0}/>);
  fireEvent.click(await screen.findByText("Review external changes"));
  await screen.findByText("Check recorded temporary files");return view;
}
function check(){fireEvent.click(screen.getByText("Check recorded temporary files"));}
afterEach(()=>{cleanup();vi.resetAllMocks();});
it("reads only after an explicit request, binds the selected proposal and clears prior approval",async()=>{
  backend();await open();
  expect(vi.mocked(invoke).mock.calls.some(([cmd])=>cmd==="xmp_review_stage_inspect")).toBe(false);
  fireEvent.click(screen.getByLabelText("I reviewed the current and proposed versions."));
  check();await screen.findByText(/Identity and proposed bytes matched during this check/);
  expect(invoke).toHaveBeenCalledWith("xmp_review_stage_inspect",{workspace:"w",id:7,candidateHash:row.candidate_hash});
  expect(screen.getByText(/It does not prove historical ownership/)).toBeTruthy();
  expect((screen.getByText("Apply reviewed changes") as HTMLButtonElement).disabled).toBe(true);
  expect(vi.mocked(invoke).mock.calls.some(([cmd])=>["xmp_review_apply","xmp_review_restore","xmp_review_decide"].includes(cmd))).toBe(false);
});
it.each([
  ["different","Current bytes or length differ"],
  ["unavailable","Could not check this file"],
  ["record_mismatch","Recorded bindings differ — contents not read"],
  ["not_checked","Contents not checked — read limit"],
] as const)("shows %s without offering stage recovery or deletion",async(status,label)=>{
  const value=report();value.entries=[{...entry,status,bytes:null,sha256:null,error:"Fixture diagnostic"}];value.limited=status==="not_checked";
  backend(value);await open();check();await screen.findByText(label,{exact:false});
  expect(screen.getByText("Fixture diagnostic")).toBeTruthy();
  expect(screen.queryByText("Restore saved original")).toBeNull();expect(screen.queryByText(/Delete temporary/)).toBeNull();
  if(value.limited)expect(screen.getByText(/Only part of the recorded files/)).toBeTruthy();
});
it("distinguishes an empty creation journal from inspected matching files",async()=>{
  backend({...report(),entries:[]});await open();check();await screen.findByText("No creation records were saved for this operation.");
  expect(screen.queryByText(/Identity and proposed bytes matched/)).toBeNull();
});
it.each([
  ["consistent","Original save details match the retained journal"],
  ["different","Original save details conflict — file not opened"],
  ["not_recorded","Original save details were not recorded for this older attempt"],
] as const)("shows %s intent independently of file ownership",async(intent,label)=>{
  const value=report();value.entries=[intent==="different"?{...entry,intent,status:"record_mismatch",bytes:null,sha256:null,error:"Conflicting saved intent"}:{...entry,intent}];
  backend(value);await open();check();await screen.findByText(label);
  expect(screen.getByText(/It does not prove historical ownership/)).toBeTruthy();
  if(intent==="different")expect(screen.queryByText(/Identity and proposed bytes matched/)).toBeNull();
});
it.each([
  {id:8},{candidate_hash:"changed"},{limited:"yes"},{limited:true,entries:[]},
  {entries:[{...entry,name:"../foreign.tmp"}]},{entries:[{...entry,status:"verified_owner"}]},
  {entries:[{...entry,bytes:9}]},{entries:[{...entry,sha256:"b".repeat(64)}]},
  {entries:[{...entry,error:"cannot match and fail"}]},{entries:[entry,entry]},
  {entries:[{...entry,status:"not_checked",sha256:null}]},
  {entries:[{...entry,status:"different",bytes:NaN,sha256:null}]},
  {entries:[{...entry,intent:undefined}]},{entries:[{...entry,intent:"verified_owner"}]},
  {entries:[{...entry,intent:"different"}]},{entries:[{...entry,intent:"different",status:"unavailable",sha256:null}]},
  {entries:Array.from({length:21},(_,i)=>({...entry,name:`.openphoto-xmp-123-7-${i}.tmp`}))},
])("refuses malformed or mismatched inspection responses %j",async invalid=>{
  backend({...report(),...invalid});await open();check();await screen.findByRole("alert");
  expect(screen.queryByRole("region",{name:"Temporary-file check"})).toBeNull();
  expect(screen.queryByText("Apply reviewed changes")).toBeNull();expect(screen.getByText("Read current version again")).toBeTruthy();
});
it("keeps saved versions and invalidates approval after an inspection failure",async()=>{
  const failure=Promise.reject(Error("Original media changed"));failure.catch(()=>{});backend(failure);await open();check();await screen.findByRole("alert");
  expect(screen.getByText(row.candidate)).toBeTruthy();expect(screen.queryByText("Apply reviewed changes")).toBeNull();
});
it("ignores an old workspace's late report",async()=>{
  let complete!:(value:StageInspection)=>void;
  backend(new Promise<StageInspection>(resolve=>{complete=resolve}));const view=await open();check();
  await screen.findByText("Checking recorded temporary files…");
  view.rerender(<XmpRecovery workspace="other" refresh={0}/>);await screen.findByText("Review external changes");
  await act(async()=>{complete(report());});
  expect(screen.queryByRole("region",{name:"Temporary-file check"})).toBeNull();
});
it("clears inspection observations when closing and reopening the review",async()=>{
  backend();await open();check();await screen.findByRole("region",{name:"Temporary-file check"});
  fireEvent.click(screen.getByText("Close review"));fireEvent.click(screen.getByText("Review external changes"));
  await screen.findByText("Check recorded temporary files");expect(screen.queryByRole("region",{name:"Temporary-file check"})).toBeNull();
});
