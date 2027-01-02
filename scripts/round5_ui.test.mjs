import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,readdirSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
import {english} from '../frontend/js/messages.js';
import {t,format,getLocale,setLocale,localizedLabels,onLocaleChange,LANGUAGE_KEY} from '../frontend/js/i18n.js';
import {systemMessage} from '../frontend/js/system_messages.js';
import {trackCount,albumCount,fileCount,playCount,skipCount} from '../frontend/js/library_model.js';
import {nowAlbumTarget} from '../frontend/js/beta2_model.js';
import {LibraryGridCache} from '../frontend/js/library_grid.js';
import {icon} from '../frontend/js/icons.js';
const read=file=>readFileSync(new URL('../'+file,import.meta.url),'utf8');

test('first launch and unknown stored locale default to English; only an explicit Russian choice wins',async()=>{
 const before=Object.getOwnPropertyDescriptor(globalThis,'localStorage');
 try{
  for(const value of [null,'','de','en','RU','ru']){
   Object.defineProperty(globalThis,'localStorage',{configurable:true,value:{getItem:key=>{assert.equal(key,LANGUAGE_KEY);return value;}}});
   const i18n=await import('../frontend/js/i18n.js?initial='+encodeURIComponent(String(value)));
   assert.equal(i18n.getLocale(),value==='ru'?'ru':'en');
  }
  Object.defineProperty(globalThis,'localStorage',{configurable:true,get(){throw Error('Storage denied');}});
  const denied=await import('../frontend/js/i18n.js?denied');assert.equal(denied.getLocale(),'en');assert.doesNotThrow(()=>denied.setLocale('ru'));assert.equal(denied.getLocale(),'ru');
 }finally{if(before)Object.defineProperty(globalThis,'localStorage',before);else delete globalThis.localStorage;}
});
test('locale switching persists, updates dynamic labels and emits once; subscriptions can be removed',()=>{
 const before=Object.getOwnPropertyDescriptor(globalThis,'localStorage'),writes=[];
 Object.defineProperty(globalThis,'localStorage',{configurable:true,value:{setItem:(...args)=>writes.push(args)}});
 try{
  setLocale('en',false);let calls=0;const unsubscribe=onLocaleChange(()=>calls++),labels=localizedLabels({library:'Библиотека',settings:'Настройки'});
  assert.equal(labels.library,'Library');assert.ok(Object.isFrozen(labels));
  setLocale('ru');assert.equal(labels.library,'Библиотека');assert.equal(t(' Настройки '),' Настройки ');assert.equal(calls,1);
  setLocale('ru');assert.equal(calls,1);assert.deepEqual(writes.at(-1),[LANGUAGE_KEY,'ru']);
  setLocale('en');assert.equal(labels.settings,'Settings');assert.equal(t(' Настройки '),' Settings ');assert.equal(calls,2);
  unsubscribe();setLocale('ru',false);assert.equal(calls,2);setLocale('en',false);assert.equal(getLocale(),'en');
 }finally{if(before)Object.defineProperty(globalThis,'localStorage',before);else delete globalThis.localStorage;}
});
test('cross-window storage changes update language and document language without writing back',async()=>{
 const beforeWindow=globalThis.window,beforeDocument=globalThis.document;let storage;
 globalThis.window={addEventListener:(event,fn)=>{if(event==='storage')storage=fn;}};globalThis.document={documentElement:{}};
 try{
  const i18n=await import('../frontend/js/i18n.js?cross-window');assert.equal(document.documentElement.lang,'en');
  storage({key:LANGUAGE_KEY,newValue:'ru'});assert.equal(i18n.getLocale(),'ru');assert.equal(document.documentElement.lang,'ru');
  storage({key:'unrelated',newValue:'en'});assert.equal(i18n.getLocale(),'ru');
  storage({key:LANGUAGE_KEY,newValue:null});assert.equal(i18n.getLocale(),'en');assert.equal(document.documentElement.lang,'en');
 }finally{if(beforeWindow===undefined)delete globalThis.window;else globalThis.window=beforeWindow;if(beforeDocument===undefined)delete globalThis.document;else globalThis.document=beforeDocument;}
});
test('all static UI calls and dynamic label maps have a complete English catalogue',()=>{
 const files=readdirSync(new URL('../frontend/js/',import.meta.url)).filter(f=>f.endsWith('.js')&&!['messages.js','i18n.js'].includes(f));let checked=0;
 for(const file of files){const src=read('frontend/js/'+file);for(const match of src.matchAll(/\b(?:tr|t|format)\(('(?:[^'\\]|\\.)*')/g)){const key=runInNewContext(match[1]).trim();assert.ok(Object.hasOwn(english,key),file+': '+key);checked++;}}
 assert.ok(checked>500);for(const [key,value]of Object.entries(english)){assert.ok(value.trim(),key);assert.deepEqual([...key.matchAll(/\{(\w+)\}/g)].map(m=>m[1]).sort(),[...value.matchAll(/\{(\w+)\}/g)].map(m=>m[1]).sort(),key);}
 assert.match(read('frontend/js/parity.js'),/const fields=localizedLabels\(/);assert.match(read('frontend/js/visualizer.js'),/spectrumModes\s*=\s*localizedLabels\(/);
});
test('both locales pluralize tracks, albums, files, plays and skips, including teens and 21',()=>{
 for(const locale of ['en','ru']){
  setLocale(locale,false);
  for(const n of [0,1,2,4,5,11,14,21,22,101,111]){
   const last=n%10,teen=n%100,index=teen>=11&&teen<=14?2:last===1?0:last>=2&&last<=4?1:2;
   for(const [fn,singular,plural,ru]of [[trackCount,'track','tracks',['трек','трека','треков']],[albumCount,'album','albums',['альбом','альбома','альбомов']],[fileCount,'file','files',['файл','файла','файлов']],[playCount,'play','plays',['прослушивание','прослушивания','прослушиваний']],[skipCount,'skip','skips',['пропуск','пропуска','пропусков']]])assert.equal(fn(n),n+' '+(locale==='ru'?ru[index]:n===1?singular:plural));
  }
 }
 setLocale('en',false);
});
test('localization translates known diagnostics and sentences while keeping user values verbatim',()=>{
 const user='Библиотека / \\?\\C:\\Музыка\\Альбом';
 setLocale('en',false);assert.equal(format('Хоткеи недоступны: {error}',{error:user}),'Hotkeys unavailable: '+user);assert.equal(systemMessage(user),user);assert.equal(t(user),user);
 assert.equal(systemMessage('Вывод Shared: микшер ОС'),'Shared output: OS mixer');assert.equal(systemMessage('Импортировано 1 треков'),'Imported: 1 track');assert.equal(systemMessage('Импортировано 21 треков'),'Imported: 21 tracks');
 setLocale('ru',false);assert.equal(systemMessage('Импортировано 21 треков'),'Импортировано: 21 трек');setLocale('en',false);
 assert.match(read('frontend/js/lyrics.js'),/esc\(line\.text/);assert.match(read('frontend/js/parity.js'),/esc\(value\)/);
});
test('album pill targets the playing track album and album artist, with a safe track-list fallback',()=>{
 const song={id:1,title:'Песня',album:'Альбом',artist:'Guest',album_artist:'Various'},other={...song,id:2,album_artist:'Other'};
 assert.deepEqual(nowAlbumTarget(song,[other,song]),{album:'Альбом',artist:'Various'});
 assert.equal(nowAlbumTarget(song,[other]),null);assert.deepEqual(nowAlbumTarget({...song,album_artist:''},[{...song,album_artist:''}]),{album:'Альбом',artist:'Guest'});
 for(const track of [null,undefined,{...song,id:-1},{...song,album:''},{...song,album:'  '},{...song,album:'Без альбома'}])assert.equal(nowAlbumTarget(track,[song]),null);
 const app=read('frontend/js/app.js'),handler=app.match(/function returnToAlbum\(\)\{([^\n]+)\}/)[1];assert.match(handler,/nowAlbumTarget/);assert.match(handler,/openAlbum\(track\)/);assert.match(handler,/navTo\('tracks'\)/);assert.doesNotMatch(handler,/history|tabs\.go|restore/);assert.doesNotMatch(app,/nowReturn/);
 setLocale('en',false);assert.equal(t('К альбому'),'Back to album');setLocale('ru',false);assert.equal(t('К альбому'),'К альбому');setLocale('en',false);
});
test('24px gear has eight identical teeth, a common center and 45-degree rotational/reflection symmetry',()=>{
 const svg=icon('settings',24);assert.match(svg,/viewBox="0 0 24 24"/);assert.match(svg,/stroke-width="2"/);assert.equal([...svg.matchAll(/stroke-width=/g)].length,1);assert.match(svg,/<circle cx="12" cy="12" r="3"/);
 const points=[...svg.match(/<path d="([^"]+)"/)[1].matchAll(/[ML]([\d.]+) ([\d.]+)/g)].map(m=>[Number(m[1])-12,Number(m[2])-12]);assert.equal(points.length,32);
 const present=([x,y])=>points.some(([a,b])=>Math.hypot(a-x,b-y)<.000003);
 for(const [x,y]of points){assert.ok(present([-x,y]));assert.ok(present([x,-y]));assert.ok(present([(x-y)/Math.SQRT2,(x+y)/Math.SQRT2]));}
 for(let i=0;i<8;i++){const [a,b,c]=points.slice(i*4);assert.ok(Math.abs(Math.hypot(a[0]-b[0],a[1]-b[1])-2)<.000002);assert.ok(Math.abs(Math.hypot(c[0]-b[0],c[1]-b[1])-4)<.000002);}
});
class FakeNode extends EventTarget {
 constructor(){super();this.scrollTop=0;this.isConnected=true;this.handlers=new Set();}
 querySelector(){return null;}
 addEventListener(type,fn,options){assert.equal(type,'scroll');assert.equal(options.passive,true);this.handlers.add(fn);super.addEventListener(type,fn,options);}
 removeEventListener(type,fn){this.handlers.delete(fn);super.removeEventListener(type,fn);}
}
test('grid DOM is reused with its scroll position and invalidated on metadata or language change',async()=>{
 const cache=new LibraryGridCache(),tracks=[],nodes=[];let creates=0;const create=()=>{creates++;const n=new FakeNode();nodes.push(n);return n;};
 const first=cache.retain('albums',tracks,'en',create);first.scrollTop=840;first.dispatchEvent(new Event('scroll'));first.isConnected=false;first.scrollTop=0;
 assert.equal(cache.retain('albums',tracks,'en',create),first);first.isConnected=true;await Promise.resolve();assert.equal(first.scrollTop,840);assert.equal(creates,1);
 assert.notEqual(cache.retain('albums',tracks,'ru',create),first);assert.equal(first.handlers.size,0);
 cache.retain('albums',[],'ru',create);assert.equal(nodes[1].handlers.size,0);cache.clear();assert.equal(nodes[2].handlers.size,0);
});
test('grid LRU keeps at most four views and releases evicted scroll listeners',()=>{
 const cache=new LibraryGridCache(),tracks=[],create=()=>new FakeNode(),a=cache.retain('a',tracks,'en',create);
 for(const key of ['b','c','d'])cache.retain(key,tracks,'en',create);cache.retain('a',tracks,'en',create);
 const b=cache.entries.get('b').node;cache.retain('e',tracks,'en',create);assert.equal(cache.entries.size,4);assert.equal(b.handlers.size,0);assert.equal(cache.retain('a',tracks,'en',create),a);cache.clear();assert.equal(a.handlers.size,0);
});
test('wheel lists use native scrolling, contain offscreen cards and do not decode covers repeatedly',()=>{
 const css=readdirSync(new URL('../frontend/styles/',import.meta.url)).filter(f=>f.endsWith('.css')).map(f=>read('frontend/styles/'+f)).join('\n');
 assert.doesNotMatch(css,/scroll-behavior\s*:\s*smooth/);assert.match(css,/\.library-scroll[^}]*scroll-behavior:auto|\.workspace,\.library-scroll,[^}]*scroll-behavior:auto/);
 assert.match(css,/\.album-card,\.artist-card\{content-visibility:auto;contain:layout style paint;contain-intrinsic-size:/);assert.match(css,/\.track-row\{content-visibility:auto;contain:layout style paint;contain-intrinsic-size:auto 72px/);
 const app=read('frontend/js/app.js');assert.match(app,/gridCache\.retain\('artists'/);assert.match(app,/gridCache\.retain\('albums:/);assert.match(app,/artObserver\?\.disconnect\(\)/);assert.match(app,/img\.decoding='async'/);assert.match(app,/img\.loading='lazy'/);assert.match(app,/if\(img\.src!==url\)img\.src=url/);
 for(const f of ['app.js','library_grid.js','parity.js'])assert.doesNotMatch(read('frontend/js/'+f),/addEventListener\(['"]wheel|onwheel\s*=/);
 assert.match(read('frontend/js/lyrics_scroll.js'),/440/);assert.match(css,/@media\(prefers-reduced-motion:reduce\)/);
});
test('native picker captions receive the locale through optional IPC arguments without touching audio logic',()=>{
 const bridge=read('frontend/js/bridge.js');assert.match(bridge,/uiLocale:getLocale\(\)/);
 for(const [file,names]of Object.entries({'main':['add_folder','import_file'],'parity':['choose_cover','organize_preview','export_playlist'],'audio_tools':['choose_ffmpeg','convert_preview','export_autoeq','export_eq_profile'],'services':['radio_import','device_sync_preview'],'typography':['font_import']})){
  const source=read('src-tauri/src/'+file+'.rs');for(const name of names){assert.ok(bridge.includes("'"+name+"'"));assert.match(source,new RegExp('async fn '+name+'\\(\\s*ui_locale: Option<String>'));}assert.match(source,/crate::ui_text\(\s*ui_locale\.as_deref\(\)/);
 }
 assert.match(read('src-tauri/src/main.rs'),/locale == Some\("ru"\)/);
});
