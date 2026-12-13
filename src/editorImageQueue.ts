/** Bin posters and timeline samples share one bounded queue per editor window.
 * Never cancel a decode another visible clip still needs. */
type Observer=(uri:string)=>void;
type Job={key:string;frame:boolean;load:()=>Promise<string>;observers:Set<Observer>;running:boolean};
const pending=new Map<string,Job>();
let running=0,frameRunning=false;
let players=0,largePlayers=0;

export function isLargeVideo(video:HTMLVideoElement){
  return video.videoWidth*video.videoHeight>=3840*2160;
}

// A playing source or continuous preview gets the decoder. Cached frames
// stay visible. Allow one new poster at a time below 4K, none during 4K.
export function watchEditorPlayback(video:HTMLVideoElement){
  let playing=false,large=false;
  // play can arrive before metadata, and a source can change resolution.
  const measure=()=>{
    const next=playing&&isLargeVideo(video);
    if(next===large)return;
    large=next;
    largePlayers+=large?1:-1;
    if(!largePlayers)queueMicrotask(pump);
  };
  const start=()=>{if(!playing){playing=true;players++;measure();}};
  const stop=()=>{
    if(!playing)return;
    playing=false;players--;measure();
    if(!players)queueMicrotask(pump);
  };
  const stops=["pause","ended","error","emptied"];
  video.addEventListener("play",start);
  video.addEventListener("loadedmetadata",measure);
  video.addEventListener("resize",measure);
  for(const event of stops)video.addEventListener(event,stop);
  if(!video.paused&&!video.ended)start();
  return ()=>{
    video.removeEventListener("play",start);
    video.removeEventListener("loadedmetadata",measure);
    video.removeEventListener("resize",measure);
    for(const event of stops)video.removeEventListener(event,stop);
    stop();
  };
}

let resume:ReturnType<typeof setTimeout>|undefined;

// Match the native playback grace. Cached images and in-flight work stay usable.
export function deferEditorImages(){
  clearTimeout(resume);
  resume=setTimeout(()=>{resume=undefined;pump();},1500);
}

export function requestEditorImage(key:string,frame:boolean,load:Job["load"],notify:Observer){
  let job=pending.get(key);
  if(!job){
    job={key,frame,load,observers:new Set(),running:false};
    pending.set(key,job);
  }
  job.observers.add(notify);
  pump();
  return ()=>{
    job.observers.delete(notify);
    if(!job.running&&!job.observers.size)pending.delete(key);
  };
}

function pump(){
  const limit=players?1:2;
  if(largePlayers||resume!==undefined||running>=limit)return;
  for(const job of pending.values()){
    if(job.running||(job.frame&&(frameRunning||players>0)))continue;
    job.running=true;
    running++;
    if(job.frame)frameRunning=true;
    void execute(job);
    if(running>=limit)return;
  }
}

async function execute(job:Job){
  try{
    const uri=await job.load();
    if(typeof uri==="string"&&uri){
      for(const notify of job.observers)notify(uri);
    }
  }catch{/* Preserve the placeholder if native decoding fails. */}
  finally{
    pending.delete(job.key);
    running--;
    if(job.frame)frameRunning=false;
    pump();
  }
}
