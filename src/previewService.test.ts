import {expect,it,vi} from "vitest";
import {PreviewService,type PreviewRequest} from "./previewService";
const request:PreviewRequest={root:"C:/Media",path:"C:/Media/one.jpg",sourceVersion:"one",bytes:1,modified:1,maxEdge:320,kind:"image"};
const tick=()=>new Promise(resolve=>setTimeout(resolve,0));
it("deduplicates subscribers, caches only versioned results, and partitions changed identities",async()=>{
  const load=vi.fn(async(r:PreviewRequest)=>r.sourceVersion||"legacy"),service=new PreviewService(load),first=vi.fn(),second=vi.fn();
  service.subscribe(request,first);service.subscribe(request,second);await tick();expect(load).toHaveBeenCalledTimes(1);expect(first).toHaveBeenCalledWith("one");expect(second).toHaveBeenCalledWith("one");
  service.subscribe(request,vi.fn());expect(load).toHaveBeenCalledTimes(1);
  service.subscribe({...request,sourceVersion:"two"},vi.fn());await tick();expect(load).toHaveBeenCalledTimes(2);
  service.subscribe({...request,sourceVersion:null},vi.fn());await tick();service.subscribe({...request,sourceVersion:null},vi.fn());await tick();expect(load).toHaveBeenCalledTimes(4);
});
it("bounds all previews to three active jobs and HEIC to one, retaining canceled slots until completion",async()=>{
  const active:{r:PreviewRequest;signal:AbortSignal;finish:(value:string)=>void}[]=[];
  const service=new PreviewService((r,signal)=>new Promise(resolve=>active.push({r,signal,finish:resolve}))),notify=vi.fn();
  const cancel=service.subscribe({...request,kind:"heic",path:"one.heic"},notify);
  service.subscribe({...request,kind:"heic",path:"two.heic"},vi.fn());
  for(let i=0;i<3;i++)service.subscribe({...request,path:`${i}.jpg`},vi.fn());
  expect(active).toHaveLength(3);expect(active.filter(item=>item.r.kind==="heic")).toHaveLength(1);
  cancel();expect(active[0].signal.aborted).toBe(true);expect(active).toHaveLength(3);
  active[0].finish("old");await tick();expect(notify).not.toHaveBeenCalled();expect(active).toHaveLength(4);
  for(const job of active)job.finish("preview");await tick();for(const job of active)job.finish("preview");await tick();
});
it("only reuses an exact versioned poster and never schedules work for a peek",async()=>{
 const load=vi.fn(async()=>"still"),service=new PreviewService(load);
 const source={...request,kind:"video" as const};
 expect(service.peek(source)).toBeUndefined();
 service.subscribe(source,vi.fn());await tick();
 expect(service.peek(source)).toBe("still");
 for(const change of [{sourceVersion:"new"},{sourceVersion:null},{root:"other"},{maxEdge:32},{bytes:10},{modified:5}]){
   expect(service.peek({...source,...change})).toBeUndefined();
 }
 expect(load).toHaveBeenCalledOnce();
});

it("holds grid work behind video while a viewer can promote a shared request",async()=>{
  const load=vi.fn(async(r:PreviewRequest)=>r.path),service=new PreviewService(load);
  const release=service.holdGrid(),second=service.holdGrid();
  const grid=vi.fn(),viewer=vi.fn();
  service.subscribe(request,grid,"grid");
  service.subscribe({...request,path:"next.jpg"},vi.fn(),"grid");
  const cancel=service.subscribe({...request,path:"offscreen.heic",kind:"heic"},vi.fn(),"grid");
  cancel();
  expect(load).not.toHaveBeenCalled();
  service.subscribe(request,viewer);
  await tick();
  expect(grid).toHaveBeenCalledWith(request.path);
  expect(viewer).toHaveBeenCalledWith(request.path);
  release();release();
  expect(load).toHaveBeenCalledOnce();
  second();
  expect(load).toHaveBeenCalledTimes(2);
  expect(load.mock.calls[1][0].path).toBe("next.jpg");
});

it("shares only a matching content digest and binding with the editor, respecting eviction",async()=>{
  const digest="a".repeat(64);
  const service=new PreviewService(async()=>"verified");
  const source={...request,kind:"video" as const,root:"C:\\Media",path:"C:\\Media\\one.mp4",sourceVersion:"source-v1:1:134:9:"+digest};
  service.subscribe(source,vi.fn(),"grid");
  await tick();
  expect(service.peekVideoPoster("\\\\?\\C:\\Media","\\\\?\\C:\\Media\\one.mp4",digest)).toBe("verified");
  expect(service.peekVideoPoster(source.root,source.path,"b".repeat(64))).toBeUndefined();
  expect(service.peekVideoPoster("D:\\Media",source.path,digest)).toBeUndefined();
  expect(service.peekVideoPoster(source.root,"C:\\Media\\two.mp4",digest)).toBeUndefined();
  for(let i=0;i<81;i++)service.subscribe({...request,path:"image"+i},vi.fn());
  await tick();
  expect(service.peekVideoPoster(source.root,source.path,digest)).toBeUndefined();
});
it("declines unknown versions, inconsistent sizes and non-video entries",async()=>{
  const digest="b".repeat(64);
  const service=new PreviewService(async()=>"other");
  const version="source-v1:1:134:9:"+digest;
  service.subscribe({...request,sourceVersion:version},vi.fn());
  for(const sourceVersion of ["unknown",null,"source-v1:2:134:9:"+digest]){
    service.subscribe({...request,kind:"video",sourceVersion},vi.fn());
  }
  await tick();
  expect(service.peekVideoPoster(request.root,request.path,digest)).toBeUndefined();
});
