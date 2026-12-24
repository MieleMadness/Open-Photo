type Model={kind:string;installed:boolean;compatible:boolean;bytes:number};

function processingSummary(device: "auto" | "cpu", runtime: {directml_available: boolean; gpu_recognition?: boolean} | null) {
  if (device === "cpu") return "CPU is selected for search, People and text recognition.";
  if (!runtime) return "Search uses the CPU. DirectML status is unknown. People and text recognition can use the CPU.";
  if (!runtime.directml_available) return "Search uses the CPU. DirectML was not detected. People and text recognition can use the CPU.";
  if (runtime.gpu_recognition) return "Automatic mode tries the GPU for photo indexing, People and text recognition, and uses the CPU when that fails. Searches you type use the CPU.";
  return "Search uses the CPU. Automatic mode tries DirectML for People and text recognition, with CPU fallback.";
}

export function LocalAiSettings({enabled,onChange,models,busy,message,onRefresh,onCheck,checking,runtime,device,onDeviceChange}:{enabled:boolean;onChange:(value:boolean)=>void;models:Model[];busy:boolean;message:string;onRefresh:()=>void;onCheck:()=>void;checking:boolean;runtime:{directml_available:boolean;gpu_recognition?:boolean}|null;device:"auto"|"cpu";onDeviceChange:(value:"auto"|"cpu")=>void}){
  const ready=models.length===7&&models.every(model=>model.compatible);
  return <section className="settings-card" aria-label="Local AI settings"><div>
    <h2>Local AI</h2><p>EmbeddingGemma 2 powers local photo and video search. People and text recognition use separate included models. Photos stay on this computer.</p>
    <label className="ai-switch"><input role="switch" aria-label="Local AI" type="checkbox" checked={enabled} disabled={!enabled&&(busy||!ready)} onChange={event=>onChange(event.target.checked)}/><strong>{enabled?"On":"Off"}</strong></label>
    <p>{busy?"Checking installed AI files…":ready?"AI files are installed and verified. No download is needed.":"AI files are missing or incompatible. Repair or reinstall Open-Photo to restore them."}</p>
    <small>The updated search builds its own index; previous search data is kept. Indexing starts automatically when AI is on, using saved library items. Use Sync to discover new or changed files. Turning AI off stops further work after the current image. Existing indexes and names are kept. Manage folders and failures below.</small>
    {message&&<p className="results-note" role="status">{message}</p>}
    <details><summary>AI diagnostics</summary><p>{processingSummary(device, runtime)}</p><label>Processing<select aria-label="AI processing device" value={device} onChange={event=>onDeviceChange(event.target.value as "auto"|"cpu")}><option value="auto">Automatic</option><option value="cpu">CPU</option></select></label>{models.map(model=><p key={model.kind}>{model.kind}: {model.compatible?"Verified":model.installed?"Incompatible":"Missing"}</p>)}<button className="secondary-button" disabled={busy} onClick={onRefresh}>Check installed files</button><button className="secondary-button" disabled={checking} onClick={onCheck}>{checking?"Checking…":"Run AI self-check"}</button></details>
  </div></section>;
}
