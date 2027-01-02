import {t as tr} from './i18n.js';
import {invoke,time} from './bridge.js';
import {icon,escape as esc} from './icons.js';
export class OnlineSources {
 constructor(pane){this.pane=pane;this.tab='radio';this.subscription=null;this.favorites=false;}
 render(view){
  if(view!=='online')return false;
  const root=this.pane.main;root.innerHTML=('<div class="view-head"><div><h1>'+tr('Радио и подкасты')+'</h1><p class="view-subtitle">'+tr('Прямой эфир и истории, к которым можно вернуться')+'</p></div></div><div class="source-tabs segmented" aria-label="'+tr('Источники')+'"><button data-source-tab="radio" class="')+(this.tab==='radio'?'active':'')+('">'+tr('Радио')+'</button><button data-source-tab="podcasts" class="')+(this.tab==='podcasts'?'active':'')+('">'+tr('Подкасты')+'</button></div><section id="online-content" aria-live="polite"><p class="parity-note">'+tr('Загружаем сохранённые источники…')+'</p></section>');
  root.querySelectorAll('[data-source-tab]').forEach(b=>b.onclick=()=>{this.tab=b.dataset.sourceTab;this.render('online');});
  this.load();return true;
 }
 async load(){try{const library=await invoke('online_library');const root=this.pane.main.querySelector('#online-content');if(!root)return;this.library=library;if(this.tab==='radio')this.radio(root);else this.podcasts(root);}catch(e){this.pane.toast(String(e),true);}}
 action(button,operation){return this.pane.task(button,async()=>{button.disabled=true;try{await operation();await this.load();}finally{if(button.isConnected)button.disabled=false;}});}
 radio(root){
  const stations=this.library.stations.filter(s=>!this.favorites||s.favorite);
  root.innerHTML=('<form id="radio-add" class="source-form"><label>'+tr('Название')+'<input name="name" type="text" maxlength="300" placeholder="'+tr('Моя радиостанция')+'" required></label><label class="source-url">'+tr('URL потока или M3U / PLS')+'<input name="address" type="url" placeholder="https://…" required></label><button class="pill primary" type="submit">'+tr('Добавить')+'</button></form><div class="source-toolbar"><label class="inline-check"><input id="radio-favorites" type="checkbox" ')+(this.favorites?'checked':'')+('>'+tr(' Только избранное')+'</label><button class="text-button" id="radio-import">'+tr('Импорт M3U / PLS')+'</button></div><div class="source-list">')+(stations.length?stations.map(s=>'<article class="source-row"><div class="source-symbol">'+icon('radio',23)+'</div><div class="source-description"><h2>'+esc(s.name)+'</h2><p title="'+esc(s.url)+'">'+esc(s.url)+'</p></div><button class="icon-button '+(s.favorite?'active':'')+'" data-radio-favorite="'+s.id+'" aria-label="'+(s.favorite?tr('Убрать из избранного'):tr('В избранное'))+'">'+icon('heart',18)+'</button><button class="pill" data-online-play="'+s.id+'">'+icon('play',16)+(tr('Слушать')+'</button><button class="icon-button" data-source-remove="')+s.id+('" aria-label="'+tr('Убрать станцию '))+esc(s.name)+'">'+icon('close',17)+'</button></article>').join(''):'<div class="source-empty"><h2>'+(this.favorites?tr('В избранном пока пусто'):tr('Ваш эфир начинается здесь'))+('</h2><p>'+tr('Добавьте адрес MP3, AAC или Ogg / Icecast. Станции останутся на этом устройстве.')+'</p></div>'))+('</div><p class="parity-note">'+tr('Прямые HTTP(S)-потоки и плейлисты M3U/PLS. HLS и страницы сайтов не поддерживаются.')+'</p>');
  root.querySelector('#radio-add').onsubmit=e=>{e.preventDefault();const form=e.currentTarget;this.action(form.querySelector('button'),()=>invoke('radio_add',{name:form.elements.name.value,address:form.elements.address.value}));};
  root.querySelector('#radio-import').onclick=e=>this.action(e.currentTarget,()=>invoke('radio_import'));
  root.querySelector('#radio-favorites').onchange=e=>{this.favorites=e.target.checked;this.radio(root);};
  root.querySelectorAll('[data-radio-favorite]').forEach(b=>b.onclick=()=>this.action(b,()=>{const id=Number(b.dataset.radioFavorite),s=this.library.stations.find(s=>s.id===id);return invoke('radio_favorite',{id,value:!s.favorite});}));
  this.bind(root);
 }
 podcasts(root){
  const subs=this.library.subscriptions;
  const episodes=this.library.episodes.filter(e=>this.subscription===null||e.subscription===this.subscription);
  root.innerHTML=('<form id="podcast-add" class="source-form"><label class="source-url">'+tr('RSS или Atom подкаста')+'<input name="address" type="url" placeholder="https://…/feed.xml" required></label><button class="pill primary" type="submit">'+tr('Подписаться')+'</button></form><div class="source-toolbar"><label class="podcast-filter">'+tr('Подписка')+'<select id="podcast-subscription"><option value="">'+tr('Все эпизоды')+'</option>')+subs.map(s=>'<option value="'+s.id+'" '+(this.subscription===s.id?'selected':'')+'>'+esc(s.title)+'</option>').join('')+'</select></label>'+(this.subscription!==null?'<button class="text-button" id="podcast-refresh">'+icon('refresh',16)+(tr('Обновить')+'</button><button class="text-button" id="podcast-unsubscribe">'+tr('Отписаться')+'</button>'):'')+'</div><div class="source-list">'+(episodes.length?episodes.map(e=>{const title=subs.find(s=>s.id===e.subscription)?.title||tr('Сохранённый подкаст');return '<article class="source-row episode-row"><div class="source-symbol">'+icon('podcast',23)+'</div><div class="source-description"><h2>'+esc(e.title)+'</h2><p>'+esc(title)+'</p><small>'+esc(e.published)+(e.duration?' · '+time(e.duration):'')+(e.downloaded?tr(' · На устройстве'):'')+'</small>'+(e.position>0?('<p class="episode-position">'+tr('Продолжить с '))+time(e.position)+'</p>':'')+'</div><button class="pill" data-online-play="'+e.id+'">'+icon('play',16)+(e.position>0?tr('Продолжить'):e.downloaded?tr('Слушать'):tr('Скачать и слушать'))+'</button></article>';}).join(''):('<div class="source-empty"><h2>'+tr('Место для ваших подкастов')+'</h2><p>'+tr('Добавьте RSS-подписку. Эпизод скачивается перед первым прослушиванием, позиция сохраняется автоматически.')+'</p></div>'))+('</div><p class="parity-note">'+tr('Обновление подписок — по кнопке. При отписке скачанные эпизоды и позиции сохраняются. Один эпизод — до 512 MiB.')+'</p>');
  root.querySelector('#podcast-add').onsubmit=e=>{e.preventDefault();const form=e.currentTarget;this.action(form.querySelector('button'),async()=>{this.subscription=await invoke('podcast_subscribe',{address:form.elements.address.value});});};
  root.querySelector('#podcast-subscription').onchange=e=>{this.subscription=e.target.value?Number(e.target.value):null;this.podcasts(root);};
  const refresh=root.querySelector('#podcast-refresh');if(refresh)refresh.onclick=()=>this.action(refresh,()=>invoke('podcast_refresh',{id:this.subscription}));
  const unsubscribe=root.querySelector('#podcast-unsubscribe');if(unsubscribe)unsubscribe.onclick=()=>this.action(unsubscribe,async()=>{await invoke('online_remove',{id:this.subscription});this.subscription=null;});
  this.bind(root);
 }
 bind(root){
  root.querySelectorAll('[data-online-play]').forEach(b=>b.onclick=()=>this.action(b,async()=>{const original=b.textContent;b.textContent=tr('Подготавливаем…');try{await invoke('online_play',{id:Number(b.dataset.onlinePlay)});await this.pane.refresh();}finally{if(b.isConnected)b.textContent=original;}}));
  root.querySelectorAll('[data-source-remove]').forEach(b=>b.onclick=()=>this.action(b,()=>invoke('online_remove',{id:Number(b.dataset.sourceRemove)})));
 }
}
