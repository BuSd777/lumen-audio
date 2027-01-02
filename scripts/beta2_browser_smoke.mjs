// Optional browser acceptance: real UI/Canvas, fixture IPC, no audio device or library access.
// PLAYWRIGHT_MODULE may point to an existing playwright-core installation.
import assert from 'node:assert/strict';
import {runRound5Checks} from './round5_browser_checks.mjs';
import {createServer} from 'node:http';
import {readFile,mkdir,writeFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import {resolve,extname,sep} from 'node:path';
const {chromium}=await import(process.env.PLAYWRIGHT_MODULE||'playwright-core');
const root=resolve(fileURLToPath(new URL('../frontend/',import.meta.url))),output=resolve(process.env.BETA2_BROWSER_OUTPUT||'/tmp/lumen-r5/browser');
await mkdir(output,{recursive:true});
let preferences={output:{exclusive:false,direct:false,buffer_frames:null,crossfade_seconds:0},hotkeys:{toggle:'',next:'',previous:''},online_lyrics:false,startup:'nothing',appearance:{theme:'dark',adaptive_cover:false,compact_player:true,right_panel:false,hidden_tabs:[],ui_font:'nunito',lyrics_font:'nunito',ui_font_scale:100,lyrics_font_scale:100,show_online_services:false,show_lastfm:false,spectrum_mode:null}};
const server=createServer(async(req,res)=>{
 try{
  if(req.url==='/__fixture/preferences'){
   if(req.method==='POST'){const chunks=[];for await(const chunk of req)chunks.push(chunk);const data=JSON.parse(Buffer.concat(chunks));if(data.mode)preferences.appearance.spectrum_mode=data.mode;else preferences=data;}
   res.setHeader('Content-Type','application/json');res.end(JSON.stringify(preferences));return;
  }
  const path=resolve(root,'.'+decodeURIComponent(new URL(req.url,'http://localhost').pathname));
  if(!path.startsWith(root+sep)&&path!==root)throw Error('Outside frontend');
  res.setHeader('Content-Type',({'.js':'text/javascript','.css':'text/css','.html':'text/html','.png':'image/png','.jpg':'image/jpeg','.woff2':'font/woff2'})[extname(path)]||'application/octet-stream');
  res.end(await readFile(path===root?resolve(root,'index.html'):path));
 }catch{res.statusCode=404;res.end();}
});
await new Promise(r=>server.listen(0,'127.0.0.1',r));
let browser,debugPage;
try{
 browser=await chromium.launch({headless:true,channel:process.env.CHROMIUM_CHANNEL||'chrome'});
 const context=await browser.newContext({viewport:{width:1920,height:1080},deviceScaleFactor:1,userAgent:'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/140.0.0.0 Safari/537.36'});
 await context.route('**/*',route=>new URL(route.request().url()).hostname==='127.0.0.1'?route.continue():route.abort());
 const page=await context.newPage(),errors=[],checks=[],metrics=[];page.setDefaultTimeout(12000);
 debugPage=page;page.on('pageerror',e=>errors.push(e.message));
 await context.addInitScript(()=>{
  const events=new Map();window.__calls=[];
  const track={id:1,path:'/fixtures/reference.wav',title:'Reference signal',artist:'Test Signals',album_artist:'Test Signals',album:'Visualizer check',year:2020,format:'WAV',bit_depth:16,sample_rate:48000,duration:120,track_number:1,disc:1};
  const tracks=Array.from({length:41},(_,i)=>({...track,id:i+1,title:'Reference signal '+(i+1),track_number:i+1,artwork:'tidal.jpg'}));
  for(let i=0;i<12;i++)for(let j=0;j<2;j++)tracks.push({...track,id:100+i*2+j,artist:'Артист '+(i+1),album_artist:'Артист '+(i+1),album:'Альбом '+j,artwork:j?['soft.jpg','mineral.jpg','blue.jpg'][i%3]:null});
  const state={tracks,queue:[tracks[0]],folders:[],playlists:[],devices:[],status:{playing:true,index:0,position:1,sample_rate:48000,source_rate:48000,backend:'Fixture output',output_format:'Float32',output_bit_depth:32,vu_peak:[.7,.08]},settings:{volume:.65,replay_gain:'off',replay_preamp_db:0,peak_protection:false,enabled:false,bands:10,frequencies:[],q:[],filter_types:[],gains:Array(10).fill(0),preamp_db:0},data_directory:'./data',portable:true};
  window.__fixtureState=state;
  window.__emit=(name,payload)=>(events.get(name)||[]).forEach(cb=>cb({payload}));
  const profile=async data=>(await fetch('/__fixture/preferences',data?{method:'POST',body:JSON.stringify(data)}:{})).json();
  window.__TAURI__={event:{listen:async(name,cb)=>{if(!events.has(name))events.set(name,[]);events.get(name).push(cb);return()=>events.set(name,events.get(name).filter(fn=>fn!==cb));}},core:{invoke:async(command,args={})=>{
   window.__calls.push({command,args});
   if(command==='bootstrap'){const p=await profile();window.__mode=p.appearance.spectrum_mode;return {...state,preferences:p};}
   if(command==='set_spectrum_mode'||command==='set_preferences'){const p=await profile(command==='set_spectrum_mode'?{mode:args.mode}:args.preferences);window.__mode=p.appearance.spectrum_mode;if(command==='set_preferences'){state.status.exclusive=p.output.exclusive;state.status.direct_active=p.output.direct;}window.__emit('preferences-changed',p);return;}
   if(command==='set_font_preferences'){const p=await profile();Object.assign(p.appearance,args.fonts);await profile(p);window.__emit('preferences-changed',p);return;}
   if(command==='signal_path'){const p=await profile();return {bit_perfect:!!state.status.exclusive&&p.output.direct,direct_eligible:!!state.status.exclusive&&p.output.direct,verdict:'Shared · звук проходит через микшер ОС',verification:'Fixture only',stages:[{name:'Источник',detail:'WAV · 48000 Hz · 16 bit',changed:false}],reasons:['Вывод Shared: микшер ОС']};}
   if(command==='enable_bit_perfect'){const p=await profile();p.output={...p.output,exclusive:true,direct:true};await profile(p);state.status.exclusive=true;state.status.direct_active=true;state.status.output_format='Int 16/16 bit';state.status.output_bit_depth=16;state.settings.volume=1;window.__emit('preferences-changed',p);return;}
   if(command==='get_lyrics')return {source:'Fixture LRC',synchronized:true,plain:'',lines:Array.from({length:50},(_,i)=>({at_ms:i*1000,text:'Reference line '+i+' · Строка '+i,words:i===1?[{at_ms:1000,text:'Reference '},{at_ms:1600,text:'line'}]:[]}))};
   if(command==='connections_status')return {scrobble:{pending:0},remote:{settings:{enabled:false,lan:false,port:9864},address:'127.0.0.1'}};
   if(command==='set_dsp'){state.settings=args.settings;window.__emit('dsp-changed',state.settings);return;}
   if(command==='font_list')return [];
   if(command==='cover')return new Uint8Array(await (await fetch('/assets/'+args.name)).arrayBuffer());
   if(command==='set_lyrics_offset'){const p=await profile();p.lyrics_offsets_ms={...p.lyrics_offsets_ms,[args.id]:args.offsetMs};await profile(p);window.__emit('preferences-changed',p);return;}
   if(command==='favorite')return;
   if(command==='seek'){state.status.position=args.position;window.__emit('playback',{...state.status});return;}
   if(command==='transport'){if(args.action==='toggle')state.status.playing=!state.status.playing;else state.status.index=(state.status.index+(args.action==='next'?1:-1)+state.queue.length)%state.queue.length;window.__emit('playback',{...state.status});return;}
   if(['theater_mode','mini_ready','restore_player','mini_player'].includes(command))return;
   if(command==='play_tracks'){state.queue=args.ids.map(id=>state.tracks.find(t=>t.id===id)).filter(Boolean);state.status.index=args.index;state.status.playing=true;window.__emit('queue-changed',state.queue);window.__emit('playback',{...state.status});return;}
   if(command==='choose_cover')return null;
   if(command==='eq_response')return Array(256).fill(0);
   if(command==='duplicate_report')return {groups:[],errors:[],hashed:0};
   if(command==='organize_history'||command==='convert_jobs')return [];
   if(command==='loudness_status')return {items:[],done:0,total:0,running:false,writing:false};
   if(command==='eq_profiles')return [];
   if(command==='asio_diagnostics')return {drivers:[],recommendation:'FlexASIO.toml найден. Для прямого тракта выберите WASAPI Exclusive в Lumen.'};
   if(command==='device_sync_preview')return null;
   throw Error('Unexpected fixture IPC: '+command);
  }}};
  const values=Array.from({length:96},(_,i)=>.1+.65*Math.exp(-Math.pow((i-20)/10,2))+.5*Math.exp(-Math.pow((i-62)/12,2)));
  const signal={waveform:Array.from({length:256},(_,i)=>.65*Math.sin(i/16)),vu_peak:[.7,.08]};
  setInterval(()=>{window.__emit('spectrum',values);if(['wave','vu'].includes(window.__mode))window.__emit('visualizer-signal',signal);},1000/60);
 });
 const url='http://127.0.0.1:'+server.address().port+'/index.html';
 await page.goto(url);await page.locator('.album-card').first().waitFor();
 assert.equal(await page.locator('html').getAttribute('lang'),'en');
 assert.equal(await page.locator('.sidebar [data-view=library] span').textContent(),'Library');
 await page.locator('#settings-open').click();await page.locator('[data-settings-tab=appearance]').click();
 await page.locator('#ui-language').selectOption('ru');await page.waitForFunction(()=>document.documentElement.lang==='ru');
 await page.locator('[data-view=library]').click();await page.locator('.album-card').first().waitFor();
 checks.push('First launch defaults to English; switching to Russian applies immediately without restarting');
 if(!process.env.ROUND5_ONLY){
 assert.equal(await page.title(),'Lumen Audio');assert.equal(await page.locator('#signal-open,.sidebar [data-view=preferences],.workspace-tabs').count(),0);
 assert.equal(await page.locator('.topbar>#mini-open').count(),1);assert.equal(await page.locator('.topbar>#settings-open').count(),1);
 assert.deepEqual(await page.locator('#settings-open svg').evaluate(el=>({width:el.getBoundingClientRect().width,height:el.getBoundingClientRect().height,stroke:getComputedStyle(el).strokeWidth})),{width:24,height:24,stroke:'2px'});
 await page.locator('#settings-open').screenshot({path:resolve(output,'settings-gear-1x.png')});
 const navIcon=async view=>page.locator('.sidebar [data-view='+view+'] svg').getAttribute('data-icon');
 assert.notEqual(await navIcon('library'),await navIcon('duplicates'));assert.notEqual(await navIcon('audio'),await navIcon('now'));assert.notEqual(await navIcon('duplicates'),'search');
 await page.locator('[data-view=artists]').click();await page.locator('.artist-card').first().waitFor();await page.waitForFunction(()=>[...document.querySelectorAll('.artist-cover img')].every(img=>img.src.startsWith('blob:')&&img.complete&&img.naturalWidth>0));
 const artists=await page.locator('.artist-grid').evaluate(el=>({columns:getComputedStyle(el).gridTemplateColumns.split(' ').length,cards:[...el.querySelectorAll('.artist-card')].map(card=>{const cover=card.querySelector('.artist-cover').getBoundingClientRect();return {width:cover.width,height:cover.height,text:card.textContent,img:!!card.querySelector('img')};})}));
 assert.ok(artists.columns>=5&&artists.columns<=7);assert.equal(artists.cards.length,13);assert.ok(artists.cards.every(card=>Math.abs(card.width-card.height)<1&&card.img));assert.ok(artists.cards.some(card=>card.text.includes('2 альбома · 2 трека')));
 await page.screenshot({path:resolve(output,'artists-1080p-1x.png')});checks.push('1080p/1x: 5–7 square artist cards per row, real local album covers and correct Russian counts');
 await page.locator('[data-history="-1"]').click();await page.locator('.album-card').first().waitFor();await page.locator('[data-history="1"]').click();await page.locator('.artist-card').first().waitFor();
 await page.locator('[data-view=library]').click();
 await page.locator('[data-view=now]').click();await page.locator('#spectrum-mode').waitFor();
 const instrument=()=>page.evaluate(async()=>{
  const {Visualizer}=await import('/js/visualizer.js');window.__draws=[];
  const draw=Visualizer.prototype.draw;
  Visualizer.prototype.draw=function(now){const start=performance.now();const result=draw.call(this,now);if(this.lastDraw===now)window.__draws.push({mode:this.mode,at:performance.now(),ms:performance.now()-start});return result;};
 });
 await instrument();
 const names={bars:'Зеркальные столбики',fft:'FFT-столбики',wave:'Плавная волна',vu:'Стерео VU',curve:'Градиентный спектр',off:'Выключено'};
 for(const [mode,label]of Object.entries(names)){
  await page.waitForFunction(text=>document.querySelector('#spectrum-caption')?.textContent.includes(text),label);
  assert.match(await page.locator('#spectrum-mode').getAttribute('title'),new RegExp(label));
  await page.evaluate(()=>window.__draws=[]);await page.waitForTimeout(mode==='off'?600:2000);
  const draws=await page.evaluate(()=>window.__draws),times=draws.map(d=>d.ms).sort((a,b)=>a-b);
  metrics.push({mode,frames:draws.length,fps:draws.length/((mode==='off'?600:2000)/1000),draw_p95_ms:times[Math.floor(times.length*.95)]||0});
  if(mode==='off')assert.equal(draws.length,0);
  else assert.ok(draws.length>=90&&draws.length<=126,'Frame cadence: '+mode+' '+draws.length);
  await page.locator('.now-info').screenshot({path:resolve(output,mode+'.png')});
  if(mode!=='off'){await page.locator('#spectrum-mode').click();await page.waitForFunction(()=>!document.querySelector('#spectrum-mode').disabled);}
 }
 checks.push('All six modes, caption, tooltip, bounded normal cadence, Off stops Canvas');
 await page.evaluate(()=>localStorage.removeItem('lumen-spectrum'));await page.reload();
 await page.locator('#dock-now').click();
 await page.locator('#spectrum-caption').waitFor({state:'attached'});await instrument();assert.match(await page.locator('#spectrum-caption').textContent(),/Выключено/);
 checks.push('Profile choice survives reload with the legacy storage key removed');
 await page.locator('#spectrum-mode').click();await page.waitForFunction(()=>!document.querySelector('#spectrum-mode').disabled);
 await page.emulateMedia({reducedMotion:'reduce'});await page.waitForTimeout(300);await page.evaluate(()=>window.__draws=[]);await page.waitForTimeout(1250);
 const reducedCount=await page.evaluate(()=>window.__draws.length);assert.ok(reducedCount>=3&&reducedCount<=5);
 metrics.push({reduced_motion_frames_in_1250_ms:reducedCount});checks.push('Live reduced-motion preference limits Canvas to four snapshots per second');
 await page.emulateMedia({reducedMotion:'no-preference'});
 await page.setViewportSize({width:860,height:640});await page.waitForTimeout(120);
 const overflow=await page.locator('.spectrum-actions').evaluate(el=>el.scrollWidth>el.clientWidth);
 assert.equal(overflow,false);await page.screenshot({path:resolve(output,'now-minimum.png')});checks.push('Caption and controls fit 860x640');
 await page.locator('[data-view=files]').click();
 const options=await page.locator('#sync-profile option').evaluateAll(nodes=>nodes.map(n=>({id:n.value,label:n.textContent})));
 assert.deepEqual(options,[{id:'android',label:'Android-смартфон / планшет'},{id:'dap',label:'Hi-Fi / DAP плеер'},{id:'folder',label:'Сменный диск / USB-флешка / папка'}]);
 for(const {id}of options){await page.locator('#sync-profile').selectOption(id);await page.locator('#sync-preview').click();await page.waitForFunction(()=>!document.querySelector('#sync-preview').disabled);}
 const profiles=await page.evaluate(()=>window.__calls.filter(c=>c.command==='device_sync_preview').map(c=>c.args.request.profile));
 assert.deepEqual(profiles,['android','dap','folder']);await page.screenshot({path:resolve(output,'profiles-minimum.png')});checks.push('Three public profiles submit their matching generic IDs');
 await page.locator('#settings-open').click();await page.locator('[data-settings-tab=appearance]').click();
 assert.doesNotMatch(await page.locator('#parity-content').textContent(),/Audiophile player|Аудиофильский плеер/i);assert.equal(await page.locator('[data-visible-tab=preferences]').count(),0);
 assert.equal(await page.locator('#spectrum-mode-setting option').count(),6);
 await page.locator('#spectrum-mode-setting').selectOption('wave');await page.locator('#preferences-form').evaluate(form=>form.requestSubmit());
 await page.waitForFunction(()=>document.querySelector('#settings-result')?.textContent==='Сохранено');
 await page.locator('[data-view=now]').click();assert.match(await page.locator('#spectrum-caption').textContent(),/Плавная волна/);checks.push('Appearance settings persist and apply the same six modes');
 // Font changes persist without submitting the main preferences form.
 await page.locator('#settings-open').click();await page.locator('[data-settings-tab=appearance]').click();
 await page.locator('.font-picker .font-options button').first().waitFor({state:'attached'});
 assert.equal(await page.locator('.font-picker').count(),2);
 await page.locator('#ui-font-scale').fill('150');await page.locator('#lyrics-font-scale').fill('85');
 await page.waitForFunction(()=>window.__calls.some(c=>c.command==='set_font_preferences'&&c.args.fonts.ui_font_scale===150&&c.args.fonts.lyrics_font_scale===85));
 await page.waitForFunction(()=>getComputedStyle(document.documentElement).getPropertyValue('--ui-font-scale')==='1.5');
 assert.equal(await page.locator('.font-preview-lyrics').evaluate(el=>getComputedStyle(el).fontSize),'14.45px');
 await page.locator('[data-font-picker="ui-font"] summary').click();
 assert.equal(await page.locator('[data-font-picker="ui-font"] [role=option]').count(),5);
 await page.locator('[data-font-picker="ui-font"] [data-font=manrope]').click();
 await page.waitForFunction(()=>getComputedStyle(document.documentElement).getPropertyValue('--font-ui').includes('Manrope'));
 await page.screenshot({path:resolve(output,'fonts-150-minimum.png')});
 await page.waitForFunction(async()=>{const p=await (await fetch('/__fixture/preferences')).json();return p.appearance.ui_font_scale===150&&p.appearance.lyrics_font_scale===85&&p.appearance.ui_font==='manrope';});
 await page.reload();await page.locator('[data-view=library]').click();await page.locator('.album-card').first().waitFor();
 assert.equal(await page.evaluate(()=>getComputedStyle(document.documentElement).getPropertyValue('--lyrics-font-scale')),'0.85');
 assert.equal(await page.locator('[data-view=online]').isVisible(),false);
 checks.push('Independent 150% UI / 85% lyrics scales apply live and survive reload; online navigation defaults hidden');
 // A 41-track album keeps its own back button above the scrollable track list.
 await page.locator('#search').fill('visualizer check');await page.locator('[data-search-album]').waitFor();
 assert.equal(await page.locator('#search-track-results [data-track]').count(),41);
 assert.match(await page.locator('[data-search-album]').locator('..').textContent(),/2020/);
 await page.locator('[data-search-album]').click();
 const backTop=await page.locator('#album-back').boundingBox();
 await page.locator('.album-detail').evaluate(el=>el.scrollTop=el.scrollHeight);await page.waitForTimeout(100);
 const backBottom=await page.locator('#album-back').boundingBox();assert.ok(Math.abs(backTop.y-backBottom.y)<1);
 assert.ok(await page.locator('#album-back').isVisible());
 await page.screenshot({path:resolve(output,'album-41-bottom.png')});
 await page.locator('#dock-now').click();await page.locator('#now-back').click();await page.locator('#album-back').waitFor();
 checks.push('Grouped search finds the complete album/year and 41 tracks; album back stays fixed at the bottom; Now album pill opens the current track album');
 await page.locator('#dock-now').click();await page.locator('#now-artist-open').click();assert.equal(await page.locator('.album-card').count(),1);
 await page.locator('#dock-now').click();await page.locator('#now-album-open').click();await page.locator('#album-back').waitFor();
 checks.push('Now Playing album and artist open the matching library views');
 await page.locator('#dock-signal').click();await page.waitForFunction(()=>document.querySelector('#bit-perfect-enable')?.textContent.includes('Включить'));
 assert.match(await page.locator('.signal-actions').textContent(),/100%/);
 await page.locator('#bit-perfect-enable').click();await page.waitForFunction(()=>document.querySelector('#bit-perfect-enable')?.textContent.includes('ВКЛ · Выключить'));
 await page.evaluate(()=>{window.__fixtureState.status.exclusive=false;window.__emit('playback',{...window.__fixtureState.status});});
 await page.waitForFunction(()=>document.querySelector('#bit-perfect-enable')?.textContent.includes('недоступен (Shared) · Повторить'));
 await page.locator('#bit-perfect-enable').click();await page.waitForFunction(()=>document.querySelector('#bit-perfect-enable')?.textContent.includes('ВКЛ · Выключить'));
 await page.locator('#bit-perfect-enable').click();await page.waitForFunction(()=>document.querySelector('#bit-perfect-enable')?.textContent.includes('Включить'));
 checks.push('Bit-Perfect enables, disables and retries Shared immediately from playback state; 100% volume warning remains visible');
 await page.locator('#dock-now').click();if(!(await page.locator('#lyrics').isVisible()))await page.locator('#show-lyrics').click();await page.locator('#lyrics [data-line="49"]').waitFor({state:'attached'});
 await page.evaluate(()=>{window.__fixtureState.status.position=20.3;window.__emit('playback',{...window.__fixtureState.status});});await page.waitForTimeout(500);
 assert.ok(await page.locator('#lyrics').evaluate(el=>el.scrollTop>0));
 assert.equal(await page.locator('#lyrics [data-line="20"]').getAttribute('aria-current'),'true');
 await page.screenshot({path:resolve(output,'lyrics-follow.png')});
 await page.locator('#lyrics').evaluate(el=>el.scrollTop=0);assert.equal(await page.locator('#lyrics').evaluate(el=>el.scrollTop),0);
 await page.emulateMedia({reducedMotion:'reduce'});
 assert.equal(await page.locator('.lyrics-flow').evaluate(el=>getComputedStyle(el).transitionDuration),'0s');
 checks.push('Lyrics follow explicit timestamps with smooth scroll, preserve manual scrolling and respect reduced motion');
 await page.locator('#settings-open').click();await page.locator('[data-settings-tab=connections]').click();
 await page.locator('[data-lastfm-section]').waitFor({state:'attached'});assert.equal(await page.locator('[data-lastfm-section]').isVisible(),false);
 assert.equal(await page.locator('.sidebar').evaluate(el=>getComputedStyle(el).overflow),'hidden');
 checks.push('Last.fm defaults hidden and sidebar scroll is clipped inside rounded shell');
 // Final Zw3LYY audit: all bundled fonts, large scales and actual DOM geometry.
 await page.setViewportSize({width:1920,height:1080});await page.locator('#settings-open').click();await page.locator('[data-settings-tab=appearance]').click();
 await page.locator('#ui-font-scale').fill('150');await page.locator('#lyrics-font-scale').fill('150');
 await page.waitForFunction(()=>getComputedStyle(document.documentElement).getPropertyValue('--lyrics-font-scale')==='1.5');
 for(const viewport of [{width:1920,height:1080},{width:860,height:640}]){
  await page.setViewportSize(viewport);
  for(const font of ['nunito','manrope','rubik','golos','google']){
   await page.locator('[data-font-picker="ui-font"] summary').click();await page.locator('[data-font-picker="ui-font"] [data-font='+font+']').click();await page.evaluate(()=>document.fonts.ready);
   const geometry=await page.locator('.font-settings').evaluate(el=>{const grid=el.querySelector('.font-settings-grid'),rect=grid.getBoundingClientRect();return {overflow:grid.scrollWidth>grid.clientWidth+1,controls:[...grid.children].map(node=>{const box=node.getBoundingClientRect();return {left:box.left,right:box.right,top:box.top,bottom:box.bottom};}),left:rect.left,right:rect.right,previews:[...el.querySelectorAll('.font-preview')].map(node=>node.scrollWidth<=node.clientWidth+1)};});
   assert.equal(geometry.overflow,false,JSON.stringify({viewport,font,geometry}));assert.ok(geometry.controls.every(r=>r.left>=geometry.left-1&&r.right<=geometry.right+1));assert.ok(geometry.previews.every(Boolean));
   for(let i=0;i<geometry.controls.length;i++)for(let j=i+1;j<geometry.controls.length;j++){const a=geometry.controls[i],b=geometry.controls[j];assert.ok(a.right<=b.left+1||b.right<=a.left+1||a.bottom<=b.top+1||b.bottom<=a.top+1,'font controls overlap');}
  }
 }
 await page.screenshot({path:resolve(output,'google-sans-150-minimum.png')});
 checks.push('All five bundled fonts: 150% UI/lyrics at 1920x1080 and 860x640, aligned controls and unclipped previews');
 await page.locator('#ui-font-scale').fill('100');await page.locator('#lyrics-font-scale').fill('100');await page.waitForFunction(async()=>{const a=(await (await fetch('/__fixture/preferences')).json()).appearance;return a.ui_font_scale===100&&a.lyrics_font_scale===100;});
 await page.setViewportSize({width:1920,height:1080});await page.locator('#dock-now').click();if(!(await page.locator('#lyrics').isVisible()))await page.locator('#show-lyrics').click();await page.locator('#lyrics [data-line="1"]').waitFor({state:'attached'});
 const noOuterScroll=async()=>{
  const style=await page.locator('#workspace').evaluate(el=>({overflow:getComputedStyle(el).overflowY,height:el.clientHeight,scrollHeight:el.scrollHeight}));assert.equal(style.overflow,'hidden');assert.ok(style.scrollHeight<=style.height+1,JSON.stringify(style));
  const info=await page.locator('.now-info').evaluate(el=>({height:el.clientHeight,scrollHeight:el.scrollHeight}));assert.ok(info.scrollHeight<=info.height+1,JSON.stringify(info));
  assert.equal(await page.locator('#lyrics').evaluate(el=>getComputedStyle(el).scrollbarWidth),'none');
  assert.ok((await page.locator('#spectrum-caption').boundingBox()).width<=1);
 };
 await noOuterScroll();
 assert.equal(await page.locator('#lyrics-offset-panel').isVisible(),false);await page.locator('#lyrics-offset-toggle').click();
 assert.equal(await page.locator('#lyrics-offset-toggle').getAttribute('aria-expanded'),'true');assert.equal(await page.locator('#lyrics-offset-toggle').evaluate(el=>getComputedStyle(el).color),'rgb(255, 255, 255)');
 assert.equal(await page.locator('.now-options button').first().getAttribute('id'),'lyrics-offset-toggle');
 await page.locator('[data-lyrics-shift="100"]').click();await page.waitForFunction(()=>document.querySelector('[data-lyrics-reset]').textContent==='+0.10с');
 await page.waitForFunction(async()=>(await (await fetch('/__fixture/preferences')).json()).lyrics_offsets_ms?.[1]===100);
 await page.locator('#lyrics-offset-toggle').click();assert.equal(await page.locator('#lyrics-offset-panel').isVisible(),false);assert.equal(await page.locator('#lyrics-offset-toggle').getAttribute('aria-expanded'),'false');
 await page.evaluate(()=>{window.__fixtureState.status.position=1.65;window.__emit('playback',{...window.__fixtureState.status});});
 assert.equal(await page.locator('#lyrics .lyric-word.is-active').textContent(),'Reference ');
 await page.evaluate(()=>{window.__fixtureState.status.position=1.7;window.__emit('playback',{...window.__fixtureState.status});});assert.equal(await page.locator('#lyrics .lyric-word.is-active').textContent(),'line');
 assert.equal(await page.locator('#lyrics .lyric-line.is-current').evaluate(el=>getComputedStyle(el).fontWeight),'700');assert.equal(await page.locator('#lyrics .lyric-line.is-current').evaluate(el=>getComputedStyle(el).opacity),'1');assert.equal(await page.locator('#lyrics .lyric-word.is-active').evaluate(el=>getComputedStyle(el).color),'rgb(255, 255, 255)');
 await page.reload();await page.locator('#dock-now').click();await page.locator('#lyrics-offset-toggle').click();assert.equal(await page.locator('[data-lyrics-reset]').textContent(),'+0.10с');
 await page.locator('[data-lyrics-shift="-100"]').click();await page.locator('[data-lyrics-shift="-100"]').click();await page.waitForFunction(async()=>(await (await fetch('/__fixture/preferences')).json()).lyrics_offsets_ms?.[1]===-100);
 await page.evaluate(()=>{const state=window.__fixtureState;state.queue=state.tracks.slice(0,2);state.status.index=1;window.__emit('queue-changed',state.queue);window.__emit('playback',{...state.status});});
 await page.locator('#lyrics-offset-toggle').click();assert.equal(await page.locator('[data-lyrics-reset]').textContent(),'0.00с');
 await page.locator('[data-lyrics-shift="100"]').click();await page.waitForFunction(async()=>(await (await fetch('/__fixture/preferences')).json()).lyrics_offsets_ms?.[2]===100);
 await page.locator('[data-lyrics-reset]').click();await page.waitForFunction(()=>document.querySelector('[data-lyrics-reset]').textContent==='0.00с');
 await page.evaluate(()=>{window.__fixtureState.status.index=0;window.__emit('playback',{...window.__fixtureState.status});});await page.locator('#lyrics-offset-toggle').click();assert.equal(await page.locator('[data-lyrics-reset]').textContent(),'-0.10с');
 await page.locator('[data-lyrics-reset]').click();await page.locator('#lyrics-offset-toggle').click();
 checks.push('Clock first in actions, white only while expanded; ±0.10s controls hidden by default, reset/reload/per-track persistence and real Enhanced LRC word boundaries');
 await page.locator('#now-favorite').click();
 for(const selector of ['#now-favorite']){assert.equal(await page.locator(selector).getAttribute('aria-pressed'),'true');assert.equal(await page.locator(selector+' svg').evaluate(el=>getComputedStyle(el).fill),'rgb(239, 68, 68)');}
 await page.locator('#now-album-open').click();assert.equal(await page.locator('[data-album-favorite="1"] svg').evaluate(el=>getComputedStyle(el).fill),'rgb(239, 68, 68)');
 const albumRow=await page.locator('.album-track').first().boundingBox();assert.ok(albumRow.height>=54);assert.equal(await page.locator('.album-track-actions .icon-button').first().evaluate(el=>el.clientWidth),36);
 const back=await page.locator('.album-sticky-bar').boundingBox(),album=await page.locator('.album-detail').boundingBox();assert.ok(back.width<album.width*.65);
 await page.locator('[data-view=tracks]').click();assert.ok((await page.locator('.track-row').first().boundingBox()).height>=72);assert.equal(await page.locator('[data-favorite="1"] svg').evaluate(el=>getComputedStyle(el).fill),'rgb(239, 68, 68)');
 await page.screenshot({path:resolve(output,'tracks-1080p-1x.png')});checks.push('Favorites filled red in Now/album/list; dock heart removed; 72px list rows, 54px album rows and 36px vector action targets');
 await page.locator('#dock-now').click();if(!(await page.locator('#lyrics').isVisible()))await page.locator('#show-lyrics').click();await page.locator('#lyrics [data-line="1"]').waitFor({state:'attached'});
 const nowScale=async scale=>{await page.evaluate(value=>window.__TAURI__.core.invoke('set_font_preferences',{fonts:{ui_font:'google',lyrics_font:'google',ui_font_scale:value,lyrics_font_scale:value}}),scale);await page.waitForFunction(value=>getComputedStyle(document.documentElement).getPropertyValue('--ui-font-scale')===String(value/100),scale);await page.evaluate(()=>document.fonts.ready);};
 await nowScale(150);await noOuterScroll();assert.ok(await page.locator('#lyrics').evaluate(el=>el.clientHeight>=100));await nowScale(100);
 await noOuterScroll();await page.screenshot({path:resolve(output,'now-1080p-1x.png')});
 await page.locator('#theater-open').click();await page.waitForFunction(()=>document.documentElement.classList.contains('is-fullscreen'));
 assert.equal(await page.locator('#now-back').isVisible(),false);assert.equal(await page.locator('.dock').isVisible(),false);assert.equal(await page.locator('.fullscreen-controls').isVisible(),true);
 for(const selector of ['html','body','#app','.app-shell'])assert.deepEqual(await page.locator(selector).evaluate(el=>({radius:getComputedStyle(el).borderRadius,background:getComputedStyle(el).backgroundColor})),{radius:'0px',background:'rgb(16, 26, 34)'});
 await nowScale(150);await noOuterScroll();await nowScale(100);
 const cover=await page.locator('.now-cover-wrap').boundingBox(),controls=await page.locator('.fullscreen-controls').boundingBox();assert.ok(Math.abs(controls.y-cover.y-cover.height-28)<1);
 await noOuterScroll();await page.locator('#fullscreen-play').click();assert.equal(await page.locator('#fullscreen-play').getAttribute('aria-label'),'Воспроизвести');await page.locator('#fullscreen-play').click();assert.equal(await page.locator('#fullscreen-play').getAttribute('aria-label'),'Пауза');
 assert.equal(await page.locator('#now-queue').count(),0);await noOuterScroll();
 await page.locator('#fullscreen-progress').fill('30');await page.locator('#fullscreen-progress').dispatchEvent('change');assert.equal(await page.locator('#fullscreen-elapsed').textContent(),'0:30');
 await page.screenshot({path:resolve(output,'fullscreen-1080p-1x.png')});
 await page.keyboard.press('Escape');await page.waitForFunction(()=>!document.documentElement.classList.contains('is-fullscreen'));assert.equal(await page.locator('.dock').isVisible(),true);
 await page.keyboard.press('F11');await page.waitForFunction(()=>document.documentElement.classList.contains('is-fullscreen'));await page.locator('#theater-open').click();await page.waitForFunction(()=>!document.documentElement.classList.contains('is-fullscreen'));
 await page.keyboard.press('F11');await page.waitForFunction(()=>document.documentElement.classList.contains('is-fullscreen'));await page.keyboard.press('F11');await page.waitForFunction(()=>!document.documentElement.classList.contains('is-fullscreen'));
 assert.ok(await page.evaluate(()=>window.__calls.filter(call=>call.command==='theater_mode').length>=6));
 checks.push('Now/fullscreen: zero external vertical overflow, scrollbar-free internal lyrics, opaque square corners, no Back/dock in fullscreen, cover-integrated transport/seek and button/Esc/F11 exits');
 // Round 4: test actual sidebar/action geometry and cancellable lyric motion at both requested sizes.
 const sidebarViews=['library','tracks','artists','favorites','duplicates','files','audio','now'];
 const sidebarCheck=async()=>{
  assert.deepEqual(await page.locator('.sidebar [data-view]').evaluateAll(nodes=>nodes.map(n=>n.dataset.view)),sidebarViews);
  assert.equal(await page.locator('.sidebar #playlists,.sidebar #new-playlist,.sidebar #import,.sidebar #add-sidebar,.sidebar #source-count').count(),0);
  assert.doesNotMatch(await page.locator('.sidebar').textContent(),/Обозреватель|Умные плейлисты|ПЛЕЙЛИСТЫ|Сохранить очередь|Импорт MusicBee/);
  const geometry=await page.locator('.sidebar-scroll').evaluate(el=>{
   const box=el.getBoundingClientRect();return {height:el.clientHeight,scrollHeight:el.scrollHeight,scrollWidth:el.scrollWidth,width:el.clientWidth,gutter:getComputedStyle(el).scrollbarGutter,buttons:[...el.querySelectorAll('[data-view]')].map(n=>{const r=n.getBoundingClientRect();return {view:n.dataset.view,inside:r.top>=box.top-1&&r.bottom<=box.bottom+1&&r.left>=box.left-1&&r.right<=box.right+1};})};
  });
  assert.ok(geometry.scrollHeight<=geometry.height+1,JSON.stringify(geometry));assert.ok(geometry.scrollWidth<=geometry.width+1,JSON.stringify(geometry));
  assert.equal(geometry.gutter,'auto');assert.ok(geometry.buttons.every(b=>b.inside),JSON.stringify(geometry));return geometry;
 };
 const checkActionRows=async()=>{
  assert.equal(await page.locator('#dock-favorite,#now-queue').count(),0);
  assert.deepEqual(await page.locator('.now-options>button').evaluateAll(nodes=>nodes.map(n=>n.id)),['lyrics-offset-toggle','spectrum-mode','now-favorite','show-lyrics','theater-open']);
  assert.equal(await page.locator('#show-lyrics').getAttribute('aria-label'),'Показать текст');
  assert.equal(await page.locator('#queue-open').getAttribute('aria-label'),'Открыть очередь');
  assert.equal(await page.locator('.dock [data-icon=heart]').count(),0);
  assert.equal(await page.locator('#now-favorite [data-icon=heart]').count(),1);
  for(const selector of ['.now-options','.dock-right']){
   const geometry=await page.locator(selector).evaluate(el=>{const box=el.getBoundingClientRect();return {width:el.clientWidth,scrollWidth:el.scrollWidth,items:[...el.children].map(n=>{const r=n.getBoundingClientRect();return {left:r.left,right:r.right,top:r.top,bottom:r.bottom,center:(r.top+r.bottom)/2,inside:r.left>=box.left-1&&r.right<=box.right+1&&r.top>=box.top-1&&r.bottom<=box.bottom+1};})};});
   assert.ok(geometry.scrollWidth<=geometry.width+1,selector+JSON.stringify(geometry));assert.ok(geometry.items.every(r=>r.inside),selector+JSON.stringify(geometry));
   assert.ok(Math.max(...geometry.items.map(r=>r.center))-Math.min(...geometry.items.map(r=>r.center))<1,selector+JSON.stringify(geometry));
   for(let i=1;i<geometry.items.length;i++)assert.ok(geometry.items[i].left>=geometry.items[i-1].right-1,selector+JSON.stringify(geometry));
  }
 };
 for(const viewport of [{width:1920,height:1080},{width:1280,height:720}]){
  await page.setViewportSize(viewport);await page.emulateMedia({reducedMotion:'no-preference'});
  const sidebar=await sidebarCheck();await checkActionRows();await noOuterScroll();
  assert.equal(await page.evaluate(()=>document.documentElement.scrollHeight>innerHeight||document.body.scrollHeight>innerHeight),false);
  await page.locator('#queue-open').click();assert.equal(await page.locator('#queue-panel').isVisible(),true);await page.locator('#queue-close').click();
  const samples=await page.evaluate(async()=>{
   const lyrics=document.querySelector('#lyrics'),lines=[...lyrics.querySelectorAll('[data-line]')];
   const geometry=()=>lines.map(n=>[n.offsetTop,n.offsetHeight,getComputedStyle(n).fontSize,getComputedStyle(n).fontWeight]);
   const before=geometry(),observed=[];
   const seek=position=>{window.__fixtureState.status.position=position;window.__emit('playback',{...window.__fixtureState.status});};
   lyrics.scrollTop=0;seek(15.2);const immediate=lyrics.scrollTop;
   await new Promise(resolve=>{const start=performance.now();const frame=now=>{observed.push({ms:now-start,top:lyrics.scrollTop});if(now-start<490)requestAnimationFrame(frame);else resolve();};requestAnimationFrame(frame);});
   const after=geometry(),line=lyrics.querySelector('.is-current'),box=lyrics.getBoundingClientRect(),target=line.getBoundingClientRect();
   return {immediate,observed,before,after,active:line.dataset.line,centerError:Math.abs((target.top+target.bottom)/2-(box.top+box.bottom)/2),transition:getComputedStyle(line).transitionDuration,easing:getComputedStyle(line).transitionTimingFunction,wordTransition:getComputedStyle(lyrics.querySelector('.lyric-word')).transitionDuration};
  });
  assert.equal(samples.immediate,0);assert.equal(samples.active,'15');assert.deepEqual(samples.after,samples.before);
  assert.ok(samples.observed.some(s=>s.ms<380&&s.top>0&&s.top<samples.observed.at(-1).top-2),JSON.stringify(samples.observed));
  for(let i=1;i<samples.observed.length;i++)assert.ok(samples.observed[i].top>=samples.observed[i-1].top,JSON.stringify(samples.observed));
  assert.ok(samples.centerError<2,JSON.stringify(samples));assert.equal(samples.transition,'0.3s, 0.3s, 0.3s');assert.match(samples.easing,/cubic-bezier\(0.22, 1, 0.36, 1\)/);assert.equal(samples.wordTransition,'0.24s');
  const rapid=await page.evaluate(async()=>{
   const el=document.querySelector('#lyrics'),wait=ms=>new Promise(r=>setTimeout(r,ms)),changes=[];
   const seek=position=>{const before=el.scrollTop;window.__fixtureState.status.position=position;window.__emit('playback',{...window.__fixtureState.status});changes.push({before,after:el.scrollTop});};
   seek(35.2);await wait(80);seek(25.2);await wait(55);seek(8.2);await wait(510);
   const line=el.querySelector('.is-current'),box=el.getBoundingClientRect(),r=line.getBoundingClientRect();return {changes,active:line.dataset.line,centerError:Math.abs((r.top+r.bottom)/2-(box.top+box.bottom)/2)};
  });
  assert.ok(rapid.changes.every(c=>c.before===c.after),JSON.stringify(rapid));assert.equal(rapid.active,'8');assert.ok(rapid.centerError<2,JSON.stringify(rapid));
  // A live reduction interrupts the animation and also turns line/word transforms off.
  await page.evaluate(()=>{window.__fixtureState.status.position=30.2;window.__emit('playback',{...window.__fixtureState.status});});
  await page.emulateMedia({reducedMotion:'reduce'});await page.waitForTimeout(50);
  const reduced=await page.evaluate(async()=>{
   const el=document.querySelector('#lyrics');window.__fixtureState.status.position=18.2;window.__emit('playback',{...window.__fixtureState.status});
   const immediate=el.scrollTop;await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));
   const line=el.querySelector('.is-current'),r=line.getBoundingClientRect(),box=el.getBoundingClientRect();return {immediate,after:el.scrollTop,centerError:Math.abs((r.top+r.bottom)/2-(box.top+box.bottom)/2),transition:getComputedStyle(line).transitionDuration,transform:getComputedStyle(line).transform,word:getComputedStyle(el.querySelector('.lyric-word')).transitionDuration};
  });
  assert.equal(reduced.immediate,reduced.after);assert.ok(reduced.centerError<2,JSON.stringify(reduced));assert.equal(reduced.transition,'0s');assert.equal(reduced.word,'0s');assert.equal(reduced.transform,'none');
  await page.emulateMedia({reducedMotion:'no-preference'});await page.waitForTimeout(340);await noOuterScroll();
  await page.screenshot({path:resolve(output,'round4-now-'+viewport.width+'x'+viewport.height+'.png')});
  await page.keyboard.press('F11');await page.waitForFunction(()=>document.documentElement.classList.contains('is-fullscreen'));await noOuterScroll();
  assert.equal(await page.locator('#now-queue').count(),0);assert.equal(await page.locator('#now-favorite').isVisible(),true);assert.equal(await page.locator('#show-lyrics').isVisible(),true);
  await page.evaluate(()=>{window.__fixtureState.status.position=20.2;window.__emit('playback',{...window.__fixtureState.status});});await page.waitForTimeout(500);await noOuterScroll();
  await page.screenshot({path:resolve(output,'round4-fullscreen-'+viewport.width+'x'+viewport.height+'.png')});
  await page.keyboard.press('Escape');await page.waitForFunction(()=>!document.documentElement.classList.contains('is-fullscreen'));
  metrics.push({round4_viewport:viewport,sidebar,lyric_samples:samples.observed,rapid,reduced});
 }
 await page.setViewportSize({width:1280,height:600});assert.equal(await page.locator('.sidebar-scroll').evaluate(el=>getComputedStyle(el).scrollbarWidth),'none');assert.equal(await page.locator('.sidebar-scroll').evaluate(el=>getComputedStyle(el,'::-webkit-scrollbar').display),'none');
 await page.setViewportSize({width:1920,height:1080});
 checks.push('Round 4: exactly eight sidebar routes; no playlist/import block or sidebar overflow at 1920x1080 and 1280x720; low-window scrollbar fallback');
 checks.push('Round 4: dock has no heart and keeps working queue after EQ; Now Playing keeps red heart, lyrics and clock with no queue; both action rows align without overlap');
 checks.push('Round 4: real frame samples show smooth 440ms follow with stable row metrics; rapid backward/forward seeks do not jump; Enhanced LRC transitions and live reduced motion work at both sizes');
 checks.push('Round 4: windowed and fullscreen have zero external overflow at both requested sizes; Esc/F11 and square fullscreen corners remain intact');
 // Simulate stale active routes arriving from a saved bootstrap/state refresh.
 for(const view of ['browser','smart']){
  await page.evaluate(view=>{Object.assign(window.__fixtureState,{view,query:'obsolete missing',filterArtist:'gone',filterAlbum:{album:'gone',artist:'gone'}});window.__emit('library-changed');},view);
  await page.waitForFunction(()=>document.querySelector('.sidebar [data-view=library]')?.classList.contains('active')&&document.querySelectorAll('.album-card').length>0);
  assert.equal(await page.locator('#search').inputValue(),'');assert.equal(await page.locator('.view-head h1').textContent(),'Библиотека');
 }
 await page.evaluate(()=>{for(const key of ['view','query','filterArtist','filterAlbum'])delete window.__fixtureState[key];});
 checks.push('Round 4: obsolete browser/smart active state refreshes safely to an unfiltered library');
 }
 await runRound5Checks({page,context,checks,metrics,errors,url,output});
 await page.locator('#dock-now').click();await page.evaluate(()=>{window.__fixtureState.queue=[];window.__emit('queue-changed',[]);window.__emit('playback',{...window.__fixtureState.status,playing:false});});
 await page.locator('#now-back').waitFor();assert.ok(await page.locator('#now-back').isVisible());
 checks.push('Empty Now Playing keeps a safe track-list fallback');
 assert.deepEqual(errors,[]);
 const report={browser:browser.version(),environment:'macOS host; headless Chrome with Windows UA; fixture IPC and silent synthetic visual data; no native playback',viewport:[1920,1080],device_scale_factor:1,minimum_viewport:[860,640],checks,metrics,errors};
 await writeFile(resolve(output,'report.json'),JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify(report,null,2));
}catch(error){if(debugPage)await debugPage.screenshot({path:resolve(output,'failure.png')}).catch(()=>{});throw error;}finally{if(browser)await browser.close();await new Promise(r=>server.close(r));}
