import {cleanup,fireEvent,render,screen,waitFor,within} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {fakeTree} from "./fakeTree";
import {FamilyTreePage} from "./FamilyTreePage";
const mocks=vi.hoisted(()=>({open:vi.fn()}));
vi.mock("./client",()=>({openFamilyTree:mocks.open}));

let tree:ReturnType<typeof fakeTree>;
beforeEach(()=>{tree=fakeTree();mocks.open.mockImplementation(tree.session);});
afterEach(()=>{cleanup();vi.clearAllMocks();});
const press=async(name:string|RegExp)=>fireEvent.click(await screen.findByRole("button",{name}));
/** Fills the open form and saves it. */
async function fill(values:Record<string,string>,submit="Add"){
  const dialog=await screen.findByRole("dialog");
  for(const [label,value] of Object.entries(values)){
    const field=within(dialog).getByLabelText(new RegExp(`^${label}`));
    fireEvent.change(field,{target:{value}});
  }
  fireEvent.click(within(dialog).getByRole("button",{name:submit}));
}
const closed=()=>waitFor(()=>expect(screen.queryByRole("dialog")).toBeNull());
const profile=(name:string)=>screen.findByRole("complementary",{name:`Profile of ${name}`});
const card=(name:string)=>screen.findByRole("button",{name:new RegExp(`^${name}, .*(chosen person|generation|partner)`)});
async function begin(){
  render(<FamilyTreePage workspace="one"/>);
  await press("Start a family tree");await press("Add a family");await fill({"Family name":"Example family"});await closed();
  await press("Add a person");await fill({Name:"Avery"});await closed();await profile("Avery");
}

it("starts a tree only when asked, then adds a person and their relatives",async()=>{
  await begin();
  await press("Add a parent");await fill({"Name, if someone new":"Pat",Relationship:"adoptive",From:"about 1950"});await closed();
  await card("Pat");
  await press("Add a partner");await fill({"Name, if someone new":"Sam",Ending:"divorce",Until:"1980-05"});await closed();
  const panel=await profile("Avery");
  await waitFor(()=>expect(panel.textContent).toContain("Divorce"));
  expect(panel.textContent).toContain("From about 1950");expect(panel.textContent).toContain("until May 1980");
  expect(tree.changes.map(change=>change.change)).toEqual(["parent_link","partnership"]);
  // Choosing a relative redraws the tree and opens their profile.
  fireEvent.click(await card("Pat"));
  expect((await profile("Pat")).textContent).toContain("Avery");
});

it("keeps the form open with what was typed when a date or a link is refused",async()=>{
  await begin();
  await press("Add a fact");await fill({Date:"May 1890",Place:"Harbor"},"Save");
  const dialog=await screen.findByRole("dialog");
  expect((await within(dialog).findByRole("alert")).textContent).toContain("Date is not a date");
  expect(within(dialog).getByLabelText<HTMLInputElement>(/^Place/).value).toBe("Harbor");expect(tree.changes).toHaveLength(0);
  await fill({Date:"before 1890"},"Save");await closed();
  await waitFor(async()=>expect((await profile("Avery")).textContent).toContain("before 1890"));

  tree.refuse.message="This would make someone their own ancestor. Nothing was saved.";
  await press("Add a child");await fill({"Name, if someone new":"Casey"});
  expect((await screen.findByRole("alert")).textContent).toContain("their own ancestor");
  tree.refuse.message=undefined;await fill({});await closed();
  // The second try links the person who was already added.
  expect(await screen.findAllByRole("button",{name:/^Casey, /})).toHaveLength(1);
});

it("adds a source to a fact, edits the fact, removes it and restores it",async()=>{
  await begin();
  await press("Add a fact");await fill({Place:"Harbor"},"Save");await closed();
  await press("Add source to birth");await fill({"Title, if a new source":"Parish book","Where in the source":"Page 4"});await closed();
  await waitFor(async()=>expect((await profile("Avery")).textContent).toContain("Source: Parish book, Page 4"));
  await press("Edit birth");await fill({"How sure is this":"disputed"},"Save");await closed();
  await waitFor(async()=>expect((await profile("Avery")).textContent).toContain("Certainty: disputed"));
  await press("Remove birth");await press("Restore Birth");
  await screen.findByRole("button",{name:"Edit birth"});
  expect(tree.changes.at(-1)).toMatchObject({change:"archive",record:"fact",archived:false,edit:{revision:3}});
});

it("merges a duplicate, undoes it, and archives and restores a person",async()=>{
  await begin();
  await press("Add a person");await fill({Name:"A. Copy"});await closed();await profile("A. Copy");
  await press("Merge duplicate");await fill({},"Merge");await closed();
  expect((await profile("Avery")).textContent).toContain("A. Copy");
  await press("Undo merge of A. Copy");
  await waitFor(()=>expect(screen.queryByRole("button",{name:/^Undo merge/})).toBeNull());
  await press("Archive person");await press("Restore Avery");await profile("Avery");
});

it("explains how two people are related",async()=>{
  await begin();
  await press("Add a parent");await fill({"Name, if someone new":"Pat"});await closed();await card("Pat");
  fireEvent.change(await screen.findByLabelText(/^How is Avery related to/),{target:{value:screen.getByRole<HTMLOptionElement>("option",{name:"Pat"}).value}});
  await screen.findByText("Pat is a parent of Avery.");
});

it("sums up the family from recorded facts",async()=>{
  await begin();
  await press("Add a fact");await fill({Kind:"birth",Date:"1900"},"Save");await closed();
  await press("Add a fact");await fill({Kind:"death",Date:"1970"},"Save");await closed();
  const numbers=(await screen.findByText("Family in numbers")).closest("details")!;
  await waitFor(()=>expect(numbers.textContent).toContain("70 years, from 1 person"));
});

it("records a shared event, its people and a source, and removes and restores it",async()=>{
  await begin();
  await press("Add a partner");await fill({"Name, if someone new":"Sam",From:"1925"});await closed();
  await press("Add an event");await fill({Title:"The crossing",From:"1921",Story:"Invented."});await closed();
  const timeline=await screen.findByRole("region",{name:"Timeline of Avery"});
  // Earliest first, and the partnership is part of it.
  await waitFor(()=>expect(within(timeline).getAllByRole("listitem").map(item=>item.textContent)).toEqual(["1921The crossingStory with Avery","1925Married: Avery and Sam"]));
  await press("The crossing");await press("Add someone to The crossing");await fill({Person:screen.getAllByRole<HTMLOptionElement>("option",{name:"Sam"}).at(-1)!.value});await closed();
  await screen.findByRole("button",{name:"Take Sam out of The crossing"});
  await press("Add source to The crossing");await fill({"Title, if a new source":"Letters"});await closed();
  await screen.findByRole("button",{name:"Remove source Letters from The crossing"});
  await press("Take Sam out of The crossing");
  await waitFor(()=>expect(screen.queryByRole("button",{name:/^Take /})).toBeNull());
  await press("Remove The crossing");await press("Restore The crossing");
  await waitFor(()=>expect(within(timeline).getAllByRole("listitem")[0].textContent).toContain("The crossing"));
  expect(tree.changes.filter(change=>change.change==="event")).toHaveLength(1);
});

it("reads the family timeline only when it is opened, and adds an event for a chosen person",async()=>{
  await begin();
  expect(screen.queryByRole("region",{name:"Family timeline"})).toBeNull();
  const summary=screen.getByText("Timeline of Example family"),details=summary.closest("details")!;
  details.open=true;fireEvent(details,new Event("toggle"));
  const timeline=await screen.findByRole("region",{name:"Family timeline"});
  fireEvent.click(within(timeline).getByRole("button",{name:"Add an event"}));
  await fill({Title:"Fair",Kind:"celebration"});await closed();
  await waitFor(()=>expect(timeline.textContent).toContain("Celebration with Avery"));
});

it("finds people by name and reports nobody",async()=>{
  await begin();
  const box=screen.getByLabelText("Find a person");
  fireEvent.change(box,{target:{value:"zzz"}});await screen.findByText("Nobody found for “zzz”");
  fireEvent.change(box,{target:{value:"AVE"}});await screen.findByText("1 person found");
  fireEvent.click(screen.getByRole("button",{name:"Avery"}));expect((box as HTMLInputElement).value).toBe("");
});

it("shows a storage problem without offering to start a second tree",async()=>{
  mocks.open.mockImplementation((workspace:string)=>({...tree.session(workspace),status:()=>Promise.resolve({state:"error",error:{code:"newer_database",message:"A newer version saved this."}})}));
  render(<FamilyTreePage workspace="one"/>);
  expect((await screen.findByRole("alert")).textContent).toContain("A newer version saved this.");
  expect(screen.queryByRole("button",{name:"Start a family tree"})).toBeNull();
});

it("shows nothing of the earlier workspace after a switch, even while the new one loads or fails",async()=>{
  const page=render(<FamilyTreePage workspace="one"/>);
  await press("Start a family tree");await press("Add a family");await fill({"Family name":"Example family"});await closed();
  await press("Add a person");await fill({Name:"Avery"});await closed();await profile("Avery");
  let answer!:(reply:unknown)=>void;const second=fakeTree(),status=new Promise(resolve=>{answer=resolve;});
  mocks.open.mockImplementation((id:string)=>({...second.session(id),status:()=>status}));
  page.rerender(<FamilyTreePage workspace="two"/>);
  expect(mocks.open).toHaveBeenLastCalledWith("two");
  expect(document.body.textContent).not.toMatch(/Avery|Example family/);
  answer({state:"error",error:{code:"unreadable_database",message:"This family tree could not be read."}});
  expect((await screen.findByRole("alert")).textContent).toContain("could not be read");
  expect(document.body.textContent).not.toMatch(/Avery|Example family/);
});
