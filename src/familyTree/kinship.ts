/** Works out how two people are related from the recorded links. It never guesses a missing one. */
import type {FamilyIndex} from "./layout";

/** Limits for families whose lines meet many times. `complete` says whether they were reached. */
const MAX_PATHS=20_000,MAX_STEPS=60,MAX_RESULTS=12;

export type Kinship={
  /** What the other person is to the first one, such as `first cousin once removed`. */
  relation:string;
  /** Closest shared ancestors, or the ancestor themselves. */
  shared:string[];
  /** Everyone on the way from the first person up and down to the other. */
  path:string[];
  adoptive:boolean;
};
export type KinshipAnswer={
  same:boolean;partners:"current"|"former"|null;blood:Kinship[];
  /** Only when they are not related themselves: `through` is a partner on one side. */
  marriage:{through:string;/** Whether `through` is the first person's own partner. */own:boolean;kin:Kinship}|null;
  complete:boolean;
};

const times=(count:number)=>["","once","twice","three times"][count]??`${count} times`;
const ORDINAL=["","first","second","third","fourth","fifth","sixth","seventh","eighth","ninth","tenth"];
const greats=(count:number,word:string)=>count>3?`${count}× great-${word}`:"great-".repeat(count)+word;

/** `up` steps from the first person to the shared ancestor, then `down` steps to the other. */
export function relationName(up:number,down:number):string{
  if(!up&&!down)return "same person";
  if(!up)return down===1?"child":greats(down-2,"grandchild");
  if(!down)return up===1?"parent":greats(up-2,"grandparent");
  if(up===1&&down===1)return "sibling";
  if(down===1)return `${greats(up-2,"aunt")} or ${greats(up-2,"uncle")}`;
  if(up===1)return `${greats(down-2,"niece")} or ${greats(down-2,"nephew")}`;
  const degree=Math.min(up,down)-1,removed=Math.abs(up-down);
  return `${ORDINAL[degree]??`${degree}th`} cousin${removed?` ${times(removed)} removed`:""}`;
}

type Path={people:string[];adoptive:boolean};
/** Every line upwards, by the ancestor it reaches. Only descent counts, not guardians or step-parents. */
function linesUp(index:FamilyIndex,start:string){
  const found=new Map<string,Path[]>();let row:Path[]=[{people:[start],adoptive:false}],count=0,complete=true;
  while(row.length){
    const next:Path[]=[];
    for(const path of row){
      const top=path.people[path.people.length-1],known=found.get(top);
      if(known)known.push(path);else found.set(top,[path]);
      if(++count>=MAX_PATHS)return {found,complete:false};
      for(const parent of index.parents.get(top)??[]){
        if((parent.kind!=="biological"&&parent.kind!=="adoptive")||!index.people.has(parent.id)||path.people.includes(parent.id))continue;
        if(path.people.length>MAX_STEPS){complete=false;continue;}
        next.push({people:[...path.people,parent.id],adoptive:path.adoptive||parent.kind==="adoptive"});
      }
    }
    row=next;
  }
  return {found,complete};
}

/** One shared parent can mean a half-sibling, or only that the other parent is not recorded. */
function siblingName(index:FamilyIndex,one:string,other:string,shared:number){
  const parents=(id:string)=>(index.parents.get(id)??[]).filter(item=>item.kind==="biological"||item.kind==="adoptive").length;
  if(shared>1)return "sibling";
  return parents(one)>1&&parents(other)>1?"half-sibling":"sibling or half-sibling";
}

function related(index:FamilyIndex,one:string,other:string){
  const left=linesUp(index,one),right=linesUp(index,other),results=new Map<string,Kinship&{steps:number}>();
  let complete=left.complete&&right.complete,compared=0;
  outer:for(const [ancestor,ups] of left.found)for(const up of ups)for(const down of right.found.get(ancestor)??[]){
    if(++compared>MAX_PATHS){complete=false;break outer;}
    // Lines that already met lower down describe the closer ancestor again.
    const below=new Set(up.people.slice(0,-1));
    if(down.people.slice(0,-1).some(person=>below.has(person)))continue;
    const rise=up.people.length-1,fall=down.people.length-1;
    // A couple shares the same two lines, so they belong in one answer.
    const key=rise&&fall?[...up.people.slice(0,-1),"|",...down.people.slice(0,-1)].join(" "):[...up.people,"|",...down.people].join(" ");
    const known=results.get(key);
    if(known){known.shared.push(ancestor);known.adoptive&&=up.adoptive||down.adoptive;continue;}
    results.set(key,{relation:relationName(rise,fall),shared:[ancestor],path:[...up.people,...down.people.slice(0,-1).reverse()],adoptive:up.adoptive||down.adoptive,steps:rise+fall});
  }
  const list=[...results.values()].sort((a,b)=>a.steps-b.steps||Number(a.adoptive)-Number(b.adoptive));
  if(list.length>MAX_RESULTS)complete=false;
  return {complete,kin:list.slice(0,MAX_RESULTS).map(({steps:_,...kin})=>kin.relation==="sibling"?{...kin,relation:siblingName(index,one,other,kin.shared.length)}:kin)};
}

/** What `other` is to `one`. */
export function kinship(index:FamilyIndex,one:string,other:string):KinshipAnswer{
  const couple=index.partners.get(one)?.find(item=>item.id===other),blood=one===other?{kin:[],complete:true}:related(index,one,other);
  const answer:KinshipAnswer={same:one===other,partners:couple?(couple.ended?"former":"current"):null,blood:blood.kin,marriage:null,complete:blood.complete};
  if(answer.same||couple||blood.kin.length)return answer;
  const options:NonNullable<KinshipAnswer["marriage"]>[]=[];
  for(const {id} of index.partners.get(one)??[]){const kin=related(index,id,other).kin[0];if(kin)options.push({through:id,own:true,kin});}
  for(const {id} of index.partners.get(other)??[]){const kin=related(index,one,id).kin[0];if(kin)options.push({through:id,own:false,kin});}
  answer.marriage=options.sort((a,b)=>a.kin.path.length-b.kin.path.length)[0]??null;
  return answer;
}

/** Links on the way that someone marked as uncertain or disputed. */
export function weakLinks(index:FamilyIndex,answers:Kinship[]){
  const found=new Map<string,{parent:string;child:string;certainty:"uncertain"|"disputed"}>();
  const check=(one?:string,other?:string)=>{
    for(const [parent,child] of [[one,other],[other,one]]){
      const link=child&&index.parents.get(child)?.find(item=>item.id===parent&&(item.kind==="biological"||item.kind==="adoptive"));
      if(child&&link&&(link.certainty==="uncertain"||link.certainty==="disputed"))found.set(`${link.id} ${child}`,{parent:link.id,child,certainty:link.certainty});
    }
  };
  for(const {path,shared} of answers){
    path.slice(1).forEach((person,at)=>check(path[at],person));
    // The path names one shared ancestor. The others have the same neighbours.
    const top=path.indexOf(shared[0]);
    for(const other of shared.slice(1)){check(path[top-1],other);check(other,path[top+1]);}
  }
  return [...found.values()];
}

/** The answer in sentences. The first person is named, because the direction matters. */
export function kinshipText(index:FamilyIndex,one:string,other:string,answer=kinship(index,one,other)):string[]{
  const name=(id:string)=>index.people.get(id)?.name??"Someone",a=name(one),b=name(other),lines:string[]=[];
  if(answer.same)return [`${a} is the same person.`];
  if(answer.partners)lines.push(`${b} is ${answer.partners==="former"?"a former":"a"} partner of ${a}.`);
  for(const kin of answer.blood){
    const shared=kin.shared.filter(id=>id!==one&&id!==other).map(name);
    lines.push(`${b} is a ${kin.relation} of ${a}${kin.adoptive?", by adoption":""}${shared.length?`, through ${shared.join(" and ")}`:""}.`.replace(/ a (aunt|8× |eighth)/,(_,word)=>` an ${word}`));
  }
  const {marriage}=answer;
  if(marriage){
    const {through,own,kin}=marriage,relation=/^(aunt|8× |eighth)/.test(kin.relation)?`an ${kin.relation}`:`a ${kin.relation}`,adopted=kin.adoptive?", by adoption":"";
    lines.push(own?`${b} is ${relation} of ${name(through)}${adopted}, a partner of ${a}.`:`${b} is a partner of ${name(through)}, who is ${relation} of ${a}${adopted}.`);
  }
  const weak=weakLinks(index,[...answer.blood,...(marriage?[marriage.kin]:[])]);
  if(weak.length)lines.push(`This depends on ${weak.length===1?"a link that is":"links that are"} not certain: ${weak.slice(0,5).map(link=>`${name(link.parent)}, parent of ${name(link.child)} (${link.certainty})`).join("; ")}${weak.length>5?`; and ${weak.length-5} more`:""}.`);
  if(!lines.length)lines.push(`No recorded link connects ${a} and ${b}.`);
  if(!answer.complete)lines.push("These families meet in many places, so there may be more links than are listed.");
  return lines;
}
