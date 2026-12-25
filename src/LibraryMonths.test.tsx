import {cleanup,fireEvent,render,screen} from "@testing-library/react";
import {afterEach,expect,it} from "vitest";
import {LibraryMonths,monthAt,monthStarts} from "./LibraryMonths";
afterEach(cleanup);
type Item={capture_local:string|null;date:string};
const dateOf=(item:Item)=>new Date(item.date);
const item=(date:string,captured=true):Item=>({date,capture_local:captured?date:null});
const list=[...Array.from({length:10},()=>item("2024-03-05T12:00:00")),item("2024-01-31T23:59:59"),...Array.from({length:9},()=>item("2023-12-01T00:00:00",false))];

it("finds where each month starts and marks months known only from file dates",()=>{
  expect(monthStarts(list,dateOf).map(({key,index,fileDates})=>[key,index,fileDates])).toEqual([["2024-3",0,false],["2024-1",10,false],["2023-12",11,true]]);
  expect(monthStarts([],dateOf)).toEqual([]);
});
it("names the month in the top row",()=>{
  const starts=monthStarts(list,dateOf),at=(top:number)=>monthAt(starts,top,100,4)?.key;
  expect([at(0),at(100),at(200),at(9999)]).toEqual(["2024-3","2024-3","2023-12","2023-12"]);
  expect(monthAt([],0,100,4)).toBeUndefined();
});
it("scrolls to the chosen month and keeps it shown when the list cannot scroll that far",()=>{
  const host=document.createElement("div");let limit=1000,top=0;
  Object.defineProperty(host,"scrollTop",{get:()=>top,set:(value:number)=>{top=Math.min(limit,value);}});
  const view=(scrollTop:number)=><LibraryMonths items={list} dateOf={dateOf} host={host} scrollTop={scrollTop} rowHeight={50} columns={1}/>;
  const {rerender}=render(view(0));const select=screen.getByLabelText("Go to month") as HTMLSelectElement;
  expect(select.value).toBe("2024-3");expect(select.options[2].text).toMatch(/file date/);
  fireEvent.change(select,{target:{value:"2024-1"}});expect(top).toBe(500);rerender(view(top));expect(select.value).toBe("2024-1");
  limit=300;fireEvent.change(select,{target:{value:"2023-12"}});expect(top).toBe(300);
  rerender(view(300));expect(select.value).toBe("2023-12");
  rerender(<LibraryMonths items={list} dateOf={dateOf} host={host} scrollTop={300} rowHeight={100} columns={1}/>);expect(select.value).toBe("2024-3");
  rerender(view(200));expect(select.value).toBe("2024-3");
});
it("stays away when there is only one month",()=>{
  render(<LibraryMonths items={list.slice(0,5)} dateOf={dateOf} host={null} scrollTop={0} rowHeight={50} columns={1}/>);
  expect(screen.queryByLabelText("Go to month")).toBeNull();
});
