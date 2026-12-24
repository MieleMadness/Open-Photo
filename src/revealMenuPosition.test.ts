import {describe,expect,it} from "vitest";
import {revealMenuPosition} from "./revealMenuPosition";

describe("file reveal context menu positioning",()=>{
  it("preserves a normal anchor",()=>expect(revealMenuPosition(20,30,180,42,800,600)).toEqual({left:20,top:30}));
  it("clamps the bottom right",()=>expect(revealMenuPosition(799,599,180,42,800,600)).toEqual({left:612,top:550}));
  it("keeps a keyboard anchor off the top left edge",()=>expect(revealMenuPosition(-1,-5,180,42,800,600)).toEqual({left:8,top:8}));
  it("prioritizes visibility over the gutter in a tight viewport",()=>expect(revealMenuPosition(99,99,94,94,100,100)).toEqual({left:3,top:3}));
  it("keeps an oversized measured panel at the viewport origin",()=>expect(revealMenuPosition(50,50,180,42,100,30)).toEqual({left:0,top:0}));
  it("never clips a panel that can fit in the viewport",()=>{
    for(const vw of [20,50,100,800])for(const vh of [20,50,100,600])for(const w of [1,12,30,94,180])for(const h of [1,12,30,94,180])for(const anchor of [-20,0,12,500]){
      const {left,top}=revealMenuPosition(anchor,anchor,w,h,vw,vh);
      expect(left).toBeGreaterThanOrEqual(0);expect(top).toBeGreaterThanOrEqual(0);
      if(w<=vw)expect(left+w).toBeLessThanOrEqual(vw);
      if(h<=vh)expect(top+h).toBeLessThanOrEqual(vh);
    }
  });
});
