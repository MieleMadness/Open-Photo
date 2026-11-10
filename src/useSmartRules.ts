import {useCallback,useRef,useState} from "react";
import {readStructuredSetting,validateStructuredSetting,type SmartRule} from "./settingsRepository";
import {saveSetting} from "./userData";

export const smartRulesKey="openphoto.smartRules";
/** Queue explicit intent before publication; mounting never rewrites saved rules. */
export function useSmartRules(){
  const [rules,setRules]=useState(()=>readStructuredSetting("smartRules"));
  const current=useRef(rules);
  const update=useCallback((change:(rules:readonly SmartRule[])=>SmartRule[])=>{
    const raw=JSON.stringify(change(current.current));
    const next=validateStructuredSetting("smartRules",raw);
    saveSetting(smartRulesKey,raw);
    current.current=next;setRules(next);
  },[]);
  return [rules,update] as const;
}
