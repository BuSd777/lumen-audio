import {activeWord} from './beta2_model.js';
import {invoke} from './bridge.js';
import {escape as esc} from './icons.js';
import {activeLine} from './library_model.js';
import {lyricsOffset,shiftLyrics,lyricsPosition,offsetLabel} from './lyrics_model.js';
export class LyricsViews {
 constructor(context){this.context=context;this.requests=new Map();this.views=new Map();this.tokens=new WeakMap();this.offsetWrites=Promise.resolve();this.pendingOffsets=new Map();}
 invalidate(){this.requests.clear();}
 offset(id){return lyricsOffset(this.context.state.preferences?.lyrics_offsets_ms?.[id]);}
 applyOffsets(offsets){
  this.persistedOffsets={...offsets};this.refreshOffsets();
 }
 refreshOffsets(){
  const offsets={...this.persistedOffsets};
  for(const [id,pending]of this.pendingOffsets)offsets[id]=pending.value;
  this.context.state.preferences.lyrics_offsets_ms=offsets;
  for(const lyrics of this.views.values()){lyrics.offset=this.offset(lyrics.trackId);lyrics.active=-2;}
  this.updateOffsetControls();this.sync(this.context.state.status.position);
 }
 bindOffsetControls(track,root){
  this.offsetTrack=track;this.offsetRoot=root;
  const toggle=root.querySelector('#lyrics-offset-toggle'),panel=root.querySelector('#lyrics-offset-panel');
  if(!toggle||!panel)return;
  toggle.onclick=()=>{const open=panel.hidden;panel.hidden=!open;toggle.classList.toggle('is-open',open);toggle.setAttribute('aria-expanded',String(open));toggle.setAttribute('aria-pressed',String(open));};
  root.querySelectorAll('[data-lyrics-shift]').forEach(b=>b.onclick=()=>this.saveOffset(track.id,shiftLyrics(this.offset(track.id),Number(b.dataset.lyricsShift))));
  root.querySelector('[data-lyrics-reset]').onclick=()=>this.saveOffset(track.id,0);
  this.updateOffsetControls();
 }
 updateOffsetControls(){
  if(!this.offsetRoot?.isConnected)return;
  const reset=this.offsetRoot.querySelector('[data-lyrics-reset]');if(!reset)return;
  const label=offsetLabel(this.offset(this.offsetTrack.id));reset.textContent=label;reset.ariaLabel='Текущий сдвиг '+label+'. Нажмите, чтобы сбросить в 0.00с';
 }
 saveOffset(id,value){
  const offset=lyricsOffset(value),token=Symbol();
  this.persistedOffsets??={...this.context.state.preferences.lyrics_offsets_ms};
  this.pendingOffsets.set(id,{value:offset,token});this.refreshOffsets();
  const status=this.offsetRoot?.querySelector('[data-offset-status]');if(status)status.textContent='Сдвиг '+offsetLabel(offset);
  this.offsetWrites=this.offsetWrites.catch(()=>{}).then(async()=>{
   await invoke('set_lyrics_offset',{id,offsetMs:offset});
   this.persistedOffsets[id]=offset;
   if(this.pendingOffsets.get(id)?.token===token)this.pendingOffsets.delete(id);
   this.refreshOffsets();
  }).catch(e=>{
   if(this.pendingOffsets.get(id)?.token===token)this.pendingOffsets.delete(id);
   this.refreshOffsets();
   this.context.toast('Не удалось сохранить сдвиг: '+String(e),true);
  });
 }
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
   container.querySelectorAll('button[data-at]').forEach(b=>b.onclick=()=>this.context.run(()=>invoke('seek',{position:Math.max(0,Number(b.dataset.at)/1000+this.offset(track.id)/1000)})));
   container.querySelector('[data-lyrics-search]')?.addEventListener('click',()=>this.context.run(async()=>{
    const preferences={...this.context.state.preferences,online_lyrics:true};
    await invoke('set_preferences',{preferences});this.context.state.preferences=preferences;await this.load(track,container,true);
   }));
   this.views.set(container,{...lyrics,trackId:track.id,offset:this.offset(track.id),active:-2});this.sync(this.context.state.status.position);
  }catch(e){if(container.isConnected&&this.tokens.get(container)===token){container.textContent='Не удалось прочитать текст: '+String(e);}}
 }
 sync(position){
  for(const [container,lyrics] of this.views){
   if(!container.isConnected){this.views.delete(container);continue;}
   if(!lyrics.synchronized||container.hidden||!container.clientHeight)continue;
   const at=lyricsPosition(position,lyrics.offset),active=activeLine(lyrics.lines,at),height=container.clientHeight,width=container.clientWidth;
   container.querySelectorAll('.lyric-word.is-active,.lyric-word.is-sung').forEach(n=>n.classList.remove('is-active','is-sung'));
   const words=[...container.querySelectorAll('[data-line="'+active+'"] .lyric-word')],word=activeWord(lyrics.lines[active]?.words||[],at);words.forEach((n,i)=>{n.classList.toggle('is-active',i===word);n.classList.toggle('is-sung',i<word);});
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
