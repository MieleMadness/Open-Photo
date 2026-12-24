import {expect,it} from "vitest";
import {locatePlace,placeAt} from "./useBrowsePosition";
const list=(...names:string[])=>names.map(path=>({path}));
const layout=(items:{path:string}[],columns=2,rowHeight=100)=>({items,columns,rowHeight});
const before=layout(list("a","b","c","d","e","f","g","h"));

it("returns to the exact offset when nothing changed",()=>{
  expect(locatePlace(placeAt(before,230),before)).toBe(230);
});
it("finds the item again after the order, columns or row height changed",()=>{
  const place=placeAt(before,200); // "e" is at the top
  expect(locatePlace(place,layout(list("h","g","f","e","d","c","b","a")))).toBe(100);
  expect(locatePlace(place,layout(before.items,1,64))).toBe(256);
});
it("uses the next remaining item, then the previous one, when the item was removed",()=>{
  const place=placeAt(before,200);
  expect(locatePlace(place,layout(list("a","b","c","d","g","h"),1))).toBe(400);
  expect(locatePlace(place,layout(list("a","b","c"),1))).toBe(200);
  expect(locatePlace(place,layout(list("new"),1))).toBe(0);
});
it("stays at the start of the list when it was not scrolled",()=>{
  expect(locatePlace(placeAt(before,0),layout(list("new","a","b")))).toBe(0);
  expect(locatePlace(placeAt(null,300),before)).toBe(0);
});
