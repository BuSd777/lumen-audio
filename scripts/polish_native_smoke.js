(async()=>{
 const invoke=window.__TAURI__.core.invoke,checks=[],errors=[],metrics=[];let done=false,stage='boot';
 const sleep=ms=>new Promise(r=>setTimeout(r,ms));
 const wait=async(fn,label,timeout=4000)=>{const start=performance.now();while(!await fn()){if(performance.now()-start>timeout)throw Error('Timeout: '+label);await sleep(40);}};
 const check=(ok,label)=>{checks.push({label,ok:Boolean(ok)});if(!ok)throw Error(label);};
 const rect=selector=>document.querySelector(selector).getBoundingClientRect();
 const capture=async name=>{stage=name;await sleep(150);document.querySelector('#toast').hidden=true;await invoke('smoke_capture',{name});};
 const report=async(error=null)=>{if(done)return;done=true;await invoke('smoke_report',{report:{checks,errors,metrics,error,stage,status:await invoke('get_status'),mini:await invoke('smoke_mini_status')}});};
 window.addEventListener('error',e=>errors.push(e.message));window.addEventListener('unhandledrejection',e=>errors.push(String(e.reason)));
 const watchdog=setTimeout(()=>report('Watchdog: '+stage),35000);
 try{
  await wait(()=>document.querySelector('#demo-load'),'app ready');
  document.querySelector('#demo-load').click();await wait(()=>document.querySelectorAll('.album-card').length===6,'demo rendered');
  document.body.classList.remove('macos');document.body.classList.add('windows');
  const geometry=label=>{const b=rect('.brand'),s=rect('.sidebar'),q=rect('.search-box'),h=rect('.view-head'),grid=rect('.album-grid'),scroll=rect('.library-scroll'),tools=rect('.library-tools');const data={label,width:innerWidth,brand_delta:(b.left+b.width/2)-(s.left+s.width/2),search_delta:q.left-h.left,scroll_top:scroll.top,cover_top:grid.top,header_bottom:tools.bottom,right_gap:scroll.right-grid.right};metrics.push(data);check(Math.abs(data.brand_delta)<.6&&Math.abs(b.width-s.width)<.6,label+': lumen centered over sidebar');check(Math.abs(data.search_delta)<.6,label+': search aligned with content');check(Math.abs(scroll.top-grid.top)<.6&&scroll.top>=tools.bottom,label+': scrollbar starts at first cover below fixed header');check(data.right_gap>=18,label+': covers have right breathing room');};
  check(!document.querySelector('.search-box .keycap')&&!document.body.textContent.includes('⌘'),'Windows UI has no Mac shortcut badge');
  document.dispatchEvent(new KeyboardEvent('keydown',{key:'k',ctrlKey:true,bubbles:true,cancelable:true}));check(document.activeElement===document.querySelector('#search'),'Ctrl+K focuses search');document.activeElement.blur();
  geometry('1240');await capture('polish-library-windows-grid');
  const scroll=document.querySelector('.library-scroll'),head=rect('.view-head').top,toolsTop=rect('.library-tools').top;
  // More fixture cards exercise actual overflow without altering library data.
  const grid=document.querySelector('.album-grid');for(let i=0;i<3;i++)for(const card of [...grid.children].slice(0,6))grid.append(card.cloneNode(true));
  check(scroll.scrollHeight>scroll.clientHeight,'Album grid really overflows');scroll.scrollTop=180;await sleep(80);
  check(scroll.scrollTop>0&&Math.abs(rect('.view-head').top-head)<.6&&Math.abs(rect('.library-tools').top-toolsTop)<.6,'Library title, add button and collection label stay fixed while albums scroll');
  await capture('polish-library-scrolled');
  await invoke('smoke_resize',{width:860,height:640});await sleep(160);scroll.scrollTop=0;geometry('860');await capture('polish-library-minimum');
  document.querySelector('#settings-open').click();await wait(()=>document.querySelector('.settings-layout'),'preferences');
  const settings=label=>{const tabs=[...document.querySelectorAll('[data-settings-tab]')],nav=rect('.settings-tabs'),pane=rect('.settings-content');check(nav.right<pane.left&&tabs.every((b,i)=>i===0||b.getBoundingClientRect().top>=tabs[i-1].getBoundingClientRect().bottom),label+': settings navigation is vertical and left of content');};
  settings('860');await capture('polish-settings-minimum');
  for(const name of ['appearance','connections','audio']){document.querySelector('[data-settings-tab="'+name+'"]').click();check(document.querySelector('[data-settings-tab="'+name+'"]').getAttribute('aria-pressed')==='true'&&!document.querySelector('[data-settings-pane="'+name+'"]').hidden,'Settings instantly selects '+name);}
  await invoke('smoke_resize',{width:1240,height:820});await sleep(100);settings('1240');await capture('polish-settings-audio');
  document.querySelector('[data-settings-tab="appearance"]').click();await capture('polish-settings-appearance');
  document.querySelector('[data-settings-tab="audio"]').click();
  document.querySelector('.asio-diagnostics').open=true;
  await wait(()=>document.querySelector('#asio-status').textContent.includes('WASAPI Exclusive'),'ASIO diagnostics rendered');
  check(document.querySelector('#asio-status').textContent.includes('Нативный ASIO в этой сборке не подключён'),'ASIO diagnostics state the available output honestly');await capture('polish-asio-diagnostics');
  document.querySelector('#profiles-open').click();await wait(()=>document.querySelector('#profile-name'),'custom EQ profile manager');
  const presetName='Zw3LYY · smoke preset',savedSettings=(await invoke('bootstrap')).settings;
  document.querySelector('#profile-name').value=presetName;document.querySelector('#profile-save').click();
  await wait(()=>[...document.querySelectorAll('#saved-profile option')].some(o=>o.value===presetName),'custom profile saved and reloaded');
  await invoke('set_dsp',{settings:{...savedSettings,preamp_db:-4.5}});
  document.querySelector('#saved-profile').value=presetName;document.querySelector('#saved-profile').dispatchEvent(new Event('change',{bubbles:true}));document.querySelector('#profile-apply').click();
  await wait(async()=>(await invoke('bootstrap')).settings.preamp_db===savedSettings.preamp_db,'custom profile applied');
  check((await invoke('eq_profiles')).some(p=>p.name===presetName&&p.origin==='Пользовательский профиль'),'Custom preset persists and restores real DSP settings');await capture('polish-custom-preset');
  document.querySelector('#profile-delete').click();await wait(async()=>!(await invoke('eq_profiles')).some(p=>p.name===presetName),'custom profile deleted');
  await wait(()=>![...document.querySelectorAll('#saved-profile option')].some(o=>o.value===presetName),'deleted profile removed from UI');
  check((await invoke('eq_profiles')).length>=2,'Deleting a custom profile preserves bundled presets');document.querySelector('[data-close]').click();
  document.querySelector('[data-view="library"]').click();document.querySelector('[data-album-open]').click();document.querySelector('#album-play-all').click();
  await wait(async()=>{const s=await invoke('get_status');return s.playing&&!s.buffering;},'native playback');await sleep(450);
  await invoke('mini_player');await wait(async()=>{const m=await invoke('smoke_mini_status');return m.ready&&m.mini_visible&&m.styles;},'mini ready and style probe');
  const m=await invoke('smoke_mini_status');check(m.styles.html.background==='rgba(0, 0, 0, 0)'&&m.styles.body.background==='rgba(0, 0, 0, 0)','Mini root surfaces are fully transparent');check(m.styles.capsule.overflow==='hidden'&&m.styles.ambient_inside&&m.styles.outside,'Mini clips ambient to capsule and leaves all corners outside');
  await sleep(100);await invoke('smoke_capture_window',{name:'polish-mini-transparent',label:'mini'});
  await invoke('restore_player');await wait(async()=>(await invoke('smoke_mini_status')).main_visible,'restore main');
  await invoke('mini_player');await wait(async()=>(await invoke('smoke_mini_status')).mini_visible,'reopen mini');await invoke('restore_player');
  check(true,'Mini opens restores and reopens');
  await invoke('transport',{action:'pause'});check((await invoke('get_status')).underruns===0,'Zero underruns across UI and Mini transitions');check(errors.length===0,'No WebView errors');await report();clearTimeout(watchdog);
 }catch(e){await invoke('transport',{action:'pause'}).catch(()=>{});await report(String(e.stack||e));clearTimeout(watchdog);}
})();
