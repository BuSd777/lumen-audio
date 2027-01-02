import {activeWord} from './beta2_model.js';
import {invoke} from './bridge.js';
import {escape as esc} from './icons.js';
import {activeLine} from './library_model.js';
export class LyricsViews {
 constructor(context){this.context=context;this.requests=new Map();this.views=new Map();this.tokens=new WeakMap();}
 invalidate(){this.requests.clear();}
 async load(track,container,force=false){
  const token=Symbol();this.tokens.set(container,token);this.views.delete(container);
  if(track.id<0){container.innerHTML='<p class="lyrics-message">Текст доступен для локальной музыки.</p>';return;}
  container.innerHTML='<p class="lyrics-message" role="status">Читаем текст…</p>';
  if(force)this.requests.delete(track.id);
  if(!this.requests.has(track.id))this.requests.set(track.id,invoke('get_lyrics',{id:track.id}).catch(e=>{this.requests.delete(track.id);throw e;}));
  try{
   const lyrics=await this.requests.get(track.id);
   if(!container.isConnected||this.tokens.get(container)!==token)return;
   container.innerHTML='<div class="lyrics-source">'+esc(lyrics.source)+(lyrics.synchronized?' · синхронный текст':'')+'</div>'+'<div class="lyrics-flow">'+(lyrics.synchronized?lyrics.lines.map((line,i)=>'<button class="lyric-line" data-line="'+i+'" data-at="'+line.at_ms+'" title="Перейти к '+(line.at_ms/1000).toFixed(1)+' с">'+(line.words?.length?line.words.map(w=>'<span class="lyric-word" data-word-at="'+w.at_ms+'">'+esc(w.text)+'</span>').join(''):esc(line.text||'…'))+'</button>').join(''):'<p class="lyrics-message">'+esc(lyrics.plain||'Добавьте .lrc рядом с аудиофайлом или найдите текст онлайн.')+'</p><button class="pill compact" data-lyrics-search>Найти в LRCLIB</button>')+'</div>';
   container.querySelectorAll('button[data-at]').forEach(b=>b.onclick=()=>this.context.run(()=>invoke('seek',{position:Number(b.dataset.at)/1000})));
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
   const words=[...container.querySelectorAll('[data-line="'+active+'"] .lyric-word')],at=Math.round(position*1000);const word=activeWord(lyrics.lines[active]?.words||[],at/1000);words.forEach((n,i)=>{n.classList.toggle('is-active',i===word);n.classList.toggle('is-sung',i<word);});
   if(active===lyrics.active&&height===lyrics.height&&width===lyrics.width)continue;
   lyrics.active=active;lyrics.height=height;lyrics.width=width;
   container.querySelectorAll('[data-line]').forEach(n=>{const current=Number(n.dataset.line)===active;n.classList.toggle('is-current',current);n.classList.toggle('is-near',Math.abs(Number(n.dataset.line)-active)<=2);if(current){n.setAttribute('aria-current','true');
    const flow=container.querySelector('.lyrics-flow');
    if(flow){
     // Move the native scrollbar immediately, then animate the inverse offset.
     // This keeps every line reachable by wheel, touch and keyboard while paused.
     const oldScroll=container.scrollTop,shift=new DOMMatrixReadOnly(getComputedStyle(flow).transform).m42;
     flow.style.transition='none';flow.style.transform='none';
     container.scrollTop=Math.max(0,flow.offsetTop+n.offsetTop-container.clientHeight/2+n.offsetHeight/2);
     flow.style.transform='translateY('+(shift+container.scrollTop-oldScroll)+'px)';
     void flow.offsetHeight;
     flow.style.transition='';flow.style.transform='translateY(0)';
    }
   }else n.removeAttribute('aria-current');});
  }
 }
}
