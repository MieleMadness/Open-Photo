import {cleanup,render,screen,waitFor} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {libraryPreviews} from "../previewService";
import type {FamilyTreeSession} from "./client";
import {FamilyThumbnail} from "./FamilyThumbnail";
import {fakeTree} from "./fakeTree";
vi.mock("../heicPreview",()=>({decodeHeicPreview:async(encoded:string)=>`data:decoded,${encoded}`}));

const FOLDER="C:\\Pictures",VERSION="source-v1:1:2:3:a";
let session:FamilyTreeSession;
beforeEach(()=>{session=fakeTree().session("one");});
afterEach(()=>{cleanup();vi.restoreAllMocks();});
const view=(name="one.jpg",version:string|undefined=VERSION)=><FamilyThumbnail session={session} folder={FOLDER} path={`${FOLDER}\\${name}`} version={version} name={name}/>;
const refused=(code:"invalid_record"|"workspace_changed")=>({state:"error",error:{code,message:""}}) as const;

it("asks the family tree for every showing, and never the Library or a cache",async()=>{
  const library=vi.spyOn(libraryPreviews,"subscribe"),ask=vi.spyOn(session,"preview");
  render(view());await screen.findByAltText("one.jpg");cleanup();
  // Its folder was excluded meanwhile. What was shown before does not come back.
  ask.mockResolvedValue(refused("invalid_record"));
  render(view());await screen.findByText("Preview unavailable");
  expect(screen.queryByRole("img")).toBeNull();
  expect(ask.mock.calls).toEqual(Array(2).fill([FOLDER,`${FOLDER}\\one.jpg`,VERSION]));
  expect(library).not.toHaveBeenCalled();
});

it("asks once more when a setting changed meanwhile, and only then",async()=>{
  const ask=vi.spyOn(session,"preview").mockResolvedValueOnce(refused("workspace_changed"));
  render(view());await screen.findByAltText("one.jpg");expect(ask).toHaveBeenCalledTimes(2);cleanup();
  ask.mockClear().mockResolvedValue(refused("workspace_changed"));
  render(view());await screen.findByText("Preview unavailable");expect(ask).toHaveBeenCalledTimes(2);
});

it("shows no late answer for another file, and reads at most three at a time",async()=>{
  const open:{path:string;finish:()=>void}[]=[];
  vi.spyOn(session,"preview").mockImplementation((_,path)=>new Promise(resolve=>open.push({path,finish:()=>resolve({state:"ok",value:{version:VERSION,image:`data:${path.at(-5)}`}})})));
  const shown=render(view("1.jpg"));await waitFor(()=>expect(open).toHaveLength(1));
  shown.rerender(view("2.jpg"));await waitFor(()=>expect(open).toHaveLength(2));
  open[1].finish();await waitFor(()=>expect(screen.getByAltText<HTMLImageElement>("2.jpg").src).toBe("data:2"));
  open[0].finish();await Promise.resolve();
  expect(screen.getByAltText<HTMLImageElement>("2.jpg").src).toBe("data:2");cleanup();open.length=0;

  const many=render(<>{["1","2","3","4","5"].map(name=><div key={name}>{view(`${name}.jpg`)}</div>)}</>);
  await waitFor(()=>expect(open).toHaveLength(3));
  many.rerender(<>{["1","2","3","5"].map(name=><div key={name}>{view(`${name}.jpg`)}</div>)}</>);
  open[0].finish();
  // The fourth left while it waited, so its file is never read.
  await waitFor(()=>expect(open.map(item=>item.path.at(-5))).toEqual(["1","2","3","5"]));
  for(const item of open)item.finish();
  await waitFor(()=>expect(screen.getAllByRole("img")).toHaveLength(4));
});

it("decodes HEIC here, from the bytes that were checked",async()=>{
  vi.spyOn(session,"preview").mockResolvedValue({state:"ok",value:{version:VERSION,image:"Rmlyc3Q="}});
  render(view("one.HEIC"));
  expect((await screen.findByAltText<HTMLImageElement>("one.HEIC")).src).toBe("data:decoded,Rmlyc3Q=");
});
