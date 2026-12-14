// Estimate a repeat only from three distinct, evenly spaced loss bursts
// during uninterrupted UHD playback. Use the monotonic clock, never a
// hard-coded media timestamp. No background timer or per-frame callbacks.
export class PlaybackCadence {
  private previous?:number;
  private interval?:number;
  private expected?:number;

  reset(){
    this.previous=this.interval=this.expected=undefined;
  }

  sample(now:number,lost:number){
    if(lost>0){
      const gap=this.previous===undefined?undefined:now-this.previous;
      // Count a burst once. Frequent drops already get reactive recovery.
      if(gap!==undefined&&gap<5000)return false;
      this.previous=now;
      this.expected=undefined;
      if(gap!==undefined&&gap>=15000&&gap<=120000){
        // Polling and the grace window each limit timing precision.
        if(this.interval!==undefined&&Math.abs(gap-this.interval)<=1500){
          this.expected=now+(gap+this.interval)/2;
        }
        this.interval=gap;
      }else this.interval=undefined;
      return false;
    }
    if(this.expected===undefined||now<this.expected-1250)return false;
    // Spend at most one 1.5 s grace window. A successful prediction
    // does not renew itself. A missed deadline gets no late request.
    const early=now<this.expected;
    this.expected=undefined;
    return early;
  }
}
