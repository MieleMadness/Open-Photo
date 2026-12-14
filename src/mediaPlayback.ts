import {PlaybackCadence} from "./playbackCadence";
import {invoke} from "@tauri-apps/api/core";
import {deferEditorImages,isLargeVideo,watchEditorPlayback} from "./editorImageQueue";
import {readSetting,saveSetting} from "./userData";
import {useCallback,useEffect,useRef,useState} from "react";

const volumeKey="openphoto.videoVolume";
const volumeEvent="openphoto-video-volume";
export function savedVideoVolume(){
  const saved=readSetting(volumeKey);
  if(saved===null||!saved.trim())return 1;
  const value=Number(saved);
  return Number.isFinite(value)&&value>=0&&value<=1?value:1;
}
export function saveVideoVolume(value:number){
  if(!Number.isFinite(value))return;
  const next=Math.max(0,Math.min(1,value));
  // Restoring a volume, synchronizing a second player and toggling mute
  // also emit volumechange. Only an actual level change needs persistence.
  if(next===savedVideoVolume())return;
  saveSetting(volumeKey,String(next));
  window.dispatchEvent(new CustomEvent<number>(volumeEvent,{detail:next}));
}
export function applySavedVideoVolume(element:HTMLVideoElement|null){
  if(element)element.volume=savedVideoVolume();
}

/** Release a detached decoder before its job-owned file can be removed or another player starts. */
export function releaseVideo(element:HTMLVideoElement|null){
  if(!element)return;
  element.pause();element.removeAttribute("src");element.load();
}

/** React can detach and reattach the same ref in StrictMode. Release only after ownership changes. */
export function useReleasingVideoRef(syncVolume=false){
  const video=useRef<HTMLVideoElement>(null);
  const bindVideo=useCallback((element:HTMLVideoElement|null)=>{
    const previous=video.current;video.current=element;if(element&&syncVolume)applySavedVideoVolume(element);
    if(previous&&previous!==element)queueMicrotask(()=>{if(video.current!==previous)releaseVideo(previous);});
  },[syncVolume]);
  return [video,bindVideo] as const;
}

export function useVideoElement(editor=false){
  const [video,bind]=useReleasingVideoRef(true);
  const detach=useRef<(()=>void)|undefined>(undefined);
  const bindVideo=useCallback((element:HTMLVideoElement|null)=>{
    detach.current?.();
    bind(element);
    detach.current=editor&&element?watchEditorPlayback(element):undefined;
  },[bind,editor]);
  useEffect(()=>{
    const syncVolume=(event:Event)=>{
      const next=(event as CustomEvent<number>).detail;
      if(!Number.isFinite(next)||next<0||next>1)return;
      const element=video.current;
      if(element&&element.volume!==next)element.volume=next;
    };
    window.addEventListener(volumeEvent,syncVolume);
    return ()=>window.removeEventListener(volumeEvent,syncVolume);
  },[]);
  return [video,bindVideo] as const;
}

// Check the range containing the playhead. A later, disconnected range
// cannot protect the decoder. Exclude startup and natural end-of-clip drain.
function needsBufferTime(video:HTMLVideoElement){
  const {currentTime,playbackRate,duration}=video;
  if(!Number.isFinite(duration)||playbackRate<=0||currentTime<=0||
    duration-currentTime<=1.5*playbackRate||video.readyState<2)return false;
  const ranges=video.buffered;
  for(let i=0;i<ranges.length;i++){
    if(ranges.start(i)>currentTime)break;
    const end=ranges.end(i);
    if(end>=currentTime)return end-currentTime<playbackRate;
  }
  return video.readyState===2;
}

/** Coalesce play, seek and buffering bursts without waiting for scheduling IPC. */
export function usePlaybackPriority(editor=false){
  const [cadence]=useState(()=>new PlaybackCadence());
  const nextPriority=useRef(0);
  const sample=useRef<{video:HTMLVideoElement;source:string;at:number;drops:number;rate:number}|null>(null);
  const nextRecovery=useRef(0);
  const sendPriority=useCallback(()=>{
    const now=performance.now();
    if(now<nextPriority.current)return;
    nextPriority.current=now+500;
    if(editor)deferEditorImages();
    void invoke("video_playback_priority").catch(()=>{});
  },[editor]);

  const prioritizePlayback=useCallback(()=>{
    sample.current=null;
    cadence.reset();
    sendPriority();
  },[cadence,sendPriority]);

  // Sample only on existing timeupdate events. Recovery buys the decoder
  // 1.5 s between AI items, with room for indexing even during a long movie.
  const monitorPlayback=useCallback((video:HTMLVideoElement)=>{
    if(document.hidden||video.paused||video.seeking||video.ended){
      sample.current=null;
      cadence.reset();
      return;
    }
    const now=performance.now(),last=sample.current;
    if(last&&now-last.at<500)return;
    const drops=video.getVideoPlaybackQuality?.().droppedVideoFrames??0;
    const source=video.currentSrc,rate=video.playbackRate;
    sample.current={video,source,at:now,drops,rate};
    if(!last||last.video!==video||last.source!==source||last.rate!==rate||now-last.at>2000||drops<last.drops){
      cadence.reset();
      return;
    }
    // A single late UHD frame can precede a burst. Keep the same five-second
    // cooldown so a long edit never continuously holds off background work.
    const large=isLargeVideo(video),lost=drops-last.drops;
    const low=large&&needsBufferTime(video);
    const stable=editor&&large&&!low&&video.readyState===4&&rate>0;
    if(!stable)cadence.reset();
    const anticipate=stable&&cadence.sample(now,lost);
    if(now<nextRecovery.current)return;
    if(lost>=(large?1:2)||low||anticipate){
      nextRecovery.current=now+5000;
      sendPriority();
    }
  },[cadence,editor,sendPriority]);
  return {prioritizePlayback,monitorPlayback};
}
