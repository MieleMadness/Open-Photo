import {cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {open,save} from "@tauri-apps/plugin-dialog";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {fakeTree} from "./fakeTree";
import {leftOutText} from "./FamilyFiles";
import {FamilyTreePage} from "./FamilyTreePage";
const mocks=vi.hoisted(()=>({open:vi.fn()}));
vi.mock("./client",()=>({openFamilyTree:mocks.open}));
vi.mock("@tauri-apps/plugin-dialog",()=>({open:vi.fn(),save:vi.fn()}));

let tree:ReturnType<typeof fakeTree>;
beforeEach(()=>{tree=fakeTree();mocks.open.mockImplementation(tree.session);});
afterEach(()=>{cleanup();vi.clearAllMocks();});
const press=async(name:string)=>fireEvent.click(await screen.findByRole("button",{name,hidden:true}));

it("shows what a file adds and leaves out before saving it as a new family",async()=>{
  const session=tree.session("one"),datasets=()=>session.datasets().then(reply=>reply.state==="ok"?reply.value.map(item=>item.name):[]);
  await session.create();await session.addDataset("Mine");
  render(<FamilyTreePage workspace="one"/>);
  vi.mocked(open).mockResolvedValueOnce(null);await press("Import a GEDCOM file");
  expect(screen.queryByText(/Nothing is saved yet/)).toBeNull();
  vi.mocked(open).mockResolvedValueOnce("C:\\Trees\\bad.ged");await press("Import a GEDCOM file");
  expect((await screen.findByText("This is not a complete GEDCOM file.")).getAttribute("role")).toBe("alert");
  vi.mocked(open).mockResolvedValueOnce("C:\\Trees\\Harbor.ged");await press("Import a GEDCOM file");
  const review=(await screen.findByText(/Nothing is saved yet/)).closest("section")!;
  expect(review.textContent).toContain("adds 1 person, 0 couples, 2 parent links, 3 facts, 0 events and 1 source");
  expect(review.textContent).toContain("1 parent link does not say how they are related");
  expect(review.textContent).toContain("Sex (INDI.SEX): 1");expect(review.textContent).toContain("Other details (INDI._ODD): 2");
  expect(await datasets()).toEqual(["Mine"]);
  const name=screen.getByLabelText<HTMLInputElement>("Name of the new family");expect(name.value).toBe("Harbor");
  fireEvent.change(name,{target:{value:" "}});await press("Import as a new family");
  expect((await screen.findByText("Enter a name for this family.")).getAttribute("role")).toBe("alert");
  fireEvent.change(name,{target:{value:"Harbor side"}});await press("Import as a new family");
  await screen.findByText("Harbor side imported.");
  await waitFor(()=>expect(screen.getByLabelText<HTMLSelectElement>("Family").selectedOptions[0].textContent).toBe("Harbor side"));
  expect(screen.queryByText(/Nothing is saved yet/)).toBeNull();
});

it("hides people who may be living unless that is turned off",async()=>{
  const session=tree.session("one");await session.create();
  const family=await session.addDataset("A/B: family");if(family.state!=="ok")throw Error("no family");await session.addPerson(family.value,"Avery");
  render(<FamilyTreePage workspace="one"/>);
  vi.mocked(save).mockResolvedValue("C:\\Trees\\out.ged");await press("Export as GEDCOM");
  expect((await screen.findByText(/^Exported 1 person/)).textContent).toContain("1 person is hidden");
  expect(vi.mocked(save).mock.calls[0][0]?.defaultPath).toBe("A B  family.ged");
  fireEvent.click(screen.getByLabelText("Hide people who may be living"));
  expect(screen.queryByText(/^Exported/)).toBeNull();
  await press("Export as GEDCOM");
  await waitFor(()=>expect(tree.exported).toEqual([{destination:"C:\\Trees\\out.ged",withhold:true},{destination:"C:\\Trees\\out.ged",withhold:false}]));
});

it("keeps plain descriptions as they are",()=>{
  expect(leftOutText({item:"Long text, shortened",count:1200})).toBe(`Long text, shortened: ${(1200).toLocaleString()}`);
});
