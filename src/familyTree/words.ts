/** What the interface calls each stored word. */
import type {Certainty,EventKind,FactKind} from "./records";

export const CERTAINTY:Record<Certainty,string>={unknown:"Not stated",certain:"Certain",probable:"Probable",uncertain:"Uncertain",disputed:"Disputed"};
export const FACT:Record<FactKind,string>={birth:"Birth",death:"Death",burial:"Burial",residence:"Residence",migration:"Migration",occupation:"Occupation",education:"Education",other:"Other"};
export const EVENT:Record<EventKind,string>={story:"Story",celebration:"Celebration",travel:"Travel",milestone:"Milestone",other:"Other event"};
