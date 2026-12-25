/** Places one person's ancestors and descendants without overlaps. No drawing happens here. */
import type {Certainty,Graph,ParentKind,TreePerson} from "./records";

export const CARD={width:192,height:72,gapX:20,gapY:56} as const;
/** Enough for any readable view. The rest stays reachable by choosing another person. */
export const CARD_LIMIT=600;

export type Card={
  /** Unique per place in the drawing. One person can appear in two places. */
  key:string;person:TreePerson;x:number;y:number;
  /** Negative above the chosen person, positive below. */
  generation:number;partner:boolean;
  /** This person's relatives are already drawn at their other place. */
  repeat:boolean;
  /** More relatives exist in this direction than are drawn. */
  more:boolean;
};
export type Line={key:string;from:string;to:string;kind:ParentKind|"couple";ended:boolean};
export type TreeLayout={cards:Card[];lines:Line[];width:number;height:number};

/** An SVG path between two cards, down from a parent or across to a partner. */
export function linePath(line:Line,byKey:Map<string,Card>){
  const from=byKey.get(line.from)!,to=byKey.get(line.to)!;
  if(line.kind==="couple"){const y=from.y+CARD.height/2;return `M${from.x+CARD.width} ${y}H${to.x}`;}
  const x=from.x+CARD.width/2,y=from.y+CARD.height;
  return `M${x} ${y}V${y+CARD.gapY/2}H${to.x+CARD.width/2}V${to.y}`;
}

type Relative={id:string;kind:ParentKind;certainty:Certainty};
type Partner={id:string;ended:boolean};
export type FamilyIndex={people:Map<string,TreePerson>;parents:Map<string,Relative[]>;children:Map<string,Relative[]>;partners:Map<string,Partner[]>};

const ORDER:Record<ParentKind,number>={biological:0,adoptive:1,step:2,guardian:3};
const byText=(a:string,b:string)=>a<b?-1:a>b?1:0;
const push=<T>(map:Map<string,T[]>,key:string,value:T)=>{const list=map.get(key);if(list)list.push(value);else map.set(key,[value]);};

export function indexFamily(graph:Graph,biologicalOnly=false):FamilyIndex{
  const people=new Map(graph.people.map(person=>[person.id,person]));
  const links=new Map<string,Relative&{child:string}>();
  for(const {parent,child,kind,certainty} of graph.parents){
    if(biologicalOnly&&kind!=="biological")continue;
    // A birth parent who is also a guardian gets one line.
    const key=`${parent} ${child}`,known=links.get(key);
    if(!known||ORDER[kind]<ORDER[known.kind])links.set(key,{id:parent,child,kind,certainty});
  }
  const parents=new Map<string,Relative[]>(),children=new Map<string,Relative[]>(),partners=new Map<string,Partner[]>();
  for(const {id:parent,child,kind,certainty} of links.values()){
    // A grown child can be a parent's guardian. The tree keeps the parent above.
    if(kind==="guardian"&&links.has(`${child} ${parent}`)&&links.get(`${child} ${parent}`)!.kind!=="guardian")continue;
    push(parents,child,{id:parent,kind,certainty});push(children,parent,{id:child,kind,certainty});
  }
  const couples=new Map<string,Partner&{other:string}>();
  for(const {people:[one,other],ended} of graph.couples){
    const key=`${one} ${other}`,known=couples.get(key);
    couples.set(key,{id:one,other,ended:ended&&(known?.ended??true)});
  }
  for(const {id,other,ended} of couples.values()){push(partners,id,{id:other,ended});push(partners,other,{id,ended});}
  const name=(id:string)=>people.get(id)?.name.toLocaleLowerCase()??"",born=(id:string)=>people.get(id)?.born?.start??"9999";
  for(const list of parents.values())list.sort((a,b)=>ORDER[a.kind]-ORDER[b.kind]||byText(name(a.id),name(b.id))||byText(a.id,b.id));
  for(const list of children.values())list.sort((a,b)=>byText(born(a.id),born(b.id))||byText(name(a.id),name(b.id))||byText(a.id,b.id));
  for(const list of partners.values())list.sort((a,b)=>Number(a.ended)-Number(b.ended)||byText(name(a.id),name(b.id))||byText(a.id,b.id));
  return {people,parents,children,partners};
}

/** `cards` holds the person first, then partners beside them. */
type Branch={cards:Card[];next:Branch[];span:number};

export function layoutTree(index:FamilyIndex,focus:string,{generations}:{generations:number}):TreeLayout|null{
  const chosen=index.people.get(focus);
  if(!chosen)return null;
  const cards:Card[]=[],lines:Line[]=[],step=CARD.width+CARD.gapX;
  const card=(key:string,id:string,generation:number,partner=false):Card=>({key,person:index.people.get(id)!,x:0,y:generation*(CARD.height+CARD.gapY),generation,partner,repeat:false,more:false});

  /** Nearest generations first, so the limit always cuts the most distant relatives. */
  function grow(root:Branch,direction:1|-1){
    const links=direction===1?index.children:index.parents,expanded=new Set<string>();
    let row=[root];
    while(row.length){
      const next:Branch[]=[];
      for(const branch of row){
        const [own]=branch.cards,id=own.person.id,relatives=(links.get(id)??[]).filter(item=>index.people.has(item.id));
        if(!relatives.length)continue;
        if(expanded.has(id)){own.repeat=true;continue;}
        if(Math.abs(own.generation)>=generations||cards.length+relatives.length>CARD_LIMIT){own.more=true;continue;}
        expanded.add(id);
        for(const relative of relatives){
          const child=card(`${own.key}${direction===1?"/":"<"}${relative.id}`,relative.id,own.generation+direction),grown:Branch={cards:[child],next:[],span:0};
          cards.push(child);branch.next.push(grown);next.push(grown);
          lines.push(direction===1?{key:`${child.key}|`,from:own.key,to:child.key,kind:relative.kind,ended:false}:{key:`${child.key}|`,from:child.key,to:own.key,kind:relative.kind,ended:false});
          if(direction===1){
            addPartners(grown);
          }
        }
        // A partner beside this person who is also the parent gets a line of their own.
        for(const beside of branch.cards.slice(1))for(const child of branch.next){
          const link=index.parents.get(child.cards[0].person.id)?.find(item=>item.id===beside.person.id);
          if(link)lines.push({key:`${child.cards[0].key}|${beside.key}`,from:beside.key,to:child.cards[0].key,kind:link.kind,ended:false});
        }
      }
      row=next;
    }
  }
  function addPartners(branch:Branch){
    const [own]=branch.cards;
    for(const partner of index.partners.get(own.person.id)??[]){
      if(!index.people.has(partner.id))continue;
      if(cards.length>=CARD_LIMIT){own.more=true;return;}
      const beside=card(`${own.key}+${partner.id}`,partner.id,own.generation,true);
      cards.push(beside);branch.cards.push(beside);
      lines.push({key:`${beside.key}=`,from:own.key,to:beside.key,kind:"couple",ended:partner.ended});
    }
  }
  /** Every branch owns its columns, which is why cards can never overlap. */
  function measure(branch:Branch):number{
    branch.span=Math.max(branch.cards.length,branch.next.reduce((sum,item)=>sum+measure(item),0));
    return branch.span;
  }
  function place(branch:Branch,left:number){
    const start=left+(branch.span-branch.cards.length)/2;
    branch.cards.forEach((item,position)=>{item.x=(start+position)*step;});
    let edge=left+(branch.span-branch.next.reduce((sum,item)=>sum+item.span,0))/2;
    for(const item of branch.next){place(item,edge);edge+=item.span;}
  }

  const own=card(focus,focus,0),below:Branch={cards:[own],next:[],span:0},above:Branch={cards:[own],next:[],span:0};
  cards.push(own);addPartners(below);
  grow(above,-1);const more=own.more;own.more=false;grow(below,1);own.more||=more;
  measure(below);place(below,0);const x=own.x;
  measure(above);place(above,0);const shift=x-own.x;
  const moveUp=(branch:Branch)=>{for(const item of branch.next){item.cards[0].x+=shift;moveUp(item);}};
  moveUp(above);own.x=x;

  let left=Infinity,top=Infinity,right=-Infinity,bottom=-Infinity;
  for(const item of cards){left=Math.min(left,item.x);top=Math.min(top,item.y);right=Math.max(right,item.x+CARD.width);bottom=Math.max(bottom,item.y+CARD.height);}
  for(const item of cards){item.x-=left;item.y-=top;}
  return {cards,lines,width:right-left,height:bottom-top};
}
