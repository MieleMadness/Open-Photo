import type {IndexReport} from "./useAiIndex";

export type RunState="off"|"waiting"|"preparing"|"running"|"waiting_for_media"|"stopping"|"paused"|"unavailable"|"error"|"finished";
export type ServiceProgress={service:string;pending:number;indexed:number;failed:number;blocked:number;skipped:number;milliseconds_per_item:number|null};

const names:Record<string,string>={semantic:"Photo search",ocr:"Text in photos",people:"People",video:"Video search"};
export const serviceName=(service:string)=>names[service]||service;
/** The worker finishes services in this order. */
const order=["semantic","ocr","people","video"];
export const inOrder=(progress:ServiceProgress[])=>[...progress].sort((a,b)=>order.indexOf(a.service)-order.indexOf(b.service));

export const count=(value:number)=>value.toLocaleString();
export const files=(value:number)=>`${count(value)} ${value===1?"file":"files"}`;
export const stepsLeft=(item:ServiceProgress)=>item.pending+item.blocked;

export function runState(report:IndexReport,enabled:boolean):RunState{
  if(!enabled)return "off";
  if(report.state)return report.state;
  // Reports without a state only say whether the worker runs.
  if(report.running)return report.media_active?"waiting_for_media":"running";
  if(report.error)return "error";
  return report.counts.pending?"waiting":"finished";
}

/** The service to show: the active one, or the next one with work left. */
export function mainService(report:IndexReport){
  const progress=inOrder(report.progress||[]);
  return progress.find(item=>item.service===report.activity?.service)
    ||progress.find(item=>stepsLeft(item)>0)||null;
}

/** Estimates depend on photo sizes and other work on the PC, so round them. */
export function approximateTime(seconds:number){
  if(seconds<120)return "Less than 2 minutes left";
  const minutes=Math.round(seconds/300)*5;
  if(minutes<60)return `About ${Math.max(5,minutes)} minutes left`;
  const hours=Math.round(seconds/1800)/2;
  if(hours>24)return "More than a day left";
  return `About ${hours} ${hours===1?"hour":"hours"} left`;
}

export function timeLeft(report:IndexReport,state:RunState){
  if(state!=="running")return "";
  if(report.eta_complete&&report.eta_seconds!=null)return approximateTime(report.eta_seconds);
  // Another service has no measured speed yet, so a total would be too low.
  const service=mainService(report);
  if(!service||service.milliseconds_per_item==null)return "Estimating time left…";
  const own=approximateTime(service.pending*service.milliseconds_per_item/1000);
  return `${serviceName(service.service)}: ${own[0].toLowerCase()}${own.slice(1)}`;
}

export function speed(item:ServiceProgress){
  // A video is indexed in many steps of different lengths.
  if(item.service==="video"||!item.milliseconds_per_item)return "";
  const perMinute=60000/item.milliseconds_per_item;
  if(perMinute<1)return "Less than 1 per minute";
  return perMinute<=60?`${Math.round(perMinute)} per minute`:`${(perMinute/60).toFixed(1)} per second`;
}

export function deviceName(device:string|null|undefined){
  return device==="gpu"?"GPU":device==="cpu"?"CPU":device==="mixed"?"GPU and CPU":"";
}

export function stateMessage(report:IndexReport,state:RunState){
  const left=report.counts.pending,failed=report.counts.failed;
  switch(state){
    case "off":return "Local AI is off. Saved results are kept.";
    case "waiting":return `${files(left)} waiting to be indexed.`;
    case "preparing":return "Getting ready…";
    case "running":return "Indexing your library on this computer. You can keep browsing and searching.";
    case "waiting_for_media":return "Waiting while you watch, edit or export. Indexing continues by itself.";
    case "stopping":return "Stopping…";
    case "paused":return `Paused. ${files(left)} left. Finished results are kept.`;
    case "unavailable":return "A folder is not connected. Reconnect it, then choose Try again.";
    case "error":return "Indexing stopped.";
    case "finished":return failed?`Finished. ${files(failed)} could not be indexed.`:"Your library is up to date. Use Sync to find new or changed files.";
  }
}
