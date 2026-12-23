import {useId,useLayoutEffect,useRef,useState} from "react";
import {NumberField} from "./EditorFields";
import {useEditorDraft} from "./editorDrafts";
import {validTitleText} from "./titleText";
import {type SequenceSession,type TitleOverlay} from "./videoSequence";
import {projectDuration} from "./timelineCommands";

/** Edit locally until blur so temporarily blank text does not invalidate a saved project. */
function TitleTextInput({title,onCommit}:{title:TitleOverlay;onCommit:(text:string)=>void}){
  const [draft,setDraft]=useState(title.text);
  const [previous,setPrevious]=useState({id:title.id,text:title.text});
  const setPending=useEditorDraft();
  const cancelled=useRef(false);
  const errorId=useId(),invalid=!validTitleText(draft);
  if(previous.id!==title.id||previous.text!==title.text){setPrevious({id:title.id,text:title.text});setDraft(title.text);}
  useLayoutEffect(()=>{setPending(false);},[title.id,title.text,setPending]);
  function finish(){
    if(cancelled.current){cancelled.current=false;return;}
    if(validTitleText(draft)){onCommit(draft);setPending(false);}else setPending(true);
  }
  return <><span className="title-count">{Array.from(draft).length} / 100</span><input type="text" aria-label="Title text" value={draft} maxLength={200} required aria-invalid={invalid||undefined} aria-describedby={invalid?errorId:undefined} onFocus={()=>{cancelled.current=false;}} onChange={event=>{setPending(event.target.value!==title.text);setDraft(event.target.value);}} onBlur={finish} onKeyDown={event=>{if(event.nativeEvent.isComposing)return;if(event.key==="Enter"){event.preventDefault();event.currentTarget.blur();}if(event.key==="Escape"){event.preventDefault();cancelled.current=true;setDraft(title.text);setPending(false);event.currentTarget.blur();}}}/>{invalid&&<span id={errorId} role="status">Use 1–100 characters without control characters. Press Escape to cancel.</span>}</>;
}

/** Simple, always-visible controls; timeline title range is measured in project seconds. */
export function SequenceTitles({session,disabled,playhead}:{session:SequenceSession;disabled:boolean;playhead:number}){
  const fields=useRef<HTMLFieldSetElement>(null);
  const added=useRef<string|null>(null);
  const project=session.history.present;
  const titles=project.titles||[];
  const duration=projectDuration(project);
  function commit(next:TitleOverlay[]){session.commit({...project,titles:next});}
  function update(id:string,change:Partial<TitleOverlay>){
    commit(titles.map(title=>title.id===id?{...title,...change}:title));
  }
  function addTitle(bottom:boolean){
    const start=Math.min(Math.max(0,playhead),Math.max(0,duration-0.04));
    const id=crypto.randomUUID();
    added.current=id;
    commit([...titles,{id,text:bottom?"Your caption":"Your title",start_seconds:start,end_seconds:Math.min(duration,start+3),x_percent:50,y_percent:bottom?90:50}]);
  }
  useLayoutEffect(()=>{
    if(!added.current)return;
    const index=titles.findIndex(title=>title.id===added.current);
    if(index<0)return;
    added.current=null;
    const field=fields.current?.querySelectorAll<HTMLInputElement>('input[aria-label="Title text"]')[index];
    field?.focus();
    field?.select();
  },[titles]);
  return <section aria-label="Video text overlays" className="sequence-titles">
    <div className="timeline-heading"><h2>Titles</h2><p>{titles.length} / 20</p></div>
    <p className="timeline-help">Add a title or a bottom caption at the playhead. Press Enter to apply text or Esc to cancel typing. Render a preview to see overlays.</p>
    <fieldset ref={fields} disabled={disabled||duration<=0}>
      <div className="title-actions">
        <button className="secondary-button" type="button" disabled={titles.length>=20||duration<=0} onClick={()=>addTitle(false)}>Add title</button>
        <button className="secondary-button" type="button" disabled={titles.length>=20||duration<=0} onClick={()=>addTitle(true)}>Add caption</button>
      </div>
      {titles.map(title=><div key={title.id} className="sequence-title-fields">
        <label>Title text<TitleTextInput title={title} onCommit={text=>update(title.id,{text})}/></label>
        <NumberField label="Start (seconds)" ariaLabel="Title start" min={0} max={title.end_seconds} step="any" value={title.start_seconds} onCommit={value=>{if(value>=title.end_seconds)return "Start must be before the title end.";update(title.id,{start_seconds:value});}}/>
        <NumberField label="End (seconds)" ariaLabel="Title end" min={title.start_seconds} max={duration} step="any" value={title.end_seconds} onCommit={value=>{if(value<=title.start_seconds)return "End must be after the title start.";update(title.id,{end_seconds:value});}}/>
        <label>Horizontal placement<select aria-label="Title horizontal position" value={title.x_percent} onChange={event=>update(title.id,{x_percent:Number(event.target.value)})}><option value={10}>Left</option><option value={50}>Center</option><option value={90}>Right</option></select></label>
        <label>Vertical placement<select aria-label="Title vertical position" value={title.y_percent} onChange={event=>update(title.id,{y_percent:Number(event.target.value)})}><option value={10}>Top</option><option value={50}>Middle</option><option value={90}>Bottom</option></select></label>
        <button className="secondary-button" type="button" aria-label="Remove title" onClick={()=>commit(titles.filter(item=>item.id!==title.id))}>Remove title</button>
      </div>)}
    </fieldset>
  </section>;
}
