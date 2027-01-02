import {t as tr} from './i18n.js';
import {icon} from './icons.js';
const views=new Set(['library','tracks','artists','favorites','playlist','duplicates','online','files','preferences','audio','now']);
export const normalizeView=view=>views.has(view)?view:'library';
export function snapshot(state){
 if(!views.has(state.view))return snapshot({view:'library'});
 return {view:views.has(state.view)?state.view:'library',tab:state.tab==='tracks'?'tracks':'albums',query:String(state.query||'').slice(0,1000),filterAlbum:state.filterAlbum?{album:String(state.filterAlbum.album),artist:String(state.filterAlbum.artist)}:null,filterArtist:state.filterArtist?String(state.filterArtist):null,playlistId:state.playlist?.id||null};
}
export function restore(saved,state){
 if(!views.has(saved?.view))saved={view:'library'};
 const view=normalizeView(saved.view);
 const playlist=state.playlists.find(p=>p.id===saved?.playlistId)||null;
 return {view:view==='playlist'&&!playlist?'library':view,tab:saved?.tab==='tracks'?'tracks':'albums',query:typeof saved?.query==='string'?saved.query.slice(0,1000):'',filterAlbum:saved?.filterAlbum&&typeof saved.filterAlbum.album==='string'&&typeof saved.filterAlbum.artist==='string'?saved.filterAlbum:null,filterArtist:typeof saved?.filterArtist==='string'?saved.filterArtist:null,playlist};
}
export class WorkspaceTabs {
 constructor({state,app,render}){
  this.state=state;this.app=app;this.render=render;this.items=[];this.index=-1;this.ready=false;this.travelling=false;
  this.el=document.createElement('nav');this.el.className='workspace-history';this.el.ariaLabel=tr('История навигации');
  this.el.innerHTML=('<button type="button" class="icon-button" data-history="-1" aria-label="'+tr('Назад')+'" title="'+tr('Назад · Alt ←')+'">')+icon('back')+('</button><button type="button" class="icon-button" data-history="1" aria-label="'+tr('Вперёд')+'" title="'+tr('Вперёд · Alt →')+'">')+icon('arrow')+'</button>';
  app.querySelector('.search-box').before(this.el);
  this.el.querySelectorAll('[data-history]').forEach(b=>b.onclick=()=>this.go(Number(b.dataset.history)));
  this.localize();this.draw();
 }
 localize(){
  this.el.ariaLabel=tr('История навигации');
  for(const [step,label,title]of [[-1,tr('Назад'),tr('Назад · Alt ←')],[1,tr('Вперёд'),tr('Вперёд · Alt →')]]){const button=this.el.querySelector('[data-history="'+step+'"]');button.ariaLabel=label;button.title=title;}
 }
 initialize(){this.ready=true;this.sync();}
 capture(){if(this.ready&&this.index>=0)this.items[this.index]=snapshot(this.state);}
 sync(){
  if(!this.ready)return;
  const next=snapshot(this.state);
  if(!this.travelling&&JSON.stringify(this.items[this.index])!==JSON.stringify(next)){
   this.items.splice(this.index+1);this.items.push(next);
   if(this.items.length>100)this.items.shift();
   this.index=this.items.length-1;
  }
  this.travelling=false;this.draw();
 }
 draw(){this.el.querySelector('[data-history="-1"]').disabled=this.index<=0;this.el.querySelector('[data-history="1"]').disabled=this.index<0||this.index>=this.items.length-1;}
 go(delta){
  const next=this.index+delta;if(next<0||next>=this.items.length)return;
  this.capture();this.index=next;this.travelling=true;
  Object.assign(this.state,restore(this.items[this.index],this.state));this.app.querySelector('#search').value=this.state.query;this.render();
 }
}
