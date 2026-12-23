type Media = {path:string;bytes:number};

// A scan merges by absolute path. Share the snapshot across sorting, totals,
// cleanup and navigation without rebuilding it when an AI progress event arrives.
export function indexLibrary<T extends Media>(items:readonly T[],timeOf:(photo:T)=>number) {
  const byPath=new Map<string,T>();
  const times=new Map<T,number>();
  let bytes=0;
  for(const item of items){
    byPath.set(item.path,item);
    times.set(item,timeOf(item));
    bytes+=item.bytes;
  }
  return {byPath,bytes,time:(photo:T)=>times.get(photo)??timeOf(photo)};
}

export function summarizeSelection<T extends Media>(byPath:ReadonlyMap<string,T>,selection:readonly string[]){
  const paths=new Set(selection);
  let bytes=0;
  for(const path of paths)bytes+=byPath.get(path)?.bytes??0;
  return {paths,bytes};
}
