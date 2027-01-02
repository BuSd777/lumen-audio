import assert from 'node:assert/strict';
import {resolve} from 'node:path';
export async function runRound5Checks({page,context,checks,metrics,errors,url,output}){
 const strings={en:{library:'Library',tracks:'All tracks',settings:'Settings',album:'Back to album',fallback:'Back to tracks',queue:'Up next',lyrics:'Show lyrics',openQueue:'Open queue',appearance:'Appearance',tags:'Tags · 1 file',title:'Title',audio:'Audio tools',source:'Source',shared:'Shared · audio passes through the OS mixer',files:'Files and devices',restore:'Open full player',pause:'Pause'},ru:{library:'Библиотека',tracks:'Все треки',settings:'Настройки',album:'К альбому',fallback:'К трекам',queue:'На очереди',lyrics:'Показать текст',openQueue:'Открыть очередь',appearance:'Вид и кастомизация',tags:'Теги · 1 файл',title:'Название',audio:'Аудиоинструменты',source:'Источник',shared:'Shared · звук проходит через микшер ОС',files:'Файлы и устройства',restore:'Открыть полный плеер',pause:'Пауза'}};
 const language=async locale=>{
  if(!(await page.locator('#ui-language').isVisible())){await page.locator('#settings-open').click();await page.locator('[data-settings-tab=appearance]').click();}
  await page.locator('#ui-language').selectOption(locale);await page.waitForFunction(value=>document.documentElement.lang===value,locale);
 };
 const fits=async selector=>{
  const bad=await page.locator(selector).evaluateAll(nodes=>nodes.filter(n=>n.getClientRects().length&&n.scrollWidth>n.clientWidth+1).map(n=>({id:n.id,text:n.textContent.trim().slice(0,70),width:n.clientWidth,scroll:n.scrollWidth})));
  assert.deepEqual(bad,[],selector);
 };
 const outer=async()=>assert.equal(await page.evaluate(()=>document.documentElement.scrollHeight>innerHeight||document.documentElement.scrollWidth>innerWidth||document.body.scrollHeight>innerHeight),false);
 const snapshot=async(name,locale,viewport)=>page.screenshot({path:resolve(output,'round5-'+name+'-'+locale+'-'+viewport.width+'.png')});
 const original=await page.evaluate(()=>structuredClone({tracks:window.__fixtureState.tracks,queue:window.__fixtureState.queue,status:window.__fixtureState.status}));
 if(!process.env.ROUND5_BENCH_ONLY){
 const mini=await context.newPage();mini.on('pageerror',e=>errors.push('Mini: '+e.message));await mini.goto(url.replace('index.html','mini.html'));await mini.locator('#mini-controls button').first().waitFor();
 for(const locale of ['en','ru']){
  const text=strings[locale];await language(locale);
  await mini.waitForFunction(value=>document.documentElement.lang===value,locale);assert.equal(await mini.locator('#mini-restore').getAttribute('title'),text.restore);assert.equal(await mini.locator('#mini-play').getAttribute('aria-label'),text.pause);
  const transportBefore=await page.evaluate(()=>window.__calls.filter(c=>['transport','play_tracks'].includes(c.command)).length);
  assert.equal(await page.locator('[data-settings-tab=appearance]').getAttribute('aria-pressed'),'true');assert.equal(await page.evaluate(()=>localStorage.getItem('lumen-language')),locale);
  await page.locator('#crossfade-seconds').evaluate(el=>el.value='3.2');
  await language(locale==='en'?'ru':'en');assert.equal(await page.locator('#crossfade-seconds').inputValue(),'3.2');await language(locale);assert.equal(await page.locator('#crossfade-seconds').inputValue(),'3.2');
  assert.equal(await page.evaluate(()=>window.__calls.filter(c=>['transport','play_tracks'].includes(c.command)).length),transportBefore);
  await page.reload();await page.locator('.album-card').first().waitFor();assert.equal(await page.locator('html').getAttribute('lang'),locale);
  for(const viewport of [{width:1920,height:1080},{width:1280,height:720}]){
   await page.setViewportSize(viewport);await page.locator('[data-view=library]').click();await page.locator('.album-card').first().waitFor();await page.evaluate(()=>document.fonts.ready);
   assert.equal(await page.locator('.sidebar [data-view=library] span').textContent(),text.library);
   const sidebar=await page.locator('.sidebar-scroll').evaluate(el=>{const box=el.getBoundingClientRect();return {height:el.clientHeight,scrollHeight:el.scrollHeight,width:el.clientWidth,scrollWidth:el.scrollWidth,visible:[...el.querySelectorAll('[data-view]')].every(n=>{const r=n.getBoundingClientRect();return r.top>=box.top&&r.bottom<=box.bottom&&n.scrollWidth<=n.clientWidth+1;})};});
   assert.ok(sidebar.scrollHeight<=sidebar.height+1&&sidebar.scrollWidth<=sidebar.width+1&&sidebar.visible,JSON.stringify({locale,viewport,sidebar}));
   assert.equal(await page.locator('.sidebar [data-view]').count(),8);assert.equal(await page.locator('.sidebar #playlists,.sidebar #new-playlist,.sidebar #import,.sidebar [data-view=browser],.sidebar [data-view=smart]').count(),0);await outer();await snapshot('library',locale,viewport);
   await page.locator('[data-view=artists]').click();const columns=await page.locator('.artist-grid').evaluate(el=>getComputedStyle(el).gridTemplateColumns.split(' ').length);if(viewport.width===1920)assert.equal(columns,7);
   assert.ok(await page.locator('.artist-cover').evaluateAll(nodes=>nodes.every(n=>Math.abs(n.getBoundingClientRect().width-n.getBoundingClientRect().height)<1)));
   // A history-back implementation would open Favorites here, rather than the playing album.
   await page.locator('[data-view=favorites]').click();await page.locator('#dock-now').click();assert.equal(await page.locator('#now-back').textContent(),text.album);await page.locator('#now-back').click();
   assert.equal(await page.locator('.view-head h1').textContent(),'Visualizer check');assert.equal(await page.locator('.album-track').count(),41);
   await page.locator('[data-album-menu="0"]').click();await page.locator('#track-tags').click();assert.equal(await page.locator('.parity-dialog').getAttribute('aria-label'),text.tags);
   assert.ok((await page.locator('label.tag-field').first().textContent()).includes(text.title));assert.equal(await page.locator('[data-value=title]').inputValue(),'Reference signal 1');await fits('.parity-dialog button');
   await page.locator('#choose-cover').click();assert.equal(await page.evaluate(()=>window.__calls.filter(c=>c.command==='choose_cover').at(-1).args.uiLocale),locale);await snapshot('tags',locale,viewport);await page.locator('[data-close]').click();
   await page.locator('#dock-now').click();if(!(await page.locator('#lyrics').isVisible()))await page.locator('#show-lyrics').click();await page.locator('#lyrics [data-line="1"]').waitFor({state:'attached'});
   await fits('.now-sticky-bar button,.now-options,.dock-right');assert.equal(await page.locator('#show-lyrics').getAttribute('aria-label'),text.lyrics);assert.equal(await page.locator('#queue-open').getAttribute('aria-label'),text.openQueue);assert.equal(await page.locator('#dock-signal').getAttribute('aria-label'),locale==='en'?'Open Signal Path':'Открыть Signal Path');
   assert.equal(await page.locator('#dock-favorite,#now-queue').count(),0);await page.locator('#queue-open').click();assert.equal(await page.locator('#queue-panel h2').textContent(),text.queue);assert.match(await page.locator('#queue-panel .view-subtitle').textContent(),locale==='en'?/^\d+ tracks?$/:/^\d+ трек/);await fits('.queue-footer');await page.locator('#queue-close').click();
   await page.emulateMedia({reducedMotion:'no-preference'});await page.evaluate(()=>{window.__fixtureState.status.position=18.2;window.__emit('playback',{...window.__fixtureState.status});});await page.waitForTimeout(500);
   assert.equal(await page.locator('#lyrics .is-current').getAttribute('data-line'),'18');assert.match(await page.locator('#lyrics .lyric-line').first().evaluate(el=>getComputedStyle(el).transitionTimingFunction),/cubic-bezier\(0.22, 1, 0.36, 1\)/);
   await outer();assert.equal(await page.locator('#workspace').evaluate(el=>el.scrollHeight<=el.clientHeight+1),true);await snapshot('now',locale,viewport);
   await page.keyboard.press('F11');await page.waitForFunction(()=>document.documentElement.classList.contains('is-fullscreen'));assert.equal(await page.locator('html').evaluate(el=>getComputedStyle(el).borderRadius),'0px');await outer();await snapshot('fullscreen',locale,viewport);await page.keyboard.press('Escape');
   await page.locator('#dock-signal').click();await page.locator('.signal-path li').waitFor();assert.equal(await page.locator('.view-head h1').textContent(),text.audio);assert.equal(await page.locator('.signal-path h3').first().textContent(),text.source);assert.equal(await page.locator('#signal-verdict').textContent(),text.shared);
   await page.locator('[data-audio-tab=rack]').click();await fits('.audio-tabs button,.menu-actions button');
   await page.locator('[data-view=files]').click();assert.equal(await page.locator('.view-head h1').textContent(),text.files);await fits('.source-tabs button,.menu-actions button');
   await page.locator('#settings-open').click();assert.equal(await page.locator('.view-head h1').textContent(),text.settings);await page.waitForFunction(()=>document.querySelector('#asio-status')?.textContent.includes('FlexASIO.toml'));assert.equal(/[А-Яа-яЁё]/.test(await page.locator('#asio-status').textContent()),locale==='ru');
   await page.locator('[data-settings-tab=appearance]').click();assert.equal((await page.locator('[data-settings-tab=appearance]').textContent()).trim(),text.appearance);await fits('.settings-tabs button,.settings-save button,.navigation-toggles label');await snapshot('settings',locale,viewport);
   await page.locator('[data-settings-tab=connections]').click();await page.locator('#scrobble-form').waitFor();await fits('#connections-content button');metrics.push({round5_locale:locale,viewport,sidebar,artistColumns:columns});
  }
  await page.evaluate(()=>{const state=window.__fixtureState;state.queue=[{...state.tracks[0],album:''}];window.__emit('queue-changed',state.queue);});await page.locator('#dock-now').click();assert.equal(await page.locator('#now-back').textContent(),text.fallback);await page.locator('#now-back').click();assert.equal(await page.locator('.view-head h1').textContent(),text.tracks);
  await page.evaluate(queue=>{window.__fixtureState.queue=queue;window.__emit('queue-changed',queue);},original.queue);
 }
 await mini.locator('#mini-play').click();assert.ok(await mini.evaluate(()=>window.__calls.some(c=>c.command==='transport'&&c.args.action==='toggle')));await mini.close();
 checks.push('Round 5: EN/RU × 1920x1080/1280x720: eight scrollbar-free sidebar routes, seven square artist columns at 1080p, aligned player actions, translated settings/tags/DSP/files/queue and unclipped controls');
 checks.push('Round 5: persisted language, live switching without transport calls, preserved settings drafts and cross-window Mini localization');
 checks.push('Round 5: album pill targets the playing album regardless of history; missing album falls back to All tracks; native picker IPC carries locale');
 checks.push('Round 5: smooth lyrics, square fullscreen, Esc/F11 and zero external Now overflow in both languages and sizes');
 }
 await page.setViewportSize({width:1920,height:1080});await language('en');await page.locator('[data-view=library]').click();
 await page.evaluate(()=>{const state=window.__fixtureState,base=state.tracks[0];state.tracks=[...state.tracks,...Array.from({length:2000},(_,i)=>({...base,id:10000+i,title:'Scroll item '+i,artist:'Scroll artist '+i,album_artist:'Scroll artist '+i,album:'Scroll album '+i,artwork:['tidal.jpg','mineral.jpg','blue.jpg','soft.jpg'][i%4]}))];window.__emit('library-changed');});await page.waitForFunction(()=>document.querySelectorAll('.album-card').length>2000);
 for(const [view,card]of [['library','.album-card'],['artists','.artist-card'],['tracks','.track-row']]){
  await page.locator('[data-view='+view+']').click();await page.locator(card).first().waitFor();await page.waitForTimeout(450);const scroll=page.locator('#library-content>.library-scroll');
  const configuration=await scroll.evaluate((el,card)=>{const node=el.querySelector(card),style=getComputedStyle(node);window.__retainedGrid=el;window.__wheelData={frames:[],wheel:[],scroll:[]};let last=performance.now();window.__wheelMeasure=true;
   const frame=now=>{window.__wheelData.frames.push(now-last);last=now;if(window.__wheelMeasure)requestAnimationFrame(frame);};requestAnimationFrame(frame);
   el.addEventListener('wheel',()=>window.__wheelData.wheel.push(performance.now()),{passive:true});el.addEventListener('scroll',()=>window.__wheelData.scroll.push({at:performance.now(),top:el.scrollTop}),{passive:true});
   return {count:el.querySelectorAll(card).length,behavior:getComputedStyle(el).scrollBehavior,visibility:style.contentVisibility,contain:style.contain,intrinsic:style.containIntrinsicSize,backdrop:style.backdropFilter,height:node.clientHeight,cover:node.querySelector('.cover-button')?.clientHeight,images:el.querySelectorAll('img').length,ready:el.querySelectorAll('img[data-art-ready]').length};
  },card);
  assert.ok(Math.abs(parseFloat(configuration.intrinsic.replace('auto ',''))-configuration.height)<2,JSON.stringify(configuration));assert.equal(configuration.behavior,'auto');assert.equal(configuration.visibility,'auto');assert.ok(configuration.contain==='content'||configuration.contain.includes('layout'));assert.equal(configuration.backdrop,'none');if(configuration.images>100)assert.ok(configuration.ready<configuration.images/3,JSON.stringify(configuration));
  const box=await scroll.boundingBox();await page.mouse.move(box.x+box.width*.65,box.y+box.height*.45);for(let i=0;i<14;i++)await page.mouse.wheel(0,280);
  const timings=await page.evaluate(async()=>{const el=window.__retainedGrid,tail=[];for(let i=0;i<8;i++){await new Promise(r=>setTimeout(r,60));tail.push(el.scrollTop);}window.__wheelMeasure=false;const d=window.__wheelData,frames=d.frames.filter(n=>n>0).sort((a,b)=>a-b);return {wheelEvents:d.wheel.length,scrollEvents:d.scroll.length,firstResponseMs:d.scroll[0]?.at-d.wheel[0],frameP95Ms:frames[Math.floor(frames.length*.95)],frameMaxMs:Math.max(...frames),tail,top:el.scrollTop,covers:window.__calls.filter(c=>c.command==='cover').length};});
  assert.equal(timings.wheelEvents,14);assert.ok(timings.top>1000);assert.ok(timings.firstResponseMs<100&&timings.frameP95Ms<85,JSON.stringify(timings));assert.equal(timings.tail.at(-1),timings.tail.at(-3),'No ongoing scroll after native wheel settles');
  if(view!=='tracks'){
   await page.locator('[data-view=files]').click();await page.locator('[data-view='+view+']').click();await page.waitForTimeout(200);assert.equal(await scroll.evaluate(el=>el===window.__retainedGrid),true);assert.ok(Math.abs(await scroll.evaluate(el=>el.scrollTop)-timings.top)<=1);
   assert.equal(await page.evaluate(()=>window.__calls.filter(c=>c.command==='cover').length),timings.covers);await page.locator(card).first().dispatchEvent('pointerenter');assert.equal(await page.evaluate(()=>window.__calls.filter(c=>c.command==='cover').length),timings.covers);
  }
  metrics.push({round5_scroll:view,configuration,timings});
 }
 checks.push('Round 5: 2,065-track fixture, 14 real wheel events per albums/artists/tracks view; native auto scrolling, frame/response measurements, no ongoing tail, offscreen containment, lazy covers and cached grid DOM/scroll without new cover IPC');
 await page.evaluate(original=>{Object.assign(window.__fixtureState,original);window.__emit('library-changed');},original);await page.locator('[data-view=library]').click();await page.waitForFunction(()=>document.querySelectorAll('.album-card').length<100);await language('ru');await page.locator('[data-view=library]').click();
}
