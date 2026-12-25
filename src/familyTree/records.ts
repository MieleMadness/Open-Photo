/** Family Tree records as the native module sends and accepts them. */

export type Certainty="unknown"|"certain"|"probable"|"uncertain"|"disputed";
export type NameKind="birth"|"married"|"nickname"|"religious"|"other";
export type FactKind="birth"|"death"|"burial"|"residence"|"migration"|"occupation"|"education"|"other";
export type EventKind="story"|"celebration"|"travel"|"milestone"|"other";
export type ParentKind="biological"|"adoptive"|"guardian"|"step";
export type PartnerKind="marriage"|"partnership";
export type Ending="none"|"unknown"|"divorce"|"annulment"|"separation"|"death";
/** `start` and `end` are `YYYY`, `YYYY-MM` or `YYYY-MM-DD`. Only `between` has an end. */
export type FamilyDate={qualifier:"exact"|"about"|"before"|"after"|"between";start:string;end?:string|null};

type Saved={id:string;archived:boolean;revision:number};
export type Dataset={id:string;name:string};
export type Listed={id:string;name:string};
export type People={total:number;people:Listed[]};
export type Person=Saved&{name:string;biography:string};
export type Source=Saved&{title:string;detail:string};
export type Citation=Saved&{source:string;title:string;detail:string};
type Evident=Saved&{certainty:Certainty;citations:Citation[]};
export type PersonName=Evident&{person:string;kind:NameKind;value:string};
export type Fact=Evident&{person:string;kind:FactKind;date:FamilyDate|null;place:string;detail:string};
type Period={started:FamilyDate|null;ended:FamilyDate|null;detail:string};
/** `parent` and `child` are the stored people. `relative` is the other one as shown now. */
export type ParentLink=Evident&Period&{parent:string;child:string;relative:Listed;kind:ParentKind};
export type Partnership=Evident&Period&{people:[string,string];relative:Listed;kind:PartnerKind;ending:Ending};
/** Archived records are included and marked. `merged` lists everyone shown as this person. */
export type Profile={person:Person;merged:Person[];names:PersonName[];facts:Fact[];parents:ParentLink[];children:ParentLink[];partnerships:Partnership[]};

/** Everyone who is shown, with each link once. `ended` means no period is current. */
export type TreePerson={id:string;name:string;born:FamilyDate|null;died:FamilyDate|null};
export type Graph={people:TreePerson[];parents:{parent:string;child:string;kind:ParentKind;certainty:Certainty}[];couples:{people:[string,string];kind:PartnerKind;ended:boolean}[]};

/** `available` means that size and time still match. A preview checks the content. */
export type PhotoState="available"|"changed"|"missing"|"excluded"|"folder_removed";
export type PhotoOwner={person:string}|{event:string};
/** `owner` is the person or event the link was made for, also after a merge. */
export type LinkedPhoto=Saved&{owner:string;folder:string;path:string;version:string;state:PhotoState};
/** `person` is who they are shown as now. */
export type Portrait={person:string;photo:LinkedPhoto};
/** `kept` files have other content, or are already linked. */
/** A family member linked to one file. */
export type ShownPerson={family:string;name:string;dataset:string;id:string};
export type MovedPhotos={moved:number;not_found:number;kept:number};
export type LinkedPhotos={total:number;photos:LinkedPhoto[]};

/** `id` is the stored person, which a change repeats. `shown` is who they are now. */
export type FamilyEvent=Saved&Period&{kind:EventKind;title:string;place:string;certainty:Certainty;people:{id:string;shown:Listed}[];citations:Citation[]};
/** Only events have a title. */
export type TimelineEntry={id:string;title:string;started:FamilyDate|null;ended:FamilyDate|null;place:string;people:Listed[]}
  &({record:"fact";kind:FactKind}|{record:"partnership";kind:PartnerKind}|{record:"event";kind:EventKind});
export type Timeline={total:number;entries:TimelineEntry[]};

/** `item` is a GEDCOM tag with its parent, or a plain description. */
export type LeftOut={item:string;count:number};
/** What a GEDCOM file would add. `fingerprint` ties an import to the file that was reviewed. */
export type GedcomPreview={fingerprint:string;people:number;couples:number;parents:number;facts:number;events:number;sources:number;assumed:number;private:number;left_out:LeftOut[]};
export type GedcomExport={people:number;families:number;events:number;sources:number;withheld:number;left_out:LeftOut[]};

/** The earliest and latest recorded dates at one place, which can be the same. */
export type FamilyPlaces={total:number;places:{place:string;records:number;people:Listed[];first:FamilyDate|null;last:FamilyDate|null}[]};

/** The record and revision a view is editing. Leave it out to add a record. */
export type Edit={id:string;revision:number};
export type RecordKind="person"|"name"|"fact"|"parent_link"|"partnership"|"source"|"citation"|"photo"|"event"|"event_citation"|"event_photo";
/** Records that can name a source. */
export type Cited="name"|"fact"|"parent_link"|"partnership"|"event";
export type Change=
  |{change:"person";edit:Edit;name:string;biography:string}
  |{change:"name";edit?:Edit;person:string;kind:NameKind;value:string;certainty:Certainty}
  |{change:"fact";edit?:Edit;person:string;kind:FactKind;date:FamilyDate|null;place:string;detail:string;certainty:Certainty}
  |{change:"parent_link";edit?:Edit;parent:string;child:string;kind:ParentKind;started:FamilyDate|null;ended:FamilyDate|null;detail:string;certainty:Certainty}
  |{change:"partnership";edit?:Edit;people:[string,string];kind:PartnerKind;started:FamilyDate|null;ended:FamilyDate|null;ending:Ending;detail:string;certainty:Certainty}
  |{change:"source";edit?:Edit;title:string;detail:string}
  |{change:"citation";edit?:Edit;source:string;record:Cited;target:string;detail:string}
  /** `people` are the first participants of a new event. Leave it out of an edit. */
  |{change:"event";edit?:Edit;kind:EventKind;title:string;started:FamilyDate|null;ended:FamilyDate|null;place:string;detail:string;certainty:Certainty;people?:string[]}
  /** A linked photo of this person, or `null` for none. */
  |{change:"portrait";person:string;photo:string|null}
  |{change:"participant";event:Edit;person:string;present:boolean}
  |{change:"archive";record:RecordKind;edit:Edit;archived:boolean}
  |{change:"merge";person:string;into:string}
  |{change:"unmerge";person:string};

const record=(value:unknown):value is Record<string,unknown>=>!!value&&typeof value==="object"&&!Array.isArray(value);
const texts=(value:unknown,...keys:string[]):value is Record<string,unknown>=>record(value)&&keys.every(key=>typeof value[key]==="string");
const list=<T>(value:unknown,item:(value:unknown)=>value is T):value is T[]=>Array.isArray(value)&&value.every(item);
const saved=(value:unknown,...keys:string[]):value is Record<string,unknown>=>
  texts(value,"id",...keys)&&typeof value.archived==="boolean"&&Number.isSafeInteger(value.revision);
const date=(value:unknown)=>value===null||texts(value,"qualifier","start");
const listed=(value:unknown):value is Listed=>texts(value,"id","name");
const person=(value:unknown):value is Person=>saved(value,"name","biography");
const citation=(value:unknown):value is Citation=>saved(value,"source","title","detail");
const evident=(value:unknown,...keys:string[]):value is Record<string,unknown>=>saved(value,"kind","certainty",...keys)&&list(value.citations,citation);
const personName=(value:unknown):value is PersonName=>evident(value,"person","value");
const fact=(value:unknown):value is Fact=>evident(value,"person","place","detail")&&date(value.date);
const related=(value:unknown,...keys:string[]):value is Record<string,unknown>=>evident(value,"detail",...keys)&&date(value.started)&&date(value.ended)&&listed(value.relative);
const parentLink=(value:unknown):value is ParentLink=>related(value,"parent","child");
const pair=(value:unknown):value is [string,string]=>Array.isArray(value)&&value.length===2&&value.every(id=>typeof id==="string");
const partnership=(value:unknown):value is Partnership=>related(value,"ending")&&pair(value.people);

const counts=(value:unknown,...keys:string[]):value is Record<string,unknown>=>record(value)&&keys.every(key=>Number.isSafeInteger(value[key]));
const leftOut=(value:unknown):value is LeftOut=>texts(value,"item")&&counts(value,"count");
export const isGedcomPreview=(value:unknown):value is GedcomPreview=>texts(value,"fingerprint")&&counts(value,"people","couples","parents","facts","events","sources","assumed","private")&&list(value.left_out,leftOut);
export const isGedcomExport=(value:unknown):value is GedcomExport=>counts(value,"people","families","events","sources","withheld")&&list(value.left_out,leftOut);
export const isDatasets=(value:unknown):value is Dataset[]=>list(value,listed);
export const isSources=(value:unknown):value is Source[]=>list(value,(item):item is Source=>saved(item,"title","detail"));
export const isPeople=(value:unknown):value is People=>record(value)&&Number.isSafeInteger(value.total)&&list(value.people,listed);
const STATES:readonly unknown[]=["available","changed","missing","excluded","folder_removed"] satisfies PhotoState[];
const linkedPhoto=(value:unknown):value is LinkedPhoto=>saved(value,"owner","folder","path","version")&&STATES.includes(value.state);
export const isPhotos=(value:unknown):value is LinkedPhotos=>record(value)&&Number.isSafeInteger(value.total)&&list(value.photos,linkedPhoto);
export const isShown=(value:unknown):value is ShownPerson[]=>list(value,(item):item is ShownPerson=>texts(item,"family","name","dataset","id"));
export const isMoved=(value:unknown):value is MovedPhotos=>record(value)&&[value.moved,value.not_found,value.kept].every(Number.isSafeInteger);
/** An image address, or the encoded file for HEIC. */
export type FilePreview={version:string;image:string};
export const isPreview=(value:unknown):value is FilePreview=>texts(value,"version","image");
export const isPortraits=(value:unknown):value is Portrait[]=>list(value,(item):item is Portrait=>texts(item,"person")&&linkedPhoto(item.photo));
export const isEvent=(value:unknown):value is FamilyEvent|null=>value===null||(saved(value,"kind","title","place","detail","certainty")&&date(value.started)&&date(value.ended)
  &&list(value.people,(item):item is FamilyEvent["people"][number]=>texts(item,"id")&&listed(item.shown))&&list(value.citations,citation));
const RECORDS:readonly unknown[]=["fact","partnership","event"] satisfies TimelineEntry["record"][];
export const isTimeline=(value:unknown):value is Timeline=>record(value)&&Number.isSafeInteger(value.total)
  &&list(value.entries,(item):item is TimelineEntry=>texts(item,"id","kind","title","place")&&RECORDS.includes(item.record)&&date(item.started)&&date(item.ended)&&list(item.people,listed));
export const isPlaces=(value:unknown):value is FamilyPlaces=>counts(value,"total")&&list(value.places,(item):item is FamilyPlaces["places"][number]=>texts(item,"place")&&counts(item,"records")&&list(item.people,listed)&&date(item.first)&&date(item.last));
export const isGraph=(value:unknown):value is Graph=>record(value)
  &&list(value.people,(item):item is TreePerson=>texts(item,"id","name")&&date(item.born)&&date(item.died))
  &&list(value.parents,(item):item is Graph["parents"][number]=>texts(item,"parent","child","kind","certainty"))
  &&list(value.couples,(item):item is Graph["couples"][number]=>texts(item,"kind")&&pair(item.people)&&typeof item.ended==="boolean");
export const isProfile=(value:unknown):value is Profile|null=>value===null||(record(value)&&person(value.person)&&list(value.merged,person)
  &&list(value.names,personName)&&list(value.facts,fact)&&list(value.parents,parentLink)&&list(value.children,parentLink)&&list(value.partnerships,partnership));
