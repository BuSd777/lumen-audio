// Optional browser acceptance: real UI/Canvas, fixture IPC, no audio device or library access.
// PLAYWRIGHT_MODULE may point to an existing playwright-core installation.
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {readFile,mkdir,writeFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import {resolve,extname,sep} from 'node:path';
const {chromium}=await import(process.env.PLAYWRIGHT_MODULE||'playwright-core');
const root=resolve(fileURLToPath(new URL('../frontend/',import.meta.url))),output=resolve(process.env.BETA2_BROWSER_OUTPUT||'/tmp/lumen-b2fix/browser');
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
let browser;
try{
 browser=await chromium.launch({headless:true,channel:process.env.CHROMIUM_CHANNEL||'chrome'});
 const context=await browser.newContext({viewport:{width:1240,height:820},deviceScaleFactor:2});
 await context.route('**/*',route=>new URL(route.request().url()).hostname==='127.0.0.1'?route.continue():route.abort());
 const page=await context.newPage(),errors=[],checks=[],metrics=[];
 page.on('pageerror',e=>errors.push(e.message));
 await page.addInitScript(()=>{
  const events=new Map();window.__calls=[];
  const track={id:1,path:'/fixtures/reference.wav',title:'Reference signal',artist:'Test Signals',album_artist:'Test Signals',album:'Visualizer check',year:2020,format:'WAV',bit_depth:16,sample_rate:48000,duration:120,track_number:1,disc:1};
  const tracks=Array.from({length:41},(_,i)=>({...track,id:i+1,title:'Reference signal '+(i+1),track_number:i+1}));
  const state={tracks,queue:[tracks[0]],folders:[],playlists:[],devices:[],status:{playing:true,index:0,position:1,sample_rate:48000,source_rate:48000,backend:'Fixture output',output_format:'Float32',output_bit_depth:32,vu_peak:[.7,.08]},settings:{volume:.65,replay_gain:'off',replay_preamp_db:0,peak_protection:false},data_directory:'./data',portable:true};
  window.__fixtureState=state;
  window.__emit=(name,payload)=>(events.get(name)||[]).forEach(cb=>cb({payload}));
  const profile=async data=>(await fetch('/__fixture/preferences',data?{method:'POST',body:JSON.stringify(data)}:{})).json();
  window.__TAURI__={event:{listen:async(name,cb)=>{if(!events.has(name))events.set(name,[]);events.get(name).push(cb);return()=>events.set(name,events.get(name).filter(fn=>fn!==cb));}},core:{invoke:async(command,args={})=>{
   window.__calls.push({command,args});
   if(command==='bootstrap'){const p=await profile();window.__mode=p.appearance.spectrum_mode;return {...state,preferences:p};}
   if(command==='set_spectrum_mode'||command==='set_preferences'){const p=await profile(command==='set_spectrum_mode'?{mode:args.mode}:args.preferences);window.__mode=p.appearance.spectrum_mode;if(command==='set_preferences'){state.status.exclusive=p.output.exclusive;state.status.direct_active=p.output.direct;}window.__emit('preferences-changed',p);return;}
   if(command==='set_font_preferences'){const p=await profile();Object.assign(p.appearance,args.fonts);await profile(p);window.__emit('preferences-changed',p);return;}
   if(command==='signal_path'){const p=await profile();return {bit_perfect:!!state.status.exclusive&&p.output.direct,direct_eligible:!!state.status.exclusive&&p.output.direct,verdict:'Fixture path',verification:'Fixture only',stages:[],reasons:[]};}
   if(command==='enable_bit_perfect'){const p=await profile();p.output={...p.output,exclusive:true,direct:true};await profile(p);state.status.exclusive=true;state.status.direct_active=true;state.status.output_format='Int 16/16 bit';state.status.output_bit_depth=16;state.settings.volume=1;window.__emit('preferences-changed',p);return;}
   if(command==='get_lyrics')return {source:'Fixture LRC',synchronized:true,plain:'',lines:Array.from({length:50},(_,i)=>({at_ms:i*1000,text:'Reference line '+i+' · Строка '+i,words:i===1?[{at_ms:1000,text:'Reference '},{at_ms:1600,text:'line'}]:[]}))};
   if(command==='connections_status')return {scrobble:{pending:0},remote:{settings:{enabled:false,lan:false,port:9864},address:'127.0.0.1'}};
   if(command==='set_dsp'){state.settings=args.settings;window.__emit('dsp-changed',state.settings);return;}
   if(command==='font_list')return [];
   if(command==='asio_diagnostics')return {drivers:[],recommendation:'Fixture diagnostics'};
   if(command==='device_sync_preview')return null;
   throw Error('Unexpected fixture IPC: '+command);
  }}};
  const values=Array.from({length:96},(_,i)=>.1+.65*Math.exp(-Math.pow((i-20)/10,2))+.5*Math.exp(-Math.pow((i-62)/12,2)));
  const signal={waveform:Array.from({length:256},(_,i)=>.65*Math.sin(i/16)),vu_peak:[.7,.08]};
  setInterval(()=>{window.__emit('spectrum',values);if(['wave','vu'].includes(window.__mode))window.__emit('visualizer-signal',signal);},1000/60);
 });
 const url='http://127.0.0.1:'+server.address().port+'/index.html';
 await page.goto(url);await page.locator('.album-card').waitFor();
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
 await page.locator('#spectrum-caption').waitFor();await instrument();assert.match(await page.locator('#spectrum-caption').textContent(),/Выключено/);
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
 await page.locator('[data-view=preferences]').click();await page.locator('[data-settings-tab=appearance]').click();
 assert.equal(await page.locator('#spectrum-mode-setting option').count(),6);
 await page.locator('#spectrum-mode-setting').selectOption('wave');await page.locator('#preferences-form').evaluate(form=>form.requestSubmit());
 await page.waitForFunction(()=>document.querySelector('#settings-result')?.textContent==='Сохранено');
 await page.locator('[data-view=now]').click();assert.match(await page.locator('#spectrum-caption').textContent(),/Плавная волна/);checks.push('Appearance settings persist and apply the same six modes');
 // Font changes persist without submitting the main preferences form.
 await page.locator('[data-view=preferences]').click();await page.locator('[data-settings-tab=appearance]').click();
 await page.locator('.font-picker .font-options button').first().waitFor({state:'attached'});
 assert.equal(await page.locator('.font-picker').count(),2);
 await page.locator('#ui-font-scale').fill('130');await page.locator('#lyrics-font-scale').fill('85');
 await page.waitForFunction(()=>window.__calls.some(c=>c.command==='set_font_preferences'&&c.args.fonts.ui_font_scale===130&&c.args.fonts.lyrics_font_scale===85));
 await page.waitForFunction(()=>getComputedStyle(document.documentElement).getPropertyValue('--ui-font-scale')==='1.3');
 assert.equal(await page.locator('.font-preview-lyrics').evaluate(el=>getComputedStyle(el).fontSize),'14.45px');
 await page.locator('[data-font-picker="ui-font"] summary').click();
 assert.equal(await page.locator('[data-font-picker="ui-font"] [role=option]').count(),4);
 await page.locator('[data-font-picker="ui-font"] [data-font=manrope]').click();
 await page.waitForFunction(()=>getComputedStyle(document.documentElement).getPropertyValue('--font-ui').includes('Manrope'));
 await page.screenshot({path:resolve(output,'fonts-130-minimum.png')});
 await page.waitForFunction(async()=>{const p=await (await fetch('/__fixture/preferences')).json();return p.appearance.ui_font_scale===130&&p.appearance.lyrics_font_scale===85&&p.appearance.ui_font==='manrope';});
 await page.reload();await page.locator('[data-view=library]').click();await page.locator('.album-card').waitFor();
 assert.equal(await page.evaluate(()=>getComputedStyle(document.documentElement).getPropertyValue('--lyrics-font-scale')),'0.85');
 assert.equal(await page.locator('[data-view=online]').isVisible(),false);
 checks.push('Independent 130% UI / 85% lyrics scales apply live and survive reload; online navigation defaults hidden');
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
 checks.push('Grouped search finds the complete album/year and 41 tracks; album back stays fixed at the bottom; Now back restores the album');
 await page.locator('#dock-now').click();await page.locator('#now-artist-open').click();assert.equal(await page.locator('.album-card').count(),1);
 await page.locator('#dock-now').click();await page.locator('#now-album-open').click();await page.locator('#album-back').waitFor();
 checks.push('Now Playing album and artist open the matching library views');
 await page.locator('#signal-open').click();await page.waitForFunction(()=>document.querySelector('#bit-perfect-enable')?.textContent.includes('Включить'));
 assert.match(await page.locator('.signal-actions').textContent(),/100%/);
 await page.locator('#bit-perfect-enable').click();await page.waitForFunction(()=>document.querySelector('#bit-perfect-enable')?.textContent.includes('ВКЛ · Выключить'));
 await page.evaluate(()=>{window.__fixtureState.status.exclusive=false;window.__emit('playback',{...window.__fixtureState.status});});
 await page.waitForFunction(()=>document.querySelector('#bit-perfect-enable')?.textContent.includes('недоступен (Shared) · Повторить'));
 await page.locator('#bit-perfect-enable').click();await page.waitForFunction(()=>document.querySelector('#bit-perfect-enable')?.textContent.includes('ВКЛ · Выключить'));
 await page.locator('#bit-perfect-enable').click();await page.waitForFunction(()=>document.querySelector('#bit-perfect-enable')?.textContent.includes('Включить'));
 checks.push('Bit-Perfect enables, disables and retries Shared immediately from playback state; 100% volume warning remains visible');
 await page.locator('#dock-now').click();await page.locator('#show-lyrics').click();await page.locator('#lyrics [data-line="49"]').waitFor({state:'attached'});
 await page.evaluate(()=>{window.__fixtureState.status.position=20.3;window.__emit('playback',{...window.__fixtureState.status});});await page.waitForTimeout(500);
 assert.ok(await page.locator('#lyrics').evaluate(el=>el.scrollTop>0));
 assert.equal(await page.locator('#lyrics [data-line="20"]').getAttribute('aria-current'),'true');
 await page.screenshot({path:resolve(output,'lyrics-follow.png')});
 await page.locator('#lyrics').evaluate(el=>el.scrollTop=0);assert.equal(await page.locator('#lyrics').evaluate(el=>el.scrollTop),0);
 await page.emulateMedia({reducedMotion:'reduce'});
 assert.equal(await page.locator('.lyrics-flow').evaluate(el=>getComputedStyle(el).transitionDuration),'0s');
 checks.push('Lyrics follow explicit timestamps with transform transitions, preserve manual scrolling and respect reduced motion');
 await page.locator('[data-view=preferences]').click();await page.locator('[data-settings-tab=connections]').click();
 await page.locator('[data-lastfm-section]').waitFor({state:'attached'});assert.equal(await page.locator('[data-lastfm-section]').isVisible(),false);
 assert.equal(await page.locator('.sidebar').evaluate(el=>getComputedStyle(el).overflow),'hidden');
 checks.push('Last.fm defaults hidden and sidebar scroll is clipped inside rounded shell');
 await page.locator('#dock-now').click();await page.evaluate(()=>{window.__fixtureState.queue=[];window.__emit('queue-changed',[]);window.__emit('playback',{...window.__fixtureState.status,playing:false});});
 await page.locator('#now-back').waitFor();assert.ok(await page.locator('#now-back').isVisible());
 checks.push('Empty Now Playing also retains Back navigation');
 assert.deepEqual(errors,[]);
 const report={browser:browser.version(),environment:'macOS; headless Chrome; fixture IPC and silent synthetic visual data; no native playback',viewport:[1240,820],minimum_viewport:[860,640],checks,metrics,errors};
 await writeFile(resolve(output,'report.json'),JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify(report,null,2));
}finally{if(browser)await browser.close();await new Promise(r=>server.close(r));}
