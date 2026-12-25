import {vi} from "vitest";

/** For tests: jsdom neither loads nor decodes images, so a test fires `load` or `error` itself. */
export function decodable(){
  const decode=vi.fn<()=>Promise<void>>(async()=>{});
  Object.defineProperty(HTMLImageElement.prototype,"decode",{configurable:true,value:decode});
  return decode;
}
