import {icon,escape as esc} from './icons.js';
const views=new Set(['library','tracks','artists','favorites','playlist','browser','smart','duplicates','online','files','preferences','audio','now']);
const labels={library:'Библиотека',tracks:'Все треки',artists:'Исполнители',favorites:'Избранное',browser:'Обозреватель',smart:'Умные плейлисты',duplicates:'Дубликаты',online:'Радио и подкасты',files:'Файлы и устройства',preferences:'Настройки',audio:'Аудиоинструменты',now:'Сейчас играет'};
export function snapshot(state){
 return {view:views.has(state.view)?state.view:'library',tab:state.tab==='tracks'?'tracks':'albums',query:String(state.query||'').slice(0,1000),filterAlbum:state.filterAlbum?{album:String(state.filterAlbum.album),artist:String(state.filterAlbum.artist)}:null,filterArtist:state.filterArtist?String(state.filterArtist):null,playlistId:state.playlist?.id||null};
}
export function restore(saved,state){
 const view=views.has(saved?.view)?saved.view:'library';
 const playlist=state.playlists.find(p=>p.id===saved?.playlistId)||null;
 return {view:view==='playlist'&&!playlist?'library':view,tab:saved?.tab==='tracks'?'tracks':'albums',query:typeof saved?.query==='string'?saved.query.slice(0,1000):'',filterAlbum:saved?.filterAlbum&&typeof saved.filterAlbum.album==='string'&&typeof saved.filterAlbum.artist==='string'?saved.filterAlbum:null,filterArtist:typeof saved?.filterArtist==='string'?saved.filterArtist:null,playlist};
}
export class WorkspaceTabs {
 constructor({state,app,render}){
  this.state=state;this.app=app;this.render=render;this.active=0;this.items=[snapshot(state)];
  try{const saved=JSON.parse(localStorage.getItem('lumen-workspace-tabs'));if(Array.isArray(saved?.items)&&saved.items.length){this.items=saved.items.slice(0,12).map(item=>{const normalized=snapshot(restore(item,{playlists:[]}));if(item?.view==='playlist'&&Number.isSafeInteger(item.playlistId)){normalized.view='playlist';normalized.playlistId=item.playlistId;}return normalized;});this.saved=this.items;this.active=Math.max(0,Math.min(this.items.length-1,Math.trunc(Number(saved.active)||0)));}}catch{}
  this.el=document.createElement('nav');this.el.className='workspace-tabs';this.el.ariaLabel='Рабочие вкладки';app.querySelector('#workspace').before(this.el);
  this.el.addEventListener('keydown',e=>{if(!['ArrowLeft','ArrowRight','Home','End'].includes(e.key))return;if(!e.target.closest('[role="tab"]'))return;e.preventDefault();const to=e.key==='Home'?0:e.key==='End'?this.items.length-1:(this.active+(e.key==='ArrowRight'?1:-1)+this.items.length)%this.items.length;this.activate(to);this.el.querySelector('[aria-selected="true"]')?.focus();});
 }
 initialize(){if(this.saved){this.items=this.saved;Object.assign(this.state,restore(this.items[this.active],this.state));this.saved=null;this.app.querySelector('#search').value=this.state.query;}this.sync();}
 capture(){this.items[this.active]=snapshot(this.state);}
 sync(){if(this.saved){this.draw();return;}this.capture();this.draw();try{localStorage.setItem('lumen-workspace-tabs',JSON.stringify({active:this.active,items:this.items}));}catch{}}
 title(item){return item.filterAlbum?.album||item.filterArtist||(item.view==='playlist'?this.state.playlists.find(p=>p.id===item.playlistId)?.name:labels[item.view])||'Библиотека';}
 draw(){
  this.el.innerHTML='<div role="tablist" aria-label="Библиотеки и плейлисты">'+this.items.map((item,i)=>'<div class="workspace-tab '+(i===this.active?'active':'')+'"><button type="button" role="tab" aria-selected="'+(i===this.active)+'" aria-controls="workspace" tabindex="'+(i===this.active?0:-1)+'" data-workspace-tab="'+i+'" title="'+esc(this.title(item))+'">'+esc(this.title(item))+'</button>'+(this.items.length>1?'<button type="button" class="tab-close" data-tab-close="'+i+'" aria-label="Закрыть вкладку '+esc(this.title(item))+'">'+icon('close',13)+'</button>':'')+'</div>').join('')+'</div><button type="button" class="icon-button" id="workspace-tab-add" aria-label="Новая вкладка библиотеки" title="Новая вкладка · ⌘/Ctrl T" '+(this.items.length>=12?'disabled':'')+'>'+icon('plus',16)+'</button>';
  this.el.querySelectorAll('[data-workspace-tab]').forEach(b=>b.onclick=()=>this.activate(Number(b.dataset.workspaceTab)));
  this.el.querySelectorAll('[data-tab-close]').forEach(b=>b.onclick=()=>this.close(Number(b.dataset.tabClose)));
  this.el.querySelector('#workspace-tab-add').onclick=()=>this.add();
 }
 activate(index){this.capture();this.active=index;Object.assign(this.state,restore(this.items[index],this.state));this.app.querySelector('#search').value=this.state.query;this.render();}
 add(){if(this.items.length>=12)return;this.capture();this.items.push(snapshot({...this.state,view:'library',query:'',filterAlbum:null,filterArtist:null,playlist:null}));this.active=this.items.length-1;Object.assign(this.state,restore(this.items[this.active],this.state));this.app.querySelector('#search').value='';this.render();}
 close(index=this.active){if(this.items.length===1)return;this.capture();this.items.splice(index,1);if(index<this.active)this.active--;else if(this.active>=this.items.length)this.active=this.items.length-1;Object.assign(this.state,restore(this.items[this.active],this.state));this.app.querySelector('#search').value=this.state.query;this.render();}
}
