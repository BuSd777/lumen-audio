import {systemMessage} from './system_messages.js';
import {t as tr} from './i18n.js';
import {LyricsScroll} from './lyrics_scroll.js';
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
  const label=offsetLabel(this.offset(this.offsetTrack.id));reset.textContent=label;reset.ariaLabel=tr('Текущий сдвиг ')+label+tr('. Нажмите, чтобы сбросить в 0.00с');
 }
 saveOffset(id,value){
  const offset=lyricsOffset(value),token=Symbol();
  this.persistedOffsets??={...this.context.state.preferences.lyrics_offsets_ms};
  this.pendingOffsets.set(id,{value:offset,token});this.refreshOffsets();
  const status=this.offsetRoot?.querySelector('[data-offset-status]');if(status)status.textContent=tr('Сдвиг ')+offsetLabel(offset);
  this.offsetWrites=this.offsetWrites.catch(()=>{}).then(async()=>{
   await invoke('set_lyrics_offset',{id,offsetMs:offset});
   this.persistedOffsets[id]=offset;
   if(this.pendingOffsets.get(id)?.token===token)this.pendingOffsets.delete(id);
   this.refreshOffsets();
  }).catch(e=>{
   if(this.pendingOffsets.get(id)?.token===token)this.pendingOffsets.delete(id);
   this.refreshOffsets();
   this.context.toast(tr('Не удалось сохранить сдвиг: ')+String(e),true);
  });
 }
 async load(track,container,force=false){
  const token=Symbol();this.tokens.set(container,token);this.views.get(container)?.scroll.destroy();this.views.delete(container);
  if(track.id<0){container.innerHTML=('<p class="lyrics-message">'+tr('Текст доступен для локальной музыки.')+'</p>');return;}
  container.innerHTML=('<p class="lyrics-message" role="status">'+tr('Читаем текст…')+'</p>');
  if(force)this.requests.delete(track.id);
  if(!this.requests.has(track.id))this.requests.set(track.id,invoke('get_lyrics',{id:track.id}).catch(e=>{this.requests.delete(track.id);throw e;}));
  try{
   const lyrics=await this.requests.get(track.id);
   if(!container.isConnected||this.tokens.get(container)!==token)return;
   container.innerHTML='<div class="lyrics-source">'+esc(systemMessage(lyrics.source))+(lyrics.synchronized?tr(' · синхронный текст'):'')+'</div><div class="lyrics-flow">'+(lyrics.synchronized?lyrics.lines.map((line,i)=>'<button class="lyric-line" data-line="'+i+'" data-at="'+line.at_ms+('" title="'+tr('Перейти к '))+(line.at_ms/1000).toFixed(1)+(tr(' с')+'">')+(line.words?.length?line.words.map(w=>'<span class="lyric-word" data-word-at="'+w.at_ms+'">'+esc(w.text)+'</span>').join(''):esc(line.text||'…'))+'</button>').join(''):'<p class="lyrics-message">'+esc(lyrics.plain||tr('Добавьте .lrc рядом с аудиофайлом или найдите текст онлайн.'))+('</p><button class="pill compact" data-lyrics-search>'+tr('Найти в LRCLIB')+'</button>'))+'</div>';
   container.querySelectorAll('button[data-at]').forEach(b=>b.onclick=()=>this.context.run(()=>invoke('seek',{position:Math.max(0,Number(b.dataset.at)/1000+this.offset(track.id)/1000)})));
   container.querySelector('[data-lyrics-search]')?.addEventListener('click',()=>this.context.run(async()=>{
    const preferences={...this.context.state.preferences,online_lyrics:true};
    await invoke('set_preferences',{preferences});this.context.state.preferences=preferences;await this.load(track,container,true);
   }));
   this.views.set(container,{...lyrics,trackId:track.id,offset:this.offset(track.id),active:-2,scroll:new LyricsScroll(container)});this.sync(this.context.state.status.position);
  }catch(e){if(container.isConnected&&this.tokens.get(container)===token){container.textContent=tr('Не удалось прочитать текст: ')+String(e);}}
 }
 sync(position){
  for(const [container,lyrics] of this.views){
   if(!container.isConnected){lyrics.scroll.destroy();this.views.delete(container);continue;}
   if(!lyrics.synchronized||container.hidden||!container.clientHeight){lyrics.scroll.cancel();continue;}
   const at=lyricsPosition(position,lyrics.offset),active=activeLine(lyrics.lines,at),height=container.clientHeight,width=container.clientWidth;
   const word=activeWord(lyrics.lines[active]?.words||[],at);
   if(active!==lyrics.active||word!==lyrics.word){
    container.querySelectorAll('.lyric-word.is-active,.lyric-word.is-sung').forEach(n=>n.classList.remove('is-active','is-sung'));
    const words=container.querySelectorAll('[data-line="'+active+'"] .lyric-word');
    words.forEach((n,i)=>{n.classList.toggle('is-active',i===word);n.classList.toggle('is-sung',i<word);});
    lyrics.word=word;
   }
   if(active===lyrics.active&&height===lyrics.height&&width===lyrics.width)continue;
   lyrics.active=active;lyrics.height=height;lyrics.width=width;
   container.querySelectorAll('[data-line]').forEach(n=>{
    const current=Number(n.dataset.line)===active;
    n.classList.toggle('is-current',current);n.classList.toggle('is-near',Math.abs(Number(n.dataset.line)-active)<=2);
    if(current)n.setAttribute('aria-current','true');else n.removeAttribute('aria-current');
   });
   const line=container.querySelector('[data-line="'+active+'"]'),flow=container.querySelector('.lyrics-flow');
   if(line&&flow)lyrics.scroll.to(flow.offsetTop+line.offsetTop-height/2+line.offsetHeight/2);
   else lyrics.scroll.cancel();
  }
 }
}
