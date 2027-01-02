/** Reuse library DOM across navigation; invalidate when metadata or language changes. */
export class LibraryGridCache {
 constructor(){
  /** @type {Map<string,{node:HTMLElement,top:number,observer:ResizeObserver|null,onScroll:()=>void}>} */
  this.entries=new Map();
  /** @type {object[]|null} */
  this.tracks=null;this.locale='';
 }
 /** @param {{node:HTMLElement,observer:ResizeObserver|null,onScroll:()=>void}} entry */
 release(entry){entry.observer?.disconnect();entry.node.removeEventListener('scroll',entry.onScroll);}
 clear(){for(const entry of this.entries.values())this.release(entry);this.entries.clear();}
 /** @param {string} key @param {object[]} tracks @param {string} locale @param {()=>HTMLElement} create */
 retain(key,tracks,locale,create){
  if(this.tracks!==tracks||this.locale!==locale){this.clear();this.tracks=tracks;this.locale=locale;}
  const cached=this.entries.get(key);
  if(cached){
   this.entries.delete(key);this.entries.set(key,cached);
   queueMicrotask(()=>{if(cached.node.isConnected)cached.node.scrollTop=cached.top;});
   return cached.node;
  }
  const node=create();
  /** @type {{node:HTMLElement,top:number,observer:ResizeObserver|null,onScroll:()=>void}} */
  const entry={node,top:0,observer:null,onScroll:()=>{if(node.isConnected)entry.top=node.scrollTop;}};
  node.addEventListener('scroll',entry.onScroll,{passive:true});
  const grid=node.querySelector('.album-grid,.artist-grid');
  if(grid&&typeof ResizeObserver!=='undefined'){
   let width=0,height=0;
   entry.observer=new ResizeObserver(()=>{
    const card=grid.firstElementChild;
    if(!(card instanceof HTMLElement)||!card.clientWidth||!card.clientHeight)return;
    if(Math.abs(card.clientWidth-width)<1&&Math.abs(card.clientHeight-height)<1)return;
    width=card.clientWidth;height=card.clientHeight;
    const style=/** @type {HTMLElement} */(grid).style;
    style.setProperty('--cover-size',width+'px');style.setProperty('--card-height',height+'px');
   });
   entry.observer.observe(grid);
   if(grid.firstElementChild)entry.observer.observe(grid.firstElementChild);
  }
  this.entries.set(key,entry);
  if(this.entries.size>4){const oldest=this.entries.keys().next().value,entry=oldest===undefined?null:this.entries.get(oldest);if(oldest!==undefined&&entry){this.release(entry);this.entries.delete(oldest);}}
  return node;
 }
}
