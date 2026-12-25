/** Partial and approximate dates, in words and as typed by a person. */
import type {FamilyDate,TreePerson} from "./records";

const MONTHS=["January","February","March","April","May","June","July","August","September","October","November","December"];
function dayText(text:string){
  const [year,month,day]=text.split("-"),plain=String(Number(year));
  return [day&&String(Number(day)),month&&MONTHS[Number(month)-1],plain].filter(Boolean).join(" ");
}
/** A date in words, without filling in what is unknown. */
export function dateText({qualifier,start,end}:FamilyDate){
  if(qualifier==="between")return `between ${dayText(start)} and ${dayText(end??"")}`;
  return qualifier==="exact"?dayText(start):`${qualifier} ${dayText(start)}`;
}
const year=(date:FamilyDate)=>{
  const value=String(Number(date.start.slice(0,4)));
  return {exact:value,about:`c. ${value}`,before:`before ${value}`,after:`after ${value}`,between:`${value}/${Number(date.end?.slice(0,4))}`}[date.qualifier];
};
/** Years for a card, such as `c. 1890 – 1950`. */
export function lifeYears({born,died}:TreePerson){
  if(born&&died)return `${year(born)} – ${year(died)}`;
  return born?`Born ${year(born)}`:died?`Died ${year(died)}`:"";
}

export const DATE_HELP="Year, 1890-05 or 1890-05-02. You can add about, before or after, or write between 1890 and 1895.";
const DAY="\\d{4}(?:-\\d{2}(?:-\\d{2})?)?";
/** Empty text means no date. `undefined` means the text is not a date. The app checks the calendar when it saves. */
export function readDate(text:string):FamilyDate|null|undefined{
  const plain=text.trim().toLowerCase().replace(/\s+/g," ");
  if(!plain)return null;
  const range=new RegExp(`^between (${DAY}) and (${DAY})$`).exec(plain);
  if(range)return {qualifier:"between",start:range[1],end:range[2]};
  const single=new RegExp(`^(?:(about|before|after) )?(${DAY})$`).exec(plain);
  return single?{qualifier:(single[1] as "about"|"before"|"after"|undefined)??"exact",start:single[2]}:undefined;
}
/** The text that `readDate` reads back as the same date. */
export const dateEntry=(date:FamilyDate|null)=>!date?"":date.qualifier==="between"?`between ${date.start} and ${date.end}`:`${date.qualifier==="exact"?"":`${date.qualifier} `}${date.start}`;
