export const originalCrop = {cropLeft:0, cropTop:0, cropRight:0, cropBottom:0};
export const initial = {
  rotation:0, flipHorizontal:false, flipVertical:false, ...originalCrop,
  brightness:0, contrast:0, hueRotate:0, grayscale:false,
  blurSigma:0, sharpenSigma:0, sharpenThreshold:0,
  width:"", height:"", jpegQuality:92, preserveModifiedTime:true,
};
export type Settings = typeof initial;
export type Preview = {data_uri:string; width:number; height:number; source_width:number; source_height:number};

export function photoOptions({width,height,...values}:Settings) {
  const valid = (value:string) => !value || (/^\d+$/.test(value) && Number(value)>=1 && Number(value)<=20000);
  if (!valid(width) || !valid(height)) return "Use whole numbers from 1 to 20,000 pixels.";
  if (Number(width)*Number(height)>100_000_000) return "Reduce the output to 100 megapixels or less.";
  if (values.cropLeft+values.cropRight>=90 || values.cropTop+values.cropBottom>=90)
    return "Keep more than 10% of each side of the photo.";
  return {...values,resizeWidth:width?Number(width):undefined,resizeHeight:height?Number(height):undefined};
}

// The native pipeline rotates before cropping and rounds percentages to pixels.
export function centeredCrop(source:Preview,rotation:number,aspect:number) {
  const ratio = rotation%180 ? source.source_height/source.source_width : source.source_width/source.source_height;
  const inset = Math.round(500*(1-Math.min(ratio/aspect,aspect/ratio)))/10;
  if (inset>=45) return null;
  return ratio>aspect ? {...originalCrop,cropLeft:inset,cropRight:inset} : {...originalCrop,cropTop:inset,cropBottom:inset};
}

type History = {past:Settings[]; now:Settings; future:Settings[]; group?:symbol};
export const start:History = {past:[],now:initial,future:[]};
export type Action = "undo"|"redo"|{patch:Partial<Settings>;group?:symbol};
export function history(state:History,action:Action):History {
  const {past,now,future}=state;
  if(action==="undo") return past.length ? {past:past.slice(0,-1),now:past[past.length-1],future:[now,...future]} : state;
  if(action==="redo") return future.length ? {past:[...past,now],now:future[0],future:future.slice(1)} : state;
  const next={...now,...action.patch};
  if ((Object.keys(action.patch) as (keyof Settings)[]).every(key=>next[key]===now[key])) return state;
  const merge=action.group && action.group===state.group;
  return {past:merge?past:[...past.slice(-49),now],now:next,future:[],group:action.group};
}
