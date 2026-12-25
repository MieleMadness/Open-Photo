import {act,cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import {afterEach,beforeEach,expect,it,vi} from "vitest";
import {libraryPreviews} from "../previewService";
import type {FamilyTreeSession} from "./client";
import {FamilyThumbnail} from "./FamilyThumbnail";
import {fakeTree} from "./fakeTree";
import {decodable} from "./imageEvents";
vi.mock("../heicPreview",()=>({decodeHeicPreview:async(encoded:string)=>`data:decoded,${encoded}`}));

const FOLDER="C:\\Pictures",VERSION="source-v1:1:2:3:a";
let session:FamilyTreeSession;
let decode:ReturnType<typeof decodable>;
beforeEach(()=>{session=fakeTree().session("one");decode=decodable();});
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

/** Lets every answer and decoding that is ready take effect. */
const settle=()=>act(async()=>{await new Promise(resolve=>setTimeout(resolve));});
const OTHER="source-v1:9:9:9:b";
const watched=(onShown:(version:string|null)=>void,over:{version?:string;session?:FamilyTreeSession;name?:string}={})=>
  <FamilyThumbnail session={over.session??session} folder={FOLDER} path={`${FOLDER}\\${over.name??"one.jpg"}`} version={over.version} name="photo" onShown={onShown}/>;

it("tells which content is visible only after the image has loaded and decoded",async()=>{
  const told=vi.fn();let decoded=()=>{};
  decode.mockImplementationOnce(()=>new Promise<void>(resolve=>{decoded=resolve;}));
  render(watched(told));const image=await screen.findByAltText("photo");await settle();
  expect(told.mock.calls).toEqual([[null]]);
  fireEvent.load(image);await settle();expect(told.mock.calls).toEqual([[null]]);
  decoded();await settle();expect(told.mock.calls).toEqual([[null],[VERSION]]);
});

it("tells nothing for an image that does not load or decode, also when events come late",async()=>{
  const told=vi.fn(),shown=render(watched(told));
  const broken=await screen.findByAltText("photo");
  // The error comes while the same image is still being decoded.
  let decoded=()=>{};decode.mockImplementationOnce(()=>new Promise<void>(resolve=>{decoded=resolve;}));
  fireEvent.load(broken);fireEvent.error(broken);
  await screen.findByText("Preview unavailable");expect(screen.queryByAltText("photo")).toBeNull();
  decoded();fireEvent.load(broken);await settle();
  expect(told.mock.calls.flat().every(version=>version===null)).toBe(true);
  // Its header is intact, so it loads, but the picture cannot be decoded.
  decode.mockRejectedValueOnce(new DOMException("","EncodingError"));
  shown.rerender(watched(told,{name:"two.jpg"}));fireEvent.load(await screen.findByAltText("photo"));
  await screen.findByText("Preview unavailable");
  expect(told.mock.calls.flat().every(version=>version===null)).toBe(true);
});

it("takes its answer back when it leaves or something else is asked, and ignores late events",async()=>{
  const told=vi.fn(),last=()=>told.mock.calls.at(-1)?.[0],shown=render(watched(told));
  const visible=async()=>{const image=await screen.findByAltText("photo");fireEvent.load(image);await settle();return image;};
  const tree=fakeTree();tree.contents.set(`${FOLDER}\\one.jpg`,OTHER);
  let previous=await visible();expect(last()).toBe(VERSION);
  for(const [over,version] of [[{version:VERSION},VERSION],[{session:tree.session("two")},OTHER],[{name:"two.jpg"},VERSION]] as const){
    // An image that is still being decoded belongs to the earlier request.
    let decoded=()=>{};decode.mockImplementationOnce(()=>new Promise<void>(resolve=>{decoded=resolve;}));
    fireEvent.load(previous);told.mockClear();
    shown.rerender(watched(told,over));
    expect(last()).toBeNull();expect(screen.queryByAltText("photo")).toBeNull();
    decoded();fireEvent.load(previous);fireEvent.error(previous);await settle();
    expect(told.mock.calls.flat().every(value=>value===null)).toBe(true);
    const image=await visible();expect(image).not.toBe(previous);expect(last()).toBe(version);
    fireEvent.error(previous);await settle();expect(last()).toBe(version);previous=image;
  }
  told.mockClear();shown.unmount();expect(told.mock.calls).toEqual([[null]]);
  fireEvent.load(previous);await settle();expect(told).toHaveBeenCalledTimes(1);
});
