import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {waveformPosition,waveformSeek,waveformWindow} from "./waveformNavigation";
import {trackProjectWork} from "./projectSession";

type Props={
  workspaceId:string;
  projectId:string;
  assetId:string;
  revision:number;
  sourceIn:number;
  duration:number;
  ready:boolean;
  trackStart:number;
  playhead:number;
  onSeek:(seconds:number)=>void;
};

/** Real, server-measured peaks. Never synthesize decorative waveform amplitudes. */
export function AudioWaveform({workspaceId,projectId,assetId,revision,sourceIn,duration,ready,trackStart,playhead,onSeek}:Props){
  const identity=JSON.stringify([workspaceId,projectId,assetId,revision,sourceIn,duration]);
  const [result,setResult]=useState<{identity:string;peaks:number[]}|null>(null);
  const [failure,setFailure]=useState<{identity:string;message:string}|null>(null);
  const [attempt,setAttempt]=useState(0);
  const visibleSeconds=waveformWindow(duration);
  const peaks=ready&&result?.identity===identity?result.peaks:null;
  const error=failure?.identity===identity?failure.message:"";
  useEffect(()=>{
    let disposed=false,jobId:string|undefined,cancellation:Promise<void>|undefined;
    setResult(null);setFailure(null);
    const cancel=()=>{
      if(!jobId)return Promise.resolve();
      if(!cancellation)cancellation=trackProjectWork(async()=>{try{await invoke("cancel_audio_waveform",{jobId});}catch{/* The measurement response still owns its worker lifetime. */}});
      return cancellation;
    };
    if(!ready||revision<1||visibleSeconds===0||!Number.isFinite(sourceIn)||sourceIn<0)return()=>{disposed=true;};
    void trackProjectWork(async()=>{
      try{
        const reserved=await invoke<string>("start_audio_waveform");
        if(typeof reserved!=="string"||!reserved||reserved.length>128)throw Error("Invalid waveform job");
        jobId=reserved;
        if(disposed){await cancel();return;}
        const values=await invoke<number[]>("workspace_audio_waveform",{
          jobId,workspaceId,id:projectId,assetId,expectedRevision:revision,
          sourceInSeconds:sourceIn,durationSeconds:duration
        });
        if(disposed)return;
        if(!Array.isArray(values)||values.length!==64||!values.every(value=>typeof value==="number"&&Number.isFinite(value)&&value>=0&&value<=100))throw Error("Invalid waveform measurements");
        setResult({identity,peaks:values});
      }catch{
        const stopped=cancel();
        if(!disposed)setFailure({identity,message:"Waveform unavailable — audio editing still works."});
        await stopped;
      }finally{if(cancellation)await cancellation;}
    });
    return()=>{disposed=true;void cancel();};
  },[workspaceId,projectId,assetId,revision,sourceIn,duration,ready,visibleSeconds,identity,attempt]);
  return <div className="sequence-waveform-container" role="group" aria-label="Measured audio waveform">
    {peaks?<div className="sequence-waveform-seek">
      <div className="sequence-waveform" aria-hidden="true">{peaks.map((peak,index)=><span key={index} className="sequence-waveform-peak" style={{height:`${Math.max(2,Math.min(100,peak))}%`}}/>)}</div>
      <input
        className="sequence-waveform-slider"
        type="range"
        aria-label="Seek project using audio waveform"
        aria-valuetext={`${(trackStart+waveformPosition(playhead,trackStart,duration)).toFixed(2)} seconds on project timeline`}
        min={0}
        max={visibleSeconds}
        step="0.01"
        value={waveformPosition(playhead,trackStart,duration)}
        onChange={event=>{
          const target=waveformSeek(trackStart,Number(event.target.value),duration);
          if(target!==null)onSeek(target);
        }}
      />
    </div>:<p className="sequence-waveform-fallback" role="status">{!ready?"Relink this file to view its waveform.":revision<1?"Save this project to measure audio.":visibleSeconds===0?"Select audio within the supported project length.":error||"Measuring full track…"}</p>}
    {error&&ready&&<button type="button" className="secondary-button" onClick={()=>setAttempt(value=>value+1)}>Retry waveform</button>}
    {peaks&&<small>Full selected track · Drag or use arrow keys to seek.</small>}
  </div>;
}
