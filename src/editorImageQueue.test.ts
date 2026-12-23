import {expect,it,vi} from "vitest";
import {requestEditorImage,watchEditorPlayback} from "./editorImageQueue";

it("reserves 4K playback through late metadata, multiple players and detachment",async()=>{
  const first=document.createElement("video"),second=document.createElement("video");
  const detach=watchEditorPlayback(first),release=watchEditorPlayback(second);
  const poster=vi.fn(async()=>"poster"),frame=vi.fn(async()=>"frame");
  const dimensions=(video:HTMLVideoElement,width:number,height:number)=>{
    Object.defineProperties(video,{videoWidth:{value:width,configurable:true},videoHeight:{value:height,configurable:true}});
  };
  first.dispatchEvent(new Event("play"));
  dimensions(first,3840,2160);
  first.dispatchEvent(new Event("loadedmetadata"));
  dimensions(second,2160,3840);
  second.dispatchEvent(new Event("play"));
  const cancel=requestEditorImage("poster",false,poster,()=>{});
  const stop=requestEditorImage("frame",true,frame,()=>{});
  try{
    detach();
    await Promise.resolve();
    expect(poster).not.toHaveBeenCalled();
    dimensions(second,1920,1080);
    second.dispatchEvent(new Event("resize"));
    await Promise.resolve();
    expect(poster).toHaveBeenCalledTimes(1);
    expect(frame).not.toHaveBeenCalled();
    second.dispatchEvent(new Event("pause"));
    await Promise.resolve();
    expect(frame).toHaveBeenCalledTimes(1);
  }finally{
    cancel();stop();detach();release();
  }
});
