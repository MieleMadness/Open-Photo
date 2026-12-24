import {StrictMode} from "react";
import {act,cleanup,fireEvent,render,screen,within} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {invoke} from "@tauri-apps/api/core";
import {flushSettings} from "./userData";
import {LibraryCleanupReview} from "./LibraryCleanupReview";
import {reviewCleanup,type CleanupReview} from "./cleanupReview";

vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn()}));
vi.mock("./userData",()=>({flushSettings:vi.fn(async()=>{}),settingsSaveVersion:()=>"stable",subscribeSettingChanges:()=>()=>{}}));
const selection=[{root:"C:\\Photos",path:"C:\\Photos\\one.jpg",expected_source_version:"source-v1:one"}];
const report=():CleanupReview=>({read_only:true,blocked:false,blockers:[],selected_aliases:[],impact:{complete:false,items:selection.map(item=>({...item,references:[]})),limitations:["Physical aliases are unchecked"]},items:[{...selection[0],status:"current",notes:[],related:[{path:"C:\\Photos\\one.xmp",kind:"xmp_candidate"},{path:"C:\\Photos\\one.mov",kind:"live_asset_id_match"}]}],limitations:["Windows Recycle Bin execution and undo are not enabled"]});
const props={workspaceId:"one",selection,snapshot:{},scope:"one"};
it.each([
  "Existing waveform peak-cache records were observed read-only; opaque keys do not establish source/range ownership or selected-media references",
  "The waveform peak-cache directory was absent at both checks; absence does not establish media ownership or future cache state",
])("shows waveform observation limit without inventing a selected-media reference: %s",async limit=>{
  const value=report();value.limitations.push(limit);nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText(limit);
  expect(screen.getByText("0 saved reference candidates — incomplete inventory")).toBeTruthy();
  expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
  expect(screen.getByText("Windows Recycle Bin execution and undo are not enabled")).toBeTruthy();
});
it("keeps a busy waveform cache failure retryable without showing a partial report",async()=>{
  nativeReview.mockRejectedValueOnce("Waveform cache is busy, linked or unavailable; retry cleanup review").mockResolvedValue(report());
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText(/Waveform cache is busy/);
  expect(screen.queryByText("Matches saved snapshot")).toBeNull();check();await screen.findByText("Matches saved snapshot");
});
const nativeReview=vi.fn();
it("shows private project migration limits without inventing file-use candidates",async()=>{
  const value=report();value.impact.limitations.push(
    "Saved project migration mappings were fingerprinted privately; mappings do not establish media paths, source/range ownership or selected-file usage",
    "Migration source/target availability and historical continuity remain unchecked; retained mappings do not prove that legacy drafts or copied projects still exist",
  );nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText(/Saved project migration mappings were fingerprinted privately/);
  expect(screen.getByText(/Migration source\/target availability/)).toBeTruthy();expect(screen.getByText("0 saved reference candidates — incomplete inventory")).toBeTruthy();expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
});
beforeEach(()=>{
  let next=0;
  vi.mocked(flushSettings).mockResolvedValue();
  vi.mocked(invoke).mockImplementation(async(command,args)=>{
    if(command==="start_library_recycle_review")return 'review-'+(++next);
    if(command==="cancel_library_recycle_review")return;
    return nativeReview(command,args);
  });
});
afterEach(()=>{cleanup();vi.resetAllMocks();});
function open(){fireEvent.click(screen.getByRole("button",{name:"Review cleanup…"}));}
function check(){fireEvent.click(screen.getByRole("button",{name:"Check selected files"}));}

it.each(["current","changed","unavailable","unverified"] as const)("shows cached search records for %s originals without inventing a workspace",async status=>{
  const value=report();value.items[0].status=status;value.impact.items[0].references=[{kind:"ai_cache",workspace_id:null,workspace_name:null,name:"Saved image search embedding",id:"a".repeat(64),revision:null,history_id:null}];nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText("Saved image search embedding");
  expect(screen.getByText(/Saved AI search cache:/)).toBeTruthy();expect(screen.getByText(/library-wide cache record; current results and ownership unchecked/)).toBeTruthy();expect(screen.queryByText(/Unavailable or unnamed workspace/)).toBeNull();
});
it.each(["Saved search-cache source binding","Saved search-cache staged source binding"])("shows %s separately from saved work",async name=>{
  const value=report();value.impact.items[0].references=[{kind:"ai_cache",workspace_id:null,workspace_name:null,name,id:"b".repeat(64),revision:null,history_id:null}];nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText(name);expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
});
it.each(["Saved face index record","Saved face embedding 100","Saved person assignment for face 100","Saved person assignment for face 100 — person record unavailable","Saved face-cache source binding","Saved face-cache staged source binding"])("shows %s without exposing private person metadata",async name=>{
  const value=report();value.impact.items[0].references=[{kind:"ai_cache",workspace_id:null,workspace_name:null,name,id:"e".repeat(64),revision:null,history_id:null}];nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText(name);expect(screen.getByText(/library-wide cache record; current results and ownership unchecked/)).toBeTruthy();expect(screen.queryByText(/Unavailable or unnamed workspace/)).toBeNull();expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
});
it.each(["Saved text-recognition result","Saved text-recognition source binding","Saved text-recognition staged source binding"])("shows %s as private library-wide metadata",async name=>{
  const value=report();value.impact.items[0].references=[{kind:"ai_cache",workspace_id:null,workspace_name:null,name,id:"d".repeat(64),revision:null,history_id:null}];nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText(name);expect(screen.getByText(/library-wide cache record; current results and ownership unchecked/)).toBeTruthy();expect(screen.queryByText(/Unavailable or unnamed workspace/)).toBeNull();expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
});
it.each(["Saved video search index record","Saved video search frame — 1.250 s","Saved video search sample 1 — 1.250 s (embedding recorded)","Saved video search sample 2 — 2.500 s (no embedding recorded)"])("shows %s as a saved cache candidate without implying active work",async name=>{
  const value=report();value.impact.items[0].references=[{kind:"ai_cache",workspace_id:null,workspace_name:null,name,id:"c".repeat(64),revision:null,history_id:null}];nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText(name);expect(screen.getByText(/library-wide cache record; current results and ownership unchecked/)).toBeTruthy();expect(screen.queryByText(/Unavailable or unnamed workspace/)).toBeNull();expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
});
it.each([{id:"row"},{id:"A".repeat(64)},{workspace_id:"one"},{workspace_name:"Library"},{revision:1},{history_id:7},{source_snapshot:"a".repeat(64)}])("rejects malformed or overclaimed saved search-cache metadata %j",async invalid=>{
  const value=report();value.impact.items[0].references=[{kind:"ai_cache",workspace_id:null,workspace_name:null,name:"Saved image search embedding",id:"a".repeat(64),revision:null,history_id:null,...invalid}];nativeReview.mockResolvedValue(value);
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});

it.each(["current","changed","unavailable","unverified"] as const)("shows saved AI queue metadata for %s originals without claiming results",async status=>{
  const value=report();value.items[0].status=status;value.impact.items[0].references=[{kind:"ai_job",workspace_id:"removed",workspace_name:null,name:"Text recognition work — failed",id:"a".repeat(64),revision:null,history_id:null}];nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText("Text recognition work — failed");
  expect(screen.getByText(/Saved AI work:/)).toBeTruthy();expect(screen.getByText(/saved queue state; current results and ownership unchecked/)).toBeTruthy();
});
it("shows saved AI exclusion coverage and its recorded folder",async()=>{
  const value=report();value.impact.items[0].references=[{kind:"ai_exclusion",workspace_id:"one",workspace_name:"Library",name:"Folder excluded from local AI",id:"C:\\Photos",revision:null,history_id:null}];nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText("Folder excluded from local AI");expect(screen.getByText("C:\\Photos",{exact:true})).toBeTruthy();expect(screen.getByText(/saved folder policy; no media-use or ownership claim/)).toBeTruthy();
});
it.each([{id:"row"},{id:"A".repeat(64)},{workspace_id:null},{revision:1},{history_id:7},{source_snapshot:"a".repeat(64)}])("rejects malformed saved AI work claims %j",async invalid=>{
  const value=report();value.impact.items[0].references=[{kind:"ai_job",workspace_id:"one",workspace_name:null,name:"Image search work — queued",id:"a".repeat(64),revision:null,history_id:null,...invalid}];nativeReview.mockResolvedValue(value);
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});
it.each([{id:"relative"},{id:"C:/Photos/../Other"},{id:"x".repeat(4097)},{revision:1},{history_id:7},{source_snapshot:"a".repeat(64)}])("rejects malformed AI folder coverage %j",async invalid=>{
  const value=report();value.impact.items[0].references=[{kind:"ai_exclusion",workspace_id:"one",workspace_name:null,name:"Folder excluded from local AI",id:"C:\\Photos",revision:null,history_id:null,...invalid}];nativeReview.mockResolvedValue(value);
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});

it.each([
  ["global_rating","Saved rating","Rating: 5 stars"],
  ["global_rating_history","Earlier rating","Cleared rating"],
  ["global_keep","Saved preferred-copy choice","Preferred copy"],
  ["global_keep_history","Earlier preferred-copy choice","Preferred copy"],
  ["global_comparison","Saved comparison","Compared file"],
  ["global_comparison_history","Earlier comparison","Compared file"],
] as const)("shows %s as library-wide metadata without a fabricated workspace",async(kind,label,name)=>{
  const value=report();value.impact.items[0].references=[{kind,workspace_id:null,workspace_name:null,name,id:"a".repeat(64),revision:null,history_id:kind.endsWith("_history")?7:null}];nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText(name);
  expect(screen.getByText(new RegExp(label+":"))).toBeTruthy();expect(screen.getByText(/library-wide saved metadata; ownership and aliases unchecked/)).toBeTruthy();
  expect(screen.queryByText(/Unavailable or unnamed workspace/)).toBeNull();expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
});
it.each(["current","changed","unavailable","unverified"] as const)("allows lexical annotation candidates for %s originals",async status=>{
  const value=report();value.items[0].status=status;value.impact.items[0].references=[{kind:"global_keep",workspace_id:null,workspace_name:null,name:"Preferred copy",id:"a".repeat(64),revision:null,history_id:null}];nativeReview.mockResolvedValue(value);
  await expect(reviewCleanup("one",selection)).resolves.toEqual(value);
});
it.each([
  {workspace_id:"one"},{workspace_name:"Library"},{revision:1},{history_id:7},{id:"row"},{id:"A".repeat(64)},{source_snapshot:"a".repeat(64)},
])("rejects malformed or misowned global metadata %j",async invalid=>{
  const value=report();value.impact.items[0].references=[{kind:"global_rating",workspace_id:null,workspace_name:null,name:"Rating: 5 stars",id:"a".repeat(64),revision:null,history_id:null,...invalid}];nativeReview.mockResolvedValue(value);
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});
it.each([null,-1,1.5,9007199254740992])("rejects invalid earlier annotation identity %s",async history_id=>{
  const value=report();value.impact.items[0].references=[{kind:"global_rating_history",workspace_id:null,workspace_name:null,name:"Rating: 5 stars",id:"a".repeat(64),revision:null,history_id}];nativeReview.mockResolvedValue(value);
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});

const stageName=".openphoto-xmp-123-7-456.tmp";
it.each(["current","changed","unavailable","unverified"] as const)("shows historical XMP creation records for %s originals without claiming ownership",async status=>{
  const value=report();value.items[0].status=status;value.impact.items[0].references=[{kind:"xmp_stage_creation",workspace_id:"removed",workspace_name:null,name:stageName,id:"7",revision:null,history_id:null}];nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText(stageName);
  expect(screen.getByText(/Saved XMP temporary-file record:/)).toBeTruthy();expect(screen.getByText(/creation recorded; current file and ownership unchecked/)).toBeTruthy();expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
});
it.each([
  {id:"0"},{id:"9007199254740992"},{id:"row"},{id:"8"},{revision:1},{history_id:7},{source_snapshot:"a".repeat(64)},
  {name:"../foreign.tmp"},{name:".openphoto-xmp-0-7-456.tmp"},{name:".openphoto-xmp-4294967296-7-456.tmp"},
  {name:".openphoto-xmp-123-7-340282366920938463463374607431768211456.tmp"},{name:".openphoto-xmp-123-7-456.tmp\n"},
  {name:".openphoto-xmp-123-7-"+"0".repeat(110)+".tmp"},
  {name:stageName+String.fromCharCode(10)},{name:stageName+String.fromCharCode(13)},
])("rejects malformed historical stage evidence %j",async invalid=>{
  const value=report();value.impact.items[0].references=[{kind:"xmp_stage_creation",workspace_id:"one",workspace_name:null,name:stageName,id:"7",revision:null,history_id:null,...invalid}];nativeReview.mockResolvedValue(value);
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});
it("accepts native-sized staging name boundaries without adding recovery actions",async()=>{
  const value=report();value.impact.items[0].references=[{kind:"xmp_stage_creation",workspace_id:"one",workspace_name:"Library",name:".openphoto-xmp-4294967295-7-340282366920938463463374607431768211455.tmp",id:"7",revision:null,history_id:null}];nativeReview.mockResolvedValue(value);
  await expect(reviewCleanup("one",selection)).resolves.toEqual(value);
});

it("shows observed XMP folder identity with its saved root and historical continuity caveat",async()=>{
  const value=report();value.impact.items[0].references=[{kind:"xmp_folder_identity",workspace_id:"removed",workspace_name:null,name:"Observed XMP folder identity",id:"C:\\Photos",revision:null,history_id:null}];nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText("Observed XMP folder identity");expect(screen.getByText(/Saved XMP folder identity:/)).toBeTruthy();expect(screen.getByText("C:\\Photos",{exact:true})).toBeTruthy();expect(screen.getByText(/current root observed; historical continuity unproven/)).toBeTruthy();expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
});
it.each(["changed","unavailable","unverified"] as const)("rejects observed folder identity for %s originals",async status=>{
  const value=report();value.items[0].status=status;value.impact.items[0].references=[{kind:"xmp_folder_identity",workspace_id:"one",workspace_name:null,name:"Observed XMP folder identity",id:"C:\\Photos",revision:null,history_id:null}];nativeReview.mockResolvedValue(value);await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});
it.each([{revision:1},{history_id:7},{source_snapshot:"a".repeat(64)},{id:"x".repeat(4097)}])("rejects malformed observed folder evidence %j",async invalid=>{
  const value=report();value.impact.items[0].references=[{kind:"xmp_folder_identity",workspace_id:"one",workspace_name:null,name:"Observed XMP folder identity",id:"C:\\Photos",revision:null,history_id:null,...invalid}];nativeReview.mockResolvedValue(value);await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});

it("shows recorded XMP identity and hash evidence without claiming historical continuity",async()=>{
  const value=report();value.impact.items[0].references=[{kind:"xmp_source_identity",workspace_id:"removed",workspace_name:null,name:"Retained XMP decision",id:"7",revision:null,history_id:null}];nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText("Retained XMP decision");expect(screen.getByText(/Saved XMP identity and hash:/)).toBeTruthy();expect(screen.getByText(/recorded values match; historical identity unproven/)).toBeTruthy();expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
});
it.each(["changed","unavailable","unverified"] as const)("rejects recorded XMP identity evidence for %s originals",async status=>{
  const value=report();value.items[0].status=status;value.impact.items[0].references=[{kind:"xmp_source_identity",workspace_id:"one",workspace_name:null,name:"Pending XMP proposal",id:"7",revision:null,history_id:null}];nativeReview.mockResolvedValue(value);await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});
it.each([{id:"0"},{id:"9007199254740992"},{id:"row"},{revision:1},{history_id:7},{source_snapshot:"a".repeat(64)}])("rejects malformed XMP identity evidence %j",async invalid=>{
  const value=report();value.impact.items[0].references=[{kind:"xmp_source_identity",workspace_id:"one",workspace_name:null,name:"Pending XMP proposal",id:"7",revision:null,history_id:null,...invalid}];nativeReview.mockResolvedValue(value);await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});

it("shows XMP source-hash candidates with copied-content and incomplete-inventory wording",async()=>{
  const value=report();value.impact.items[0].references=[{kind:"xmp_source_hash",workspace_id:"removed",workspace_name:null,name:"Retained XMP decision",id:"7",revision:null,history_id:null}];nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText("Retained XMP decision");expect(screen.getByText(/Saved XMP source hash:/)).toBeTruthy();expect(screen.getByText(/content hash match; copied content may match/)).toBeTruthy();expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
});
it.each(["changed","unavailable","unverified"] as const)("rejects XMP source-hash claims for %s originals",async status=>{
  const value=report();value.items[0].status=status;value.impact.items[0].references=[{kind:"xmp_source_hash",workspace_id:"one",workspace_name:null,name:"Pending XMP proposal",id:"7",revision:null,history_id:null}];nativeReview.mockResolvedValue(value);await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});
it.each([{id:"0"},{id:"9007199254740992"},{id:"row"},{revision:1},{history_id:7},{source_snapshot:"a".repeat(64)}])("rejects malformed XMP source-hash evidence %j",async invalid=>{
  const value=report();value.impact.items[0].references=[{kind:"xmp_source_hash",workspace_id:"one",workspace_name:null,name:"Pending XMP proposal",id:"7",revision:null,history_id:null,...invalid}];nativeReview.mockResolvedValue(value);await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});

it("shows recorded XMP folder coverage with its saved root and incomplete-use warning",async()=>{
  const value=report();value.impact.items[0].references=[{kind:"xmp_folder_binding",workspace_id:"removed",workspace_name:null,name:"Recorded XMP folder binding",id:"C:\\Photos",revision:null,history_id:null}];
  value.impact.limitations.push("Recorded XMP folder bindings describe saved folder coverage, not media use, verified physical identity or current access");nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText("Recorded XMP folder binding");expect(screen.getByText(/Saved XMP folder coverage:/)).toBeTruthy();expect(screen.getByText("C:\\Photos",{exact:true})).toBeTruthy();expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
});
it.each([{revision:1},{history_id:7},{source_snapshot:"a".repeat(64)},{id:"x".repeat(4097)}])("rejects invalid recorded folder-binding claims %j",async invalid=>{
  const value=report();value.impact.items[0].references=[{kind:"xmp_folder_binding",workspace_id:"one",workspace_name:null,name:"Recorded XMP folder binding",id:"C:\\Photos",revision:null,history_id:null,...invalid}];nativeReview.mockResolvedValue(value);await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});

it("shows saved XMP journal path candidates without implying XML or sidecar verification",async()=>{
  const value=report();value.impact.items[0].references=[{kind:"xmp_operation",workspace_id:"removed",workspace_name:null,name:"Pending XMP proposal",id:"7",revision:null,history_id:null}];
  value.impact.limitations.push("XMP journal path metadata is inspected; XML integrity and sidecar ownership are not checked");
  nativeReview.mockResolvedValue(value);render(<LibraryCleanupReview {...props}/>);open();check();
  await screen.findByText("Pending XMP proposal");expect(screen.getByText(/Saved XMP journal path:/)).toBeTruthy();expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
});
it.each([{id:"0"},{id:"-1"},{id:"9007199254740992"},{id:"row"},{revision:2},{history_id:1}])("rejects malformed XMP journal identity/revision claims %j",async invalid=>{
  const value=report();value.impact.items[0].references=[{kind:"xmp_operation",workspace_id:"one",workspace_name:null,name:"Saved XMP path",id:"7",revision:null,history_id:null,...invalid}];nativeReview.mockResolvedValue(value);
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory is incomplete or invalid/);
});

const aliasEntry={root:"C:\\Photos",path:"C:\\Photos\\alias.jpg",expected_source_version:"source-v1:alias"};
function aliasReport():CleanupReview{
  const value=report();value.items.push({...aliasEntry,status:"current",notes:[],related:[]});
  value.impact.items.push({...aliasEntry,references:[{kind:"collection",workspace_id:"one",workspace_name:"Library",id:"album",name:"Album using alias path",revision:null,history_id:null}]});
  value.selected_aliases=[[selection[0],aliasEntry]];return value;
}
it("shows the other selected alias and retains per-path saved candidates without extending selection",async()=>{
  nativeReview.mockResolvedValue(aliasReport());const selected=[...selection,aliasEntry];
  render(<LibraryCleanupReview {...props} selection={selected}/>);open();check();
  await screen.findAllByText("Same file observed in other selected entries:");
  expect(screen.getAllByText("Review the saved candidates under each selected path. Other aliases and their references remain unchecked.")).toHaveLength(2);
  expect(screen.getByText("Album using alias path")).toBeTruthy();
  expect(screen.getByText("0 saved reference candidates — incomplete inventory")).toBeTruthy();
  expect(screen.getByText("1 saved reference candidates — incomplete inventory")).toBeTruthy();
  expect(nativeReview).toHaveBeenCalledWith("review_library_recycle",expect.objectContaining({selection:selected}));
});
it.each([
  undefined,null,{},[[]],[[selection[0]]],[[selection[0],selection[0]]],
  [[selection[0],{...aliasEntry,path:"C:\\Photos\\foreign.jpg"}]],
  [[selection[0],{...aliasEntry,root:"C:\\Other"}]],
  [[selection[0],aliasEntry],[selection[0],aliasEntry]],
  [[selection[0],{path:aliasEntry.path}]],[[selection[0],null]],
  [Array.from({length:21},()=>aliasEntry)],
  Array.from({length:11},()=>[selection[0],aliasEntry]),
])("rejects missing, foreign, overlapping or malformed alias groups: %j",async groups=>{
  const value=aliasReport();Object.assign(value,{selected_aliases:groups});nativeReview.mockResolvedValue(value);
  await expect(reviewCleanup("one",[...selection,aliasEntry])).rejects.toThrow(/selected alias report/);
});
it.each(["changed","unavailable","unverified"] as const)("rejects selected alias claims for %s originals",async status=>{
  const value=aliasReport();value.items[1].status=status;nativeReview.mockResolvedValue(value);
  await expect(reviewCleanup("one",[...selection,aliasEntry])).rejects.toThrow(/selected alias report/);
});

it("shows unresolved hard-link warnings without expanding the selection or allowing removal",async()=>{
  const value=report();value.items[0].notes=["Original has multiple hard links. The other names keep the content; saved references to them were not checked"];
  value.items[0].related=[{path:"D:/Other/one-link.jpg",kind:"hard_link"}];
  nativeReview.mockResolvedValue(value);render(<LibraryCleanupReview {...props}/>);open();check();
  await screen.findByText(value.items[0].notes[0]);
  expect(screen.getByText("Another name for the same file (hard link)")).toBeTruthy();
  expect(screen.getByText("Matches saved snapshot")).toBeTruthy();
  expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
  expect(screen.queryByRole("button",{name:/recycle|delete|undo/i})).toBeNull();
  expect(nativeReview).toHaveBeenCalledWith("review_library_recycle",expect.objectContaining({selection}));
});

it("shows named workspace, collection, project and recovery candidates without declaring safe removal",async()=>{
  const value=report();
  value.impact.items[0].references=[
    {kind:"workspace_folder",name:"Family library",workspace_id:"family",workspace_name:"Family library",id:"C:\\Photos",revision:null,history_id:null},
    {kind:"collection",name:"Weekend album",workspace_id:"family",workspace_name:"Family library",id:"album",revision:null,history_id:null},
    {kind:"project",name:"Holiday edit",workspace_id:"other",workspace_name:"Other workspace",id:"edit",revision:4,history_id:null},
    {kind:"project_history",name:"Earlier edit",workspace_id:"removed",workspace_name:null,id:"edit",revision:2,history_id:7},
  ];
  nativeReview.mockResolvedValue(value);render(<LibraryCleanupReview {...props}/>);open();check();
  await screen.findByText("4 saved reference candidates — incomplete inventory");
  expect(screen.getByText("Weekend album")).toBeTruthy();expect(screen.getByText("Holiday edit")).toBeTruthy();
  expect(screen.getByText(/revision 4/)).toBeTruthy();expect(screen.getByText(/Earlier project save:/)).toBeTruthy();
  expect(screen.getByText(/Unavailable or unnamed workspace/)).toBeTruthy();
  expect(screen.getByText(/zero count does not establish/)).toBeTruthy();
  expect(screen.queryByRole("button",{name:/delete|recycle|undo/i})).toBeNull();
});
it("keeps zero saved-reference candidates explicitly incomplete",async()=>{
  nativeReview.mockResolvedValue(report());render(<LibraryCleanupReview {...props}/>);open();check();
  await screen.findByText("0 saved reference candidates — incomplete inventory");
  expect(screen.getByText("Physical aliases are unchecked")).toBeTruthy();
});
it("shows transition snapshot/current/saved revisions as content matches with unresolved folders",async()=>{
  const value=report();const hash="a".repeat(64);
  value.impact.items[0].references=[
    {kind:"transition_base",workspace_id:"old",workspace_name:null,name:"Retained source",id:"edit",revision:null,history_id:null,source_snapshot:hash},
    {kind:"transition_draft",workspace_id:"old",workspace_name:null,name:"Current saved draft",id:"edit",revision:3,history_id:null,source_snapshot:hash},
    {kind:"transition_revision",workspace_id:"old",workspace_name:null,name:"Retained draft revision",id:"edit",revision:1,history_id:null,source_snapshot:hash},
  ];
  nativeReview.mockResolvedValue(value);render(<LibraryCleanupReview {...props}/>);open();check();
  await screen.findByText("3 saved reference candidates — incomplete inventory");
  expect(screen.getAllByText(/verified content match; original folder unrecorded/)).toHaveLength(3);
  expect(screen.getByText("Retained draft revision")).toBeTruthy();expect(screen.getByText(/revision 3/)).toBeTruthy();
  expect(screen.queryByRole("button",{name:/delete|recycle|undo/i})).toBeNull();
});
it.each([
  {kind:"transition_base",revision:null,history_id:null,source_snapshot:undefined},
  {kind:"transition_base",revision:null,history_id:null,source_snapshot:"short"},
  {kind:"transition_base",revision:1,history_id:null,source_snapshot:"a".repeat(64)},
  {kind:"transition_draft",revision:null,history_id:null,source_snapshot:"a".repeat(64)},
  {kind:"transition_revision",revision:1,history_id:7,source_snapshot:"a".repeat(64)},
  {kind:"collection",revision:null,history_id:null,source_snapshot:"a".repeat(64)},
])("rejects malformed transition snapshot identities and misleading content claims",async(fields)=>{
  const value=report();
  nativeReview.mockResolvedValue({...value,impact:{...value.impact,items:[{...selection[0],references:[{workspace_id:"old",workspace_name:null,name:"Draft",id:"edit",...fields}]}]}});
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory/);
});
it.each(["changed","unavailable","unverified"] as const)("rejects a transition content match for a %s original",async(status)=>{
  const value=report();value.items[0].status=status;
  value.impact.items[0].references=[{kind:"transition_base",workspace_id:"old",workspace_name:null,name:"Source",id:"edit",revision:null,history_id:null,source_snapshot:"a".repeat(64)}];
  nativeReview.mockResolvedValue(value);await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory/);
});
it("distinguishes folder-owned legacy drafts and archived settings without inventing workspaces",async()=>{
  const value=report();
  value.impact.items[0].references=[
    {kind:"legacy_project",workspace_id:null,workspace_name:null,name:"Old one-source edit",id:"legacy",revision:3,history_id:null},
    {kind:"legacy_project_history",workspace_id:null,workspace_name:null,name:"Earlier one-source edit",id:"legacy",revision:null,history_id:8},
    {kind:"legacy_sequence",workspace_id:null,workspace_name:null,name:"Old sequence",id:"sequence",revision:2,history_id:null},
    {kind:"legacy_sequence_history",workspace_id:null,workspace_name:null,name:"Earlier sequence",id:"sequence",revision:1,history_id:9},
    {kind:"workspace_history",workspace_id:"old",workspace_name:"Archived name",name:"Archived name",id:"C:\\Photos",revision:null,history_id:4},
    {kind:"collection_history",workspace_id:"old",workspace_name:null,name:"Earlier album",id:"album",revision:null,history_id:5},
  ];
  nativeReview.mockResolvedValue(value);render(<LibraryCleanupReview {...props}/>);open();check();
  await screen.findByText("6 saved reference candidates — incomplete inventory");
  expect(screen.getByText("Old one-source edit")).toBeTruthy();expect(screen.getByText("Archived name")).toBeTruthy();
  expect(screen.getAllByText(/current folder candidate/)).toHaveLength(2);
  expect(screen.getByText(/Workspace name not recorded for this save/)).toBeTruthy();
  expect(screen.queryByText(/Unavailable or unnamed workspace/)).toBeNull();
});
it.each([
  {kind:"legacy_project",workspace_id:"invented",workspace_name:null,name:"Legacy",id:"legacy",revision:1,history_id:null},
  {kind:"legacy_sequence_history",workspace_id:null,workspace_name:null,name:"Legacy",id:"legacy",revision:null,history_id:null},
  {kind:"workspace_history",workspace_id:"one",workspace_name:null,name:"Workspace",id:"C:\\Photos",revision:null,history_id:0},
  {kind:"collection",workspace_id:null,workspace_name:null,name:"Album",id:"album",revision:null,history_id:null},
])("rejects fabricated legacy ownership and invalid recovery identities",async(reference)=>{
  const value=report();
  nativeReview.mockResolvedValue({...value,impact:{...value.impact,items:[{...selection[0],references:[reference]}]}});
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory/);
});
it.each([
  undefined,
  {...report().impact,complete:true},
  {...report().impact,items:[]},
  {...report().impact,items:[{...selection[0],path:"C:\\Foreign\\one.jpg",references:[]}]},
  {...report().impact,items:[{...selection[0],references:[{kind:"safe_to_delete"}]}]},
  {...report().impact,items:[{...selection[0],references:[{kind:"project_history",workspace_id:"one",workspace_name:null,name:"Edit",id:"edit",revision:1,history_id:-1}]}]},
  {...report().impact,items:[{...selection[0],references:Array.from({length:257},()=>({kind:"collection",workspace_id:"one",workspace_name:null,name:"Album",id:"album",revision:null,history_id:null}))}]},
])("rejects missing, foreign, malformed or supposedly complete impact inventories",async(impact)=>{
  nativeReview.mockResolvedValue({...report(),impact});await expect(reviewCleanup("one",selection)).rejects.toThrow(/inventory/);
});
it("rejects duplicated impact items even when original-source results are valid",async()=>{
  const second={...selection[0],path:"C:\\Photos\\two.jpg"};
  const value=report();value.items.push({...value.items[0],path:second.path});value.impact.items.push(value.impact.items[0]);
  nativeReview.mockResolvedValue(value);await expect(reviewCleanup("one",[...selection,second])).rejects.toThrow(/inventory/);
});

it("requires an explicit read-only check and keeps XMP/Live candidates separate from selected originals",async()=>{
  nativeReview.mockResolvedValue(report());
  render(<StrictMode><LibraryCleanupReview {...props}/></StrictMode>);open();
  expect(invoke).not.toHaveBeenCalled();
  expect(within(screen.getByRole("list",{name:"Selected originals"})).getAllByRole("listitem")).toHaveLength(1);
  check();await screen.findByText("Matches saved snapshot");
  expect(nativeReview).toHaveBeenCalledExactlyOnceWith("review_library_recycle",{workspaceId:"one",selection,jobId:"review-1"});
  expect(screen.getByText("2 related candidates — preserved, not selected")).toBeTruthy();
  expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
  expect(screen.queryByRole("button",{name:/recycle|delete|undo/i})).toBeNull();
});
it("refresh clears the previous report and a failed refresh provides an explicit retry",async()=>{
  nativeReview.mockResolvedValueOnce(report()).mockRejectedValueOnce("Folder is offline").mockResolvedValueOnce(report());
  render(<LibraryCleanupReview {...props}/>);open();check();await screen.findByText("Matches saved snapshot");
  fireEvent.click(screen.getByRole("button",{name:"Refresh review"}));
  await screen.findByRole("alert");expect(screen.queryByText("Matches saved snapshot")).toBeNull();
  fireEvent.click(screen.getByRole("button",{name:"Retry review"}));await screen.findByText("Matches saved snapshot");
  expect(nativeReview).toHaveBeenCalledTimes(3);
});
it.each(["scope","snapshot"])("discards pending reports after %s changes",async(field)=>{
  let finish!:(value:CleanupReview)=>void;
  nativeReview.mockImplementation(()=>new Promise(resolve=>{finish=resolve}));
  const app=render(<LibraryCleanupReview {...props}/>);open();check();
  await act(async()=>{});
  app.rerender(<LibraryCleanupReview {...props} {...(field==="scope"?{scope:"new-workspace-or-selection"}:{snapshot:{}})}/>);
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(invoke).toHaveBeenCalledWith("cancel_library_recycle_review",{jobId:"review-1"});
  await act(async()=>finish(report()));
  open();expect(screen.queryByText("Matches saved snapshot")).toBeNull();
  expect(screen.getByRole("button",{name:"Check selected files"})).toBeTruthy();
});
it("closing while checking restores focus and a late reply cannot populate a reopened review",async()=>{
  let finish!:(value:CleanupReview)=>void;
  nativeReview.mockImplementation(()=>new Promise(resolve=>{finish=resolve}));
  render(<LibraryCleanupReview {...props}/>);
  const trigger=screen.getByRole("button",{name:"Review cleanup…"});trigger.focus();open();check();
  await act(async()=>{});
  fireEvent.keyDown(screen.getByRole("dialog"),{key:"Escape"});expect(document.activeElement).toBe(trigger);
  expect(invoke).toHaveBeenCalledWith("cancel_library_recycle_review",{jobId:"review-1"});
  open();await act(async()=>finish(report()));
  expect(screen.queryByText("Matches saved snapshot")).toBeNull();
});
it("bounds the selection before issuing native work",()=>{
  render(<LibraryCleanupReview {...props} selection={Array.from({length:21},(_,i)=>({...selection[0],path:`C:\\Photos\\${i}.jpg`}))}/>);
  expect((screen.getByRole("button",{name:"Review cleanup…"}) as HTMLButtonElement).disabled).toBe(true);
  expect(screen.getByText(/supports up to 20/)).toBeTruthy();expect(invoke).not.toHaveBeenCalled();
});
it.each(["changed","unavailable","unverified"] as const)("distinguishes the %s result without suggesting removal",async(status)=>{
  const value=report();value.items[0].status=status;nativeReview.mockResolvedValue(value);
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
  nativeReview.mockResolvedValue(value);await expect(reviewCleanup("one",selection)).rejects.toThrow(/review/i);
});
it("rejects duplicate responses and duplicate requests",async()=>{
  const second={...selection[0],path:"C:\\Photos\\two.jpg"};
  nativeReview.mockResolvedValue({...report(),items:[report().items[0],report().items[0]]});
  await expect(reviewCleanup("one",[...selection,second])).rejects.toThrow(/selection/);
  vi.mocked(invoke).mockClear();
  await expect(reviewCleanup("one",[...selection,...selection])).rejects.toThrow(/only once/);
  expect(invoke).not.toHaveBeenCalled();
});

it("cancellation while settings are saving never reserves or starts a native read",async()=>{
  let finish!:()=>void;
  vi.mocked(flushSettings).mockImplementation(()=>new Promise(resolve=>{finish=resolve}));
  const controller=new AbortController();
  const pending=reviewCleanup("one",selection,controller.signal);
  controller.abort();finish();
  await expect(pending).rejects.toThrow(/cancelled/);
  expect(invoke).not.toHaveBeenCalled();
});
it("a reservation received after close is cancelled without starting native review",async()=>{
  let finish!:(value:string)=>void;
  vi.mocked(invoke).mockImplementation(async(command)=>command==="start_library_recycle_review"?new Promise<string>(resolve=>{finish=resolve}):undefined);
  const controller=new AbortController();
  const pending=reviewCleanup("one",selection,controller.signal);
  await act(async()=>{});
  controller.abort();finish("late-reservation");
  await expect(pending).rejects.toThrow(/cancelled/);
  expect(invoke).toHaveBeenCalledWith("cancel_library_recycle_review",{jobId:"late-reservation"});
  expect(nativeReview).not.toHaveBeenCalled();
  expect(vi.mocked(invoke).mock.calls.some(([command])=>command==="review_library_recycle")).toBe(false);
});
it("an in-flight aborted read cannot return success even if its native reply wins the cancellation race",async()=>{
  let finish!:(value:CleanupReview)=>void;
  nativeReview.mockImplementation(()=>new Promise(resolve=>{finish=resolve}));
  const controller=new AbortController();
  const pending=reviewCleanup("one",selection,controller.signal);
  await act(async()=>{});
  controller.abort();finish(report());
  await expect(pending).rejects.toThrow(/cancelled/);
  expect(vi.mocked(invoke).mock.calls.filter(([command])=>command==="cancel_library_recycle_review")).toHaveLength(1);
});
it("a busy native worker is reported for retry without queueing a report request",async()=>{
  vi.mocked(invoke).mockRejectedValueOnce("Another cleanup review is finishing");
  render(<LibraryCleanupReview {...props}/>);open();check();
  await screen.findByRole("alert");
  expect(screen.getByRole("button",{name:"Retry review"})).toBeTruthy();
  expect(nativeReview).not.toHaveBeenCalled();
});
it("failed review IPC releases the native reservation",async()=>{
  nativeReview.mockRejectedValue("Synthetic transport error");
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/transport/);
  expect(invoke).toHaveBeenCalledWith("cancel_library_recycle_review",{jobId:"review-1"});
});
it("cancellation during the final native acknowledgement also rejects the completed report",async()=>{
  let finish!:()=>void;
  vi.mocked(invoke).mockImplementation(async(command,args)=>{
    if(command==="start_library_recycle_review")return "review-1";
    if(command==="cancel_library_recycle_review")return new Promise<void>(resolve=>{finish=resolve});
    return nativeReview(command,args);
  });
  nativeReview.mockResolvedValue(report());
  const controller=new AbortController();
  const pending=reviewCleanup("one",selection,controller.signal);
  await act(async()=>{});controller.abort();finish();
  await expect(pending).rejects.toThrow(/cancelled/);
});
it("a failed cancellation transport cannot turn an aborted reply into success",async()=>{
  let finish!:(value:CleanupReview)=>void;
  vi.mocked(invoke).mockImplementation(async(command,args)=>{
    if(command==="start_library_recycle_review")return "review-1";
    if(command==="cancel_library_recycle_review")throw Error("Synthetic cancellation transport failure");
    return nativeReview(command,args);
  });
  nativeReview.mockImplementation(()=>new Promise(resolve=>{finish=resolve}));
  const controller=new AbortController();
  const pending=reviewCleanup("one",selection,controller.signal);
  await act(async()=>{});controller.abort();finish(report());
  await expect(pending).rejects.toThrow(/cancelled/);
});

const peopleBlocker={code:"people_store_unreadable",message:"Saved People data exists but is locked, damaged or unreadable, so faces and names could not be checked"};
it("shows blocked evidence before the results and separately from standing limits",async()=>{
  const value={...report(),blocked:true,blockers:[peopleBlocker]};nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();
  const blocked=await screen.findByRole("region",{name:"Blocked evidence"});
  expect(within(blocked).getAllByRole("listitem").map(item=>item.textContent)).toEqual([peopleBlocker.message]);
  expect(blocked.compareDocumentPosition(screen.getByRole("list",{name:"Reviewed originals"}))&Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(within(blocked).queryByText("Windows Recycle Bin execution and undo are not enabled")).toBeNull();
  expect(screen.getByRole("status").textContent).toBe("Review finished with blocked evidence. Files remain unchanged.");
  expect(screen.queryByRole("button",{name:/recycle|delete|undo/i})).toBeNull();
});
it("shows no blocked-evidence section for a complete check and keeps the incomplete-inventory warning",async()=>{
  nativeReview.mockResolvedValue(report());render(<LibraryCleanupReview {...props}/>);open();check();
  await screen.findByText("Matches saved snapshot");expect(screen.queryByRole("region",{name:"Blocked evidence"})).toBeNull();
  expect(screen.getByRole("status").textContent).toBe("Read-only review complete. Files remain unchanged.");
  expect(screen.getByText("Impact inventory is incomplete.")).toBeTruthy();
});
it("rejects a response from before structured blockers existed",async()=>{
  const {blocked,blockers,...old}=report();expect([blocked,blockers]).toEqual([false,[]]);nativeReview.mockResolvedValue(old);
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/evidence is blocked/);
});
it.each([
  {blocked:undefined},{blocked:"false"},{blockers:undefined},{blockers:null},{blockers:{}},
  {blocked:true},{blocked:false,blockers:[peopleBlocker]},
  {blocked:true,blockers:[null]},{blocked:true,blockers:["people_store_unreadable"]},
  {blocked:true,blockers:[{code:"people_store_unreadable"}]},{blocked:true,blockers:[{...peopleBlocker,message:" "}]},
  {blocked:true,blockers:[{...peopleBlocker,code:"People store"}]},{blocked:true,blockers:[peopleBlocker,peopleBlocker]},
])("rejects missing, malformed or contradictory blocker evidence %j",async invalid=>{
  nativeReview.mockResolvedValue({...report(),...invalid});
  await expect(reviewCleanup("one",selection)).rejects.toThrow(/evidence is blocked/);
});
it("accepts a blocker code added by a newer native build",async()=>{
  const value={...report(),blocked:true,blockers:[{code:"future_store_unreadable",message:"A newer store could not be checked"}]};nativeReview.mockResolvedValue(value);
  await expect(reviewCleanup("one",selection)).resolves.toEqual(value);
});
it.each([
  ["xmp_candidate",/^XMP candidate: /],["xmp_shared_candidate",/owner unclear: /],["live_asset_id_match",/^Live-image identifier match: /],
  ["live_stem_match",/^Live Photo pair by file name/],["raw_jpeg_match",/^RAW and JPEG pair by file name/],["aae_sidecar",/^AAE edit sidecar/],
] as const)("labels %s companions as preserved candidates",async(kind,label)=>{
  const value=report();value.items[0].related=[{path:"C:\\Photos\\one.companion",kind}];nativeReview.mockResolvedValue(value);
  render(<LibraryCleanupReview {...props}/>);open();check();
  const summary=await screen.findByText("1 related candidate — preserved, not selected");
  expect(within(summary.closest("details")!).getByRole("listitem",{hidden:true}).textContent).toMatch(label);
});
