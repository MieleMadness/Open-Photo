import {cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {invoke} from "@tauri-apps/api/core";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {FamilyPhotos} from "./FamilyPhotos";
import {knownPeople} from "./FamilySuggestions";
import {fakeTree} from "./fakeTree";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn(),convertFileSrc:(path:string)=>path}));
vi.mock("@tauri-apps/plugin-dialog",()=>({open:vi.fn()}));

const ROOT="C:\\Pictures",face=(path:string)=>({root:ROOT,path});
const groups=[
  {id:"g1",name:"Casey",members:[face("casey.jpg")]},
  {id:"g2",name:"",members:[face("unnamed.jpg")]},
  {id:"g3",name:"Grandma A",members:["one.jpg","C:/pictures/ONE.jpg","two.jpg","removed.jpg","three.jpg"].map(face)},
];
let tree:ReturnType<typeof fakeTree>,session:ReturnType<ReturnType<typeof fakeTree>["session"]>,avery:string;
beforeEach(async()=>{
  vi.mocked(invoke).mockResolvedValue(groups);
  tree=fakeTree();session=tree.session("one");await session.create();
  const added=await session.addPerson("d","Avery");if(added.state!=="ok")throw Error("refused");avery=added.value;
  for(const name of ["one","removed"]){
    const link=await session.linkPhoto("d",{person:avery},`${ROOT}\\${name}.jpg`);
    if(name==="removed"&&link.state==="ok")await session.change("d",{change:"archive",record:"photo",edit:{id:link.value,revision:1},archived:true});
  }
});
afterEach(()=>{cleanup();vi.clearAllMocks();});
const show=(recognised?:{workspace:string;roots:string[]})=>render(<FamilyPhotos session={session} dataset="d" owner={{person:avery}} name="Avery" recognised={recognised}/>);
const expand=()=>{const details=screen.getByText("Suggestions from People").parentElement as HTMLDetailsElement;details.open=true;fireEvent(details,new Event("toggle"));};
const pick=async(value:string)=>fireEvent.change(await screen.findByLabelText("Person in People"),{target:{value}});
/** Link waits for the preview. */
const ready=(name:string)=>waitFor(()=>expect(screen.getByRole<HTMLButtonElement>("button",{name:`Link ${name}`}).disabled).toBe(false));

it("lists named people, the ones already in linked photos first",()=>{
  const people=knownPeople(groups,new Set(["c:/pictures/one.jpg"]),new Set(["c:/pictures/removed.jpg"]));
  expect(people.map(item=>[item.name,item.shared])).toEqual([["Grandma A",1],["Casey",0]]);
  expect(people[0].photos.map(photo=>photo.path)).toEqual([`${ROOT}\\two.jpg`,`${ROOT}\\three.jpg`]);
});

it("reads People only when asked, and links nothing without a choice for each photo",async()=>{
  show({workspace:"one",roots:[ROOT]});
  await screen.findByText("one.jpg");expect(invoke).not.toHaveBeenCalled();
  expand();await pick("g3");
  expect(invoke).toHaveBeenCalledWith("ai_people_groups",{workspaceId:"one",roots:[ROOT],legacyNames:{}});
  const before=tree.changes.length;
  await screen.findByRole("button",{name:"Link two.jpg"});
  const linked=async()=>{const reply=await session.photos("d",{person:avery},{archived:false,offset:0});return reply.state==="ok"?reply.value.photos.map(photo=>photo.path):[];};
  expect(await linked()).toEqual([`${ROOT}\\one.jpg`]);
  await ready("two.jpg");fireEvent.click(screen.getByRole("button",{name:"Link two.jpg"}));
  await waitFor(()=>expect(screen.queryByRole("button",{name:"Link two.jpg"})).toBeNull());
  expect(await linked()).toEqual([`${ROOT}\\one.jpg`,`${ROOT}\\two.jpg`]);
  await ready("three.jpg");
  await waitFor(()=>expect(document.activeElement).toBe(screen.getByRole("button",{name:"Link three.jpg"})));
  fireEvent.click(screen.getByRole("button",{name:"Skip three.jpg"}));await screen.findByText("No more photos to suggest.");
  expect((await linked()).length).toBe(2);
  // Who it was in People is not written to the family tree.
  expect(tree.changes.length).toBe(before);
});

it("keeps a photo that was refused, and stays away while recognition is off",async()=>{
  vi.mocked(invoke).mockResolvedValue([{id:"g",name:"Avery",members:[{root:"D:\\Other",path:"far.jpg"}]}]);
  const view=show({workspace:"one",roots:["D:\\Other"]});expand();await pick("g");
  await ready("far.jpg");fireEvent.click(screen.getByRole("button",{name:"Link far.jpg"}));
  await screen.findByText("Choose a photo or video in one of this workspace's folders.");
  expect(screen.getByRole("button",{name:"Link far.jpg"})).toBeTruthy();
  view.unmount();show();await screen.findByText("one.jpg");
  expect(screen.queryByText("Suggestions from People")).toBeNull();
});

it("says when People could not be read",async()=>{
  vi.mocked(invoke).mockRejectedValue("Face model is not installed");
  show({workspace:"one",roots:[ROOT]});expand();
  expect((await screen.findByRole("alert")).textContent).toBe("People could not be read. Face model is not installed");
});

it("links only the content that was shown, and shows a changed file again first",async()=>{
  const link=vi.spyOn(session,"linkPhoto"),path=`${ROOT}\\two.jpg`;
  tree.files.set(`${ROOT}\\three.jpg`,"excluded");
  show({workspace:"one",roots:[ROOT]});expand();await pick("g3");
  await ready("two.jpg");const first=(screen.getByAltText("two.jpg") as HTMLImageElement).src;
  // A file that cannot be shown cannot be linked from here.
  await screen.findByText("Preview unavailable");
  expect(screen.getByRole<HTMLButtonElement>("button",{name:"Link three.jpg"}).disabled).toBe(true);
  // The same path leads to another file after the preview.
  tree.contents.set(path,"source-v1:9:9:9:b");
  fireEvent.click(screen.getByRole("button",{name:"Link two.jpg"}));
  await screen.findByText(/^This is no longer the file that was shown/);
  expect(link).toHaveBeenLastCalledWith("d",{person:avery},path,"source-v1:1:2:3:a");
  await waitFor(()=>expect((screen.getByAltText("two.jpg") as HTMLImageElement).src).not.toBe(first));
  await ready("two.jpg");fireEvent.click(screen.getByRole("button",{name:"Link two.jpg"}));
  await waitFor(()=>expect(screen.queryByRole("button",{name:"Link two.jpg"})).toBeNull());
  expect(link).toHaveBeenLastCalledWith("d",{person:avery},path,"source-v1:9:9:9:b");
});
