import {useEffect,useId,useRef,useState} from "react";
import type {IndexReport} from "./useAiIndex";
import {count,deviceName,files,inOrder,mainService,runState,serviceName,speed,stateMessage,stepsLeft,timeLeft} from "./aiProgress";
import {Modal} from "./Ui";
import "./aiProgressPanel.css";

export type IndexControls={pause:()=>Promise<void>;resume:()=>Promise<void>;cancelRemaining:()=>Promise<void>;queueSkipped:()=>Promise<void>};

/** Keep an estimate on screen for a while, so it does not jump with every file. */
const HOLD=30000;
function useSteady(value:string,scope:string){
  const shown=useRef({value,scope,at:performance.now()});
  const now=performance.now();
  if(shown.current.scope!==scope||shown.current.value!==value&&now-shown.current.at>=HOLD)shown.current={value,scope,at:now};
  return shown.current.value;
}

export function AiProgress({report,enabled,controls}:{report:IndexReport;enabled:boolean;controls:IndexControls}){
  const [asking,setAsking]=useState(false),[working,setWorking]=useState(false),[error,setError]=useState("");
  const message=useRef<HTMLParagraphElement>(null),active=useRef(true),label=useId();
  useEffect(()=>{active.current=true;return()=>{active.current=false;};},[]);
  const state=runState(report,enabled),service=mainService(report),counts=report.counts;
  const measured=service?.milliseconds_per_item!=null;
  const estimate=useSteady(timeLeft(report,state),[state,service?.service,report.activity?.device,measured,report.eta_complete].join());
  const busy=state==="preparing"||state==="running"||state==="waiting_for_media";
  const skipped=counts.skipped||0;
  const total=counts.indexed+counts.pending+counts.failed+skipped+counts.excluded+counts.unsupported;
  const done=service?service.indexed+service.failed:0,all=service?done+stepsLeft(service):0;
  const searchable=report.progress?.find(item=>item.service==="semantic")?.indexed||0;

  async function act(task:()=>Promise<void>){
    if(working)return;
    setWorking(true);setError("");
    try{await task();}catch(cause){if(active.current)setError(String(cause));}
    finally{if(active.current)setWorking(false);}
  }
  async function cancelRemaining(){
    setAsking(false);
    await act(controls.cancelRemaining);
    // The Cancel button is gone now. Do not drop keyboard users at the top.
    message.current?.focus();
  }
  // One button that changes its label keeps keyboard focus in place.
  const main=state==="stopping"?"Stopping…":busy?"Pause":state==="paused"?"Resume":state==="waiting"?"Start indexing":state==="error"||state==="unavailable"?"Try again":"";

  return <div className="ai-progress">
    <p ref={message} role="status" tabIndex={-1} className="ai-progress-state">{stateMessage(report,state)}</p>
    {state!=="off"&&report.gpu_problem&&<p>The GPU is not available right now, so photo search uses the CPU. It takes longer.</p>}
    {error&&<p role="alert" className="field-error">Your change was not saved. {error}</p>}
    {service&&all>0&&state!=="off"&&<div className="ai-progress-main">
      <span id={label}>{serviceName(service.service)}</span><span>{count(done)} of {count(all)}</span>
      <progress aria-labelledby={label} max={all} value={done}/>
      {estimate&&<small>{estimate}</small>}
    </div>}
    <div className="ai-progress-actions">
      {main&&<button className="primary-button" aria-disabled={working||state==="stopping"} onClick={()=>{if(state!=="stopping")void act(busy?controls.pause:controls.resume);}}>{main}</button>}
      {counts.pending>0&&state!=="off"&&state!=="stopping"&&<button className="secondary-button" disabled={working} onClick={()=>setAsking(true)}>Cancel remaining…</button>}
      {skipped>0&&state!=="off"&&<button className="secondary-button" disabled={working} onClick={()=>void act(controls.queueSkipped)}>Index skipped files</button>}
    </div>
    <dl className="ai-progress-counts">
      {([["Total files",total],["Indexed",counts.indexed],["Remaining",counts.pending],["Failed",counts.failed],["Skipped",skipped],["Excluded",counts.excluded],["Not supported",counts.unsupported]] as const)
        .filter(([name,value])=>value>0||!["Skipped","Excluded","Not supported"].includes(name))
        .map(([name,value])=><div key={name}><dt>{name}</dt><dd>{count(value)}</dd></div>)}
    </dl>
    {searchable>counts.indexed&&<p>A file counts as indexed when all its steps finish. You can already search {count(searchable)} {searchable===1?"photo":"photos"}.</p>}
    {!!report.progress?.length&&<ul className="ai-progress-services">{inOrder(report.progress).map(item=>{
      const detail=[`${count(item.indexed)} done`,`${count(stepsLeft(item))} left`,item.failed?`${count(item.failed)} failed`:"",item.skipped?`${count(item.skipped)} skipped`:"",speed(item)];
      return <li key={item.service}><strong>{serviceName(item.service)}</strong><span>{detail.filter(Boolean).join(" · ")}</span></li>;
    })}</ul>}
    {report.activity&&deviceName(report.activity.device)&&<p>{serviceName(report.activity.service)} is using the {deviceName(report.activity.device)}.</p>}
    {asking&&<Modal label="Cancel remaining indexing" className="task-dialog" onClose={()=>setAsking(false)}>
      <h2>Skip the remaining {files(counts.pending)}?</h2>
      <p>Finished results are kept, and your files stay in place. You can index the skipped files later. Files that you add or change are still indexed after Sync.</p>
      <div className="feedback-actions"><button className="secondary-button" data-initial-focus="" onClick={()=>setAsking(false)}>Keep indexing</button><button className="primary-button" onClick={()=>void cancelRemaining()}>Skip remaining</button></div>
    </Modal>}
  </div>;
}
