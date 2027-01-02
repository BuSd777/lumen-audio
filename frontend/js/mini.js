import {t as tr,onLocaleChange} from './i18n.js';
import {applyCoverAmbient,applyFonts} from './appearance.js';
import {icon,button} from './icons.js';
import {invoke,listen,artwork,time,initTheme,setTheme} from './bridge.js';
import {Visualizer} from './visualizer.js';
initTheme();document.querySelector('#mini-cover').innerHTML=icon('music',25);
let queue=[],status={},lastId=null,adaptive=true;
const viz=new Visualizer(document.querySelector('#mini-fft'),'bars');
function localize(){
 document.querySelector('#mini-restore').title=tr('Открыть полный плеер');
 document.querySelector('#mini-progress').ariaLabel=tr('Позиция воспроизведения');
 document.querySelector('#mini-fft').ariaLabel=tr('Спектр');
 if(!queue[status.index])document.querySelector('#mini-artist').textContent=tr('Ваша музыка');
 document.querySelector('#mini-controls').innerHTML=button('previous',tr('Предыдущий трек'),'data-action="previous"')+'<button class="play-button" id="mini-play" aria-label="'+tr('Воспроизвести')+'">'+icon('play',18)+'</button>'+button('next',tr('Следующий трек'),'data-action="next"')+button('expand',tr('Открыть полный плеер'),'id="expand"','icon-button mini-restore');
 document.querySelectorAll('[data-action]').forEach(b=>b.onclick=()=>invoke('transport',{action:b.dataset.action}));
 document.querySelector('#mini-play').onclick=()=>invoke('transport',{action:'toggle'});
 document.querySelector('#expand').onclick=()=>invoke('restore_player');
 update(status);
}
function update(s){
 status=s;const t=queue[s.index];
 document.querySelector('#mini-play').innerHTML=icon(s.playing?'pause':'play',18);
 document.querySelector('#mini-play').ariaLabel=s.playing?tr('Пауза'):tr('Воспроизвести');
 document.querySelector('#mini-time').textContent=time(s.position);
 if(document.activeElement!==document.querySelector('#mini-progress')){document.querySelector('#mini-progress').max=t?.duration||100;document.querySelector('#mini-progress').value=s.position||0;}
 if(t&&lastId!==t.id){
  lastId=t.id;document.querySelector('#mini-title').textContent=t.title;document.querySelector('#mini-artist').textContent=t.artist;applyCoverAmbient(t,adaptive);
  artwork(t.artwork).then(url=>{if(url&&lastId===t.id){const img=new Image();img.src=url;img.alt=t.album;document.querySelector('#mini-cover').replaceChildren(img);}});
 }
 if(!s.playing)viz.active=false;
}
localize();onLocaleChange(localize);
document.querySelector('#mini-progress').onchange=e=>invoke('seek',{position:Number(e.target.value)});
document.querySelector('#mini-restore').onclick=()=>invoke('restore_player');
document.addEventListener('keydown',e=>{if(e.code==='Space'&&e.target.tagName!=='INPUT'){e.preventDefault();invoke('transport',{action:'toggle'});}if(e.key==='Escape')invoke('restore_player');});
await listen('preferences-changed',p=>{setTheme(p.appearance.theme);applyFonts(p.appearance);adaptive=p.appearance.adaptive_cover;lastId=null;update(status);});
await listen('queue-changed',q=>{queue=q;});
await listen('playback',update);await listen('spectrum',values=>viz.update(values,status.playing));
const data=await invoke('bootstrap');adaptive=data.preferences.appearance.adaptive_cover;setTheme(data.preferences.appearance.theme);await applyFonts(data.preferences.appearance);queue=data.queue;update(data.status);
await invoke('mini_ready');
