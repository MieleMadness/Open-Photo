import {expect,it} from "vitest";
import {indexLibrary,summarizeSelection} from "./libraryIndex";

it("indexes dates once and looks up only the chosen paths in a 50,000-item library",()=>{
  const media=Array.from({length:50_000},(_,i)=>({path:"folder/"+i,bytes:i+1,modified:i%31}));
  let reads=0;
  const index=indexLibrary(media,item=>{reads++;return item.modified;});
  const sorted=[...media].sort((a,b)=>index.time(b)-index.time(a));
  expect(sorted[0].modified).toBe(30);
  expect(reads).toBe(media.length);
  const selected=summarizeSelection(index.byPath,sorted.map(p=>p.path));
  expect(selected.bytes).toBe(1_250_025_000);
  expect(selected.bytes).toBe(index.bytes);
  expect(selected.paths.size).toBe(media.length);
  expect(media[0].modified).toBe(0);
});

it("counts paths once and excludes missing files without erasing selection state",()=>{
  const index=indexLibrary([{path:"A/photo",bytes:33},{path:"B/photo",bytes:42}],()=>0);
  const selection=summarizeSelection(index.byPath,["B/photo","B/photo","gone"]);
  expect(selection.bytes).toBe(42);
  expect(selection.paths.has("gone")).toBe(true);
  expect(index.byPath.get("A/photo")?.bytes).toBe(33);
});
