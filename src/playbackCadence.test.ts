import {expect,it} from "vitest";
import {PlaybackCadence} from "./playbackCadence";

it("arms a single early grace window after three evenly spaced losses",()=>{
  const clock=new PlaybackCadence();
  expect(clock.sample(15500,1)).toBe(false);
  expect(clock.sample(16000,2)).toBe(false);
  expect(clock.sample(78500,1)).toBe(false);
  expect(clock.sample(141000,0)).toBe(false);
  expect(clock.sample(142000,1)).toBe(false);
  expect(clock.sample(203500,0)).toBe(false);
  expect(clock.sample(204500,0)).toBe(true);
  expect(clock.sample(205000,0)).toBe(false);
  expect(clock.sample(268000,0)).toBe(false);
});

it("ignores erratic spacing, expired predictions and interrupted playback",()=>{
  const clock=new PlaybackCadence();
  for(const t of [1000,21000,55000])clock.sample(t,1);
  expect(clock.sample(81000,0)).toBe(false);
  clock.sample(89000,1);
  expect(clock.sample(124000,0)).toBe(false);
  clock.sample(125000,1);
  clock.sample(161000,1);
  clock.reset();
  expect(clock.sample(196000,0)).toBe(false);
});

it("requests one early window when replaying measured WebView2 loss times",()=>{
  // Three steady losses after startup in the idle 4K trace.
  // Round observations up to the next monitor sample as real playback does.
  for(const step of [500, 550, 650, 750]){
    const clock=new PlaybackCadence();
    const reported=[15586,78300,142039];
    const expected=reported[2]+(reported[2]-reported[0])/2;
    const calls:number[]=[];
    for(let now=step;now<=270000;now+=step){
      const lost=reported.length&&now>=reported[0]?1:0;
      if(lost)reported.shift();
      if(clock.sample(now,lost))calls.push(now);
    }
    expect(calls).toHaveLength(1);
    expect(calls[0]).toBeLessThan(expected);
    expect(calls[0]+1500).toBeGreaterThan(expected);
  }
});
