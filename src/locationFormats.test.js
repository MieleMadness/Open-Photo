import {readFileSync} from "node:fs";
import {expect,it} from "vitest";
import {LOCATION_FORMATS} from "./FileLocation";
it("offers locations for exactly the formats that the desktop code reads",()=>{
  const native=/if !matches!\(\s*ext\.as_str\(\),([^)]*)\)/.exec(readFileSync("src-tauri/src/geo.rs","utf8"))[1];
  expect([...native.matchAll(/"(\w+)"/g)].map(match=>match[1]).sort()).toEqual([...LOCATION_FORMATS].sort());
});
