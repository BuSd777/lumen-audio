/** A single cancellable scroll animation per lyrics viewport. */
export const LYRICS_SCROLL_MS=440;
export class LyricsScroll {
 /** @param {HTMLElement} container */
 constructor(container){
  this.container=container;this.frame=0;this.target=container.scrollTop;
  this.motion=matchMedia('(prefers-reduced-motion: reduce)');
  this.onInteraction=()=>this.cancel();
  /** @param {KeyboardEvent} event */
  this.onKeyDown=event=>{if(['ArrowUp','ArrowDown','PageUp','PageDown','Home','End',' '].includes(event.key))this.cancel();};
  this.onMotionChange=()=>{
   if(this.motion.matches&&this.frame){const target=this.target;this.cancel();this.container.scrollTop=target;this.target=target;}
  };
  for(const event of ['wheel','touchstart','pointerdown'])container.addEventListener(event,this.onInteraction,{passive:true});
  container.addEventListener('keydown',this.onKeyDown);
  this.motion.addEventListener('change',this.onMotionChange);
 }
 /** @param {number} top */
 to(top){
  this.cancel();
  const container=this.container,start=container.scrollTop;
  const target=Math.max(0,Math.min(top,container.scrollHeight-container.clientHeight));
  this.target=target;
  if(this.motion.matches||Math.abs(target-start)<.5){container.scrollTop=target;return;}
  const started=performance.now();
  /** @param {number} now */
  const tick=now=>{
   if(!container.isConnected||container.hidden||!container.clientHeight){this.cancel();return;}
   const progress=Math.max(0,Math.min(1,(now-started)/LYRICS_SCROLL_MS));
   // Ease out from the actual current position; a new target never jumps back.
   container.scrollTop=start+(target-start)*(1-(1-progress)**3);
   this.frame=progress<1?requestAnimationFrame(tick):0;
  };
  this.frame=requestAnimationFrame(tick);
 }
 cancel(){if(this.frame)cancelAnimationFrame(this.frame);this.frame=0;this.target=this.container.scrollTop;}
 destroy(){
  this.cancel();
  for(const event of ['wheel','touchstart','pointerdown'])this.container.removeEventListener(event,this.onInteraction);
  this.container.removeEventListener('keydown',this.onKeyDown);
  this.motion.removeEventListener('change',this.onMotionChange);
 }
}
