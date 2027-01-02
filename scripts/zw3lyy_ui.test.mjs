import {setLocale} from '../frontend/js/i18n.js';
setLocale('ru',false);
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {fontScale,groupedSearch,bitPerfectAction,activeWord} from '../frontend/js/beta2_model.js';
import {countRu,trackCount,albumCount,artistGroups} from '../frontend/js/library_model.js';
import {lyricsOffset,shiftLyrics,lyricsPosition,offsetLabel,offsetControls} from '../frontend/js/lyrics_model.js';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
const read=file=>readFileSync(new URL('../'+file,import.meta.url),'utf8');
test('independent font scales clamp, snap and preserve numeric profile round-trip',()=>{
 for(const [raw,expected]of [[0,100],[84,85],[88,90],[100,100],[129,130],[149,150],[150,150],[200,150],[NaN,100]])assert.equal(fontScale(raw),expected);
 const p=JSON.parse(JSON.stringify({ui_font_scale:85,lyrics_font_scale:150}));assert.equal(fontScale(p.ui_font_scale),85);assert.equal(fontScale(p.lyrics_font_scale),150);
});
test('grouped search returns whole albums, matching artists and songs with distinct album artists',()=>{
 const tracks=[{id:1,title:'One',artist:'Artist',album_artist:'Artist',album:'Album test',year:2020},{id:2,title:'Two',artist:'Artist',album_artist:'Artist',album:'Album test',year:2020},{id:3,title:'Other',artist:'Other',album_artist:'Other',album:'Album test',year:2021}];
 const result=groupedSearch(tracks,'ALBUM TEST');assert.equal(result.albums.length,2);assert.deepEqual(result.albums[0].map(t=>t.id),[1,2]);assert.equal(result.tracks.length,3);
 assert.equal(groupedSearch(tracks,'Artist').artists.length,1);assert.equal(groupedSearch(tracks,'one').tracks.length,1);assert.deepEqual(groupedSearch(tracks,'missing'),{albums:[],artists:[],tracks:[]});assert.equal(tracks.length,3);
});
test('Bit-Perfect action follows actual output, toggles off and exposes Shared retry',()=>{
 assert.equal(bitPerfectAction({bit_perfect:true},{exclusive:true},true).action,'disable');
 assert.match(bitPerfectAction({bit_perfect:true},{exclusive:false},true).label,/недоступен.*Shared.*Повторить/);
 assert.match(bitPerfectAction({bit_perfect:false},{exclusive:true},true).label,/Включить/);
 assert.equal(bitPerfectAction(null,{},false).action,'enable');
});
test('word highlight uses explicit timestamps, handles backward seek, rejects damaged order',()=>{
 const words=[{at_ms:1000},{at_ms:1600}];assert.equal(activeWord(words,.9),-1);assert.equal(activeWord(words,1.6),1);assert.equal(activeWord(words,1.1),0);assert.equal(activeWord([],9),-1);assert.equal(activeWord([{at_ms:2000},{at_ms:1000}],3),-1);
});
test('sticky navigation, optional services and native controls keep integration contracts',()=>{
 const app=read('frontend/js/app.js'),css=read('frontend/styles/beta2.css'),prefs=read('frontend/js/preferences.js'),connections=read('frontend/js/connections.js');
 assert.ok(app.includes('album-sticky-bar')&&app.includes('now-sticky-bar')&&app.includes('now-album-open')&&app.includes('now-artist-open'));
 assert.match(css,/album-sticky-bar[^}]*position:sticky[^}]*width:fit-content[^}]*background:transparent/);assert.match(css,/prefers-reduced-motion/);assert.match(prefs,/set_font_preferences/);assert.match(prefs,/min="85" max="150" step="5"/);assert.match(connections,/data-lastfm-section/);
 assert.ok(app.includes("b.dataset.view==='online'&&!a.show_online_services"));assert.match(read('frontend/js/audio.js'),/signal-actions'\)\.hidden=false/);
});
test('lyrics offset uses exact 100 ms steps, track-independent values and reversible seek math',()=>{
 let offset=0;for(let i=0;i<3;i++)offset=shiftLyrics(offset,100);assert.equal(offset,300);
 assert.equal(shiftLyrics(shiftLyrics(offset,-100),-100),100);
 assert.equal(shiftLyrics(0,-100),-100);assert.equal(offsetLabel(-100),'-0.10с');assert.equal(offsetLabel(100),'+0.10с');assert.equal(offsetLabel(0),'0.00с');
 assert.equal(lyricsPosition(1.7,100),1.6);assert.equal(activeWord([{at_ms:1000},{at_ms:1600}],lyricsPosition(1.7,100)),1);assert.equal(activeWord([{at_ms:1000},{at_ms:1600}],lyricsPosition(1.699,100)),0);
 assert.equal(lyricsOffset(NaN),0);assert.equal(lyricsOffset(60001),60000);assert.equal(shiftLyrics(-60000,-100),-60000);
 const saved=JSON.parse(JSON.stringify({1:100,2:-200}));assert.equal(lyricsPosition(2,saved[1]),1.9);assert.equal(lyricsPosition(2,saved[2]),2.2);assert.equal(lyricsPosition(1.9+saved[1]/1000,saved[1]),1.9);
 assert.match(offsetControls(),/lyrics-offset-panel[^>]*hidden/);assert.match(offsetControls(),/data-lyrics-reset/);
 const app=read('frontend/js/app.js'),lyrics=read('frontend/js/lyrics.js');
 assert.match(app,/button\('clock'.*id="lyrics-offset-toggle".*button\('wave'/);assert.match(lyrics,/aria-expanded/);assert.match(lyrics,/set_lyrics_offset/);assert.match(lyrics,/panel.hidden=!open/);
});
test('rapid lyric offset writes preserve the latest value across delayed events and recover on failure',async()=>{
 const previousWindow=globalThis.window,requests=[],notices=[],saved={};let views;
 globalThis.window={__TAURI__:{core:{invoke:(command,args)=>new Promise((resolve,reject)=>requests.push({command,args,finish(){saved[args.id]=args.offsetMs;views.applyOffsets(saved);resolve();},fail(){reject(Error('fixture write failure'));}}))}}};
 try{
  const {LyricsViews}=await import('../frontend/js/lyrics.js');
  views=new LyricsViews({state:{preferences:{lyrics_offsets_ms:{}},status:{position:0}},toast:message=>notices.push(message)});
  const tick=()=>new Promise(resolve=>setImmediate(resolve));
  views.saveOffset(1,100);views.saveOffset(1,200);views.saveOffset(2,-100);await tick();
  assert.equal(requests.length,1);requests[0].finish();
  assert.equal(views.offset(1),200);assert.equal(views.offset(2),-100);
  views.saveOffset(1,shiftLyrics(views.offset(1),100));await tick();
  assert.equal(requests[1].args.offsetMs,200);requests[1].finish();assert.equal(views.offset(1),300);await tick();
  requests[2].finish();await tick();requests[3].finish();await views.offsetWrites;
  assert.deepEqual(saved,{1:300,2:-100});assert.equal(views.pendingOffsets.size,0);
  views.saveOffset(1,400);await tick();requests[4].fail();await views.offsetWrites;
  assert.equal(views.offset(1),300);assert.equal(views.offset(2),-100);assert.equal(notices.length,1);
 }finally{globalThis.window=previousWindow;}
});
test('local Enhanced LRC is loaded before online/cache fallback, with only explicit word timestamps',()=>{
 const rust=read('src-tauri/src/parity.rs'),loader=read('crates/player-library/src/lyrics.rs'),parser=read('crates/player-library/src/lyrics_lrc.rs'),ui=read('frontend/js/lyrics.js'),css=read('frontend/styles/typography.css');
 const get=rust.slice(rust.indexOf('pub async fn get_lyrics'));
 assert.ok(get.indexOf('lyrics::load')<get.indexOf('lyrics-cache'));assert.ok(get.indexOf('if lyrics.synchronized')<get.indexOf('lrclib::lookup'));
 assert.match(loader,/prefer_local/);assert.match(loader,/line\.words\.is_empty/);assert.match(parser,/invalid_or_missing_word_timing_falls_back_without_invention/);
 assert.match(ui,/line\.words\?\.length\?line\.words\.map/);assert.match(ui,/activeWord\(lyrics\.lines\[active\]\?\.words\|\|\[\],at\)/);
 assert.match(css,/is-current:hover\{color:#ffffff[^}]*font-weight:700[^}]*opacity:1/);assert.match(css,/lyric-word\.is-active\{color:#ffffff/);
});
test('quiet chrome keeps distinct navigation, a single settings entry and red filled favorites',()=>{
 const app=read('frontend/js/app.js'),parity=read('frontend/js/parity.js'),audio=read('frontend/js/audio.js'),tabs=read('frontend/js/tabs.js'),css=read('frontend/styles/beta2.css');
 for(const file of ['frontend/index.html','frontend/js/preferences.js'])assert.doesNotMatch(read(file),/Audiophile|Аудиофильский/i);
 assert.equal(JSON.parse(read('src-tauri/tauri.conf.json')).app.windows[0].title,'Lumen Audio');
 assert.doesNotMatch(app,/signal-open/);assert.doesNotMatch(parity,/\['preferences','Настройки'/);assert.match(app,/nav\('playing',tr\('Сейчас играет'\)/);assert.match(audio,/icon\('eq'\).*tr\('Аудио и DSP'\)/);
 assert.doesNotMatch(parity,/\['browser','Обозреватель','browser'\]/);assert.match(parity,/\['duplicates',tr\('Дубликаты'\),'copies'\]/);
 assert.doesNotMatch(tabs,/workspace-tab|role="tablist"/);assert.match(tabs,/workspace-history/);assert.match(tabs,/go\(delta\)/);
 assert.match(css,/now-view\{[^}]*overflow:hidden/);assert.match(app,/class="screen-reader-only" id="spectrum-caption"/);
 assert.match(css,/\[data-icon=heart\]\{fill:#ef4444;stroke:#ef4444/);assert.doesNotMatch(app,/dock-favorite/);assert.match(css,/track-row\{min-height:72px/);
});
test('artist cards group local albums and select available artwork without modifying the library',()=>{
 const tracks=[{id:1,artist:'Артист',album_artist:'Артист',album:'Первый'},{id:2,artist:'Артист',album_artist:'Артист',album:'Первый',artwork:'local.jpg'},{id:3,artist:'Артист',album_artist:'Артист',album:'Второй'},{id:4,artist:'Другой',album_artist:'Другой',album:'Альбом'}];
 const before=JSON.stringify(tracks),groups=artistGroups(tracks),artist=groups.find(g=>g.name==='Артист');
 assert.equal(artist.albums,2);assert.equal(artist.tracks.length,3);assert.equal(artist.cover.artwork,'local.jpg');assert.equal(groups.find(g=>g.name==='Другой').cover,tracks[3]);assert.equal(JSON.stringify(tracks),before);
 assert.match(read('frontend/styles/beta2.css'),/\.artist-grid\{display:grid;grid-template-columns:repeat\(auto-fill,minmax\(200px,1fr\)\)/);
 assert.match(read('frontend/js/app.js'),/class="cover-button artist-cover"/);
});
test('Russian counts handle singular, few, plural and teens',()=>{
 for(const [count,track,album]of [[0,'треков','альбомов'],[1,'трек','альбом'],[2,'трека','альбома'],[4,'трека','альбома'],[5,'треков','альбомов'],[11,'треков','альбомов'],[14,'треков','альбомов'],[21,'трек','альбом'],[22,'трека','альбома'],[111,'треков','альбомов']]){
  assert.equal(trackCount(count),count+' '+track);assert.equal(albumCount(count),count+' '+album);
 }
 assert.equal(countRu(101,'файл','файла','файлов'),'101 файл');
});
test('fullscreen hides external chrome, uses opaque square roots and supports Esc/F11',()=>{
 const app=read('frontend/js/app.js'),parity=read('frontend/js/parity.js'),css=read('frontend/styles/beta2.css'),rust=read('src-tauri/src/parity.rs');
 assert.match(css,/html\.is-fullscreen[^}]*border-radius:0!important;background-color:#101a22/);
 assert.match(css,/\.theater \.now-sticky-bar,\.theater \.dock[^}]*display:none!important/);
 assert.match(css,/\.theater \.fullscreen-controls\{display:flex/);assert.match(app,/class="fullscreen-controls"/);assert.match(app,/id="fullscreen-progress"/);
 assert.match(app,/e\.key==='F11'[^}]*setTheater\(!parity\.theater\)/);assert.match(app,/e\.key==='Escape'[^}]*parity\?\.escape/);assert.match(parity,/if\(this\.theater\)this\.setTheater\(false\)/);
 assert.match(rust,/set_background_color/);assert.match(rust,/square_corners/);assert.match(rust,/set_fullscreen\(enabled\)/);
});

function fontHasGlyph(bytes,codepoint){
 let cmap=0;for(let i=0;i<bytes.readUInt16BE(4);i++){const record=12+i*16;if(bytes.toString('ascii',record,record+4)==='cmap')cmap=bytes.readUInt32BE(record+8);}
 assert.ok(cmap,'TTF cmap exists');
 for(let i=0;i<bytes.readUInt16BE(cmap+2);i++){
  const table=cmap+bytes.readUInt32BE(cmap+4+i*8+4),format=bytes.readUInt16BE(table);
  if(format===12){for(let j=0;j<bytes.readUInt32BE(table+12);j++){const group=table+16+j*12,start=bytes.readUInt32BE(group),end=bytes.readUInt32BE(group+4);if(codepoint>=start&&codepoint<=end&&bytes.readUInt32BE(group+8)+codepoint-start>0)return true;}}
  if(format===4&&codepoint<=65535){const count=bytes.readUInt16BE(table+6)/2,end=table+14,start=end+2*count+2,delta=start+2*count,range=delta+2*count;for(let j=0;j<count;j++)if(codepoint>=bytes.readUInt16BE(start+2*j)&&codepoint<=bytes.readUInt16BE(end+2*j)){const offset=bytes.readUInt16BE(range+2*j),change=bytes.readInt16BE(delta+2*j),glyph=offset?bytes.readUInt16BE(range+2*j+offset+2*(codepoint-bytes.readUInt16BE(start+2*j))):codepoint;if(glyph&&((glyph+change)&65535))return true;}}
 }
 return false;
}
test('official locally bundled Google Sans has SIL OFL 1.1 and actual А-Яа-яЁё glyphs',()=>{
 const bytes=readFileSync(new URL('../frontend/fonts/GoogleSans.ttf',import.meta.url)),provenance=JSON.parse(read('frontend/fonts/GoogleSans.ttf.json'));
 assert.equal(createHash('sha256').update(bytes).digest('hex'),provenance.sha256);assert.equal(bytes.length,provenance.bytes);assert.match(read('frontend/fonts/GoogleSans-OFL.txt'),/SIL OPEN FONT LICENSE Version 1\.1/);
 const letters=Array.from({length:64},(_,i)=>String.fromCodePoint(0x410+i)).join('')+'Ёё';for(const character of letters)assert.ok(fontHasGlyph(bytes,character.codePointAt(0)),character);
 assert.match(read('frontend/js/appearance.js'),/google:'Google Sans'/);assert.match(read('src-tauri/src/typography.rs'),/"google"/);assert.match(read('frontend/styles/typography.css'),/GoogleSans\.ttf/);
 const preferences=read('frontend/js/preferences.js');assert.match(preferences,/Предпросмотр/);assert.match(preferences,/font-settings-grid/);assert.match(preferences,/font-previews/);
});
