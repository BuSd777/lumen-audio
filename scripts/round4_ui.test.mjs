import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {LyricsScroll,LYRICS_SCROLL_MS} from '../frontend/js/lyrics_scroll.js';
import {normalizeView,snapshot,restore,WorkspaceTabs} from '../frontend/js/tabs.js';
const read=file=>readFileSync(new URL('../'+file,import.meta.url),'utf8');

test('Now Playing and dock keep one favorite and one queue entry with separate lyric controls',()=>{
 const app=read('frontend/js/app.js');
 assert.doesNotMatch(app,/dock-favorite|now-queue|syncDockFavorite/);
 assert.match(app,/button\('queue',tr\('Открыть очередь'\),'id="queue-open"'\)/);
 assert.match(app,/\$\('#queue-open'\)\.onclick=toggleQueue/);
 assert.match(app,/id="now-favorite" aria-pressed/);
 assert.match(app,/\$\('#now-favorite'\)\.onclick=\(\)=>toggleFavorite\(t.id\)/);
 assert.match(app,/button\('lyrics',tr\('Показать текст'\),'id="show-lyrics"'\)/);
 assert.match(app,/id="lyrics-offset-toggle" aria-controls="lyrics-offset-panel"/);
 assert.match(read('frontend/styles/beta2.css'),/fill:#ef4444;stroke:#ef4444/);
});
test('sidebar has no removed navigation or playlist block; queue saving and backend import stay intact',()=>{
 const app=read('frontend/js/app.js'),parity=read('frontend/js/parity.js'),prefs=read('frontend/js/preferences.js');
 assert.doesNotMatch(app,/ПЛЕЙЛИСТЫ|Сохранить очередь|Импорт MusicBee|id="(?:playlists|new-playlist|import|add-sidebar|source-count)"/);
 const navigation=parity.slice(parity.indexOf('for(const [view,label,name]'),parity.indexOf('this.online=new'));
 assert.doesNotMatch(navigation,/browser|smart|online/);
 assert.doesNotMatch(prefs,/browser:'Обозреватель'|smart:'Умные плейлисты'|online:'Радио и подкасты'/);
 assert.match(app,/invoke\('save_playlist'/);assert.match(app,/id="playlist-form"/);
 assert.match(read('src-tauri/src/main.rs'),/import_file/);
 assert.match(read('frontend/js/files.js'),/state.playlists.map/);
 const css=read('frontend/styles/beta2.css');
 assert.match(css,/@media\(max-height:719px\)\{\.sidebar-scroll\{scrollbar-width:none\}\.sidebar-scroll::-webkit-scrollbar\{display:none/);
 assert.doesNotMatch(css,/scrollbar-gutter:stable|scrollbar-width:thin/);
});
test('obsolete active routes and history restore the unfiltered library; saved playlists remain valid',()=>{
 const state={playlists:[{id:7,name:'Saved',tracks:[1,2]}]};
 for(const view of ['browser','smart','playlists','unknown']){
  const saved={view,query:'missing',filterAlbum:{album:'gone',artist:'gone'},filterArtist:'gone',playlistId:7,tab:'tracks'};
  assert.equal(normalizeView(view),'library');
  const next=restore(saved,state);
  assert.equal(next.view,'library');assert.equal(next.query,'');assert.equal(next.filterAlbum,null);assert.equal(next.filterArtist,null);assert.equal(next.playlist,null);
  assert.equal(snapshot(saved).view,'library');assert.equal(snapshot(saved).query,'');
  const search={value:'missing'};let renders=0;
  const history=Object.assign(Object.create(WorkspaceTabs.prototype),{ready:true,index:1,items:[saved,{view:'tracks'}],state:{...state,view:'tracks'},app:{querySelector:()=>search},render:()=>renders++});
  history.go(-1);assert.equal(history.state.view,'library');assert.equal(search.value,'');assert.equal(renders,1);
 }
 assert.equal(restore({view:'playlist',playlistId:7},state).playlist.name,'Saved');
 assert.equal(normalizeView('audio'),'audio');
 assert.match(read('frontend/js/app.js'),/state.view!==normalizeView\(state.view\).*restoreNavigation\(null,state\)/);
});

function environment(t,{reduced=false}={}){
 const originals=new Map(),frames=new Map(),events=new Map();let now=0,id=0;
 const install=(key,value)=>{originals.set(key,Object.getOwnPropertyDescriptor(globalThis,key));Object.defineProperty(globalThis,key,{configurable:true,writable:true,value});};
 const motion={matches:reduced,addEventListener:(_,fn)=>motion.changed=fn,removeEventListener:()=>motion.changed=null};
 const container={scrollTop:0,scrollHeight:5000,clientHeight:200,isConnected:true,hidden:false,addEventListener:(event,fn)=>events.set(event,fn),removeEventListener:event=>events.delete(event)};
 install('performance',{now:()=>now});install('matchMedia',()=>motion);
 install('requestAnimationFrame',fn=>{frames.set(++id,fn);return id;});install('cancelAnimationFrame',key=>frames.delete(key));
 const scroll=new LyricsScroll(container);
 t.after(()=>{scroll.destroy();for(const [key,descriptor]of originals)if(descriptor)Object.defineProperty(globalThis,key,descriptor);else delete globalThis[key];});
 return {scroll,container,frames,events,motion,tick(time){now=time;const callbacks=[...frames.values()];frames.clear();callbacks.forEach(fn=>fn(time));}};
}
test('lyrics scroll eases monotonically for 440 ms and stops exactly at the target',t=>{
 const {scroll,container,frames,tick}=environment(t);assert.equal(LYRICS_SCROLL_MS,440);
 scroll.to(1000);assert.equal(container.scrollTop,0);
 const positions=[];for(const now of [110,220,330,440]){tick(now);positions.push(container.scrollTop);}
 assert.ok(positions.every((value,i)=>value>(positions[i-1]??0)));
 assert.ok(positions[1]>750&&positions[1]<1000);assert.equal(container.scrollTop,1000);assert.equal(frames.size,0);
});
test('rapid line changes, seeks and offset retargets cancel the old animation without an immediate jump',t=>{
 const {scroll,container,frames,tick}=environment(t);
 scroll.to(1500);tick(110);const first=container.scrollTop;
 scroll.to(2500);assert.equal(container.scrollTop,first);assert.equal(frames.size,1);
 tick(150);assert.ok(container.scrollTop>first);const second=container.scrollTop;
 scroll.to(100);assert.equal(container.scrollTop,second);assert.equal(frames.size,1);
 tick(260);assert.ok(container.scrollTop<second&&container.scrollTop>100);
 tick(590);assert.equal(container.scrollTop,100);assert.equal(frames.size,0);
});
test('reduced motion is immediate, clamps bounds and snaps a running animation on a live preference change',t=>{
 const {scroll,container,frames,motion,tick}=environment(t,{reduced:true});
 scroll.to(6000);assert.equal(container.scrollTop,4800);assert.equal(frames.size,0);
 scroll.to(-100);assert.equal(container.scrollTop,0);
 motion.matches=false;scroll.to(2000);tick(100);assert.ok(container.scrollTop>0&&container.scrollTop<2000);
 motion.matches=true;motion.changed();assert.equal(container.scrollTop,2000);assert.equal(frames.size,0);
});
test('wheel, touch, pointer and scroll keys interrupt follow; hidden or detached views cancel; destroy releases listeners',t=>{
 const {scroll,container,frames,events,motion,tick}=environment(t);
 for(const event of ['wheel','touchstart','pointerdown']){scroll.to(1000);events.get(event)();assert.equal(frames.size,0);}
 for(const key of ['ArrowDown','PageUp','Home','End',' ']){scroll.to(1000);events.get('keydown')({key});assert.equal(frames.size,0);}
 scroll.to(1000);container.hidden=true;tick(20);assert.equal(frames.size,0);container.hidden=false;
 scroll.to(1000);container.isConnected=false;tick(40);assert.equal(frames.size,0);
 scroll.destroy();assert.equal(events.size,0);assert.equal(motion.changed,null);
});
test('line and Enhanced LRC transitions use stable metrics and reduced-motion CSS',()=>{
 const css=read('frontend/styles/typography.css'),layout=read('frontend/styles/beta2.css');
 assert.match(css,/font-weight:700;line-height:1.6/);
 assert.match(css,/transition:opacity \.3s cubic-bezier\(0.22, 1, 0.36, 1\),color \.3s cubic-bezier\(0.22, 1, 0.36, 1\),transform \.3s cubic-bezier\(0.22, 1, 0.36, 1\)/);
 assert.match(css,/lyric-word\{color:inherit;transition:color \.24s cubic-bezier\(0.22, 1, 0.36, 1\)/);
 for(const rule of css.match(/[^{}]*\{[^{}]*\}/g)||[])if(rule.includes('.is-current'))assert.doesNotMatch(rule,/font-size:/);
 assert.match(css,/transform:scale\(1.03\)/);
 assert.match(layout,/@media\(prefers-reduced-motion:reduce\)[^}]*transition:none!important;transform:none!important/);
 const lyrics=read('frontend/js/lyrics.js');assert.doesNotMatch(lyrics,/DOMMatrixReadOnly|void flow.offsetHeight|flow.style.transform/);
 assert.match(lyrics,/lyrics.scroll.to/);assert.match(lyrics,/lyrics.scroll.destroy/);
});
