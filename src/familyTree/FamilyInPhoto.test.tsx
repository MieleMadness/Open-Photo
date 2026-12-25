import {cleanup,render,screen,waitFor} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {FamilyInPhoto} from "./FamilyInPhoto";
import type {FamilyTreeReply} from "./client";
import type {ShownPerson} from "./records";

const photoPeople=vi.fn<(root:string,path:string)=>Promise<FamilyTreeReply<ShownPerson[]>>>(),close=vi.fn();
vi.mock("./client",()=>({openFamilyTree:()=>({photoPeople,close})}));
const person=(name:string,dataset="d"):ShownPerson=>({family:`The ${dataset}`,name,dataset,id:name});
const row=(path="one.jpg")=><dl><FamilyInPhoto root="C:\\Pictures" path={path} workspace="one"/></dl>;
beforeEach(()=>{photoPeople.mockReset();close.mockReset();});
afterEach(cleanup);

it("names linked family members, and the family only when there are several",async()=>{
  photoPeople.mockResolvedValue({state:"ok",value:[person("Avery"),person("Casey")]});
  const view=render(row());
  expect((await screen.findByRole("definition")).textContent).toBe("Avery, Casey");
  photoPeople.mockResolvedValue({state:"ok",value:[person("Avery"),person("Casey","other")]});
  view.rerender(row("two.jpg"));
  // The first file's names are gone at once.
  expect(screen.queryByRole("definition")).toBeNull();
  expect((await screen.findByRole("definition")).textContent).toBe("Avery (The d), Casey (The other)");
  view.unmount();expect(close).toHaveBeenCalledTimes(2);
});

it("stays away without links, and says when they could not be read",async()=>{
  photoPeople.mockResolvedValue({state:"ok",value:[]});
  const view=render(row());await waitFor(()=>expect(photoPeople).toHaveBeenCalled());
  expect(screen.queryByText("Family Tree")).toBeNull();
  photoPeople.mockResolvedValue({state:"error",error:{code:"failed",message:"x"}});
  view.rerender(row("two.jpg"));await screen.findByText("Could not be read");
});
