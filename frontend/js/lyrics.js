import {invoke} from './bridge.js';
import {escape as esc} from './icons.js';
import {activeLine} from './library_model.js';
export class LyricsViews {
 constructor(context){this.context=context;this.requests=new Map();this.views=new Map();this.tokens=new WeakMap();}
 invalidate(){this.requests.clear();}
 async load(track,container,force=false){
  const token=Symbol();this.tokens.set(container,token);this.views.delete(container);
  container.innerHTML='<p class="lyrics-message" role="status">Читаем текст…</p>';
  if(force)this.requests.delete(track.id);
  if(!this.requests.has(track.id))this.requests.set(track.id,invoke('get_lyrics',{id:track.id}).catch(e=>{this.requests.delete(track.id);throw e;}));
  try{
   const lyrics=await this.requests.get(track.id);
   if(!container.isConnected||this.tokens.get(container)!==token)return;
   container.innerHTML='<div class="lyrics-source">'+esc(lyrics.source)+(lyrics.synchronized?' · синхронный текст':'')+'</div>'+(lyrics.synchronized?lyrics.lines.map((line,i)=>'<button class="lyric-line" data-line="'+i+'" data-at="'+line.at_ms+'" title="Перейти к '+(line.at_ms/1000).toFixed(1)+' с">'+esc(line.text||'…')+'</button>').join(''):'<p class="lyrics-message">'+esc(lyrics.plain||'Добавьте .lrc рядом с аудиофайлом или найдите текст онлайн.')+'</p><button class="pill compact" data-lyrics-search>Найти в LRCLIB</button>');
   container.querySelectorAll('[data-at]').forEach(b=>b.onclick=()=>this.context.run(()=>invoke('seek',{position:Number(b.dataset.at)/1000})));
   container.querySelector('[data-lyrics-search]')?.addEventListener('click',()=>this.context.run(async()=>{
    const preferences={...this.context.state.preferences,online_lyrics:true};
    await invoke('set_preferences',{preferences});this.context.state.preferences=preferences;await this.load(track,container,true);
   }));
   this.views.set(container,{...lyrics,active:-2});this.sync(this.context.state.status.position);
  }catch(e){if(container.isConnected&&this.tokens.get(container)===token){container.textContent='Не удалось прочитать текст: '+String(e);}}
 }
 sync(position){
  for(const [container,lyrics] of this.views){
   if(!container.isConnected){this.views.delete(container);continue;}
   if(!lyrics.synchronized||container.hidden||!container.clientHeight)continue;
   const active=activeLine(lyrics.lines,position),height=container.clientHeight,width=container.clientWidth;
   if(active===lyrics.active&&height===lyrics.height&&width===lyrics.width)continue;
   lyrics.active=active;lyrics.height=height;lyrics.width=width;
   container.querySelectorAll('[data-line]').forEach(n=>{const current=Number(n.dataset.line)===active;n.classList.toggle('is-current',current);if(current){n.setAttribute('aria-current','true');
    const lineRect=n.getBoundingClientRect(),panelRect=container.getBoundingClientRect();
    const top=container.scrollTop+lineRect.top-panelRect.top-container.clientTop-container.clientHeight/2+lineRect.height/2;
    container.scrollTo({top:Math.max(0,top),behavior:matchMedia('(prefers-reduced-motion: reduce)').matches?'instant':'smooth'});
   }else n.removeAttribute('aria-current');});
  }
 }
}
