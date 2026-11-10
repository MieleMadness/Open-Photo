export function validStageName(name:string,id:string){
  if(name.length>128)return false;
  const fields=name.match(/^\.openphoto-xmp-([0-9]+)-([0-9]+)-([0-9]+)\.tmp$/);
  return !!fields&&fields[0]===name&&fields[2]===id&&BigInt(fields[1])>0n&&BigInt(fields[1])<=4294967295n&&BigInt(fields[3])<=340282366920938463463374607431768211455n;
}
export type StageInspection={id:number;candidate_hash:string;limited:boolean;entries:{name:string;status:"matches_record"|"different"|"unavailable"|"record_mismatch"|"not_checked";intent:"consistent"|"different"|"not_recorded";bytes:number|null;sha256:string|null;error:string|null}[]};
export function readStageInspection(value:StageInspection,id:number,hash:string,bytes:number):StageInspection{
  const names=new Set<string>();
  if(!value||value.id!==id||value.candidate_hash!==hash||typeof value.limited!=="boolean"||!Array.isArray(value.entries)||value.entries.length>20||(value.limited&&value.entries.length===0)||!value.entries.every(entry=>{
    if(!entry||typeof entry.name!=="string"||!validStageName(entry.name,String(id))||names.has(entry.name))return false;
    names.add(entry.name);
    return ["matches_record","different","unavailable","record_mismatch","not_checked"].includes(entry.status)
      &&["consistent","different","not_recorded"].includes(entry.intent)
      &&(entry.bytes===null||(Number.isSafeInteger(entry.bytes)&&entry.bytes>=0))
      &&(entry.sha256===null||(typeof entry.sha256==="string"&&/^[a-f0-9]{64}$/.test(entry.sha256)))
      &&(entry.error===null||(typeof entry.error==="string"&&entry.error.length<=2048))
      &&(entry.status!=="matches_record"||(entry.bytes===bytes&&entry.sha256===hash&&entry.error===null))
      &&(entry.status!=="not_checked"||value.limited)
      &&(entry.intent!=="different"||(entry.status==="record_mismatch"&&entry.bytes===null&&entry.sha256===null));
  }))throw new Error("The temporary-file check was incomplete or invalid. Refresh saved changes before trying again.");
  return value;
}
