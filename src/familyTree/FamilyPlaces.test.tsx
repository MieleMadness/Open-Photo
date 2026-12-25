import {cleanup,fireEvent,render,screen} from "@testing-library/react";
import {afterEach,expect,it,vi} from "vitest";
import {fakeTree} from "./fakeTree";
import {FamilyPlaces} from "./FamilyPlaces";

afterEach(cleanup);
it("lists places as written and opens a person from there",async()=>{
  const tree=fakeTree().session("one");await tree.create();
  const id=async(reply:ReturnType<typeof tree.addPerson>)=>{const item=await reply;if(item.state!=="ok")throw Error("refused");return item.value;};
  const family=await id(tree.addDataset("Example")),avery=await id(tree.addPerson(family,"Avery")),casey=await id(tree.addPerson(family,"Casey")),onPerson=vi.fn();
  const {unmount}=render(<FamilyPlaces session={tree} dataset={family} version={0} onPerson={onPerson}/>);
  expect(await screen.findByText(/No places are recorded yet/)).toBeTruthy();unmount();
  const live=(person:string,place:string,start:string)=>tree.change(family,{change:"fact",person,kind:"residence",date:{qualifier:"exact",start},place,detail:"",certainty:"certain"});
  await live(avery,"Harbor","1890");await live(casey,"Harbor","1910");await live(casey,"Hillside","1920");
  render(<FamilyPlaces session={tree} dataset={family} version={1} onPerson={onPerson}/>);
  const harbor=(await screen.findByText("Harbor")).closest("li")!;
  expect(harbor.textContent).toBe("Harbor2 records · 1890 to 1910Avery, Casey");
  expect(screen.getByText("Hillside").closest("li")!.textContent).toBe("Hillside1 record · 1920Casey");
  fireEvent.click(screen.getByRole("button",{name:"Avery"}));expect(onPerson).toHaveBeenCalledWith(avery);
});
