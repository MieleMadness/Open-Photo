import {useEffect,useId,useLayoutEffect,useReducer,useRef,useState,type CSSProperties,type MutableRefObject,type ReactNode} from "react";
import {invoke} from "@tauri-apps/api/core";
import {save} from "@tauri-apps/plugin-dialog";
import {Columns2,FlipHorizontal2,FlipVertical2,Redo2,RotateCcw,RotateCw,Save,Undo2} from "lucide-react";
import {ImageViewport} from "./ImageViewport";
import {useEditorDraft} from "./editorDrafts";
import {centeredCrop,history,initial,originalCrop,photoOptions,start,type Action,type Preview,type Settings} from "./photoEdits";
import "./photoEditor.css";

type Props = {
  root:string; path:string; name:string; children:ReactNode; motion?:ReactNode; liveButton?:ReactNode;
  guard:MutableRefObject<null|(()=>boolean)>;
};
type RangeKey = {[K in keyof Settings]: Settings[K] extends number ? K : never}[keyof Settings];

// Approximate the delta on the displayed pixels while a full-resolution render is
// pending. Clipped channels cannot be recovered here. Never use this for export.
function quickTone(previous:string, next:string) {
  if(!previous||!next||previous===next)return;
  const from=JSON.parse(previous),to=JSON.parse(next);
  const scale=(contrast:number)=>((100+contrast)/100)**2;
  const oldScale=scale(from.contrast);
  if(oldScale<0.01)return;
  const slope=scale(to.contrast)/oldScale;
  const intercept=(1-slope)/2+(to.brightness-from.brightness)*scale(to.contrast)/255;
  const hue=to.hueRotate-from.hueRotate;
  if(!Number.isFinite(slope+intercept+hue)||(slope===1&&!intercept&&!hue))return;
  return {slope,intercept,hue};
}

function ToneFilter({id,tone}:{id:string;tone:NonNullable<ReturnType<typeof quickTone>>}){
  const {slope,intercept,hue}=tone;
  return <svg width="0" height="0" style={{position:"absolute"}} aria-hidden="true">
    <defs><filter id={id} colorInterpolationFilters="sRGB">
      <feComponentTransfer>
        <feFuncR type="linear" slope={slope} intercept={intercept}/>
        <feFuncG type="linear" slope={slope} intercept={intercept}/>
        <feFuncB type="linear" slope={slope} intercept={intercept}/>
      </feComponentTransfer>
      {hue!==0&&<feColorMatrix type="hueRotate" values={String(hue)}/>}
    </filter></defs>
  </svg>;
}

// A viewer can switch files before a large source finishes decoding. Serialize across mounts.
let running=Promise.resolve();
// Keep only the newest request behind a slow native render. Reuse the last image while it runs.
function usePreview(root:string,path:string,options:ReturnType<typeof photoOptions>,dragging:boolean) {
  const [retry,setRetry]=useState(0);
  const [render,setRender]=useState<{image?:Preview; imageKey?:string; key?:string; error?:string}>({});
  const key=typeof options==="string" ? "" : JSON.stringify({...options,jpegQuality:undefined,preserveModifiedTime:undefined});
  useEffect(()=>{
    if(!key||dragging||key===render.key)return;
    let active=true;
    const timer=window.setTimeout(()=>{
      running=running.then(async()=>{
        if(!active)return;
        try {
          const image=await invoke<Preview>("preview_edited_photo",{root,path,maxEdge:1400,options:JSON.parse(key)});
          if(active)setRender({image,key,imageKey:key});
        } catch(error) {
          if(active)setRender(previous=>({...previous,key,error:String(error)}));
        }
      });
    },render.image?140:450);
    return ()=>{active=false;window.clearTimeout(timer);};
  },[root,path,key,retry,dragging,render.key,render.image]);
  return {image:render.image,tone:quickTone(render.imageKey||"",key), pending:!!key&&render.key!==key,
    error:typeof options==="string"?options:render.key===key?render.error:undefined,
    again:()=>{setRender(old=>({image:old.image,imageKey:old.imageKey}));setRetry(value=>value+1);}};
}

export function PhotoEditor({root,path,name,children,motion,liveButton,guard}:Props) {
  const [{past,now,future},dispatch]=useReducer(history,start);
  const gesture=useRef<symbol|undefined>(undefined);
  const [panel,setPanel]=useState("Adjust");
  const [original,setOriginal]=useState(false);
  const [saving,setSaving]=useState(false);
  const [message,setMessage]=useState("");
  const [failure,setFailure]=useState("");
  const [saved,setSaved]=useState("");
  const options=photoOptions(now);
  const [dragging,setDragging]=useState(false);
  const filterId=useId();
  const {image,pending,error,again,tone}=usePreview(root,path,options,dragging);
  const quick=pending&&!original&&!motion&&image&&tone;
  function finishGesture(){gesture.current=undefined;setDragging(false);}
  const draft=useEditorDraft();
  const signature=JSON.stringify(now);
  const dirty=signature!==JSON.stringify(initial)&&signature!==saved;
  useLayoutEffect(()=>{
    draft(dirty||saving);
    guard.current=()=>!saving&&(!dirty||window.confirm("Discard unsaved photo edits? Your original will stay unchanged."));
    return ()=>{guard.current=null;};
  },[guard,dirty,saving,draft]);

  function edit(action:Action){
    if(saving)return;
    dispatch(action);
    setOriginal(false);
    setMessage("");
    setFailure("");
  }
  function patch(values:Partial<Settings>,group?:symbol){edit({patch:values,group});}
  function range(key:RangeKey,label:string,min:number,max:number,step=1,unit=""){
    const changed=now[key]!==initial[key];
    const display=now[key].toFixed(step===1?0:1)+unit;
    return <div className="photo-range" key={key}>
      <label htmlFor={"photo-"+key}>{label}</label>
      <button className="range-value" disabled={!changed} aria-label={"Reset "+label} title={"Reset "+label}
        onClick={()=>patch({[key]:initial[key]})}>{changed&&<RotateCcw size={12}/>}{display}</button>
      <input id={"photo-"+key} type="range" min={min} max={max} step={step} value={now[key]} aria-valuetext={display}
        style={{"--progress":((now[key]-min)/(max-min)*100)+"%"} as CSSProperties}
        onDoubleClick={()=>patch({[key]:initial[key]})}
        onPointerDown={event=>{gesture.current=Symbol();setDragging(key!=="jpegQuality");event.currentTarget.setPointerCapture?.(event.pointerId);}}
        onPointerUp={finishGesture} onPointerCancel={finishGesture} onLostPointerCapture={finishGesture} onBlur={finishGesture}
        onChange={event=>patch({[key]:event.target.valueAsNumber},gesture.current)}/>
    </div>;
  }
  async function exportCopy(){
    if(saving||pending||error||!image||typeof options==="string")return;
    setSaving(true);setMessage("");setFailure("");
    try {
      const destination=await save({defaultPath:name.replace(/\.[^.]+$/,"")+"-edited.jpg",
        filters:[{name:"Edited photo",extensions:["jpg","jpeg","png","webp","bmp","tif","tiff"]}]});
      if(typeof destination!=="string")return;
      const result=await invoke<{path:string;width:number;height:number;bytes:number;preserved_modified_time:boolean}>(
        "export_edited_copy",{root,path,destination,options});
      setSaved(signature);
      setMessage("Saved "+result.width+" × "+result.height+" px · "+Math.round(result.bytes/1024)+" KB"+
        (result.preserved_modified_time?" · Source date kept":"")+" · "+result.path);
    } catch(cause){setFailure(String(cause));}
    finally{setSaving(false);}
  }
  return <section className="detail-preview photo-editor" aria-label="Photo editor" onKeyDown={event=>{
    if(!(event.ctrlKey||event.metaKey)||event.altKey||event.nativeEvent.isComposing||
      (event.target as HTMLElement).closest("textarea,input:not([type=range]),[contenteditable=true]"))return;
    const key=event.key.toLowerCase();
    if(key==="z"||key==="y"){
      event.preventDefault();event.stopPropagation();
      edit(key==="y"||event.shiftKey?"redo":"undo");
    }
  }}>
    <div className={"photo-stage edit-preview-shell"+(motion?" detail-preview-video":"")}>
      {quick&&<ToneFilter id={filterId} tone={quick}/>}
      {motion||<ImageViewport identity={path}>{original||!image ? children :
        <img className="photo-image" src={image.data_uri} style={quick?{filter:"url(#"+filterId+")"}:undefined} alt={"Edited preview of "+name}/>}</ImageViewport>}
      <div className="photo-comparison">
        {!motion&&<button className="secondary-button" aria-pressed={original} disabled={!image}
          onClick={()=>setOriginal(!original)}><Columns2 size={16}/>{original?"Show edits":"Show original"}</button>}
        {liveButton}
      </div>
    </div>
    <aside className="photo-inspector" aria-label="Photo controls">
      <div className="photo-history">
        <strong>Edit photo</strong>
        <button className="icon-button" disabled={saving||!past.length} aria-label="Undo photo edit" title="Undo (Ctrl+Z)" onClick={()=>edit("undo")}><Undo2 size={17}/></button>
        <button className="icon-button" disabled={saving||!future.length} aria-label="Redo photo edit" title="Redo (Ctrl+Y)" onClick={()=>edit("redo")}><Redo2 size={17}/></button>
        <button className="secondary-button" disabled={saving||signature===JSON.stringify(initial)} onClick={()=>patch(initial)}>Reset all</button>
      </div>
      <div className="photo-sections" role="group" aria-label="Editing tools">
        {["Adjust","Crop","Export"].map(item=><button key={item} aria-pressed={item===panel} onClick={()=>{finishGesture();setPanel(item);}}>{item}</button>)}
      </div>
      <div className="photo-scroll" key={panel}>
        <fieldset disabled={saving||!!motion}>
          {panel==="Adjust"&&<>
            {range("brightness","Brightness",-100,100)}
            {range("contrast","Contrast",-100,100)}
            {range("hueRotate","Hue",-180,180,1,"°")}
            <label className="photo-toggle"><input type="checkbox" checked={now.grayscale} onChange={()=>patch({grayscale:!now.grayscale})}/>Grayscale</label>
            {range("blurSigma","Blur",0,10,0.1)}
            {range("sharpenSigma","Sharpen",0,10,0.1)}
            {range("sharpenThreshold","Sharpen threshold",0,100)}
          </>}
          {panel==="Crop"&&<>
            <div className="photo-transforms">
              {([["Rotate left",RotateCcw,{rotation:(now.rotation+270)%360}],["Rotate right",RotateCw,{rotation:(now.rotation+90)%360}],
                ["Flip horizontal",FlipHorizontal2,{flipHorizontal:!now.flipHorizontal}],["Flip vertical",FlipVertical2,{flipVertical:!now.flipVertical}]] as const)
                .map(([label,Icon,change],i)=><button key={label} className="secondary-button" aria-label={label} title={label}
                  aria-pressed={i<2?undefined:i===2?now.flipHorizontal:now.flipVertical} onClick={()=>patch(change)}><Icon size={17}/></button>)}
              <span>{now.rotation}°</span>
            </div>
            <div className="photo-presets">
              <button className="secondary-button" onClick={()=>patch(originalCrop)}>Full</button>
              {["1:1","4:3","16:9","4:5","9:16"].map(label=>{
                const [a,b]=label.split(":").map(Number);
                const crop=image&&centeredCrop(image,now.rotation,a/b);
                return <button className="secondary-button" key={label} disabled={!crop}
                  title={crop===null?"Crop would remove 90% or more of one side":label+" centered crop"}
                  onClick={()=>crop&&patch(crop)}>{label}</button>;
              })}
            </div>
            {range("cropLeft","Left",0,45,0.1,"%")}{range("cropRight","Right",0,45,0.1,"%")}
            {range("cropTop","Top",0,45,0.1,"%")}{range("cropBottom","Bottom",0,45,0.1,"%")}
          </>}
          {panel==="Export"&&<>
            <div className="photo-size">{(["width","height"] as const).map(key=>
              <label key={key}>{key==="width"?"Width":"Height"} (px)
                <input inputMode="numeric" type="text" placeholder="Auto" value={now[key]}
                  onChange={event=>patch({[key]:event.target.value})}/>
              </label>)}</div>
            <small>Set one dimension to keep proportions. Setting both stretches the image to fit. Limit 100 megapixels.</small>
            {range("jpegQuality","JPEG quality",40,100)}
            <label className="photo-toggle"><input type="checkbox" checked={now.preserveModifiedTime}
              onChange={()=>patch({preserveModifiedTime:!now.preserveModifiedTime})}/>Keep source modified date</label>
            <small>Choose JPEG, PNG, WebP, BMP or TIFF in the save dialog. Quality applies to JPEG only.</small>
          </>}
        </fieldset>
      </div>
      <div className="photo-save">
        {error||failure?<div className="field-error" role="alert">{error||failure}
          {error&&typeof options!=="string"&&<button className="secondary-button" onClick={again}>Retry preview</button>}</div>:
          <small role="status">{message||(motion?"Show the still image to edit.":quick?"Quick preview · Refining after adjustment…":pending?dragging?"Release to update preview":"Updating preview…":
            image?image.width+" × "+image.height+" px · Original stays unchanged":"Loading preview…")}</small>}
        <button className="primary-button" disabled={saving||pending||!!error||!image||!!motion} onClick={()=>void exportCopy()}>
          <Save size={16}/>{saving?"Saving…":"Save edited copy"}
        </button>
      </div>
    </aside>
  </section>;
}
