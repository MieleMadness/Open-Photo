import {libraryPreviews} from "./previewService";
import {indexLibrary,summarizeSelection} from "./libraryIndex";
import {TagEntry,Rating,uniqueTags} from "./MetadataControls";
import {PhotoEditor} from "./PhotoEditor";
import {readStructuredSetting,type Collection,type SmartRule} from "./settingsRepository";
import {mapCaptureYears} from "./mapDiscovery";
import {virtualRows} from "./virtualRows";
import {useBrowsePosition} from "./useBrowsePosition";
import {LibraryMonths} from "./LibraryMonths";
import {PhotoLabels} from "./PhotoLabels";
import {parseSearch} from "./unifiedSearch";
import {LibraryThumbnail as PhotoThumb} from "./LibraryThumbnail";
import {useScopedTask} from "./useScopedTask";
import {libraryFolderChoices,matchesLibraryFolder,folderIdentity,folderLabel,type FolderSelection} from "./libraryFolderSelection";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, useId, type CSSProperties } from "react";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import {PrivateVault} from "./PrivateVault";
import {vaultOffered} from "./vault";
import {AppSidebar} from "./AppSidebar";
import {PageHeading} from "./PageHeading";
import {MediaDetailsHeader} from "./MediaDetailsHeader";
import {LocalAiSettings} from "./LocalAiSettings";
import {LibraryCleanupReview} from "./LibraryCleanupReview";
import {LibraryFilters} from "./LibraryFilters";
import {BrowseView,useBrowseView} from "./BrowseView";
import {LibraryFolders} from "./LibraryFolders";
import {workspaceFolders,initialWorkspace,type Workspace} from "./libraryWorkspace";
import {useUnifiedSearch} from "./useUnifiedSearch";
import {SearchStatus} from "./SearchStatus";
import {XmpRecovery} from "./XmpRecovery";
import {useManagedTags} from "./useManagedTags";
import {readMetadataBatches} from "./metadataBatches";
import {readSetting,saveSetting,retrySettings} from "./userData";
import {AiDashboard} from "./AiDashboard";
import {useAiIndex,isAiExcluded} from "./useAiIndex";
import {usePeopleWork,type PeopleAction,type PeopleChange} from "./usePeopleWork";
import {PeopleChanges} from "./PeopleChanges";
import {PhotoAiActions} from "./PhotoAiActions";
import {PeoplePhotoRescan} from "./PeoplePhotoRescan";
import {useSmartRules} from "./useSmartRules";
import {LibraryFilmstrip} from "./LibraryFilmstrip";
import {ImageViewport} from "./ImageViewport";
import FileLocation from './FileLocation';
import {useFileRevealMenu} from './FileRevealMenu';
import PhotoMap, {type PhotoLocation} from "./PhotoMap";
import {VideoSequences} from "./VideoSequences";
import {workspaceProject,type LoadedSequence} from "./videoSequence";
import {VideoExportPanel} from "./VideoExportPanel";
import {ProjectSaveGuard} from "./ProjectSaveGuard";
import {Modal,TaskForm,ErrorNotice,NoticeTarget,NoticeSurface,NoticeHostSetter} from "./Ui";
import {useEditorDraft} from "./editorDrafts";
import {trackProjectWork} from "./projectSession";
import { IPhoneMotion } from "./IPhoneMedia";
import {UpdateSettingsCard,UpdateToast,useAppUpdater} from "./appUpdater";
import { Play, Images, FolderOpen, Users, Tags, Settings2, Search, Monitor, ShieldCheck, ImageOff, HardDrive, ChevronRight, X, LayoutGrid, List, ZoomIn, ZoomOut, ArrowUpDown, MapPin, CalendarDays, Heart, Clapperboard, Library } from "lucide-react";

type View = "editor" | "library" | "folders" | "collections" | "timeline" | "memories" | "map" | "people" | "tags" | "settings";

type Theme = "light" | "dark" | "system";
type Accent = "purple" | "blue" | "teal" | "green" | "rose";
const ACCENTS:{id:Accent;label:string;color:string}[]=[
  {id:"purple",label:"Purple",color:"#6727ad"},
  {id:"blue",label:"Blue",color:"#2563eb"},
  {id:"teal",label:"Teal",color:"#0f766e"},
  {id:"green",label:"Green",color:"#15803d"},
  {id:"rose",label:"Rose",color:"#be185d"}
];
type PhotoView = "grid" | "list";
type SortBy = "relevance" | "name" | "newest" | "oldest" | "largest" | "smallest";
type Photo = { path: string; name: string; extension: string; bytes: number; modified_unix: number; source_version?: string | null; capture_local?: string | null; live_asset_id?: string | null; libraryRoot?: string };
type ScanResult = { photos: Photo[]; scanned_files: number; truncated: boolean; incomplete?:boolean; errors?:string[] };
type PersonFace = {root:string;path:string;face_index:number;x:number;y:number;width:number;height:number;score:number};
type PersonGroup = {id:string;name?:string;legacy_id?:string;members:PersonFace[]};
type FaceIndexStatus = {indexed_images:number;faces:number};
type LibraryHealth = {indexed:number;available:number;missing:number;inaccessible:number;modified:number};
type AiModelInfo = {kind:string;installed:boolean;bytes:number;sha256:string|null;expected_sha256:string;compatible:boolean};
type AiBundleReadiness = {ready:boolean;missing:string[];incompatible:string[]};
type AiValidationReport = {semantic:AiBundleReadiness;people:AiBundleReadiness;ocr:AiBundleReadiness;directml_available:boolean;cpu_fallback:boolean;core_implementation_complete:boolean;real_world_validation_required:boolean};
/** Memories is part of the By date page, so it has no entry of its own. */
const NAV: {id: View; title: string; icon: typeof Images; group?: string}[] = [
  { id: "library", title: "Library", icon: Images, group: "Browse" },
  { id: "timeline", title: "By date", icon: CalendarDays, group: "Browse" },
  { id: "map", title: "Map", icon: MapPin, group: "Browse" },
  { id: "collections", title: "Collections", icon: Library, group: "Organize" },
  { id: "people", title: "People", icon: Users, group: "Organize" },
  { id: "tags", title: "Tags", icon: Tags, group: "Organize" },
  { id: "editor", title: "Edits", icon: Clapperboard, group: "Create" },
  { id: "folders", title: "Folders & workspaces", icon: FolderOpen },
  { id: "settings", title: "Settings", icon: Settings2 }
];
const isDesktop = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const TILE_CAPTION_HEIGHT=58,TILE_ROW_GAP=18;
const EDITABLE_IMAGE_EXTENSIONS = new Set(["jpg","jpeg","png","webp","tif","tiff","bmp","avif"]);


/** The control that failed can be far below the message. */
const revealError=(node:HTMLElement|null)=>{node?.scrollIntoView?.({block:"nearest"});};
function photoDate(photo:Photo):Date {
  if(photo.capture_local){
    const captured=new Date(photo.capture_local);
    if(!Number.isNaN(captured.getTime()))return captured;
  }
  return new Date(photo.modified_unix*1000);
}

function photoTime(photo:Photo):number {
  return photoDate(photo).getTime();
}

function photoMonthKey(photo:Photo):string {
  const date=photoDate(photo);
  return `${date.getFullYear()}-${String(date.getMonth()+1).padStart(2,"0")}`;
}

function photoDateSource(photo:Photo):"EXIF metadata"|"QuickTime metadata"|"File modified fallback" {
  if(!photo.capture_local)return "File modified fallback";
  return ["mov","mp4","m4v"].includes(photo.extension.toLowerCase())
    ? "QuickTime metadata"
    : "EXIF metadata";
}

export default function App() {
  const [vaultOpen,setVaultOpen]=useState(false),[vaultReady,setVaultReady]=useState(false);
  useEffect(()=>{let current=true;void vaultOffered().then(ready=>{if(current)setVaultReady(ready);});return()=>{current=false;};},[]);
  const [view, setView] = useState<View>("library");
  // By date reopens on the part used last, so browsing several memory years needs no extra step.
  const dateView=useRef<"timeline"|"memories">("timeline");
  if(view==="timeline"||view==="memories")dateView.current=view;
  const [editorInitial,setEditorInitial]=useState<LoadedSequence|null>(null);
  const [editorBusy,setEditorBusy]=useState(false),[editorError,setEditorError]=useState("");
  const editorWorkspace=useRef("");
  const mainPane=useRef<HTMLDivElement>(null),lastFocus=useRef<Element|null>(null);
  useLayoutEffect(()=>{if(mainPane.current)mainPane.current.scrollTop=0;},[view]);
  const [noticeHost,setNoticeHost]=useState<HTMLDivElement|null>(null);
  const [form,setForm]=useState<"workspace"|"collection"|"smart"|"add"|{rename:string}|null>(null);
  const appUpdater=useAppUpdater(isDesktop);
  const [aiOptIn,setAiOptIn]=useState(()=>readSetting("openphoto.ai.optin")==="true");
  const [aiModels,setAiModels]=useState<AiModelInfo[]>([]);
  const aiModelByKind=useMemo(()=>new Map(aiModels.map(model=>[model.kind,model])),[aiModels]);
  const semanticReady=["semantic","semantic_text","semantic_tokenizer"].every(kind=>aiModelByKind.get(kind)?.compatible);
  const peopleReady=["faces","face_embedder"].every(kind=>aiModelByKind.get(kind)?.compatible);
  const ocrReady=["ocr","ocr_recognizer"].every(kind=>aiModelByKind.get(kind)?.compatible);
  const [aiModelMessage,setAiModelMessage]=useState("");
  const [aiModelBusy,setAiModelBusy]=useState(false);

  const [aiValidationBusy,setAiValidationBusy]=useState(false);
  const aiCancelRequested=useRef(false);
  const aiEpoch=useRef(0);
  const [peopleGroups,setPeopleGroups]=useState<PersonGroup[]>([]);
  const [peopleChanges,setPeopleChanges]=useState<PeopleChange[]>([]);
  const [peopleStatus,setPeopleStatus]=useState<FaceIndexStatus|null>(null);
  const [peopleMessage,setPeopleMessage]=useState("");
  const [peopleNames,setPeopleNames]=useState(()=>readStructuredSetting("peopleNames"));
  const [aiRuntime,setAiRuntime]=useState<{directml_compiled:boolean;directml_available:boolean;automatic_policy:string;cpu_fallback:boolean}|null>(null);
  const refreshModels=async()=>{setAiModelBusy(true);try{setAiModels(await invoke<AiModelInfo[]>("ai_model_status"));}catch(e){setAiModelMessage(String(e));}finally{setAiModelBusy(false);}};
  const refreshAiRuntime=()=>invoke<{directml_compiled:boolean;directml_available:boolean;automatic_policy:string;cpu_fallback:boolean}>("ai_runtime_status").then(setAiRuntime).catch(e=>setAiModelMessage(String(e)));
  const runAiSelfCheck=async()=>{
    setAiValidationBusy(true);setAiModelMessage("");
    try{
      const report=await invoke<AiValidationReport>("ai_validation_report");
      setAiModelMessage(report.semantic.ready&&report.people.ready&&report.ocr.ready?"Installed AI bundles passed readiness checks.":"Some AI assets are not ready. Repair or reinstall Open-Photo.");
      await Promise.all([refreshModels(),refreshAiRuntime()]);
    }catch(e){setAiModelMessage(String(e))}
    finally{setAiValidationBusy(false)}
  };
  useEffect(()=>{if(isDesktop){void refreshModels();void refreshAiRuntime()}},[]);
  function setAiEnabled(enabled:boolean){
    if(!enabled){aiCancelRequested.current=true;aiEpoch.current+=1;setPeopleGroups([]);setPeopleChanges([]);setPersonFilter(null);setViewerPaths(null);}
    setAiOptIn(enabled);
  }
  const [aiDevice,setAiDevice]=useState<"auto"|"cpu">(()=>readSetting("openphoto.ai.device")==="cpu"?"cpu":"auto");
  useEffect(()=>saveSetting("openphoto.ai.optin",String(aiOptIn)),[aiOptIn]);
  useEffect(()=>saveSetting("openphoto.ai.device",aiDevice),[aiDevice]);
  const [workspaces,setWorkspaces]=useState(()=>readStructuredSetting("workspaces"));
  const [activeWorkspace,setActiveWorkspace] = useState<string>(()=>readSetting("openphoto.activeWorkspace")||"");
  const [folderFilter,setFolderFilter] = useState<FolderSelection|null>(null);
  const [folderView,setFolderView]=useBrowseView(activeWorkspace,"folders"),[collectionView,setCollectionView]=useBrowseView(activeWorkspace,"collections");
  const [collectionFilter,setCollectionFilter]=useState("");
  /** The photos a person had when they were opened. Later grouping changes do not alter an open view. */
  const [personFilter,setPersonFilter]=useState<{id:string;name:string;paths:Set<string>}|null>(null);
  const [viewerPaths,setViewerPaths]=useState<string[]|null>(null);
  const [collections,setCollections]=useState(()=>readStructuredSetting("collections"));
  useEffect(()=>saveSetting("openphoto.collections",JSON.stringify(collections)),[collections]);
  const [collectionMessage,setCollectionMessage]=useState("");
  const [geoPoints,setGeoPoints]=useState<PhotoLocation[]>([]);
  const [geoBusy,setGeoBusy]=useState(false);
  const [mapMediaFilter,setMapMediaFilter]=useState<"all"|"photo"|"video">("all");
  const [mapYearFilter,setMapYearFilter]=useState("all");
  const syncRunning=useRef<number|null>(null);
  const syncGeneration=useRef(0);
  useEffect(()=>{saveSetting("openphoto.autosync","false");if(isDesktop)void invoke("set_watched_folders",{roots:[]}).catch(e=>setError(String(e)));},[]);
  const [lastSync,setLastSync]=useState("");
  const libraryTaskScope=JSON.stringify([activeWorkspace,workspaceFolders(workspaces.find(item=>item.id===activeWorkspace)),syncGeneration.current]);
  const healthTask=useScopedTask<LibraryHealth&{folders:number;failed:string[]}>(libraryTaskScope);
  const healthReport=healthTask.value,healthError=healthTask.error,healthBusy=healthTask.busy;
  const [syncChanges,setSyncChanges]=useState<{added:number;updated:number;unchanged:number;removed:number;incomplete:boolean}|null>(null);
  const duplicateTask=useScopedTask<{paths:string[];bytes:number}[]>(libraryTaskScope);
  const similarTask=useScopedTask<{paths:string[];max_distance:number}[]>(libraryTaskScope);
  const duplicates=duplicateTask.value||[],similarGroups=similarTask.value||[];
  const duplicateBusy=duplicateTask.busy||similarTask.busy,analysisError=duplicateTask.error||similarTask.error;
  const [duplicateReview,setDuplicateReview]=useState(()=>readStructuredSetting("duplicateReview"));
  useEffect(()=>saveSetting("openphoto.duplicateReview",JSON.stringify(duplicateReview)),[duplicateReview]);
  const [mediaType,setMediaType] = useState<"all"|"photo"|"video">("all");
  const [organizeFilter,setOrganizeFilter] = useState<"all"|"favorites"|"rated">("all");
  const [photoRatings,setPhotoRatings]=useState(()=>readStructuredSetting("ratings"));
  useEffect(()=>saveSetting("openphoto.ratings",JSON.stringify(photoRatings)),[photoRatings]);
  const toggleKeep=(group:string,path:string)=>setDuplicateReview(previous=>{const {[group]:kept,...rest}=previous;return kept===path?rest:{...rest,[group]:path};});
  const ratePhoto=(path:string,rating:number)=>setPhotoRatings(previous=>({...previous,[path]:previous[path]===rating?0:rating}));
  const [theme, setTheme] = useState<Theme>(() => (readSetting("openphoto.theme") as Theme) || "system");
  const [accent,setAccent]=useState<Accent>(()=>{const value=readSetting("openphoto.accent") as Accent|null;return ACCENTS.some(item=>item.id===value)?value!:"purple";});
  const [root, setRoot] = useState("");
  useEffect(()=>{saveSetting("openphoto.workspaces",JSON.stringify(workspaces))},[workspaces]);
  useEffect(()=>{saveSetting("openphoto.activeWorkspace",activeWorkspace)},[activeWorkspace]);
  const [result, setResult] = useState<ScanResult | null>(null);
  const [query, setQuery] = useState("");
  const [smartFilter,setSmartFilter]=useState<""|"recent"|"thisDay"|"large"|"unrated"|"thisMonth">("");
  const [timelineMonth,setTimelineMonth]=useState("");
  const [memoryYear,setMemoryYear]=useState<number|null>(null);
  const [selectedTag,setSelectedTag]=useState("");
  const [tagRefreshKey,setTagRefreshKey]=useState(0);
  const {managedTags,tagIndexBusy,tagIndexError}=useManagedTags(result?.photos,root,activeWorkspace,isDesktop&&(view==="tags"||!!selectedTag||!!query.trim()),tagRefreshKey);
  const [selectedSmartRule,setSelectedSmartRule]=useState("");
  const [smartRules,setSmartRules]=useSmartRules();
  const [photoView, setPhotoView] = useState<PhotoView>("grid");
  const [sortBy, setSortBy] = useState<SortBy>("newest");
  const browsingSort=useRef<SortBy>("newest"),sortChosen=useRef(false);
  const [tileSize, setTileSize] = useState(180);
  const [selection, setSelection] = useState<string[]>([]);
  const [tagText, setTagText] = useState("");
  const setTagPending=useEditorDraft(),tagWriting=useRef(false);
  useLayoutEffect(()=>{setTagPending(tagText.length>0);},[tagText,setTagPending]);
  function updateTagText(value:string){setTagPending(value.length>0);setTagText(value);}
  const [applying, setApplying] = useState(false);
  const [tagMessage, setTagMessage] = useState("");
  const [scrollTop, setScrollTop] = useState(0);
  const [gridWidth, setGridWidth] = useState(940);
  const [gridHeight, setGridHeight] = useState(700);
  const [gridHost,setGridHost]=useState<HTMLDivElement|null>(null);
  useLayoutEffect(()=>{
    if(!gridHost)return;
    const measure=()=>{setGridWidth(gridHost.clientWidth);setGridHeight(gridHost.clientHeight);};
    measure();
    const observer=typeof ResizeObserver!=="undefined"?new ResizeObserver(measure):null;
    observer?.observe(gridHost);window.addEventListener("resize",measure);
    return()=>{observer?.disconnect();window.removeEventListener("resize",measure);};
  },[gridHost]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [storageError,setStorageError]=useState("");
  const [backupMessage,setBackupMessage]=useState(""),[backupError,setBackupError]=useState("");
  const [backupBusy,setBackupBusy]=useState(false);
  const exportMetadataBackup=async()=>{
    if(backupBusy)return;
    setBackupBusy(true);setBackupMessage("");setBackupError("");
    try{
      await retrySettings();
      const destination=await save({title:"Export library metadata backup",defaultPath:"open-photo-metadata.json",filters:[{name:"Metadata backup",extensions:["json"]}]});
      if(!destination)return;
      await invoke("export_user_data",{destination});
      setBackupMessage("Library metadata backup saved. Original media files are not included.");
    }catch(error){setBackupError(`The backup was not saved. ${String(error)}`)}finally{setBackupBusy(false)}
  };

  useEffect(()=>{
    const onError=(event:Event)=>setStorageError((event as CustomEvent<string>).detail);
    window.addEventListener("openphoto-storage-error",onError);
    return()=>window.removeEventListener("openphoto-storage-error",onError);
  },[]);

  const [selected, setSelected] = useState<Photo | null>(null);
  useEffect(()=>{if(!selected)setViewerPaths(null);},[selected]);
  const [fullScreenPreview,setFullScreenPreview]=useState(false);
  const [showViewerFilmstrip,setShowViewerFilmstrip]=useState(()=>readSetting("openphoto.viewerFilmstrip")!=="false");
  useEffect(()=>saveSetting("openphoto.viewerFilmstrip",String(showViewerFilmstrip)),[showViewerFilmstrip]);
  const [livePlaying,setLivePlaying]=useState(false);
  // Viewer failures belong to the open photo and appear inside its dialog.
  const [viewerError,setViewerError]=useState<{path:string;title:string;error:string}|null>(null),viewedPath=useRef<string|undefined>(undefined);
  viewedPath.current=selected?.path;
  useEffect(()=>setViewerError(null),[selected?.path]);
  const openInPlayer=(path:string)=>{
    if(!selected)return;
    const photo=selected,workspaceAtStart=activeWorkspace;setViewerError(null);
    void invoke("open_video",{root:photo.libraryRoot||root,path}).catch(cause=>{
      if(viewedPath.current===photo.path)setViewerError({path:photo.path,title:"The video could not open in the Windows player",error:String(cause)});
      else if(editorWorkspace.current===workspaceAtStart)setError(`${photo.name} could not open in the Windows player: ${String(cause)}`);
    });
  };
  const [videoStartAt,setVideoStartAt]=useState(0);
  useEffect(()=>{const time=selected?discovery.match(selected)?.reasons.find(reason=>reason.kind==="video_semantic")?.timestamp_seconds:undefined;setVideoStartAt(time||0);setLivePlaying(time!==undefined&&!!selected&&liveVideoByImage.has(selected.path));},[selected?.path]);
  useEffect(()=>{if(!selected){setFullScreenPreview(false);}},[selected?.path]);
  const photoGuard=useRef<null|(()=>boolean)>(null);
  const browsePhoto=(photo:Photo|null)=>{
    if(photoGuard.current&&!photoGuard.current())return;
    if(!photo)setFullScreenPreview(false);
    setSelected(photo);
  };
  useEffect(()=>{
    saveSetting("openphoto.accent",accent);
    document.documentElement.dataset.accent=accent;
  },[accent]);
  useEffect(() => {
    saveSetting("openphoto.theme", theme);
    const body = document.documentElement;
    const update = () => body.dataset.theme = theme === "system" ? (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light") : theme;
    update();
    const media = matchMedia("(prefers-color-scheme: dark)");
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, [theme]);

  const exportWorkspace=()=>{
    const workspace=workspaces.find(w=>w.id===activeWorkspace);
    if(!workspace)return;
    const data={format:"open-photo-workspace",schemaVersion:1,exportedAt:new Date().toISOString(),workspace,collections:collections.filter(c=>c.workspaceId===activeWorkspace),smartRules:smartRules.filter(rule=>rule.workspaceId===activeWorkspace)};
    const blob=new Blob([JSON.stringify(data,null,2)],{type:"application/json"});
    const url=URL.createObjectURL(blob);
    const link=document.createElement("a");link.href=url;link.download="open-photo-workspace-backup.json";link.click();
    URL.revokeObjectURL(url);
  };
  const inspectDuplicates=async()=>{
    if(!result)return;
    await duplicateTask.run(()=>invoke("find_workspace_duplicates",{roots,paths:result.photos.map(p=>p.path)}));
  };
  /** Check every folder. One unavailable drive must not hide the others' results. */
  const inspectHealth=()=>healthTask.run(async()=>{
    const checks=await Promise.allSettled(roots.map(path=>invoke<LibraryHealth>("library_health",{root:path})));
    const failed=checks.flatMap((check,index)=>check.status==="rejected"?[`${roots[index]}: ${String(check.reason)}`]:[]);
    const total={indexed:0,available:0,missing:0,inaccessible:0,modified:0};
    for(const check of checks)if(check.status==="fulfilled")for(const key of Object.keys(total) as (keyof LibraryHealth)[])total[key]+=check.value[key];
    if(failed.length===checks.length)throw `Could not check: ${failed.join("; ")}`;
    return {...total,folders:checks.length-failed.length,failed};
  });
  const inspectSimilar=async()=>{
    if(!result)return;
    await similarTask.run(()=>invoke("find_similar_photos",{roots,paths:result.photos.map(p=>p.path)}));
  };
  editorWorkspace.current=activeWorkspace;
  const workspace = workspaces.find(w=>w.id===activeWorkspace);
  const roots = useMemo(()=>workspaceFolders(workspace),[workspace]);
  const backToLibrary=useCallback(()=>setView("library"),[]);
  const [searchRevision,setSearchRevision]=useState(0);

  /** Relevance needs words to compare. Matches for filters alone all score the same, so they keep the browsing order. */
  function updateSearch(value:string){
    const compared=parseSearch(query).terms.length>0,compares=parseSearch(value).terms.length>0;
    if(!value.trim())sortChosen.current=false;
    if(compares&&!compared&&!sortChosen.current){browsingSort.current=sortBy==="relevance"?"newest":sortBy;setSortBy("relevance");}
    else if(!compares&&sortBy==="relevance")setSortBy(browsingSort.current);
    setQuery(value);
  }
  function chooseSort(value:SortBy){sortChosen.current=!!query.trim()&&value!=="relevance";setSortBy(value);}

  const peopleWork=usePeopleWork<PersonGroup,FaceIndexStatus>({
    scope:JSON.stringify([activeWorkspace,syncGeneration.current,roots,aiOptIn,isDesktop]),workspaceId:activeWorkspace,generation:syncGeneration,roots,desktop:isDesktop,enabled:aiOptIn,names:peopleNames,
    onGroups:(groups,status)=>{setPeopleGroups(groups);setPeopleStatus(status);setSearchRevision(value=>value+1);},
    onNames:setPeopleNames,onChanges:setPeopleChanges,onNamed:(id,name)=>{setPeopleGroups(previous=>previous.map(group=>group.id===id?{...group,name}:group));setSearchRevision(value=>value+1);},onError:setPeopleMessage
  });
  const refreshPeople=peopleWork.refresh;
  // The open person view lists the photos from before the change.
  const changePeople=async(action:PeopleAction)=>{await peopleWork.change(action);setPersonFilter(null);};
  const aiIndex=useAiIndex({workspace:activeWorkspace,enabled:aiOptIn,device:aiDevice,snapshot:result,desktop:isDesktop,deferReports:view==="editor"&&!selected,onProgress:()=>{setSearchRevision(value=>value+1);if(view==="people")void refreshPeople();}});
  const indexPeopleWorkspace=()=>peopleWork.refreshAfter(()=>aiIndex.retry());
  useEffect(()=>{if(view==="people"&&aiOptIn&&roots.length)void refreshPeople()},[view,activeWorkspace,aiOptIn]);
  const syncFolders = async (paths: string[],restore=false) => {
    if (!isDesktop || !paths.length || syncRunning.current===syncGeneration.current) return;
    const generation=syncGeneration.current;
    syncRunning.current=generation;
    duplicateTask.reset();similarTask.reset();healthTask.reset();
    setBusy(true); setError("");
    try {
      const scans = await Promise.allSettled(paths.map(async path=>{
        const response=restore?{scan:await invoke<ScanResult>("saved_library",{root:path}),changes:{added:0,updated:0,unchanged:0,removed:0,incomplete:false}}:await invoke<{scan:ScanResult;changes:{added:number;updated:number;unchanged:number;removed:number;incomplete:boolean}}>("scan_indexed_with_changes",{root:path});
        const data=response.scan;
        return {...data,libraryRoot:path,changes:response.changes,photos:data.photos.map(photo=>({...photo,libraryRoot:path}))};
      }));
      const success=scans.filter(s=>s.status==="fulfilled");
      const failures=scans.filter((s):s is PromiseRejectedResult=>s.status==="rejected");
      if (!success.length) throw Error(failures.map(x=>String(x.reason)).join("; "));
      const merged=new Map<string,Photo>();
      const retainedRoots=new Set(paths.filter((_,index)=>scans[index].status==="rejected"));
      for(const scan of success)if(scan.value.incomplete)retainedRoots.add(scan.value.libraryRoot);
      for(const photo of result?.photos||[])if(retainedRoots.has(photo.libraryRoot||root))merged.set(photo.path,photo);
      for(const scan of success)for(const photo of scan.value.photos)merged.set(photo.path,photo);
      if(generation!==syncGeneration.current)return;
      setResult({photos:[...merged.values()],scanned_files:success.reduce((n,s)=>n+s.value.scanned_files,0),truncated:success.some(s=>s.value.truncated),incomplete:failures.length>0||success.some(s=>s.value.incomplete),errors:success.flatMap(s=>s.value.errors||[])});
      setSelection(current=>current.every(path=>merged.has(path))?current:current.filter(path=>merged.has(path)));
      const scanErrors=[...failures.map(x=>String(x.reason)),...success.flatMap(s=>s.value.errors||[])];
      if(scanErrors.length)setError(scanErrors.slice(0,10).join("; "));
      if(!restore)setSyncChanges(success.reduce<{added:number;updated:number;unchanged:number;removed:number;incomplete:boolean}>((summary,entry)=>({added:summary.added+entry.value.changes.added,updated:summary.updated+entry.value.changes.updated,unchanged:summary.unchanged+entry.value.changes.unchanged,removed:summary.removed+entry.value.changes.removed,incomplete:summary.incomplete||entry.value.changes.incomplete}),{added:0,updated:0,unchanged:0,removed:0,incomplete:false}));else setSyncChanges(null);
      if(!restore)setLastSync(new Date().toLocaleString());duplicateTask.reset();similarTask.reset();
    } catch(e){if(generation===syncGeneration.current)setError(String(e))}finally{if(syncRunning.current===generation)syncRunning.current=null;if(generation===syncGeneration.current)setBusy(false)}
  };
  const chooseFolder = async () => {
    if (!isDesktop) { setError("Folders must be selected in the Windows app."); return; }
    try {
      const path=await open({directory:true,multiple:false,title:"Add local media folder"});
      if(typeof path!=="string")return;
      const id=activeWorkspace||crypto.randomUUID();
      const current=workspaces.find(w=>w.id===id);
      const nextRoots=[...new Set([...(current?.roots?.length?current.roots:current?.root?[current.root]:[]),path])];
      setWorkspaces(old=>old.some(w=>w.id===id)?old.map(w=>w.id===id?{...w,root:nextRoots[0],roots:nextRoots}:w):[...old,{id,name:`Workspace ${old.length+1}`,root:path,roots:nextRoots}]);
      syncGeneration.current+=1;
      setActiveWorkspace(id);setRoot(nextRoots[0]);setSelection([]);setSelected(null);setFolderFilter(null);setSelectedTag("");
      await syncFolders(nextRoots);
    }catch(e){setError(String(e))}
  };
  const activateWorkspace=async(item:Workspace)=>{
    syncGeneration.current+=1;
    healthTask.reset();
    aiCancelRequested.current=true;aiEpoch.current+=1;
    setEditorInitial(null);setEditorError("");setView("library");setActiveWorkspace(item.id);setRoot(item.root);setSelection([]);setSelected(null);setResult(null);setPeopleGroups([]);setPeopleChanges([]);setPeopleStatus(null);
    clearLibraryFilters();setMapMediaFilter("all");setMapYearFilter("all");
    duplicateTask.reset();similarTask.reset();setLastSync("");setSyncChanges(null);setError("");setTagMessage("");setPeopleMessage("");
    const folders=workspaceFolders(item);
    if(folders.length)await syncFolders(folders,true);else setBusy(false);
  };
  const openWorkspace=async(id:string)=>{
    const item=workspaces.find(w=>w.id===id);if(item)await activateWorkspace(item);
  };
  function createWorkspace(name?:string){
    if(!name){setForm("workspace");return;}
    const item:Workspace={id:crypto.randomUUID(),name:name.trim(),root:"",roots:[]};
    setWorkspaces(old=>[...old,item]);setView("library");void activateWorkspace(item);
  };
  const restoredLibrary=useRef(false);
  useEffect(()=>{
    if(restoredLibrary.current)return;
    restoredLibrary.current=true;
    const saved=initialWorkspace(workspaces,activeWorkspace);
    if(saved)void openWorkspace(saved.id);
  },[]);
  function removeLibraryFolder(path:string){
    const remaining=roots.filter(folder=>folder!==path);
    syncGeneration.current+=1;
    aiCancelRequested.current=true;aiEpoch.current+=1;
    setLastSync("");setSyncChanges(null);setError("");
    setWorkspaces(old=>old.map(item=>item.id===activeWorkspace?{...item,root:remaining[0]||"",roots:remaining}:item));
    setRoot(remaining[0]||"");setResult(null);setSelection([]);setSelected(null);setFolderFilter(null);setSelectedTag("");setCollectionFilter("");setPersonFilter(null);setSelectedSmartRule("");setPeopleGroups([]);setPeopleChanges([]);setPeopleStatus(null);duplicateTask.reset();similarTask.reset();
    if(remaining.length)void syncFolders(remaining,true);else setBusy(false);
  }
  useEffect(()=>{
    if(view!=="map"||!result){setGeoPoints(current=>current.length?[]:current);setGeoBusy(false);return;}
    let active=true;
    setGeoBusy(true);
    void readMetadataBatches((result.photos).filter(photo=>["jpg","jpeg","tif","tiff","heic","heif","mov","mp4"].includes(photo.extension)),root,1000,
      (parent,paths)=>invoke<PhotoLocation[]>("gps_for_photos",{root:parent,paths}),()=>active)
      .then(({values,errors})=>{
        if(!active)return;
        setGeoPoints(values);
        if(errors.length)setError(`Some map locations could not be loaded: ${errors.join("; ")}`);
      }).finally(()=>{if(active)setGeoBusy(false)});
    return ()=>{active=false};
  },[root,result,view]);
  const library=useMemo(()=>indexLibrary(result?.photos??[],photoTime),[result]);
  const {byPath,bytes}=library;
  const {paths:selectedPathsSet,bytes:selectedBytes}=useMemo(()=>summarizeSelection(byPath,selection),[byPath,selection]);
  const mapMedia=useMemo(()=>{
    const videos=new Set(["mov","mp4","m4v"]);
    return geoPoints.filter(point=>{
      const photo=byPath.get(point.path);
      if(!photo)return false;
      const isVideo=videos.has(photo.extension.toLowerCase());
      if(mapMediaFilter==="photo"&&isVideo)return false;
      if(mapMediaFilter==="video"&&!isVideo)return false;
      return mapYearFilter==="all"||String(photoDate(photo).getFullYear())===mapYearFilter;
    });
  },[geoPoints,byPath,mapMediaFilter,mapYearFilter]);
  const mapYears=useMemo(()=>mapCaptureYears(result?.photos||[],geoPoints,photo=>photoDate(photo).getFullYear()),[result,geoPoints]);
  const folders=useMemo(()=>libraryFolderChoices(result?.photos||[],root),[result,root]);
  // Prefer Apple's shared Live Photo content identifier when available.
  // Exporters sometimes strip it, so unmatched files retain the conservative
  // same-folder + same-stem fallback. Source files remain separate and read-only.
  const livePhotoPairing=useMemo(()=>{
    const photos=result?.photos||[];
    const matches=new Map<string,Photo>();
    const usedVideos=new Set<string>();
    const byAssetId=new Map<string,{images:Photo[];videos:Photo[]}>();

    for(const photo of photos){
      const extension=photo.extension.toLowerCase();
      if(!["mov","mp4","m4v","heic","heif","jpg","jpeg"].includes(extension))continue;
      const assetId=photo.live_asset_id?.trim();
      if(!assetId)continue;
      const group=byAssetId.get(assetId)||{images:[],videos:[]};
      if(["mov","mp4","m4v"].includes(extension))group.videos.push(photo);
      else group.images.push(photo);
      byAssetId.set(assetId,group);
    }

    let metadataPairs=0;
    for(const group of byAssetId.values()){
      if(group.images.length!==1||group.videos.length!==1)continue;
      matches.set(group.images[0].path,group.videos[0]);
      usedVideos.add(group.videos[0].path);
      metadataPairs+=1;
    }

    if(!photos.some(photo=>photo.extension.toLowerCase()==="mov"&&!usedVideos.has(photo.path)))return {matches,metadataPairs,fallbackPairs:0};
    const byStem=new Map<string,{images:Photo[];videos:Photo[]}>();
    for(const photo of photos){
      if(matches.has(photo.path)||usedVideos.has(photo.path))continue;
      const extension=photo.extension.toLowerCase();
      if(!["mov","heic","heif","jpg","jpeg"].includes(extension))continue;
      const normalized=photo.path.toLowerCase().replace(/\\/g,"/");
      const stem=normalized.slice(0,normalized.lastIndexOf("."));
      const group=byStem.get(stem)||{images:[],videos:[]};
      if(extension==="mov")group.videos.push(photo);
      else group.images.push(photo);
      byStem.set(stem,group);
    }

    let fallbackPairs=0;
    for(const group of byStem.values()){
      if(group.images.length!==1||group.videos.length!==1)continue;
      matches.set(group.images[0].path,group.videos[0]);
      usedVideos.add(group.videos[0].path);
      fallbackPairs+=1;
    }
    return {matches,metadataPairs,fallbackPairs};
  },[result]);
  const liveVideoByImage=livePhotoPairing.matches;
  const discovery=useUnifiedSearch({photos:result?.photos,root,workspace:activeWorkspace,query,tags:managedTags,ratings:photoRatings,aiEnabled:aiOptIn,desktop:isDesktop,device:aiDevice,indexing:false,refresh:searchRevision,livePairs:liveVideoByImage});
  const hiddenLiveVideos=useMemo(()=>new Set([...liveVideoByImage.values()].map(video=>video.path)),[liveVideoByImage]);
  const livePhotoPairs=liveVideoByImage.size;
  const onThisDayMemories=useMemo(()=>{
    if(view!=="memories")return [];
    const today=new Date();
    const groups=new Map<number,Photo[]>();
    for(const photo of result?.photos||[]){
      const date=photoDate(photo);
      if(date.getFullYear()>=today.getFullYear())continue;
      if(date.getMonth()!==today.getMonth()||date.getDate()!==today.getDate())continue;
      const items=groups.get(date.getFullYear())||[];
      items.push(photo);
      groups.set(date.getFullYear(),items);
    }
    return [...groups.entries()]
      .sort((a,b)=>b[0]-a[0])
      .map(([year,photos])=>({year,photos:photos.sort((a,b)=>photoTime(b)-photoTime(a))}));
  },[result,view]);
  const memoryYears=useMemo(()=>{
    if(view!=="memories")return [];
    const counts=new Map<number,{count:number;exif:number;quicktime:number;fallback:number}>();
    for(const photo of result?.photos||[]){
      const year=photoDate(photo).getFullYear();
      const current=counts.get(year)||{count:0,exif:0,quicktime:0,fallback:0};
      current.count+=1;
      const source=photoDateSource(photo);
      if(source==="EXIF metadata")current.exif+=1;
      else if(source==="QuickTime metadata")current.quicktime+=1;
      else current.fallback+=1;
      counts.set(year,current);
    }
    return [...counts.entries()]
      .sort((a,b)=>b[0]-a[0])
      .map(([year,summary])=>({year,...summary}));
  },[result,view]);
  const tagBranches=useMemo(()=>{
    if(view!=="tags")return [];
    const pathsByBranch=new Map<string,Set<string>>();
    for(const [path,tags] of Object.entries(managedTags)){
      for(const rawTag of tags){
        const parts=rawTag.split("/").map(part=>part.trim()).filter(Boolean);
        for(let depth=1;depth<=parts.length;depth++){
          const branch=parts.slice(0,depth).join("/");
          const paths=pathsByBranch.get(branch)||new Set<string>();
          paths.add(path);
          pathsByBranch.set(branch,paths);
        }
      }
    }
    return [...pathsByBranch.entries()]
      .map(([tag,paths])=>({tag,count:paths.size,depth:tag.split("/").length}))
      .sort((a,b)=>a.tag.localeCompare(b.tag));
  },[managedTags,view]);
  const currentCollection=collections.find(c=>c.id===collectionFilter&&c.workspaceId===activeWorkspace);
  const workspaceCollections=collections.filter(c=>c.workspaceId===activeWorkspace);
  const renaming=typeof form==="object"?collections.find(c=>c.id===form?.rename):undefined;
  useEffect(()=>setCollectionMessage(""),[activeWorkspace,view,collectionFilter]);
  const items=(count:number)=>`${count.toLocaleString()} item${count===1?"":"s"}`;
  const files=(count:number)=>`${count.toLocaleString()} file${count===1?"":"s"}`;
  function createCollection(name:string){
    setCollections(old=>[...old,{id:crypto.randomUUID(),workspaceId:activeWorkspace,name,paths:[...selection]}]);
    setCollectionMessage(`Created "${name}" with ${files(selection.length)}.`);
  }
  function addToCollection(id:string){
    const target=workspaceCollections.find(c=>c.id===id);
    if(!target)throw Error("This collection is no longer available. Choose another one.");
    const known=new Set(target.paths),added=selection.filter(path=>!known.has(path)),already=selection.length-added.length;
    if(added.length)setCollections(old=>old.map(c=>c.id===id?{...c,paths:[...c.paths,...added]}:c));
    setCollectionMessage(added.length?`Added ${files(added.length)} to "${target.name}".${already?` ${files(already)} already there.`:""}`:`Nothing to add. "${target.name}" already has the selected files.`);
  }
  function removeFromCollection(){
    if(!currentCollection)return;
    const chosen=new Set(selection),kept=currentCollection.paths.filter(path=>!chosen.has(path)),removed=currentCollection.paths.length-kept.length;
    setCollections(old=>old.map(c=>c.id===currentCollection.id?{...c,paths:kept}:c));setSelection([]);
    setCollectionMessage(`Removed ${files(removed)} from "${currentCollection.name}". Your photos and videos stay where they are.`);
  }
  const collectionPaths=useMemo(()=>currentCollection?new Set(currentCollection.paths):null,[currentCollection]);
  const timelineMonths=useMemo(()=>view==="timeline"?
    [...new Set((result?.photos??[]).map(photoMonthKey))].sort().reverse():[],[view,result]);
  const visible = useMemo(() => {
    const today=new Date();
    const rule=smartRules.find(item=>item.id===selectedSmartRule && item.workspaceId===activeWorkspace);
    const checkDate=smartFilter==="recent"||smartFilter==="thisDay"||smartFilter==="thisMonth"||memoryYear!==null;
    const {time}=library;
    const photos = result?.photos.filter(p => {
      const mediaDate = checkDate ? new Date(time(p)) : today;
      const smartMatch = smartFilter === "" ||
        (smartFilter === "recent" && time(p) >= today.getTime() - 30 * 86400000) ||
        (smartFilter === "thisDay" && mediaDate.getMonth() === today.getMonth() && mediaDate.getDate() === today.getDate() && mediaDate.getFullYear() < today.getFullYear()) ||
        (smartFilter === "large" && p.bytes >= 50 * 1024 * 1024) ||
        (smartFilter === "unrated" && !(photoRatings[p.path] > 0)) ||
        (smartFilter === "thisMonth" && mediaDate.getMonth() === today.getMonth() && mediaDate.getFullYear() < today.getFullYear());
      const video = ["mov","mp4","m4v","avi","mkv","webm"].includes(p.extension);
      const ruleMatch=!rule || ((rule.type==="all" || (rule.type==="video" ? video : !video)) && (photoRatings[p.path]||0)>=rule.minRating && p.bytes>=rule.minMB*1024*1024);
      const timelineMatch=!timelineMonth || photoMonthKey(p)===timelineMonth;
      const memoryYearMatch=memoryYear===null || mediaDate.getFullYear()===memoryYear;
      const tagMatch=!selectedTag || (managedTags[p.path]||[]).some(tag=>tag===selectedTag||tag.startsWith(selectedTag+"/"));
      return smartMatch && ruleMatch && timelineMatch && memoryYearMatch && tagMatch &&
        (mediaType === "video" || !hiddenLiveVideos.has(p.path)) &&
        (!discovery.showingMatches||!!discovery.match(p)) &&
        (organizeFilter === "all" || (organizeFilter === "favorites" ? photoRatings[p.path] === 5 : (photoRatings[p.path] || 0) > 0)) &&
        matchesLibraryFolder(p,root,folderFilter) &&
        (!collectionPaths || collectionPaths.has(p.path)) &&
        (!personFilter || personFilter.paths.has(p.path)) &&
        (mediaType === "all" || (mediaType === "video" ? video : !video));
    }) || [];
    return photos.sort((a,b) => {
      switch (sortBy) {
        case "relevance": return discovery.showingMatches?(discovery.match(b)?.score||0)-(discovery.match(a)?.score||0)||a.path.localeCompare(b.path):time(b)-time(a)||a.path.localeCompare(b.path);
        case "name": return a.name.localeCompare(b.name) || a.path.localeCompare(b.path);
        case "newest": return time(b) - time(a) || a.path.localeCompare(b.path);
        case "oldest": return time(a) - time(b) || a.path.localeCompare(b.path);
        case "largest": return b.bytes - a.bytes || a.path.localeCompare(b.path);
        case "smallest": return a.bytes - b.bytes || a.path.localeCompare(b.path);
      }
    });
  }, [result, library, root, discovery.showingMatches, discovery.results, sortBy, folderFilter, mediaType, smartFilter, smartRules, selectedSmartRule, activeWorkspace, organizeFilter, photoRatings, collectionPaths, personFilter, hiddenLiveVideos, timelineMonth, memoryYear, selectedTag, managedTags]);
  // A photo opened from People or a map spot continues through the photos of that person or spot.
  const viewerItems=useMemo(()=>viewerPaths&&selected&&viewerPaths.includes(selected.path)?viewerPaths.flatMap(path=>byPath.get(path)||[]):visible,[viewerPaths,selected,byPath,visible]);
  const selectedIndex=useMemo(()=>selected?viewerItems.findIndex(photo=>photo.path===selected.path):-1,[selected,viewerItems]);
  // Rating a photo can remove it from the open view ("Media not yet rated").
  // Previous and Next then continue from the place it had.
  const viewerPlace=useRef({path:"",index:-1});
  if(!selected)viewerPlace.current={path:"",index:-1};
  else if(selectedIndex>=0)viewerPlace.current={path:selected.path,index:selectedIndex};
  const leftPlace=selected&&selectedIndex<0&&viewerPlace.current.path===selected.path?viewerPlace.current.index:-1;
  const previousPhoto=viewerItems[(selectedIndex>=0?selectedIndex:leftPlace)-1];
  const nextPhoto=selectedIndex>=0?viewerItems[selectedIndex+1]:viewerItems[leftPlace];
  const browseKey=JSON.stringify([activeWorkspace,root,query.trim(),sortBy,photoView,tileSize,folderFilter,collectionFilter,personFilter?.id,mediaType,organizeFilter,smartFilter,selectedSmartRule,timelineMonth,memoryYear,selectedTag]);
  // Opening a view or removing a row can remove the control that had focus.
  // Continue from the page title instead of leaving keyboard users nowhere.
  useLayoutEffect(()=>{
    if(document.activeElement!==document.body||!lastFocus.current||lastFocus.current.isConnected)return;
    lastFocus.current=null;mainPane.current?.querySelector<HTMLElement>("h1")?.focus({preventScroll:true});
  },[view,browseKey,roots,collections,smartRules]);
  const gridGap = 14;
  const columns = Math.max(1, Math.floor((gridWidth - 48 + gridGap) / (tileSize + gridGap)));
  const rowHeight = Math.max(tileSize, (gridWidth - 48) / columns - gridGap) + TILE_CAPTION_HEIGHT + TILE_ROW_GAP;
  const rowCount = Math.ceil(visible.length / columns);
  const {start:windowStart,end:windowEnd}=virtualRows(rowCount,rowHeight,scrollTop,gridHeight,2,6);
  const listRowHeight = 64;
  const {start:listStart,end:listEnd}=virtualRows(visible.length,listRowHeight,scrollTop,gridHeight,3,8);
  const filtered=!!(query.trim()||folderFilter||currentCollection||personFilter||mediaType!=="all"||organizeFilter!=="all"||smartFilter||selectedSmartRule||timelineMonth||memoryYear!==null||selectedTag);
  const handleLibraryScroll=useBrowsePosition({host:gridHost,scope:activeWorkspace,viewKey:browseKey,filtered,items:visible,
    columns:photoView==="grid"?columns:1,rowHeight:photoView==="grid"?rowHeight:listRowHeight,onPosition:setScrollTop});
  useEffect(()=>{
    if(!selected)return;
    const handle=(event:KeyboardEvent)=>{
      if(event.defaultPrevented)return;
      if(event.key==="Escape"){browsePhoto(null);return;}
      if(event.key!=="ArrowLeft"&&event.key!=="ArrowRight")return;
      if((event.target as HTMLElement)?.closest("input,select,textarea,.video-player,.video-workspace"))return;
      const next=event.key==="ArrowRight"?nextPhoto:previousPhoto;
      if(next){event.preventDefault();browsePhoto(next);}
    };
    window.addEventListener("keydown",handle);
    return ()=>window.removeEventListener("keydown",handle);
  },[selected,previousPhoto,nextPhoto]);
  const applyTags = async () => {
    if (tagWriting.current || !root || !selection.length || !tagText.trim()) return;
    const tags = uniqueTags(tagText);
    if (!tags.length) return;
    if (!window.confirm(`Add ${tags.join(", ")} to ${selection.length} selected items? Open-Photo creates new sidecars and saves proposed merges for review without replacing existing sidecars. Foreign/unknown XMP files will be skipped, and originals are never modified.`)) return;
    tagWriting.current=true;setApplying(true); setTagMessage("");
    const generation=syncGeneration.current;
    try {
      await trackProjectWork(async()=>{
        const selectedPaths=selection.map(path=>({path,libraryRoot:byPath.get(path)?.libraryRoot||root}));
        const {values:outcomes,errors:batchErrors}=await readMetadataBatches(selectedPaths,root,1000,async(parent,paths)=>[
          await invoke<{created:number;updated:number;skipped:number;review:number;errors:string[]}>("bulk_create_tags",{workspace:activeWorkspace,root:parent,paths,tags})
        ]);
        if(generation!==syncGeneration.current)return;
        const r={created:outcomes.reduce((n,x)=>n+x.created,0),updated:outcomes.reduce((n,x)=>n+x.updated,0),review:outcomes.reduce((n,x)=>n+(x.review||0),0),skipped:outcomes.reduce((n,x)=>n+x.skipped,0),errors:[...batchErrors,...outcomes.flatMap(x=>x.errors)]};
        setTagMessage(`Created ${r.created} sidecars; updated ${r.updated}; saved for review ${r.review}; skipped ${r.skipped}. ${r.errors.length ? r.errors.slice(0,3).join("; ") : ""}`);
        if(r.created+r.updated+r.review>0)setTagRefreshKey(value=>value+1);
        if(!r.errors.length){const submitted=new Set(selectedPaths.map(item=>item.path));setSelection(current=>current.length===submitted.size&&current.every(path=>submitted.has(path))?[]:current);}
        });
    } catch(e) { if(generation===syncGeneration.current)setTagMessage(String(e)); } finally {tagWriting.current=false;setApplying(false);}
  };
  const cleanupSelection=useMemo(()=>{return selection.length<=20?selection.map(path=>{const photo=byPath.get(path);return {root:photo?.libraryRoot||root,path,expected_source_version:photo?.source_version||""};}):[];},[byPath,selection,root]);
  function clearLibraryFilters(){updateSearch("");setFolderFilter(null);setCollectionFilter("");setPersonFilter(null);setMediaType("all");setOrganizeFilter("all");setSmartFilter("");setSelectedSmartRule("");setTimelineMonth("");setMemoryYear(null);setSelectedTag("");}
  /** Open one folder, collection, date or tag. Filters left from an earlier view must not hide its items. */
  function browseLibrary(choose:()=>void,newestFirst=false){clearLibraryFilters();if(newestFirst)setSortBy("newest");choose();setView("library");}
  async function openSelectedVideoEditor(){
    if(!selected)return;const photo=selected,workspaceAtStart=activeWorkspace;setEditorError("");setViewerError(null);setEditorBusy(true);
    try{const value=await workspaceProject(activeWorkspace,{type:"open_source",path:photo.path});if(editorWorkspace.current===workspaceAtStart){setEditorInitial(value);setSelected(null);setView("editor");}}
    catch(cause){
      if(editorWorkspace.current!==workspaceAtStart)return;
      if(viewedPath.current===photo.path)setViewerError({path:photo.path,title:"The editor could not open",error:String(cause)});
      else setEditorError(`${photo.name}: ${String(cause)}`);
    }
    finally{setEditorBusy(false);}
  }
  async function openSequenceEditor(){
    setEditorError("");
    if(!selection.length){setEditorInitial(null);setView("editor");return;}
    const media=(result?.photos||[]).filter(p=>selectedPathsSet.has(p.path));
    if(media.some(p=>!["mp4","mov","m4v","mkv","webm","avi","jpg","jpeg","png","bmp","tif","tiff"].includes(p.extension.toLowerCase()))){setEditorError("Timeline imports support videos plus JPEG, PNG, BMP and TIFF photos. Other image formats remain available in the photo library.");return;}
    const workspaceAtStart=activeWorkspace;setEditorBusy(true);
    try{const value=await workspaceProject(activeWorkspace,{type:"create",paths:media.map(p=>p.path)});if(editorWorkspace.current===workspaceAtStart){setEditorInitial(value);setView("editor");}}
    catch(cause){if(editorWorkspace.current===workspaceAtStart)setEditorError(String(cause));}
    finally{setEditorBusy(false);}
  }
  const fileReveal = useFileRevealMenu(activeWorkspace, JSON.stringify([libraryTaskScope, photoView, view, selected?.path, vaultOpen, busy]), isDesktop && view === "library" && !selected && !vaultOpen && !busy, isDesktop);
  const revealBindings = fileReveal.bindings;
  const selectedExtension = selected?.extension.toLowerCase() ?? "";
  const videoViewerOpen=!!selected&&(livePlaying||["mov","mp4","m4v","avi","mkv","webm"].includes(selectedExtension));
  // A viewer action (including opening Edit) should not rebuild unchanged
  // thumbnail rows behind the dialog. A changed range or hover policy still does.
  const {match,showingMatches}=discovery;
  const libraryRows=useMemo(()=>{
    if(view!=="library"||!result)return null;
    const toggleSelection = (path: string) => setSelection(old => old.includes(path) ? old.filter(p => p !== path) : [...old, path]);
    const windowPhotos = visible.slice(windowStart * columns, windowEnd * columns);
    const listPhotos = visible.slice(listStart,listEnd);
    return photoView === "grid" ? <div style={{height:rowCount*rowHeight,position:"relative"}}><div className="virtual-rows" style={{position:"absolute",top:windowStart*rowHeight,left:24,right:24,display:"grid",gridTemplateColumns:`repeat(${columns},minmax(0,1fr))`,gridAutoRows:rowHeight,gap:0}}>
                {windowPhotos.map(p=><div className="tile-cell" key={p.path}><button className={selectedPathsSet.has(p.path) ? "photo-tile is-selected" : "photo-tile"} {...revealBindings(p.libraryRoot||root,p.path)} onClick={e=>e.ctrlKey||e.metaKey ? toggleSelection(p.path):setSelected(p)}><PhotoThumb grid root={p.libraryRoot||root} photo={p} maxEdge={Math.max(360,tileSize*2)} hoverDisabled={videoViewerOpen} hoverVideoPath={["mov","mp4","m4v","avi","mkv","webm"].includes(p.extension.toLowerCase())?p.path:liveVideoByImage.get(p.path)?.path}/><span className="tile-caption"><span className="tile-name" title={p.name}>{p.name}</span><span className="tile-meta" title={showingMatches?match(p)?.reasons.map(reason=>reason.label).join(" · "):undefined}>{["mov","mp4","m4v","avi","mkv","webm"].includes(p.extension.toLowerCase())?"Video":liveVideoByImage.has(p.path)?"Live image":"Image"}{photoRatings[p.path]?` · ${photoRatings[p.path]} stars`:""}</span></span></button><input type="checkbox" aria-label={`Select ${p.name}`} checked={selectedPathsSet.has(p.path)} onChange={()=>toggleSelection(p.path)}/></div>)}
              </div></div> : <div className="virtual-list-spacer" style={{height:visible.length*listRowHeight,position:"relative"}}><div style={{position:"absolute",top:listStart*listRowHeight,left:0,right:0}}>{listPhotos.map(p=><div key={p.path} className="selectable-row"><input type="checkbox" aria-label={`Select ${p.name}`} checked={selectedPathsSet.has(p.path)} onChange={()=>toggleSelection(p.path)}/><button className="file-row" {...revealBindings(p.libraryRoot||root,p.path)} onClick={()=>setSelected(p)}><div className="file-avatar"><PhotoThumb grid root={p.libraryRoot||root} photo={p} maxEdge={96}/></div><div className="file-name"><strong>{p.name}</strong><small>{p.extension.toUpperCase()} · {formatBytes(p.bytes)}{` · ${["mov","mp4","m4v","avi","mkv","webm"].includes(p.extension.toLowerCase())?"Video":liveVideoByImage.has(p.path)?"Live image":"Image"}`}{showingMatches?` · ${match(p)?.reasons[0]?.label||"Matches filters"}`:""}</small></div><ChevronRight size={16}/></button></div>)}</div></div>;
  },[view,result,visible,windowStart,windowEnd,listStart,listEnd,columns,rowHeight,rowCount,listRowHeight,
     photoView,selectedPathsSet,root,tileSize,videoViewerOpen,liveVideoByImage,photoRatings,match,showingMatches,revealBindings]);
  // Keep the same hold across the direct viewer-to-editor handoff, until the
  // grid has unsubscribed. Otherwise up to three hidden jobs start on Edit.
  const gridCovered=videoViewerOpen||view==="editor";
  useLayoutEffect(()=>{
    if(gridCovered)return libraryPreviews.holdGrid();
  },[gridCovered]);
  // AI progress reports update the shell. Keep the editor subtree stable
  // unless its workspace, project or registered folders actually changed.
  const videoEditor=useMemo(()=><VideoSequences roots={roots} workspaceId={activeWorkspace} initial={editorInitial} onBack={backToLibrary}/>,[roots,activeWorkspace,editorInitial,backToLibrary]);
  const faceRescan = selected && selected.source_version && isDesktop && aiOptIn && peopleReady
    && (EDITABLE_IMAGE_EXTENSIONS.has(selectedExtension) || selectedExtension === "gif")
    && !isAiExcluded(selected.path, aiIndex.report?.folders)
    ? <PeoplePhotoRescan
        key={JSON.stringify([libraryTaskScope, selected.libraryRoot || root, selected.path, selected.source_version])}
        root={selected.libraryRoot || root}
        path={selected.path}
        workspaceId={activeWorkspace}
        sourceVersion={selected.source_version}
        device={aiDevice}
        onRecovered={refreshPeople}
      />
    : null;
  return <NoticeHostSetter.Provider value={setNoticeHost}><NoticeTarget.Provider value={noticeHost}><div className="app-frame"><div className="app-notices"><ProjectSaveGuard/><VideoExportPanel/><UpdateToast updater={appUpdater} onOpenSettings={()=>setView("settings")}/>
    {storageError&&<NoticeSurface><ErrorNotice title="Your latest changes could not be saved" error={storageError}><button className="secondary-button" onClick={()=>void retrySettings().then(()=>setStorageError("")).catch(e=>setStorageError(String(e)))}>Retry saving</button></ErrorNotice></NoticeSurface>}
    </div><div className="app-shell">

    <AppSidebar items={NAV} view={view==="memories"?"timeline":view} onNavigate={next=>{if(next==="editor"){setEditorInitial(null);setEditorError("");}setView(next==="timeline"?dateView.current:next);}} workspaces={workspaces} workspace={activeWorkspace} onWorkspace={id=>{void openWorkspace(id);}} onCreateWorkspace={createWorkspace} theme={theme} onTheme={setTheme} version={appUpdater.currentVersion} onVault={vaultReady?()=>setVaultOpen(true):undefined}/>{vaultOpen&&<PrivateVault key={activeWorkspace} onClose={()=>setVaultOpen(false)}/>}


    <div className="main" ref={mainPane} onFocus={event=>{lastFocus.current=event.target;}}>
      <main className={view==="editor"?"page page-editor":"page"}>
        {view === "library" && <>
          <PageHeading eyebrow="YOUR COLLECTION" title="Media library" description={<>Browse, search, sort, and edit the media in your current workspace.</>} className="library-heading" actions={<><button className="primary-button" onClick={()=>setView("folders")}><FolderOpen size={18}/>Manage folders</button></>}/>
          <p className="library-summary">{result?`${result.photos.length.toLocaleString()} media files · ${formatBytes(bytes)}`:"Add a folder to begin"}<span><ShieldCheck size={14}/> Originals protected</span></p>
          <section className="library-panel">

            {editorError&&<ErrorNotice title="The editor needs attention" error={editorError}/>}
            <div className="view-toolbar">
              <div className="view-switch" role="group" aria-label="Media view">
                <button className={photoView === "grid" ? "active" : ""} title="Icon grid" aria-label="Icon grid" aria-pressed={photoView === "grid"} onClick={()=>setPhotoView("grid")}><LayoutGrid size={18}/></button>
                <button className={photoView === "list" ? "active" : ""} title="List view" aria-label="List view" aria-pressed={photoView === "list"} onClick={()=>setPhotoView("list")}><List size={18}/></button>
              </div>
              <LibraryFilters><label className="sort-control">Rating <select aria-label="Organization filter" value={organizeFilter} onChange={e=>setOrganizeFilter(e.target.value as "all"|"favorites"|"rated")}><option value="all">All ratings</option><option value="favorites">Favorites</option><option value="rated">Rated</option></select></label><label className="sort-control">Media <select aria-label="Media type" value={mediaType} onChange={e=>setMediaType(e.target.value as "all"|"photo"|"video")}><option value="all">All media</option><option value="photo">Photos</option><option value="video">Videos</option></select></label>
              <label className="sort-control"><ArrowUpDown size={16}/><span>Sort:</span><select value={sortBy} aria-label="Sort media" onChange={e=>chooseSort(e.target.value as SortBy)}><option value="relevance" disabled={!discovery.parsed.terms.length}>Relevance</option><option value="newest">Newest first</option><option value="oldest">Oldest first</option><option value="name">Name A–Z</option><option value="largest">Largest first</option><option value="smallest">Smallest first</option></select></label></LibraryFilters><button className="secondary-button" disabled={!result||!visible.length||discovery.busy||!!discovery.parsed.error} onClick={()=>setSelection(visible.map(p=>p.path))}>Select matching</button>
<form className="search-box library-search" role="search" aria-label="Workspace media search" onSubmit={event=>{event.preventDefault();discovery.submit();}}><Search size={17}/><input aria-label="Search library" placeholder="Names, tags, people or content…" maxLength={500} value={query} onChange={e=>updateSearch(e.target.value)} disabled={!result}/>{query&&<button className="icon-button" type="button" aria-label="Clear search" title="Clear search" onClick={()=>updateSearch("")}><X size={16}/></button>}<button className="secondary-button" disabled={!result||!query.trim()||!!discovery.parsed.error} type="submit">Search</button></form>
              <button className="secondary-button" disabled={!roots.length||busy} onClick={()=>void syncFolders(roots)}>{busy?"Syncing…":"Sync"}</button>
            </div>
            {result && selection.length>0 && <div className="selection-toolbar"><span>{selection.length} selected · {formatBytes(selectedBytes)}</span><button className="secondary-button" disabled={editorBusy} onClick={()=>void openSequenceEditor()}>Create video from selection…</button><button className="secondary-button" disabled={!activeWorkspace} onClick={()=>setForm(workspaceCollections.length?"add":"collection")}>Add to collection…</button>{currentCollection&&selection.some(path=>collectionPaths?.has(path))&&<button className="secondary-button" onClick={removeFromCollection}>Remove from this collection</button>}<LibraryCleanupReview workspaceId={activeWorkspace} scope={JSON.stringify([libraryTaskScope,cleanupSelection,selection.length])} snapshot={result} disabled={busy||applying||editorBusy} selection={cleanupSelection} selectionCount={selection.length}/><button className="secondary-button" onClick={()=>setSelection([])}>Clear selection</button><TagEntry value={tagText} update={updateTagText} apply={applyTags} busy={applying}/></div>}
            {result && livePhotoPairs>0 && <p className="results-note">{livePhotoPairs} iPhone Live Photo pair{livePhotoPairs===1?"":"s"} found · {livePhotoPairing.metadataPairs} matched by Apple asset ID · {livePhotoPairing.fallbackPairs} matched by filename fallback. Original image and video files remain separate.</p>}
            {collectionMessage&&<p role="status" className="results-note">{collectionMessage}</p>}
            {tagMessage&&<div><p role="status" className="results-note">{tagMessage}</p><button className="secondary-button" onClick={()=>setView("tags")}>Review saved XMP changes</button></div>}
            {error && <ErrorNotice title="The library could not finish this action" error={error}/>}
            {!busy&&result?.truncated&&<p role="status" className="results-note">Some files are missing from this list. A folder has more files than one Sync can read. Add its subfolders as separate folders to include them.</p>}
            {fileReveal.error && <ErrorNotice title="The file location could not open" error={fileReveal.error}/>}
            {fileReveal.menu}
            {busy && <div className="empty"><div className="empty-symbol"><Images size={28}/></div><h3>Scanning your folder</h3><p>Reading file names and sizes. No photos are being changed.</p></div>}
            {!busy && !result && <div className="empty"><div className="empty-symbol"><ImageOff size={32}/></div><h3>Your library starts here</h3><p>Choose a folder containing photos or videos. Open-Photo keeps them in place and shows local previews.</p><button className="secondary-button" onClick={chooseFolder}><FolderOpen size={16}/> Add media folder</button></div>}
            {(smartFilter || selectedSmartRule) && view==="library" && <div className="selection-toolbar"><strong>Smart collection: {selectedSmartRule ? smartRules.find(rule=>rule.id===selectedSmartRule)?.name : smartFilter==="recent"?"Last 30 days":smartFilter==="thisDay"?"On this day":smartFilter==="thisMonth"?"This month in past years":smartFilter==="unrated"?"Unrated media":"Large media"}</strong><button className="secondary-button" onClick={()=>{setSmartFilter("");setSelectedSmartRule("")}}>Show all media</button></div>}
            {currentCollection && view==="library" && <div className="selection-toolbar"><strong>Collection: {currentCollection.name}</strong><button className="secondary-button" onClick={()=>setCollectionFilter("")}>Show all media</button></div>}
            {personFilter && view==="library" && <div className="selection-toolbar"><strong>Person: {personFilter.name}</strong><button className="secondary-button" onClick={()=>setPersonFilter(null)}>Show all media</button></div>}
            {timelineMonth && view==="library" && <div className="selection-toolbar"><strong>Timeline month: {new Date(Number(timelineMonth.slice(0,4)),Number(timelineMonth.slice(5,7))-1,1).toLocaleDateString(undefined,{year:"numeric",month:"long"})}</strong><button className="secondary-button" onClick={()=>setTimelineMonth("")}>Show all months</button></div>}
            {memoryYear!==null && view==="library" && <div className="selection-toolbar"><strong>Memory year: {memoryYear}</strong><button className="secondary-button" onClick={()=>setMemoryYear(null)}>Show all years</button></div>}
            {folderFilter&&view==="library"&&<div className="selection-toolbar"><strong>Folder: {folderLabel(folderFilter,roots.length>1)}</strong><span>Files directly in this folder</span><button className="secondary-button" onClick={()=>setFolderFilter(null)}>Show all folders</button></div>}
            {selectedTag && view==="library" && <div className="selection-toolbar"><strong>Tag: {selectedTag}</strong>{tagIndexBusy&&<span role="status">Refreshing tags…</span>}{tagIndexError&&<span role="alert">{tagIndexError}</span>}<button className="secondary-button" onClick={()=>setSelectedTag("")}>Show all tags</button></div>}

            {discovery.active&&<SearchStatus busy={discovery.busy} readingTags={tagIndexBusy} tagError={tagIndexError} error={discovery.parsed.error} warnings={discovery.warnings} count={visible.length}/>}
            {!busy && result && <><div className="library-grid-bar"><span>{items(visible.length)}{discovery.busy?" · Updating…":""}</span>{(sortBy==="newest"||sortBy==="oldest")&&<LibraryMonths items={visible} dateOf={photoDate} host={gridHost} scrollTop={scrollTop} rowHeight={photoView==="grid"?rowHeight:listRowHeight} columns={photoView==="grid"?columns:1}/>}              {photoView === "grid" && <div className="zoom-control"><ZoomOut size={17}/><input aria-label="Thumbnail size" type="range" min="110" max="300" step="10" value={tileSize} onChange={e=>setTileSize(Number(e.target.value))}/><ZoomIn size={17}/><span>{tileSize}px</span></div>}</div><div className={photoView === "grid" ? "photo-grid virtual-photo-grid" : "file-list"} onScroll={handleLibraryScroll} ref={setGridHost} style={photoView === "grid" ? { display:"block", padding:0, "--tile-caption-height":`${TILE_CAPTION_HEIGHT}px`, "--tile-gap-y":`${TILE_ROW_GAP}px` } as CSSProperties : undefined}>
              {libraryRows}
            </div>{visible.length === 0 && !discovery.busy && <div className="empty"><h3>{result.photos.length?"No matching media":"No saved media yet"}</h3><p>{result.photos.length?"Try another search or clear the active filters.":"Use Sync to read files in your folders."}</p>{result.photos.length>0&&<button className="secondary-button" onClick={clearLibraryFilters}>Clear filters</button>}</div>}</>}
          </section>
        </>}
        {view === "editor" && videoEditor}
        {view === "folders" && <><PageHeading eyebrow="LIBRARY ORGANIZATION" title="Folders & workspaces" description={<>Choose a workspace, manage its source folders, and review indexing status in one place.</>}/><section className="folder-management-card"><div className="sync-toolbar"><strong>{roots.length} source folder{roots.length===1?"":"s"}</strong><button className="primary-button" onClick={chooseFolder} disabled={busy}>{busy?"Scanning…":"+ Add folder"}</button><button className="secondary-button" disabled={!roots.length||busy} onClick={()=>syncFolders(roots)}>{busy?"Scanning…":"Sync now"}</button>{lastSync&&<small>Last synced: {lastSync}</small>}{syncChanges&&<small>{`Changes: +${syncChanges.added} added, ${syncChanges.updated} updated, ${syncChanges.unchanged} unchanged, ${syncChanges.removed} removed${syncChanges.incomplete?" (partial scan)":""}`}</small>}</div><LibraryFolders roots={roots} onRemove={removeLibraryFolder}/></section>{(error||analysisError)&&<ErrorNotice title="The folder action could not finish" error={error||analysisError}/>}<h2>Library cleanup</h2>{!result&&<p>Add and sync a folder to look for duplicate or similar files.</p>}{result && <div className="duplicate-bar"><button className="secondary-button" disabled={duplicateBusy||!result||!roots.length} onClick={inspectDuplicates}>Find Exact Duplicates</button><button className="secondary-button" disabled={duplicateBusy||!result||!roots.length} onClick={inspectSimilar}>Find Similar Photos</button>{duplicateBusy&&<span role="status">Analyzing local files…</span>}{duplicateTask.value?.length===0&&<span role="status">No identical files found.</span>}{similarTask.value?.length===0&&<span role="status">No visually similar photos found.</span>}{duplicates.length>0&&<span>{duplicates.length} identical-file groups</span>}{similarGroups.length>0&&<span>{similarGroups.length} visually similar groups</span>}{[...duplicates.map(group=>({paths:group.paths,label:"Identical files"})),...similarGroups.map(group=>({paths:group.paths,label:"Visually similar photos"}))].map((group,i)=><div className="duplicate-group" key={i}><strong>{group.label} · {group.paths.length} files</strong><p>Inspect each candidate and optionally mark one to keep. This review never deletes or moves a file.</p>{group.paths.map(path=><div key={path} className="collection-row"><small className="break-anywhere">{duplicateReview[group.paths.join("|")]===path?"✓ Preferred copy · ":""}{path}</small><button className="secondary-button" aria-description={path} onClick={()=>{const candidate=byPath.get(path);if(candidate)setSelected(candidate);else setError("This file is not in the current library view.")}}>Preview</button><button className="secondary-button" aria-description={path} aria-pressed={duplicateReview[group.paths.join("|")]===path} onClick={()=>toggleKeep(group.paths.join("|"),path)}>Mark to keep</button></div>)}</div>)}</div>}<div className="browse-heading"><h2>Browse folders</h2><BrowseView label="Folder view" value={folderView} onChange={setFolderView}/></div><p>Choose a folder to show its files directly. Nested folders are listed separately; no files are moved.</p><div className={`folder-list browse-items ${folderView}`}>{folders.map(folder=><button key={folderIdentity(folder)} className="folder-item" title={folder.root+(folder.directory?"/"+folder.directory:"")} onClick={()=>browseLibrary(()=>setFolderFilter(folder))}><FolderOpen size={20}/>{folderLabel(folder,roots.length>1)}<ChevronRight size={16}/></button>)}{folders.length===0&&<p>Open a workspace folder to browse its subfolders.</p>}</div></>}
        {view === "map" && <><PageHeading eyebrow="PHOTO LOCATIONS" title="Map" description={<>Zoom and explore GPS-tagged photos and videos from your current workspace. Select a marker to preview its media. Previous and Next move through everything at that spot.</>}/>{error&&<div role="alert" className="error">{error}</div>}{geoBusy?<div className="results-note" role="status">Reading embedded GPS locations…</div>:<div className="results-note">{geoPoints.length} media location{geoPoints.length===1?"":"s"} found · JPEG/TIFF/HEIC and MOV/MP4 GPS metadata is supported where present.</div>}{root&&result&&!geoBusy&&geoPoints.length>0&&<div className="map-filter-bar" aria-label="Map filters" style={{display:"flex",gap:12,flexWrap:"wrap",marginBottom:12}}><label>Media <select aria-label="Map media type" value={mapMediaFilter} onChange={event=>setMapMediaFilter(event.target.value as "all"|"photo"|"video")}><option value="all">All media</option><option value="photo">Photos</option><option value="video">Videos</option></select></label><label>Capture year <select aria-label="Map capture year" value={mapYearFilter} onChange={event=>setMapYearFilter(event.target.value)}><option value="all">All years</option>{mapYears.map(year=><option key={year} value={year}>{year}</option>)}</select></label><span role="status">{mapMedia.length} matching location{mapMedia.length===1?"":"s"}</span></div>}{root&&result&&!geoBusy&&mapMedia.length>0?<PhotoMap points={mapMedia} onChoose={(path,paths)=>{const photo=byPath.get(path);if(photo){setViewerPaths(paths||null);setSelected(photo);}}}/>:<div className="placeholder-panel"><div className="empty-symbol"><MapPin size={30}/></div><h2>{root&&result?(geoBusy?"Finding media locations…":geoPoints.length?"No locations match your filters":"No GPS locations found"):"No map data yet"}</h2><p>{root&&result?"Only media with embedded GPS coordinates appears on the map. Some files may not contain location metadata.":"Open a workspace and scan a media folder to discover GPS-tagged photos and videos."}</p></div>}</>}
        {view === "collections" && <PageHeading eyebrow="VIRTUAL ORGANIZATION" title="Collections" description={<>Group and filter media without moving or duplicating the original files.</>} actions={<BrowseView label="Collection view" value={collectionView} onChange={setCollectionView}/>}/>}
        {view === "collections" && <><h2>Smart collections</h2><p>Dynamic, read-only views prefer embedded capture dates when available and fall back to file modified dates. Nothing is moved or duplicated.</p><div className={`folder-list browse-items ${collectionView}`}>{([{id:"recent",name:"Captured in the last 30 days"},{id:"thisDay",name:"On this day in previous years"},{id:"large",name:"Large media (50 MB or more)"},{id:"unrated",name:"Media not yet rated"},{id:"thisMonth",name:"This month in previous years"}] as const).map(item=><button className="folder-item" key={item.id} onClick={()=>browseLibrary(()=>setSmartFilter(item.id))}><Images size={18}/>{item.name}<ChevronRight size={16}/></button>)}</div></>}
        {view === "collections" && <><h2>Your rules</h2><p>Create a reusable, read-only filter. Each rule belongs to this workspace.</p><button className="secondary-button" disabled={!activeWorkspace} onClick={()=>setForm("smart")}>Create smart collection</button><div className={`folder-list browse-items ${collectionView}`}>{smartRules.filter(rule=>rule.workspaceId===activeWorkspace).map(rule=><div key={rule.id} className="collection-row"><button className="folder-item" onClick={()=>browseLibrary(()=>setSelectedSmartRule(rule.id))}><Images size={18}/>{rule.name} · {rule.type} · {rule.minRating}+ stars · {rule.minMB}+ MB</button><button className="destructive-button" title="Remove this smart collection rule" aria-description={`Remove the rule ${rule.name}`} onClick={()=>{if(!window.confirm(`Remove the rule "${rule.name}"? Your photos and videos stay where they are.`))return;setSmartRules(old=>old.filter(item=>item.id!==rule.id));if(selectedSmartRule===rule.id)setSelectedSmartRule("")}}>Remove</button></div>)}{!smartRules.some(rule=>rule.workspaceId===activeWorkspace)&&<p>{activeWorkspace?"No rules yet.":"Create a workspace before adding rules."}</p>}</div></>}
        {view === "collections" && <><h2>Manual collections</h2><p>Save a reusable group from the media you select in Media library. Add more later with Add to collection.</p><button className="primary-button" disabled={!activeWorkspace} onClick={()=>setForm("collection")}>Create collection {selection.length? `with ${selection.length} selected` : ""}</button><div className={`folder-list browse-items ${collectionView}`}>{collections.filter(c=>c.workspaceId===activeWorkspace).map(c=><div key={c.id} className="collection-row"><button className="folder-item" onClick={()=>browseLibrary(()=>setCollectionFilter(c.id))}><Images size={18}/>{c.name} · {items(c.paths.length)}</button><button className="secondary-button" aria-description={`Rename the collection ${c.name}`} onClick={()=>setForm({rename:c.id})}>Rename</button><button className="destructive-button" title={`Remove ${c.name} without deleting media`} onClick={()=>{if(window.confirm(`Remove the collection "${c.name}"? Its list of ${items(c.paths.length)} cannot be restored. Your photos and videos stay where they are.`))setCollections(old=>old.filter(x=>x.id!==c.id));}}>Remove</button></div>)}{!collections.some(c=>c.workspaceId===activeWorkspace)&&<p>{activeWorkspace?"No manual collections yet. Select media in Library, then create one here.":"Create a workspace before adding collections."}</p>}</div></>}
        {(view === "timeline" || view === "memories") && <PageHeading eyebrow={view==="memories"?"ON THIS DAY":"BY CAPTURE DATE"} title="By date" description={view==="memories"?<>Revisit photos and videos captured on {new Date().toLocaleDateString(undefined,{month:"long",day:"numeric"})} in previous years. Embedded EXIF and QuickTime dates are preferred, with file modified time used only as a fallback.</>:<>Select a month to open only media from that capture month. EXIF still-image dates and QuickTime MOV/MP4/M4V dates are preferred; file modified time is the fallback.</>} actions={<div className="view-switch browse-view date-view" role="group" aria-label="Date view">{([["timeline","Months",CalendarDays],["memories","Memories",Heart]] as const).map(([id,label,Icon])=><button key={id} aria-pressed={view===id} className={view===id?"active":""} onClick={()=>setView(id)}><Icon size={16}/> {label}</button>)}</div>}/>}
        {view === "timeline" && <><div className="folder-list">{timelineMonths.map(monthKey=>{const [year,month]=monthKey.split("-").map(Number);const label=new Date(year,month-1,1).toLocaleDateString(undefined,{year:"numeric",month:"long"});return <button className="folder-item" key={monthKey} onClick={()=>browseLibrary(()=>setTimelineMonth(monthKey),true)}>{label}</button>})}{timelineMonths.length===0&&<p role="status">{busy?"Reading your library…":"No dates to show yet. Add a folder and sync it to browse by month."}</p>}</div></>}
        {view === "memories" && <><div className="selection-toolbar"><strong>{onThisDayMemories.reduce((count,group)=>count+group.photos.length,0)} memories across {onThisDayMemories.length} past years</strong><button className="primary-button" disabled={!onThisDayMemories.length} onClick={()=>browseLibrary(()=>setSmartFilter("thisDay"),true)}>Open all On This Day</button><button className="secondary-button" onClick={()=>browseLibrary(()=>setSmartFilter("thisMonth"),true)}>This month in past years</button></div>{onThisDayMemories.length===0?<div className="placeholder-panel"><div className="empty-symbol"><Images size={30}/></div><h2>No memories for today yet</h2><p>Open-Photo will show past-year matches here when your indexed library contains media captured on today’s month and day.</p></div>:<div className="folder-list">{onThisDayMemories.map(group=><div className="settings-card" key={group.year}><div><h2>{new Date().getFullYear()-group.year} years ago · {group.year}</h2><p>{group.photos.length} item{group.photos.length===1?"":"s"} from this day.</p><button className="secondary-button" onClick={()=>browseLibrary(()=>setMemoryYear(group.year),true)}>Browse all media from {group.year}</button></div><div className="folder-list">{group.photos.slice(0,12).map(photo=><button className="folder-item" key={photo.path} onClick={()=>setSelected(photo)}><Images size={18}/>{photo.name} · {photoDate(photo).toLocaleTimeString(undefined,{hour:"numeric",minute:"2-digit"})}</button>)}</div>{group.photos.length>12&&<small>Showing the first 12 of {group.photos.length} memories from {group.year}.</small>}</div>)}</div>}<h2>All years</h2><p>Jump into any capture year in the current workspace, even when there are no On This Day matches.</p><div className="folder-list">{memoryYears.map(item=><button className="folder-item" key={item.year} onClick={()=>browseLibrary(()=>setMemoryYear(item.year),true)}><Images size={18}/><span>{item.year} · {item.count.toLocaleString()} item{item.count===1?"":"s"}<small>{item.exif.toLocaleString()} EXIF · {item.quicktime.toLocaleString()} QuickTime · {item.fallback.toLocaleString()} modified fallback</small></span><ChevronRight size={16}/></button>)}{memoryYears.length===0&&<p>Open a workspace and scan media to browse memories by year.</p>}</div></>}
        {view === "people" && <PeopleView aiOptIn={aiOptIn} ready={peopleReady} status={peopleStatus} busy={!!aiIndex.report?.running} hasLibrary={!!result} message={peopleMessage} groups={peopleGroups.map(group=>({...group,members:group.members.filter(member=>!isAiExcluded(member.path,aiIndex.report?.folders))})).filter(group=>group.members.length>0)} names={peopleNames} changes={peopleChanges} onChange={changePeople} onOpenSettings={()=>setView("settings")} onIndex={()=>void indexPeopleWorkspace()} onRefresh={()=>void refreshPeople()} onName={peopleWork.name} onShowPhotos={(id,name,paths)=>browseLibrary(()=>setPersonFilter({id,name,paths:new Set(paths)}))} onOpenPhoto={(path,paths)=>{const candidate=byPath.get(path);if(candidate){setViewerPaths(paths);setSelected(candidate);}}}/>}
        {view === "tags" && <><PageHeading eyebrow="PORTABLE METADATA" title="Tags" description={<>Browse keywords stored in Open-Photo-managed XMP sidecars. Use / to build hierarchy, for example People/Family/Marc or Places/Florida/Tampa.</>}/><XmpRecovery key={activeWorkspace} workspace={activeWorkspace} refresh={tagRefreshKey} onChanged={()=>setTagRefreshKey(value=>value+1)}/>{tagIndexBusy&&<div className="results-note" role="status">Reading managed XMP sidecars…</div>}{tagIndexError&&<div role="alert" className="error">{tagIndexError}</div>}<div className="selection-toolbar"><strong>{tagBranches.length} tag branch{tagBranches.length===1?"":"es"}</strong><button className="secondary-button" disabled={!result||tagIndexBusy} onClick={()=>setTagRefreshKey(value=>value+1)}>Refresh tags</button></div><div className="folder-list">{tagBranches.map(item=><button className="folder-item" key={item.tag} style={{paddingLeft:Math.min(48,12+(item.depth-1)*18)}} onClick={()=>browseLibrary(()=>setSelectedTag(item.tag))}><Tags size={18}/><span>{item.tag.split("/").at(-1)}<small>{item.tag} · {item.count} item{item.count===1?"":"s"}</small></span><ChevronRight size={16}/></button>)}{!tagIndexBusy&&tagBranches.length===0&&<div className="placeholder-panel"><div className="empty-symbol"><Tags size={30}/></div><h2>No Open-Photo tags yet</h2><p>Select media in the Library and use Add / merge XMP tags. Hierarchical tags use / between levels.</p></div>}</div></>}
        {view === "settings" && <div className="settings-view"><PageHeading eyebrow="PREFERENCES" title="Settings" description={<>Manage appearance, local AI, backups, updates, and library health.</>}/><div className="settings-card"><div><h2>Accent color</h2><p>Choose the app accent used for selected items, buttons, focus states, and highlights.</p></div><div className="accent-picker" role="group" aria-label="Accent color">{ACCENTS.map(item=><button key={item.id} className={accent===item.id?"accent-swatch selected":"accent-swatch"} aria-label={item.label+" accent"} aria-pressed={accent===item.id} title={item.label} onClick={()=>setAccent(item.id)}><span style={{background:item.color}}/><small>{item.label}</small></button>)}</div></div><UpdateSettingsCard updater={appUpdater}/><div className="settings-card"><div><h2>Library metadata backup</h2><p>Save ratings, collections, workspace settings, and saved person names to a separate JSON backup.</p></div><div><button className="secondary-button" aria-disabled={backupBusy} onClick={()=>void exportMetadataBackup()}>{backupBusy?"Exporting…":"Export metadata backup"}</button>{backupError&&<p role="alert" className="error">{backupError}</p>}{backupMessage&&<p className="results-note" role="status">{backupMessage}</p>}</div></div><LocalAiSettings enabled={aiOptIn} onChange={setAiEnabled} models={aiModels} busy={aiModelBusy} message={aiModelMessage} onRefresh={()=>{setAiModelMessage("");void refreshModels();}} onCheck={()=>void runAiSelfCheck()} checking={aiValidationBusy} runtime={aiRuntime} device={aiDevice} onDeviceChange={setAiDevice}/><AiDashboard key={activeWorkspace} controls={aiIndex.controls} report={aiIndex.report} error={aiIndex.error} enabled={aiOptIn} onExclude={aiIndex.exclude} onRetry={aiIndex.retry} onFailures={aiIndex.failures}/><div className="settings-card"><div><h2>Workspace backup</h2><p>Export selected workspace settings, folder references, collections and smart collection rules to JSON. Photo and video files are not copied.</p></div><button className="secondary-button" disabled={!activeWorkspace} onClick={exportWorkspace}>Export Workspace JSON</button></div><div className="settings-card"><div><h2>Library health check</h2><p>Inspect indexed files for missing, inaccessible, or modified items. This is read-only and never removes your media or index records.</p>{healthReport&&<p>{roots.length===1?`Checked folder: ${root}`:`Checked ${healthReport.folders} of ${roots.length} folders`}<br/>{healthReport.indexed} indexed · {healthReport.available} available · {healthReport.missing} missing · {healthReport.inaccessible} inaccessible · {healthReport.modified} changed since indexing</p>}{!!healthReport?.failed.length&&<p role="alert" className="error">Could not check: {healthReport.failed.join("; ")}</p>}{healthError&&<p role="alert" className="error">{healthError}</p>}</div><button className="secondary-button" disabled={healthBusy||!roots.length} onClick={()=>void inspectHealth()}>{healthBusy?"Checking…":"Check library health"}</button></div><div className="settings-card"><div><h2>File safety</h2><p>Original media stays read-only. Adding tags creates new sidecars or saves proposed changes for review. Existing sidecars are never replaced automatically. Foreign sidecars are skipped. Edits and exports save separate copies; original photos and videos are never deleted or overwritten.</p></div><span className="safety-pill">Protected</span></div></div>}
      </main>
    </div>
    {form&&(typeof form==="string"||renaming)&&<TaskForm key={typeof form==="string"?form:form.rename} title={renaming?"Rename collection":form==="add"?`Add ${files(selection.length)} to a collection`:form==="workspace"?"Create workspace":form==="smart"?"Create smart collection":"Create collection"} submitLabel={renaming?"Rename":form==="add"?"Add":"Create"} onClose={()=>setForm(current=>current===form?null:current)} fields={renaming?[{name:"name",label:"Collection name",value:renaming.name}]:form==="add"?[
      {name:"collection",label:"Collection",value:workspaceCollections[0]?.id,options:[...workspaceCollections.map(c=>({value:c.id,label:`${c.name} · ${items(c.paths.length)}`})),{value:"__new__",label:"+ New collection…"}]}
    ]:form==="smart"?[
      {name:"name",label:"Collection name"},{name:"type",label:"Media type",value:"all",options:[{value:"all",label:"All media"},{value:"photo",label:"Photos"},{value:"video",label:"Videos"}]},{name:"rating",label:"Minimum star rating",type:"number",value:"0",min:0,max:5},{name:"size",label:"Minimum file size (MB)",type:"number",value:"0",min:0,step:"any"}
    ]:[{name:"name",label:form==="workspace"?"Workspace name":"Collection name"}]} onSubmit={values=>{
      if(renaming)setCollections(old=>old.map(c=>c.id===renaming.id?{...c,name:values.name}:c));
      else if(form==="add"){if(values.collection==="__new__")setForm("collection");else addToCollection(values.collection);}
      else if(form==="workspace")createWorkspace(values.name);
      else if(form==="collection")createCollection(values.name);
      else {const minRating=Number(values.rating),minMB=Number(values.size);if(!Number.isInteger(minRating)||minRating<0||minRating>5||!Number.isFinite(minMB)||minMB<0)throw Error("Choose a rating from 0 to 5 and a file size of zero or greater.");setSmartRules(old=>[...old,{id:crypto.randomUUID(),workspaceId:activeWorkspace,name:values.name,type:values.type as "all"|"photo"|"video",minRating,minMB}]);}
    }}/>}
    {selected && <Modal label="File details" onClose={()=>{browsePhoto(null);}} className={fullScreenPreview?"details details-fullscreen":"details"}>{viewerError?.path===selected.path&&<div className="viewer-error" ref={revealError}><ErrorNotice title={viewerError.title} error={viewerError.error}/></div>}<MediaDetailsHeader filmstripVisible={fullScreenPreview?showViewerFilmstrip:undefined} onToggleFilmstrip={()=>setShowViewerFilmstrip(value=>!value)} video={["mov","mp4","m4v","avi","mkv","webm"].includes(selected.extension.toLowerCase())} editing={editorBusy} fullscreen={fullScreenPreview} canPrevious={!!previousPhoto} canNext={!!nextPhoto} onEdit={()=>void openSelectedVideoEditor()} onFullscreen={()=>setFullScreenPreview(value=>!value)} onPrevious={()=>{if(previousPhoto)browsePhoto(previousPhoto);}} onNext={()=>{if(nextPhoto)browsePhoto(nextPhoto);}} onClose={()=>browsePhoto(null)}/>{discovery.showingMatches&&discovery.match(selected)&&<div className="search-match-details"><strong>Why this matched</strong><ul>{discovery.match(selected)!.reasons.map(reason=><li key={reason.kind}>{reason.label}{reason.timestamp_seconds!==undefined&&<button className="secondary-button" onClick={()=>{setVideoStartAt(reason.timestamp_seconds!);if(liveVideoByImage.has(selected.path))setLivePlaying(true);}}>Play near {Math.floor(reason.timestamp_seconds/60)}:{String(Math.floor(reason.timestamp_seconds%60)).padStart(2,"0")}</button>}</li>)}</ul></div>}<div className="file-summary"><strong>{selected.name}</strong><span>{selected.extension.toUpperCase()} · {formatBytes(selected.bytes)}</span><span>{photoDate(selected).toLocaleString()} · {photoDateSource(selected)}</span></div>
      {isDesktop&&EDITABLE_IMAGE_EXTENSIONS.has(selectedExtension)?
        <PhotoEditor key={JSON.stringify([activeWorkspace,selected.libraryRoot||root,selected.path,selected.source_version,selected.modified_unix])}
          root={selected.libraryRoot||root} path={selected.path} name={selected.name} guard={photoGuard}
          motion={livePlaying&&liveVideoByImage.has(selected.path)?<IPhoneMotion startAt={videoStartAt} autoLoad viewerMode root={selected.libraryRoot||root} path={liveVideoByImage.get(selected.path)!.path} onOpenExternal={()=>openInPlayer(liveVideoByImage.get(selected.path)!.path)}/>:null}
          liveButton={liveVideoByImage.has(selected.path)&&<button className="secondary-button live-image-play" onClick={()=>setLivePlaying(value=>!value)}><Play size={16}/>{livePlaying?"Show still image":"Play Live image"}</button>}>
          <PhotoThumb root={selected.libraryRoot||root} photo={selected} maxEdge={1600}/>
        </PhotoEditor>:
        <div className={`detail-preview edit-preview-shell${["mov","mp4","m4v","avi","mkv","webm"].includes(selectedExtension)||livePlaying?" detail-preview-video":""}`}>
          {["mov","mp4","m4v","avi","mkv","webm"].includes(selectedExtension)?<IPhoneMotion startAt={videoStartAt} autoLoad viewerMode
            cachedPoster={libraryPreviews.peek({root:selected.libraryRoot||root,path:selected.path,sourceVersion:selected.source_version,bytes:selected.bytes,modified:selected.modified_unix,maxEdge:photoView==="grid"?Math.max(360,tileSize*2):96,kind:"video"})}
            root={selected.libraryRoot||root} path={selected.path} onOpenExternal={()=>openInPlayer(selected.path)}/>:
            livePlaying&&liveVideoByImage.has(selected.path)?<IPhoneMotion startAt={videoStartAt} autoLoad viewerMode root={selected.libraryRoot||root} path={liveVideoByImage.get(selected.path)!.path} onOpenExternal={()=>openInPlayer(liveVideoByImage.get(selected.path)!.path)}/>:
            <ImageViewport identity={selected.path}><PhotoThumb root={selected.libraryRoot||root} photo={selected} maxEdge={1600}/></ImageViewport>}
          {liveVideoByImage.has(selected.path)&&<button className="secondary-button live-image-play" onClick={()=>setLivePlaying(value=>!value)}><Play size={16}/>{livePlaying?"Show still image":"Play Live image"}</button>}
        </div>}
      {["mov","mp4","m4v","avi","mkv","webm"].includes(selected.extension)&&<button className="primary-button" onClick={()=>openInPlayer(selected.path)}>Open in Windows player</button>}{aiOptIn&&<div className="rating-control"><strong>Local AI</strong>
      <PhotoAiActions
        key={JSON.stringify([libraryTaskScope, selected.libraryRoot || root, selected.path, selected.source_version, semanticReady, aiIndex.report?.folders.filter(folder => folder.excluded).map(folder => folder.path)])}
        root={selected.libraryRoot || root}
        path={selected.path}
        disabled={!semanticReady || isAiExcluded(selected.path, aiIndex.report?.folders)}
        retry={aiIndex.retry}
        onSelect={path => {
          const candidate = byPath.get(path);
          if (candidate) setSelected(candidate);
        }}
      />
      {faceRescan}</div>}<Rating value={photoRatings[selected.path]||0} rate={value=>ratePhoto(selected.path,value)}/><dl><dt>Name</dt><dd>{selected.name}</dd><dt>Location</dt><dd className="break-anywhere">{selected.path}</dd><dt>File size</dt><dd>{formatBytes(selected.bytes)}</dd><dt>File format</dt><dd>{selected.extension.toUpperCase()}</dd><dt>Date used</dt><dd>{photoDate(selected).toLocaleString()}</dd><dt>Date source</dt><dd>{photoDateSource(selected)}</dd>{selected.capture_local&&<><dt>Embedded capture</dt><dd>{new Date(selected.capture_local).toLocaleString()}</dd></>}<dt>File modified</dt><dd>{selected.modified_unix ? new Date(selected.modified_unix*1000).toLocaleString() : "Unknown"}</dd>{isDesktop&&<PhotoLabels root={selected.libraryRoot||root} path={selected.path} workspace={activeWorkspace} people={aiOptIn} refresh={tagRefreshKey}/>}</dl><FileLocation root={selected.libraryRoot||root} path={selected.path} extension={selected.extension} modified={selected.modified_unix} desktop={isDesktop}/>{fullScreenPreview&&showViewerFilmstrip&&<LibraryFilmstrip items={viewerItems} current={selected.path} onSelect={photo=>{if(photo.path!==selected.path)browsePhoto(photo);}} thumbnail={photo=><PhotoThumb root={photo.libraryRoot||root} photo={photo} maxEdge={160}/>}/>}<div className="details-foot"><ShieldCheck size={16}/> File opened read-only</div></Modal>}
  </div></div></NoticeTarget.Provider></NoticeHostSetter.Provider>;
}

function PersonCard({name,members,busy,onRename,onMerge,onHide,onShowPhotos,onOpenPhoto}:{name:string;members:PersonFace[];busy:boolean;onRename:()=>void;onMerge?:()=>void;onHide:()=>void;onShowPhotos:(paths:string[])=>void;onOpenPhoto:(path:string,paths:string[])=>void}) {
  const paths=useMemo(()=>[...new Set(members.map(member=>member.path))],[members]);
  const [limit,setLimit]=useState(12),heading=useId(),list=useRef<HTMLDivElement>(null),focusFrom=useRef<number|null>(null);
  // Showing more can remove the button that had focus. Continue from the first new face.
  useEffect(()=>{if(focusFrom.current===null)return;list.current?.querySelectorAll("button")[focusFrom.current]?.focus();focusFrom.current=null;},[limit]);
  return <div className="settings-card"><div><h2 id={heading}>{name}</h2><p>{members.length} face{members.length===1?"":"s"} in {paths.length} photo{paths.length===1?"":"s"}.</p><div className="feedback-actions"><button className="secondary-button" aria-describedby={heading} onClick={()=>onShowPhotos(paths)}>Show photos</button><button className="secondary-button" aria-describedby={heading} onClick={onRename}>Name person</button>{onMerge&&<button className="secondary-button" aria-describedby={heading} disabled={busy} onClick={onMerge}>Merge</button>}<button className="secondary-button" aria-describedby={heading} disabled={busy} onClick={onHide}>Hide</button></div></div><div><div className="folder-list" ref={list}>{members.slice(0,limit).map(member=><button className="folder-item" key={`${member.path}:${member.face_index}`} onClick={()=>onOpenPhoto(member.path,paths)}><Users size={16}/>{member.path.split(/[\\/]/).pop()} · {Math.round(member.score*100)}% face confidence</button>)}</div>{members.length>limit&&<div><small>Showing {limit} of {members.length} faces.</small> <button className="secondary-button" aria-describedby={heading} onClick={()=>{focusFrom.current=limit;setLimit(limit+48);}}>Show more faces</button></div>}</div></div>;
}
function PeopleView({aiOptIn,ready,status,busy,hasLibrary,message,groups,names,changes,onChange,onOpenSettings,onIndex,onRefresh,onName,onShowPhotos,onOpenPhoto}:{aiOptIn:boolean;ready:boolean;status:FaceIndexStatus|null;busy:boolean;hasLibrary:boolean;message:string;groups:PersonGroup[];names:Record<string,string>;changes:PeopleChange[];onChange:(action:PeopleAction)=>Promise<void>;onOpenSettings:()=>void;onIndex:()=>void;onRefresh:()=>void;onName:(id:string,name:string)=>Promise<void>;onShowPhotos:(id:string,name:string,paths:string[])=>void;onOpenPhoto:(path:string,paths:string[])=>void}) {
  const [naming,setNaming]=useState<PersonGroup|null>(null),[merging,setMerging]=useState<{group:PersonGroup;name:string}|null>(null);
  const [changing,setChanging]=useState(false),[changed,setChanged]=useState(""),[refused,setRefused]=useState(""),notice=useRef<HTMLDivElement>(null);
  const nameOf=(group:PersonGroup,index:number)=>group.name||names[group.id]||names[group.legacy_id||""]||`Suggested person ${index+1}`;
  // A named person keeps their name, so they can only be merged into another named person.
  const targets=(group:PersonGroup)=>groups.map((other,index)=>({other,index})).filter(({other})=>other.id!==group.id&&(!group.name?.trim()||!!other.name?.trim()));
  // The button that was used disappears with its card. Continue from the result.
  useEffect(()=>{if(!merging&&(changed||refused))notice.current?.focus();},[changed,refused,merging]);
  const apply=async(action:PeopleAction,done:string)=>{
    setChanging(true);setChanged("");setRefused("");
    try{await onChange(action);setChanged(done);}catch(error){setRefused(String(error));}finally{setChanging(false);}
  };
  if(!aiOptIn)return <><PageHeading eyebrow="LOCAL PEOPLE INDEX" title="People" description={<>Organize familiar faces without sending photos to a cloud recognition service.</>}/><div className="placeholder-panel"><h2>Local AI is off</h2><p>Enable Local AI in Settings before indexing faces.</p><button className="secondary-button" onClick={onOpenSettings}>Open AI settings</button></div></>;
  if(!ready)return <><PageHeading eyebrow="LOCAL PEOPLE INDEX" title="People" description={<>Find faces and organize suggested groups locally.</>}/><div className="placeholder-panel"><h2>People models are not ready</h2><p>Check the included AI files in Settings. Repair or reinstall Open-Photo if files are missing.</p><button className="secondary-button" onClick={onOpenSettings}>Open AI settings</button></div></>;
  return <><PageHeading eyebrow="LOCAL PEOPLE INDEX" title="People" description={<>Find faces and organize suggested groups locally. Suggested groups stay on this computer and original photos remain read-only.</>}/><div className="selection-toolbar"><strong>{status?`${status.faces} faces across ${status.indexed_images} indexed photos`:"People index not loaded"}</strong><button className="primary-button" disabled={busy||!hasLibrary} onClick={onIndex}>{busy?"Indexing faces…":"Index People"}</button><button className="secondary-button" disabled={busy} onClick={onRefresh}>Refresh groups</button></div>{message&&<div className="results-note" role="status">{message}</div>}{(changed||refused)&&<div className="results-note" role={refused?"alert":"status"} tabIndex={-1} ref={notice}>{refused||changed}</div>}{groups.length===0&&changes.length===0&&!busy&&<div className="placeholder-panel"><div className="empty-symbol"><Users size={30}/></div><h2>No suggested people groups yet</h2><p>{hasLibrary?"Choose Index People to look for faces in this workspace.":"Add a media folder to this workspace, then choose Index People."} The models are included with the app.</p></div>}<div className="folder-list">{groups.map((group,index)=>{const name=nameOf(group,index);return <PersonCard key={group.id} name={name} members={group.members} busy={changing} onRename={()=>setNaming(group)} onMerge={targets(group).length?()=>{setChanged("");setRefused("");setMerging({group,name});}:undefined} onHide={()=>{if(window.confirm(`Hide ${name}? They will not appear in People, File Details or people search in this workspace. Photos stay in the library, and you can show this person again at any time.`))void apply({kind:"hide",personId:group.id},`${name} is hidden. You can show them again below.`);}} onShowPhotos={paths=>onShowPhotos(group.id,name,paths)} onOpenPhoto={onOpenPhoto}/>;})}</div><PeopleChanges changes={changes} names={names} busy={changing} onUndo={(change,message)=>void apply({kind:"undo",changeId:change.id},message)}/>{merging&&<TaskForm title={`Merge ${merging.name}`} description={`All faces of ${merging.name} will be shown under the person you keep, in this workspace. You can undo this at any time.`} submitLabel="Merge" fields={[{name:"into",label:"Person to keep",options:[{value:"",label:"Choose a person"},...targets(merging.group).map(({other,index})=>({value:other.id,label:other.name||`${nameOf(other,index)} (${other.members[0].path.split(/[\\/]/).pop()})`}))]}]} onClose={()=>setMerging(null)} onSubmit={async values=>{await onChange({kind:"merge",personId:merging.group.id,intoId:values.into});setChanged(`${merging.name} was merged. You can undo this below.`);}}/>}{naming&&<TaskForm title="Name person" submitLabel="Save name" fields={[{name:"name",label:"Person name (leave blank to remove)",required:false,value:naming.name||names[naming.id]||names[naming.legacy_id||""]||""}]} onClose={()=>setNaming(null)} onSubmit={values=>onName(naming.id,values.name)}/>}</>;
}

function Placeholder({title,subtitle,icon:Icon,description}:{title:string;subtitle:string;icon:typeof Images;description:string}) {
  return <><PageHeading eyebrow="COMING SOON" title={title} description={<>{subtitle}</>}/><div className="placeholder-panel"><div className="empty-symbol"><Icon size={30}/></div><h2>Built for the long term</h2><p>{description}</p></div></>;
}
function formatBytes(n:number){if(n<1024)return n+" B";const u=["KB","MB","GB","TB"];let i=-1;do{n/=1024;i++}while(n>=1024&&i<u.length-1);return n.toFixed(n<10?1:0)+" "+u[i];}
