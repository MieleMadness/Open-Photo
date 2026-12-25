import {cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {open} from "@tauri-apps/plugin-dialog";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {FamilyPhotos} from "./FamilyPhotos";
import {fakeTree} from "./fakeTree";
vi.mock("@tauri-apps/plugin-dialog",()=>({open:vi.fn()}));

const P="C:\\Pictures\\";
let tree:ReturnType<typeof fakeTree>,session:ReturnType<ReturnType<typeof fakeTree>["session"]>,avery:string;
const id=async(reply:ReturnType<typeof session.addPerson>)=>{const answer=await reply;if(answer.state!=="ok")throw Error("refused");return answer.value;};
beforeEach(async()=>{tree=fakeTree();session=tree.session("one");await session.create();avery=await id(session.addPerson("d","Avery"));});
afterEach(()=>{cleanup();vi.clearAllMocks();});
const show=(merged=new Map<string,string>())=>render(<FamilyPhotos session={session} dataset="d" owner={{person:avery}} name="Avery" merged={merged}/>);
const press=async(name:string|RegExp)=>{const button=await screen.findByRole<HTMLButtonElement>("button",{name});await waitFor(()=>expect(button.disabled).toBe(false));fireEvent.click(button);};

it("links the chosen files and says which kind was refused",async()=>{
  show();
  vi.mocked(open).mockResolvedValue([P+"one.jpg","D:\\Elsewhere\\two.jpg",P+"three.mp4"]);
  await press("Link photos");
  await screen.findByText("2 files linked.");
  expect(screen.getByRole("alert").textContent).toBe("1 of 3 files were not linked. Choose a photo or video in one of this workspace's folders.");
  expect(screen.getAllByRole("listitem")).toHaveLength(2);
  // Closing the window without a choice changes nothing.
  vi.mocked(open).mockResolvedValue(null);await press("Link photos");
  expect(screen.getAllByRole("listitem")).toHaveLength(2);
});

it("explains an unresolved file and confirms a changed one only when asked",async()=>{
  for(const name of ["a","b","c","d"])await session.linkPhoto("d",{person:avery},`${P}${name}.jpg`);
  tree.files.set(P+"a.jpg","changed");tree.files.set(P+"b.jpg","missing");tree.files.set(P+"c.jpg","excluded");tree.files.set(P+"d.jpg","folder_removed");
  show();
  await screen.findByText(/^This file changed/);await screen.findByText(/^Not found/);await screen.findByText(/excludes/);await screen.findByText(/no longer part/);
  expect(screen.getAllByRole("button",{name:/^Confirm/})).toHaveLength(1);
  await press("Confirm a.jpg again");await screen.findByText("The current file is confirmed.");
  expect(screen.queryByText(/^This file changed/)).toBeNull();
});

it("removes and restores a link, and names who it was made for after a merge",async()=>{
  const copy=await id(session.addPerson("d","A. Copy"));
  await session.linkPhoto("d",{person:copy},P+"one.jpg");await session.change("d",{change:"merge",person:copy,into:avery});
  show(new Map([[copy,"A. Copy"]]));
  await screen.findByText("Linked to A. Copy");
  await press("Remove link to one.jpg");await screen.findByText("Link removed. The file was not changed.");
  await press("Restore link to one.jpg");await screen.findByText("Link restored.");
  await screen.findByRole("button",{name:"Remove link to one.jpg"});
});

it("shows long lists in pages and keeps the open pages after a change",async()=>{
  for(let number=0;number<130;number++)await session.linkPhoto("d",{person:avery},`${P}${number}.jpg`);
  show();
  await press("Show more (70 left)");await press("Show more (10 left)");
  await waitFor(()=>expect(screen.getAllByRole("listitem")).toHaveLength(130));
  await press("Remove link to 5.jpg");
  await screen.findByText("Link removed. The file was not changed.");
  expect(screen.getAllByRole("button",{name:/^Remove link/})).toHaveLength(129);
});

it("uses one linked photo as the portrait until it is taken back",async()=>{
  await session.linkPhoto("d",{person:avery},P+"one.jpg");await session.linkPhoto("d",{person:avery},P+"two.jpg");tree.files.set(P+"two.jpg","missing");
  const onPortrait=vi.fn();render(<FamilyPhotos session={session} dataset="d" owner={{person:avery}} name="Avery" onPortrait={onPortrait}/>);
  await press("Use one.jpg as the portrait");await screen.findByText("This is now the portrait of Avery.");
  expect(screen.queryByRole("button",{name:"Use two.jpg as the portrait"})).toBeNull();
  await waitFor(()=>expect(onPortrait).toHaveBeenCalledTimes(1));
  await press("Stop using one.jpg as the portrait");await screen.findByText("Avery has no portrait now.");
  expect(tree.changes.map(change=>change.change==="portrait"&&change.photo!==null)).toEqual([true,false]);
});

it("follows a moved folder and says how many links stay",async()=>{
  for(const name of ["a","b"]){await session.linkPhoto("d",{person:avery},`${P}${name}.jpg`);tree.files.set(`${P}${name}.jpg`,"missing");}
  show();
  vi.mocked(open).mockResolvedValue("D:\\Elsewhere");await press("Find the folder of a.jpg");
  expect((await screen.findByRole("alert")).textContent).toMatch(/^Choose a folder inside this workspace/);
  vi.mocked(open).mockResolvedValue(P+"Empty");await press("Find the folder of a.jpg");
  await screen.findByText("2 links stay as they were, because the same file was not found there.");
  vi.mocked(open).mockResolvedValue(P+"New");await press("Find the folder of a.jpg");
  await screen.findByText("1 link now points to the new folder.");await screen.findByText("1 link stays as it was, because the same file was not found there.");
  expect(screen.queryByRole("button",{name:"Find the folder of a.jpg"})).toBeNull();
  expect(vi.mocked(open).mock.calls[0][0]).toMatchObject({directory:true});
});
