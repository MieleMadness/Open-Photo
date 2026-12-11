/** Keep the contextual action visible near its pointer or keyboard anchor. */
function place(anchor:number,size:number,viewport:number){
  // Prefer the regular gutter, but sacrifice it before clipping the menu.
  const room=Math.max(0,viewport-size);
  const margin=Math.min(8,room/2);
  return Math.max(margin,Math.min(anchor,room-margin));
}
export function revealMenuPosition(x:number,y:number,width:number,height:number,viewportWidth:number,viewportHeight:number){
  return {left:place(x,width,viewportWidth),top:place(y,height,viewportHeight)};
}
