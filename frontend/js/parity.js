import {AudioTools} from './audio.js';
import {invoke} from './bridge.js';
import {icon,escape as esc} from './icons.js';

const fields={genre:'Жанр',artist:'Артист',album:'Альбом',title:'Название',year:'Год',format:'Формат',bitrate:'Битрейт, kbps',rating:'Рейтинг 0–5',play_count:'Прослушивания',skip_count:'Пропуски',added_at:'Добавлен (Unix s)',last_played:'Слушали (Unix s)',duration:'Длительность, s'};
const textFields=new Set(['genre','artist','album','title','format']);
const ops={eq:'равно',ne:'не равно',contains:'содержит',ge:'≥',le:'≤',gt:'>',lt:'<',missing:'отсутствует'};
const options=(map,selected)=>Object.entries(map).map(([v,label])=>'<option value="'+v+'" '+(v===selected?'selected':'')+'>'+esc(label)+'</option>').join('');
const emptyRule=()=>({kind:'all',rules:[]});

export class Parity {
  constructor(context){
    Object.assign(this,context);this.selected=new Set();this.browser={genre:'',artist:'',album:''};this.lyricsOpen=false;this.lyrics=null;this.lyricsVersion=0;this.theater=false;
    const nav=this.app.querySelector('.sidebar nav');
    for(const [view,label,name] of [['browser','Обозреватель','library'],['smart','Умные плейлисты','queue'],['duplicates','Дубликаты','search'],['preferences','Настройки','eq']]){
      const b=document.createElement('button');b.className='nav-item';b.dataset.view=view;b.innerHTML=icon(name)+'<span>'+label+'</span>';b.onclick=()=>this.navTo(view);nav.append(b);
    }
    this.audio=new AudioTools(this);
    this.app.addEventListener('click',e=>{if(e.target.closest('#eq-profiles-open'))this.profiles();});
    document.addEventListener('keydown',e=>{if(e.key==='Tab'&&this.modal){const nodes=[...this.modal.querySelectorAll('button,input,select,textarea')].filter(n=>!n.disabled&&!n.hidden);const first=nodes[0],last=nodes.at(-1);if(e.shiftKey&&document.activeElement===first){e.preventDefault();last?.focus();}else if(!e.shiftKey&&document.activeElement===last){e.preventDefault();first?.focus();}}});
  }
  get main(){return this.app.querySelector('#workspace');}
  run(operation){return this.task(null,operation);}
  render(view){
    if(this.audio.render(view))return true;
    if(!['browser','smart','duplicates','preferences'].includes(view))return false;
    const names={browser:'Обозреватель',smart:'Умные плейлисты',duplicates:'Возможные дубликаты',preferences:'Настройки'};
    this.main.innerHTML='<div class="view-head"><div><h1>'+names[view]+'</h1><p class="view-subtitle">'+({browser:'Жанр → Артист → Альбом',smart:'Живые правила медиатеки · AND / OR',duplicates:'Совпадение названия, артиста и длительности',preferences:'Аудиотракт, папки и управление'}[view])+'</p></div></div><section id="parity-content"></section>';
    if(view==='browser')this.renderBrowser();
    if(view==='smart')this.renderSmart();
    if(view==='duplicates')this.run(async()=>{const groups=await invoke('find_duplicates');if(this.state.view!=='duplicates')return;const content=this.main.querySelector('#parity-content');content.innerHTML='<p class="parity-note">'+groups.length+' групп. Сравните файлы перед удалением; автоматического удаления нет.</p>';for(const group of groups){const container=document.createElement('section');container.className='duplicate-group';content.append(container);this.renderTracks(container,group);}});
    if(view==='preferences')this.renderPreferences();
    return true;
  }
  filtered(){const q=this.state.query.toLocaleLowerCase();return this.state.tracks.filter(t=>!q||[t.title,t.artist,t.album,t.genre].join(' ').toLocaleLowerCase().includes(q));}
  renderBrowser(){
    const content=this.main.querySelector('#parity-content');if(!content)return;
    const all=this.filtered(),b=this.browser;
    const choices=[['genre','Жанры',all],['artist','Артисты',all.filter(t=>!b.genre||t.genre===b.genre)],['album','Альбомы',all.filter(t=>(!b.genre||t.genre===b.genre)&&(!b.artist||t.artist===b.artist))]];
    content.innerHTML='<div class="column-browser">'+choices.map(([field,label,tracks])=>{const values=[...new Set(tracks.map(t=>t[field]||''))].sort((a,b)=>a.localeCompare(b));return '<label class="browser-column"><span>'+label+' <small>'+values.length+'</small></span><select size="5" data-facet="'+field+'" aria-label="'+label+'"><option value="">Все</option>'+values.filter(Boolean).map(v=>'<option value="'+esc(v)+'" '+(b[field]===v?'selected':'')+'>'+esc(v)+'</option>').join('')+'</select></label>';}).join('')+'</div><div id="browser-tracks"></div>';
    content.querySelectorAll('[data-facet]').forEach(select=>select.onchange=()=>{const field=select.dataset.facet;b[field]=select.value;if(field==='genre'){b.artist='';b.album='';}if(field==='artist')b.album='';this.renderBrowser();});
    const visible=all.filter(t=>(!b.genre||t.genre===b.genre)&&(!b.artist||t.artist===b.artist)&&(!b.album||t.album===b.album));
    this.renderTracks(content.querySelector('#browser-tracks'),visible);this.hydrate(content);
  }
  selectedIds(tracks){const ids=tracks.filter(t=>this.selected.has(t.id)).map(t=>t.id);return ids.length?ids:tracks.map(t=>t.id);}
  decorateTracks(table,tracks){
    const toolbar=document.createElement('div');toolbar.className='batch-toolbar';
    toolbar.innerHTML='<span class="selection-count">'+tracks.filter(t=>this.selected.has(t.id)).length+' выбрано</span><button data-batch="next">Далее</button><button data-batch="enqueue">В очередь</button><button data-batch="tags">Теги</button><button data-batch="organize">Файлы</button><button data-batch="export">Экспорт</button>';
    table.before(toolbar);
    const all=document.createElement('input');all.type='checkbox';all.ariaLabel='Выбрать все показанные треки';all.checked=tracks.length>0&&tracks.every(t=>this.selected.has(t.id));
    table.querySelector('.table-header span')?.replaceChildren(all);
    all.onchange=()=>{tracks.forEach(t=>all.checked?this.selected.add(t.id):this.selected.delete(t.id));table.querySelectorAll('[data-select-track]').forEach(c=>c.checked=all.checked);toolbar.querySelector('.selection-count').textContent=tracks.filter(t=>this.selected.has(t.id)).length+' выбрано';};
    table.querySelectorAll('[data-track]').forEach((row,i)=>{
      const t=tracks[i],select=document.createElement('input');select.type='checkbox';select.dataset.selectTrack=t.id;select.checked=this.selected.has(t.id);select.ariaLabel='Выбрать '+t.title;
      select.onchange=()=>{select.checked?this.selected.add(t.id):this.selected.delete(t.id);toolbar.querySelector('.selection-count').textContent=tracks.filter(t=>this.selected.has(t.id)).length+' выбрано';all.checked=tracks.every(t=>this.selected.has(t.id));};
      row.querySelector('.track-index').replaceChildren(select);
      const favorite=row.querySelector('[data-favorite]'),actions=document.createElement('div');actions.className='track-actions';favorite.replaceWith(actions);actions.append(favorite);
      const menu=document.createElement('button');menu.className='icon-button track-menu';menu.textContent='⋯';menu.ariaLabel='Действия: '+t.title;menu.onclick=()=>this.trackMenu(t);actions.append(menu);
      row.title=t.path+'\n'+(t.rating||0)+' ★ · '+(t.play_count||0)+' прослушиваний · '+(t.skip_count||0)+' пропусков';
    });
    toolbar.querySelectorAll('[data-batch]').forEach(b=>b.onclick=()=>{const ids=this.selectedIds(tracks);if(!ids.length)return;({next:()=>this.run(()=>invoke('enqueue',{ids,next:true})),enqueue:()=>this.run(()=>invoke('enqueue',{ids,next:false})),tags:()=>this.tagEditor(ids),organize:()=>this.organize(ids),export:()=>this.export(ids)}[b.dataset.batch])();});
  }
  openDialog(title,html){
    this.closeDialog();this.previousFocus=document.activeElement;
    const modal=document.createElement('section');modal.className='parity-dialog glass';modal.setAttribute('role','dialog');modal.setAttribute('aria-modal','true');modal.setAttribute('aria-label',title);
    modal.innerHTML='<div class="panel-title"><h2>'+esc(title)+'</h2><button class="icon-button" data-close aria-label="Закрыть">'+icon('close')+'</button></div>'+html;
    this.app.querySelector('.app-shell').append(modal);this.modal=modal;this.main.inert=true;modal.querySelector('[data-close]').onclick=()=>this.closeDialog();modal.querySelector('input,button')?.focus();return modal;
  }
  closeDialog(){if(this.modal){this.modal.remove();this.modal=null;this.main.inert=false;this.previousFocus?.focus();}}
  escape(){this.closeDialog();if(this.theater)this.setTheater(false);}
  trackMenu(t){
    const m=this.openDialog(t.title,'<p class="parity-note">'+esc(t.path)+'</p><div class="menu-actions"><button class="pill" id="track-next">Играть следующим</button><button class="pill" id="track-enqueue">Добавить в очередь</button><button class="pill" id="track-tags">Редактировать теги</button></div><label class="setting-row">Рейтинг <select id="track-rating" aria-label="Рейтинг">'+Array.from({length:6},(_,n)=>'<option value="'+n+'" '+(t.rating===n?'selected':'')+'>'+(n?'★'.repeat(n):'Без оценки')+'</option>').join('')+'</select></label><p class="parity-note">Прослушивания: '+t.play_count+' · Пропуски: '+t.skip_count+' · '+t.bitrate+' kbps</p>');
    m.querySelector('#track-next').onclick=()=>this.run(async()=>{await invoke('enqueue',{ids:[t.id],next:true});this.closeDialog();});
    m.querySelector('#track-enqueue').onclick=()=>this.run(async()=>{await invoke('enqueue',{ids:[t.id],next:false});this.closeDialog();});
    m.querySelector('#track-tags').onclick=()=>this.tagEditor([t.id]);
    m.querySelector('#track-rating').onchange=e=>this.run(async()=>{await invoke('rate_track',{id:t.id,rating:Number(e.target.value)});this.toast('Рейтинг сохранён');});
  }
  tagEditor(ids){
    const virtual=ids.map(id=>this.state.tracks.find(t=>t.id===id)).filter(t=>t?.cue);
    if(virtual.length){const m=this.openDialog('Теги CUE','<p class="parity-note">Виртуальные треки читают метаданные листа CUE. Изменение тегов общего образа затронуло бы все главы. Для отдельных файлов используйте конвертер.</p>'+virtual.map(t=>'<div class="audio-card"><h3>'+esc(t.title)+'</h3><p>'+esc(t.artist)+' · '+esc(t.album)+'</p><p class="parity-note">TRACK '+t.track_number+' · INDEX 01 '+t.cue.track.index01+'/75 s · INDEX 00 '+(t.cue.track.index00??'—')+' · '+esc(t.cue.disc_id)+'</p><p class="parity-note">'+esc(t.cue.image)+'</p></div>').join(''));return m;}
    const tracks=ids.map(id=>this.state.tracks.find(t=>t.id===id)).filter(Boolean);let cover=null;
    const labels={title:'Название',artist:'Артист',album:'Альбом',album_artist:'Артист альбома',genre:'Жанр',year:'Год',track_number:'№ трека',disc:'Диск',lyrics:'Текст / LRC'};
    const m=this.openDialog('Теги · '+tracks.length+' файлов','<p class="parity-note">Отметьте изменяемые поля. Оригинал каждого файла сохраняется рядом в .lumen-….bak.</p><form id="tag-form"><div class="tag-fields">'+Object.entries(labels).map(([key,label])=>{const same=tracks.every(t=>t[key]===tracks[0][key]);const value=same?tracks[0][key]??'':'';return '<label class="tag-field"><span><input type="checkbox" data-write="'+key+'"> '+label+'</span>'+(key==='lyrics'?'<textarea data-value="'+key+'" rows="4">'+esc(value)+'</textarea>':'<input data-value="'+key+'" type="'+(['year','track_number','disc'].includes(key)?'number':'text')+'" min="0" value="'+esc(value)+'" placeholder="'+(same?'':'Разные значения')+'">')+'</label>';}).join('')+'</div><div class="menu-actions"><button type="button" class="pill" id="choose-cover">Сменить обложку</button><label><input type="checkbox" id="remove-cover"> Удалить обложки</label><span id="chosen-cover" class="parity-note"></span></div><button class="pill primary" type="submit">Записать отмеченные поля</button><pre class="operation-result" id="tag-result" role="status"></pre></form>');
    m.querySelector('#choose-cover').onclick=()=>this.run(async()=>{cover=await invoke('choose_cover');m.querySelector('#chosen-cover').textContent=cover||'';if(cover)m.querySelector('#remove-cover').checked=false;});
    m.querySelector('#tag-form').onsubmit=e=>{e.preventDefault();this.run(async()=>{
      const patch={cover,remove_cover:m.querySelector('#remove-cover').checked};
      m.querySelectorAll('[data-write]:checked').forEach(c=>{const key=c.dataset.write,v=m.querySelector('[data-value="'+key+'"]').value;patch[key]=['year','track_number','disc'].includes(key)?Number(v):v;});
      if(Object.keys(patch).length===2&&!patch.cover&&!patch.remove_cover)throw Error('Отметьте хотя бы одно поле');
      const r=await invoke('edit_tags',{ids,patch});m.querySelector('#tag-result').textContent='Записано: '+r.written.length+'\n'+(r.errors.length?r.errors.join('\n'):'Резервные копии:\n'+r.backups.join('\n'));await this.refresh();
    });};
  }
  organize(ids){
    let plan=null;
    const m=this.openDialog('Организация файлов','<p class="parity-note">Только выбранные файлы. Шаблон: {artist}, {album_artist}, {album}, {title}, {genre}, {year}, {track}, {disc}. Расширение добавляется автоматически. Связанные .lrc перемещаются вместе с аудио. Перемещение — в пределах одного диска.</p><label class="tag-field">Шаблон<input id="file-template" type="text" value="{album_artist}/{album}/{track} - {title}"></label><div class="menu-actions"><button class="pill" id="file-preview">Выбрать папку и просмотреть</button><button class="pill primary" id="file-apply" disabled>Применить план</button></div><pre class="operation-result" id="file-plan" role="status"></pre>');
    m.querySelector('#file-preview').onclick=()=>this.run(async()=>{plan=await invoke('organize_preview',{ids,template:m.querySelector('#file-template').value});m.querySelector('#file-plan').textContent=plan?plan.moves.flatMap(v=>[v,...(v.sidecars||[])]).map(v=>v.from+'\n→ '+v.to).join('\n\n'):'';m.querySelector('#file-apply').disabled=!plan?.moves.length;});
    m.querySelector('#file-template').oninput=()=>{plan=null;m.querySelector('#file-apply').disabled=true;};
    m.querySelector('#file-apply').onclick=()=>this.run(async()=>{await invoke('organize_apply',{plan});m.querySelector('#file-apply').disabled=true;this.toast('Файлы перемещены, ссылки в плейлистах сохранены');await this.refresh();});
  }
  export(ids){const m=this.openDialog('Экспорт плейлиста','<label class="setting-row">Формат<select id="playlist-format"><option>m3u8</option><option>m3u</option><option>pls</option></select></label><p class="parity-note">UTF-8, абсолютные локальные пути, порядок и повторы сохраняются. Выберите новое имя файла.</p><button class="pill primary" id="playlist-export">Сохранить файл</button>');m.querySelector('#playlist-export').onclick=()=>this.run(async()=>{const path=await invoke('export_playlist',{ids,format:m.querySelector('#playlist-format').value});if(path){this.toast('Сохранено: '+path);this.closeDialog();}});}
  renderSmart(){
    const content=this.main.querySelector('#parity-content');
    content.innerHTML='<form id="smart-form" class="smart-editor"><div class="smart-heading"><input id="smart-name" type="text" placeholder="Название плейлиста" aria-label="Название умного плейлиста" value="Моя подборка"><select id="smart-mode" aria-label="Сочетание правил"><option value="all">Все правила · AND</option><option value="any">Любое правило · OR</option></select></div><div id="smart-rules"></div><button type="button" class="text-button" id="smart-add">+ Добавить правило</button><details><summary>Вложенные группы AND / OR (JSON)</summary><p class="parity-note">Включите JSON, чтобы использовать дерево rule с kind: all / any / compare, rules или field / op / value. Даты — Unix seconds.</p><label><input type="checkbox" id="smart-json-enabled"> Использовать JSON</label><textarea id="smart-json" rows="7" aria-label="Дерево правил JSON">'+esc(JSON.stringify({kind:'all',rules:[{kind:'compare',field:'rating',op:'ge',value:4}]},null,2))+'</textarea></details><div class="menu-actions"><button class="pill" type="button" id="smart-preview">Проверить</button><button class="pill primary" type="submit">Сохранить плейлист</button><button class="pill" type="button" id="smart-autodj">Auto-DJ по этим правилам</button></div><p class="parity-note" id="smart-result" role="status">'+(this.state.preferences?.auto_dj?'Auto-DJ включён: автоматически добавляет до 5 подходящих треков.':'Auto-DJ выключен.')+'</p></form><section id="smart-tracks"></section>';
    const add=(field='rating',op='ge',value=4)=>{const row=document.createElement('div');row.className='rule-row';row.innerHTML='<select data-field aria-label="Поле правила">'+options(fields,field)+'</select><select data-op aria-label="Оператор">'+options(ops,op)+'</select><input data-value type="text" aria-label="Значение правила" value="'+esc(value)+'"><button type="button" class="icon-button" aria-label="Удалить правило">'+icon('close')+'</button>';row.querySelector('button').onclick=()=>row.remove();content.querySelector('#smart-rules').append(row);};
    add();content.querySelector('#smart-add').onclick=()=>add('genre','contains','');
    const definition=()=>({rule:content.querySelector('#smart-json-enabled').checked?JSON.parse(content.querySelector('#smart-json').value):{kind:content.querySelector('#smart-mode').value,rules:[...content.querySelectorAll('.rule-row')].map(row=>{const field=row.querySelector('[data-field]').value;return {kind:'compare',field,op:row.querySelector('[data-op]').value,value:textFields.has(field)?row.querySelector('[data-value]').value:Number(row.querySelector('[data-value]').value)};})},limit:10000});
    content.querySelector('#smart-preview').onclick=()=>this.run(async()=>{const tracks=await invoke('smart_preview',{definition:definition()});const results=content.querySelector('#smart-tracks');results.replaceChildren();this.renderTracks(results,tracks);this.hydrate(results);content.querySelector('#smart-result').textContent='Подходит треков: '+tracks.length;});
    content.querySelector('#smart-form').onsubmit=e=>{e.preventDefault();this.run(async()=>{await invoke('save_smart_playlist',{name:content.querySelector('#smart-name').value,definition:definition()});this.toast('Умный плейлист сохранён');await this.refresh();});};
    content.querySelector('#smart-autodj').onclick=()=>this.run(async()=>{const preferences=structuredClone(this.state.preferences);preferences.auto_dj=definition();await invoke('set_preferences',{preferences});this.state.preferences=preferences;content.querySelector('#smart-result').textContent='Auto-DJ включён. Для запуска выберите трек.';});
  }
  renderPreferences(){
    const p=this.state.preferences||{output:{exclusive:false,direct:false,crossfade_seconds:0},hotkeys:{}};const content=this.main.querySelector('#parity-content');const status=this.state.status;
    content.innerHTML='<form id="preferences-form" class="preferences-grid"><section><h2>Воспроизведение</h2><label class="setting-row">Crossfade, секунд<input id="crossfade-seconds" type="number" min="0" max="12" step="0.1" value="'+p.output.crossfade_seconds+'"></label><label class="setting-row">Exclusive / CoreAudio Hog<input id="exclusive-mode" type="checkbox" '+(p.output.exclusive?'checked':'')+'></label><label class="setting-row">Direct PCM · обход DSP<input id="direct-mode" type="checkbox" '+(p.output.direct?'checked':'')+'></label><p class="parity-note">Direct PCM требует Exclusive, Crossfade 0, выключенные эффекты, ReplayGain и лимитер, громкость 100% и совпадение частот. При обработке обход отключается. Bit-Perfect требует отдельной цифровой проверки. Для проверки используйте тихий сигнал и аппаратную громкость.</p><p class="audio-status" id="output-status">'+esc(status.backend)+' · '+status.sample_rate/1000+' kHz</p><p class="parity-note" id="output-notice">'+esc(status.output_notice||'')+'</p><p class="parity-note" id="direct-status">Direct активен: '+(status.direct_active?'да':'нет')+' · Underruns: '+status.underruns+'</p><button type="button" class="pill" id="profiles-open">Профили EQ / AutoEQ</button></section><section><h2>Управление и медиатека</h2>'+Object.entries({toggle:'Play / Pause',next:'Следующий',previous:'Предыдущий'}).map(([key,label])=>'<label class="tag-field">'+label+'<input type="text" data-hotkey="'+key+'" value="'+esc(p.hotkeys[key])+'"></label>').join('')+'<p class="parity-note">'+esc(this.state.hotkey_status||'')+'</p><p class="parity-note">'+esc(this.state.watch_status||'')+'</p><p class="parity-note">Прослушивание учитывается после половины трека или 4 минут звучащего аудио. Next увеличивает Skip Count.</p><label class="setting-row">Auto-DJ<input id="auto-dj-enabled" type="checkbox" '+(p.auto_dj?'checked':'')+'></label><p class="parity-note">Правила Auto-DJ задаются в «Умных плейлистах».</p></section><button class="pill primary" type="submit">Сохранить настройки</button></form>';
    content.querySelector('#profiles-open').onclick=()=>this.profiles();
    content.querySelector('#preferences-form').onsubmit=e=>{e.preventDefault();this.run(async()=>{const preferences=structuredClone(p);preferences.output={...preferences.output,exclusive:content.querySelector('#exclusive-mode').checked,direct:content.querySelector('#direct-mode').checked,crossfade_seconds:Number(content.querySelector('#crossfade-seconds').value)};content.querySelectorAll('[data-hotkey]').forEach(n=>preferences.hotkeys[n.dataset.hotkey]=n.value);preferences.auto_dj=content.querySelector('#auto-dj-enabled').checked?(preferences.auto_dj||{rule:emptyRule(),limit:10000}):null;await invoke('set_preferences',{preferences});this.state.preferences=preferences;this.toast('Настройки сохранены');await this.refresh();});};
  }
  updateStatus(status){
    this.audio.updateStatus(status);
    const output=this.main.querySelector('#output-status');if(output)output.textContent=status.backend+' · '+status.sample_rate/1000+' kHz';
    const notice=this.main.querySelector('#output-notice');if(notice)notice.textContent=status.output_notice||'';
    const direct=this.main.querySelector('#direct-status');if(direct)direct.textContent='Direct активен: '+(status.direct_active?'да':'нет')+' · Underruns: '+status.underruns;
  }
  profiles(){this.run(async()=>{const profiles=await invoke('eq_profiles');const m=this.openDialog('Профили EQ','<label class="tag-field">Профиль<select id="saved-profile">'+profiles.map(p=>'<option>'+esc(p.name)+'</option>').join('')+'</select></label><p class="parity-note" id="profile-origin">'+esc(profiles[0]?.origin||'')+'</p><div class="menu-actions"><button class="pill" id="profile-apply">Применить</button><button class="pill" id="profile-import">Импорт AutoEQ / .sde / JSON</button></div><label class="tag-field">Сохранить текущую настройку<input id="profile-name" type="text" placeholder="Название профиля"></label><button class="pill primary" id="profile-save">Сохранить профиль</button><button class="pill" id="profile-export-autoeq">Экспорт AutoEQ .txt</button><button class="pill" id="profile-delete">Удалить пользовательский</button>');m.querySelector('#saved-profile').onchange=e=>m.querySelector('#profile-origin').textContent=profiles.find(p=>p.name===e.target.value)?.origin||'';m.querySelector('#profile-apply').onclick=()=>this.run(async()=>{const origin=await invoke('apply_eq_profile',{name:m.querySelector('#saved-profile').value});this.toast(origin);await this.refresh();});m.querySelector('#profile-import').onclick=()=>this.run(async()=>{const result=await invoke('import_file');if(result){this.toast(result);await this.refresh();}});m.querySelector('#profile-export-autoeq').onclick=()=>this.run(async()=>{const path=await invoke('export_autoeq');if(path)this.toast('Сохранено: '+path);});m.querySelector('#profile-delete').onclick=()=>this.run(async()=>{await invoke('delete_eq_profile',{name:m.querySelector('#saved-profile').value});this.profiles();});m.querySelector('#profile-save').onclick=()=>this.run(async()=>{await invoke('save_eq_profile',{name:m.querySelector('#profile-name').value});this.toast('Профиль сохранён');this.profiles();});});}
  async loadLyrics(t,container){
    const version=++this.lyricsVersion;container.textContent='Читаем текст…';
    try{const lyrics=await invoke('get_lyrics',{id:t.id});if(version!==this.lyricsVersion||!container.isConnected)return;this.lyrics={...lyrics,container};container.innerHTML='<div class="lyrics-source">'+esc(lyrics.source)+(lyrics.synchronized?' · синхронный текст':'')+'</div>'+(lyrics.synchronized?lyrics.lines.map((line,i)=>'<button class="lyric-line" data-line="'+i+'" data-at="'+line.at_ms+'">'+esc(line.text||'…')+'</button>').join(''):'<p>'+esc(lyrics.plain||'Текст отсутствует. Добавьте .lrc рядом с аудиофайлом или запишите его в теги.')+'</p>');container.querySelectorAll('[data-at]').forEach(b=>b.onclick=()=>this.run(()=>invoke('seek',{position:Number(b.dataset.at)/1000})));this.syncLyrics(this.state.status.position);}catch(e){if(container.isConnected)container.textContent=String(e);}
  }
  syncLyrics(position){const l=this.lyrics;if(!l?.synchronized||!l.container.isConnected)return;let active=-1;for(let i=0;i<l.lines.length;i++){if(l.lines[i].at_ms<=position*1000)active=i;else break;}if(l.active===active)return;l.active=active;l.container.querySelectorAll('[data-line]').forEach(n=>{const current=Number(n.dataset.line)===active;n.classList.toggle('is-current',current);if(current){n.setAttribute('aria-current','true');n.scrollIntoView({block:'nearest',behavior:matchMedia('(prefers-reduced-motion: reduce)').matches?'instant':'smooth'});}else n.removeAttribute('aria-current');});}
  addTheaterButton(){const actions=this.main.querySelector('.now-options');if(!actions)return;const b=document.createElement('button');b.className='icon-button';b.id='theater-open';b.ariaLabel=this.theater?'Выйти из Theater':'Theater · обложка на весь экран';b.innerHTML=icon('expand');b.onclick=()=>this.setTheater(!this.theater);actions.append(b);}
  setTheater(enabled){this.run(async()=>{await invoke('theater_mode',{enabled});this.theater=enabled;document.body.classList.toggle('theater',enabled);if(enabled)this.navTo('now');});}
}
