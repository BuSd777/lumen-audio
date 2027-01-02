import {systemMessage} from './system_messages.js';
import {t as tr,localizedLabels} from './i18n.js';
import {fileCount,playCount,skipCount} from './library_model.js';
import {OnlineSources} from './online.js';
import {FileTools,renderDuplicates} from './files.js';
import {AudioTools} from './audio.js';
import {renderPreferences} from './preferences.js';
import {LyricsViews} from './lyrics.js';
import {invoke} from './bridge.js';
import {icon,escape as esc} from './icons.js';

const fields=localizedLabels({genre:'Жанр',artist:'Артист',album:'Альбом',title:'Название',year:'Год',format:'Формат',bitrate:'Битрейт, kbps',rating:'Рейтинг 0–5',play_count:'Прослушивания',skip_count:'Пропуски',added_at:'Добавлен (Unix s)',last_played:'Слушали (Unix s)',duration:'Длительность, s'});
const textFields=new Set(['genre','artist','album','title','format']);
const ops=localizedLabels({eq:'равно',ne:'не равно',contains:'содержит',ge:'≥',le:'≤',gt:'>',lt:'<',missing:'отсутствует'});
const options=(map,selected)=>Object.entries(map).map(([v,label])=>'<option value="'+v+'" '+(v===selected?'selected':'')+'>'+esc(label)+'</option>').join('');

export class Parity {
  constructor(context){
    Object.assign(this,context);this.selected=new Set();this.browser={genre:'',artist:'',album:''};this.lyricsOpen=false;this.lyrics=null;this.lyricsVersion=0;this.theater=false;
    const nav=this.app.querySelector('.sidebar nav');
    for(const [view,label,name] of [['duplicates',tr('Дубликаты'),'copies'],['files',tr('Файлы и устройства'),'device']]){
      const b=document.createElement('button');b.className='nav-item';b.dataset.view=view;b.title=label;b.innerHTML=icon(name)+'<span>'+label+'</span>';b.onclick=()=>this.navTo(view);nav.append(b);
    }
    this.online=new OnlineSources(this);this.files=new FileTools(this);this.audio=new AudioTools(this);this.lyricsViews=new LyricsViews(this);
    this.app.addEventListener('click',e=>{if(e.target.closest('#eq-profiles-open'))this.profiles();});
    document.addEventListener('keydown',e=>{if(e.key==='Tab'&&this.modal){const nodes=[...this.modal.querySelectorAll('button,input,select,textarea')].filter(n=>!n.disabled&&!n.hidden);const first=nodes[0],last=nodes.at(-1);if(e.shiftKey&&document.activeElement===first){e.preventDefault();last?.focus();}else if(!e.shiftKey&&document.activeElement===last){e.preventDefault();first?.focus();}}});
  }
  get main(){return this.app.querySelector('#workspace');}
  run(operation){return this.task(null,operation);}
  render(view){
    if(this.online.render(view)||this.files.render(view)||this.audio.render(view))return true;
    if(!['browser','smart','duplicates','preferences'].includes(view))return false;
    const names={browser:tr('Обозреватель'),smart:tr('Умные плейлисты'),duplicates:tr('Поиск дубликатов'),preferences:tr('Настройки')};
    this.main.innerHTML='<div class="view-head"><div><h1>'+names[view]+'</h1><p class="view-subtitle">'+({browser:tr('Жанр → Артист → Альбом'),smart:tr('Живые правила медиатеки · AND / OR'),duplicates:tr('Хеш файла и метаданные · без удаления'),preferences:tr('Аудиотракт, папки и управление')}[view])+'</p></div></div><section id="parity-content"></section>';
    if(view==='browser')this.renderBrowser();
    if(view==='smart')this.renderSmart();
    if(view==='duplicates')renderDuplicates(this);
    if(view==='preferences')this.renderPreferences();
    return true;
  }
  filtered(){const q=this.state.query.toLocaleLowerCase();return this.state.tracks.filter(t=>!q||[t.title,t.artist,t.album,t.genre].join(' ').toLocaleLowerCase().includes(q));}
  renderBrowser(){
    const content=this.main.querySelector('#parity-content');if(!content)return;
    const all=this.filtered(),b=this.browser;
    const choices=[['genre',tr('Жанры'),all],['artist',tr('Артисты'),all.filter(t=>!b.genre||t.genre===b.genre)],['album',tr('Альбомы'),all.filter(t=>(!b.genre||t.genre===b.genre)&&(!b.artist||t.artist===b.artist))]];
    content.innerHTML='<div class="column-browser">'+choices.map(([field,label,tracks])=>{const values=[...new Set(tracks.map(t=>t[field]||''))].sort((a,b)=>a.localeCompare(b));return '<label class="browser-column"><span>'+label+' <small>'+values.length+'</small></span><select size="5" data-facet="'+field+'" aria-label="'+label+('"><option value="">'+tr('Все')+'</option>')+values.filter(Boolean).map(v=>'<option value="'+esc(v)+'" '+(b[field]===v?'selected':'')+'>'+esc(v)+'</option>').join('')+'</select></label>';}).join('')+'</div><div id="browser-tracks"></div>';
    content.querySelectorAll('[data-facet]').forEach(select=>select.onchange=()=>{const field=select.dataset.facet;b[field]=select.value;if(field==='genre'){b.artist='';b.album='';}if(field==='artist')b.album='';this.renderBrowser();});
    const visible=all.filter(t=>(!b.genre||t.genre===b.genre)&&(!b.artist||t.artist===b.artist)&&(!b.album||t.album===b.album));
    this.renderTracks(content.querySelector('#browser-tracks'),visible);this.hydrate(content);
  }
  selectedIds(tracks){const ids=tracks.filter(t=>this.selected.has(t.id)).map(t=>t.id);return ids.length?ids:tracks.map(t=>t.id);}
  decorateTracks(table,tracks){
    const toolbar=document.createElement('div');toolbar.className='batch-toolbar';
    toolbar.innerHTML='<span class="selection-count">'+tracks.filter(t=>this.selected.has(t.id)).length+(tr(' выбрано')+'</span><button data-batch="next">'+tr('Далее')+'</button><button data-batch="enqueue">'+tr('В очередь')+'</button><button data-batch="tags">'+tr('Теги')+'</button><button data-batch="organize">'+tr('Файлы')+'</button><button data-batch="export">'+tr('Экспорт')+'</button>');
    table.before(toolbar);
    const all=document.createElement('input');all.type='checkbox';all.ariaLabel=tr('Выбрать все показанные треки');all.checked=tracks.length>0&&tracks.every(t=>this.selected.has(t.id));
    table.querySelector('.table-header span')?.replaceChildren(all);
    all.onchange=()=>{tracks.forEach(t=>all.checked?this.selected.add(t.id):this.selected.delete(t.id));table.querySelectorAll('[data-select-track]').forEach(c=>c.checked=all.checked);toolbar.querySelector('.selection-count').textContent=tracks.filter(t=>this.selected.has(t.id)).length+tr(' выбрано');};
    table.querySelectorAll('[data-track]').forEach((row,i)=>{
      const t=tracks[i],select=document.createElement('input');select.type='checkbox';select.dataset.selectTrack=t.id;select.checked=this.selected.has(t.id);select.ariaLabel=tr('Выбрать ')+t.title;
      select.onchange=()=>{select.checked?this.selected.add(t.id):this.selected.delete(t.id);toolbar.querySelector('.selection-count').textContent=tracks.filter(t=>this.selected.has(t.id)).length+tr(' выбрано');all.checked=tracks.every(t=>this.selected.has(t.id));};
      row.querySelector('.track-index').replaceChildren(select);
      const favorite=row.querySelector('[data-favorite]'),actions=document.createElement('div');actions.className='track-actions';favorite.replaceWith(actions);
      const play=document.createElement('button');play.className='icon-button';play.innerHTML=icon('play');play.ariaLabel=tr('Воспроизвести ')+t.title;play.title=play.ariaLabel;play.onclick=()=>this.playList(tracks,i);actions.append(play,favorite);
      const menu=document.createElement('button');menu.className='icon-button track-menu';menu.innerHTML=icon('more');menu.ariaLabel=tr('Действия: ')+t.title;menu.onclick=e=>{e.stopPropagation();this.trackMenu(t);};actions.append(menu);
      row.title=t.path+'\n'+(t.rating||0)+' ★ · '+playCount(t.play_count||0)+' · '+skipCount(t.skip_count||0);
    });
    toolbar.querySelectorAll('[data-batch]').forEach(b=>b.onclick=()=>{const ids=this.selectedIds(tracks);if(!ids.length)return;({next:()=>this.run(()=>invoke('enqueue',{ids,next:true})),enqueue:()=>this.run(()=>invoke('enqueue',{ids,next:false})),tags:()=>this.tagEditor(ids),organize:()=>this.organize(ids),export:()=>this.export(ids)}[b.dataset.batch])();});
  }
  openDialog(title,html){
    this.closeDialog();this.previousFocus=document.activeElement;
    const modal=document.createElement('section');modal.className='parity-dialog glass';modal.setAttribute('role','dialog');modal.setAttribute('aria-modal','true');modal.setAttribute('aria-label',title);
    modal.innerHTML='<div class="panel-title"><h2>'+esc(title)+('</h2><button class="icon-button" data-close aria-label="'+tr('Закрыть')+'">')+icon('close')+'</button></div>'+html;
    this.app.querySelector('.app-shell').append(modal);this.modal=modal;this.main.inert=true;this.app.querySelector('.workspace-history').inert=true;modal.querySelector('[data-close]').onclick=()=>this.closeDialog();modal.querySelector('input,button')?.focus();return modal;
  }
  closeDialog(){if(this.modal){this.modal.remove();this.modal=null;this.main.inert=false;this.app.querySelector('.workspace-history').inert=false;this.previousFocus?.focus();}}
  escape(){this.closeDialog();if(this.theater)this.setTheater(false);}
  trackMenu(t){
    const m=this.openDialog(t.title,'<p class="parity-note">'+esc(t.path)+('</p><div class="menu-actions"><button class="pill" id="track-next">'+tr('Играть следующим')+'</button><button class="pill" id="track-enqueue">'+tr('Добавить в очередь')+'</button><button class="pill" id="track-tags">'+tr('Редактировать теги')+'</button></div><label class="setting-row">'+tr('Рейтинг ')+'<select id="track-rating" aria-label="'+tr('Рейтинг')+'">')+Array.from({length:6},(_,n)=>'<option value="'+n+'" '+(t.rating===n?'selected':'')+'>'+(n?'★'.repeat(n):tr('Без оценки'))+'</option>').join('')+('</select></label><p class="parity-note">'+tr('Прослушивания: '))+t.play_count+tr(' · Пропуски: ')+t.skip_count+' · '+t.bitrate+' kbps</p>');
    m.querySelector('#track-next').onclick=()=>this.run(async()=>{await invoke('enqueue',{ids:[t.id],next:true});this.closeDialog();});
    m.querySelector('#track-enqueue').onclick=()=>this.run(async()=>{await invoke('enqueue',{ids:[t.id],next:false});this.closeDialog();});
    m.querySelector('#track-tags').onclick=()=>this.tagEditor([t.id]);
    m.querySelector('#track-rating').onchange=e=>this.run(async()=>{await invoke('rate_track',{id:t.id,rating:Number(e.target.value)});this.toast(tr('Рейтинг сохранён'));});
  }
  tagEditor(ids){
    const virtual=ids.map(id=>this.state.tracks.find(t=>t.id===id)).filter(t=>t?.cue);
    if(virtual.length){const m=this.openDialog(tr('Теги CUE'),('<p class="parity-note">'+tr('Виртуальные треки читают метаданные листа CUE. Изменение тегов общего образа затронуло бы все главы. Для отдельных файлов используйте конвертер.')+'</p>')+virtual.map(t=>'<div class="audio-card"><h3>'+esc(t.title)+'</h3><p>'+esc(t.artist)+' · '+esc(t.album)+'</p><p class="parity-note">TRACK '+t.track_number+' · INDEX 01 '+t.cue.track.index01+'/75 s · INDEX 00 '+(t.cue.track.index00??'—')+' · '+esc(t.cue.disc_id)+'</p><p class="parity-note">'+esc(t.cue.image)+'</p></div>').join(''));return m;}
    const tracks=ids.map(id=>this.state.tracks.find(t=>t.id===id)).filter(Boolean);let cover=null;
    const labels={title:tr('Название'),artist:tr('Артист'),album:tr('Альбом'),album_artist:tr('Артист альбома'),genre:tr('Жанр'),year:tr('Год'),track_number:tr('№ трека'),disc:tr('Диск'),lyrics:tr('Текст / LRC')};
    const m=this.openDialog(tr('Теги · ')+fileCount(tracks.length),('<p class="parity-note">'+tr('Отметьте изменяемые поля. Оригинал каждого файла сохраняется рядом в .lumen-….bak.')+'</p><form id="tag-form"><div class="tag-fields">')+Object.entries(labels).map(([key,label])=>{const same=tracks.every(t=>t[key]===tracks[0][key]);const value=same?tracks[0][key]??'':'';return '<label class="tag-field"><span><input type="checkbox" data-write="'+key+'"> '+label+'</span>'+(key==='lyrics'?'<textarea data-value="'+key+'" rows="4">'+esc(value)+'</textarea>':'<input data-value="'+key+'" type="'+(['year','track_number','disc'].includes(key)?'number':'text')+'" min="0" value="'+esc(value)+'" placeholder="'+(same?'':tr('Разные значения'))+'">')+'</label>';}).join('')+('</div><div class="menu-actions"><button type="button" class="pill" id="choose-cover">'+tr('Сменить обложку')+'</button><label><input type="checkbox" id="remove-cover">'+tr(' Удалить обложки')+'</label><span id="chosen-cover" class="parity-note"></span></div><button class="pill primary" type="submit">'+tr('Записать отмеченные поля')+'</button><pre class="operation-result" id="tag-result" role="status"></pre></form>'));
    m.querySelector('#choose-cover').onclick=()=>this.run(async()=>{cover=await invoke('choose_cover');m.querySelector('#chosen-cover').textContent=cover||'';if(cover)m.querySelector('#remove-cover').checked=false;});
    m.querySelector('#tag-form').onsubmit=e=>{e.preventDefault();this.run(async()=>{
      const patch={cover,remove_cover:m.querySelector('#remove-cover').checked};
      m.querySelectorAll('[data-write]:checked').forEach(c=>{const key=c.dataset.write,v=m.querySelector('[data-value="'+key+'"]').value;patch[key]=['year','track_number','disc'].includes(key)?Number(v):v;});
      if(Object.keys(patch).length===2&&!patch.cover&&!patch.remove_cover)throw Error(tr('Отметьте хотя бы одно поле'));
      const r=await invoke('edit_tags',{ids,patch});m.querySelector('#tag-result').textContent=tr('Записано: ')+r.written.length+'\n'+(r.errors.length?r.errors.join('\n'):(tr('Резервные копии:')+'\n')+r.backups.join('\n'));await this.refresh();
    });};
  }
  organize(ids){
    let plan=null;
    const m=this.openDialog(tr('Организация файлов'),('<p class="parity-note">'+tr('Только выбранные файлы. Шаблон: {artist}, {album_artist}, {album}, {title}, {genre}, {year}, {track}, {disc}. Расширение добавляется автоматически. Связанные .lrc перемещаются вместе с аудио. Перемещение — в пределах одного диска.')+'</p><label class="tag-field">'+tr('Шаблон')+'<input id="file-template" type="text" value="{album_artist}/{album}/{track} - {title}"></label><div class="menu-actions"><button class="pill" id="file-preview">'+tr('Выбрать папку и просмотреть')+'</button><button class="pill primary" id="file-apply" disabled>'+tr('Применить план')+'</button></div><pre class="operation-result" id="file-plan" role="status"></pre>'));
    m.querySelector('#file-preview').onclick=()=>this.run(async()=>{plan=await invoke('organize_preview',{ids,template:m.querySelector('#file-template').value});m.querySelector('#file-plan').textContent=plan?plan.moves.flatMap(v=>[v,...(v.sidecars||[])]).map(v=>v.from+'\n→ '+v.to).join('\n\n'):'';m.querySelector('#file-apply').disabled=!plan?.moves.length;});
    m.querySelector('#file-template').oninput=()=>{plan=null;m.querySelector('#file-apply').disabled=true;};
    m.querySelector('#file-apply').onclick=()=>this.run(async()=>{await invoke('organize_apply',{plan});m.querySelector('#file-apply').disabled=true;this.toast(tr('Файлы перемещены. Undo: Файлы и устройства → Журнал'));await this.refresh();});
  }
  export(ids){const m=this.openDialog(tr('Экспорт плейлиста'),('<label class="setting-row">'+tr('Формат')+'<select id="playlist-format"><option>m3u8</option><option>m3u</option><option>pls</option></select></label><p class="parity-note">'+tr('UTF-8, абсолютные локальные пути, порядок и повторы сохраняются. Выберите новое имя файла.')+'</p><button class="pill primary" id="playlist-export">'+tr('Сохранить файл')+'</button>'));m.querySelector('#playlist-export').onclick=()=>this.run(async()=>{const path=await invoke('export_playlist',{ids,format:m.querySelector('#playlist-format').value});if(path){this.toast(tr('Сохранено: ')+path);this.closeDialog();}});}
  renderSmart(){
    const content=this.main.querySelector('#parity-content');
    content.innerHTML=('<form id="smart-form" class="smart-editor"><div class="smart-heading"><input id="smart-name" type="text" placeholder="'+tr('Название плейлиста')+'" aria-label="'+tr('Название умного плейлиста')+'" value="'+tr('Моя подборка')+'"><select id="smart-mode" aria-label="'+tr('Сочетание правил')+'"><option value="all">'+tr('Все правила · AND')+'</option><option value="any">'+tr('Любое правило · OR')+'</option></select></div><div id="smart-rules"></div><button type="button" class="text-button" id="smart-add">'+tr('+ Добавить правило')+'</button><details><summary>'+tr('Вложенные группы AND / OR (JSON)')+'</summary><p class="parity-note">'+tr('Включите JSON, чтобы использовать дерево rule с kind: all / any / compare, rules или field / op / value. Даты — Unix seconds.')+'</p><label><input type="checkbox" id="smart-json-enabled">'+tr(' Использовать JSON')+'</label><textarea id="smart-json" rows="7" aria-label="'+tr('Дерево правил JSON')+'">')+esc(JSON.stringify({kind:'all',rules:[{kind:'compare',field:'rating',op:'ge',value:4}]},null,2))+('</textarea></details><div class="menu-actions"><button class="pill" type="button" id="smart-preview">'+tr('Проверить')+'</button><button class="pill primary" type="submit">'+tr('Сохранить плейлист')+'</button><button class="pill" type="button" id="smart-autodj">'+tr('Auto-DJ по этим правилам')+'</button></div><p class="parity-note" id="smart-result" role="status">')+(this.state.preferences?.auto_dj?tr('Auto-DJ включён: автоматически добавляет до 5 подходящих треков.'):tr('Auto-DJ выключен.'))+'</p></form><section id="smart-tracks"></section>';
    const add=(field='rating',op='ge',value=4)=>{const row=document.createElement('div');row.className='rule-row';row.innerHTML=('<select data-field aria-label="'+tr('Поле правила')+'">')+options(fields,field)+('</select><select data-op aria-label="'+tr('Оператор')+'">')+options(ops,op)+('</select><input data-value type="text" aria-label="'+tr('Значение правила')+'" value="')+esc(value)+('"><button type="button" class="icon-button" aria-label="'+tr('Удалить правило')+'">')+icon('close')+'</button>';row.querySelector('button').onclick=()=>row.remove();content.querySelector('#smart-rules').append(row);};
    add();content.querySelector('#smart-add').onclick=()=>add('genre','contains','');
    const definition=()=>({rule:content.querySelector('#smart-json-enabled').checked?JSON.parse(content.querySelector('#smart-json').value):{kind:content.querySelector('#smart-mode').value,rules:[...content.querySelectorAll('.rule-row')].map(row=>{const field=row.querySelector('[data-field]').value;return {kind:'compare',field,op:row.querySelector('[data-op]').value,value:textFields.has(field)?row.querySelector('[data-value]').value:Number(row.querySelector('[data-value]').value)};})},limit:10000});
    content.querySelector('#smart-preview').onclick=()=>this.run(async()=>{const tracks=await invoke('smart_preview',{definition:definition()});const results=content.querySelector('#smart-tracks');results.replaceChildren();this.renderTracks(results,tracks);this.hydrate(results);content.querySelector('#smart-result').textContent=tr('Подходит треков: ')+tracks.length;});
    content.querySelector('#smart-form').onsubmit=e=>{e.preventDefault();this.run(async()=>{await invoke('save_smart_playlist',{name:content.querySelector('#smart-name').value,definition:definition()});this.toast(tr('Умный плейлист сохранён'));await this.refresh();});};
    content.querySelector('#smart-autodj').onclick=()=>this.run(async()=>{const preferences=structuredClone(this.state.preferences);preferences.auto_dj=definition();await invoke('set_preferences',{preferences});this.state.preferences=preferences;content.querySelector('#smart-result').textContent=tr('Auto-DJ включён. Для запуска выберите трек.');});
  }
  renderPreferences(){renderPreferences(this);}
  updateStatus(status){
    this.audio.updateStatus(status);
    const output=this.main.querySelector('#output-status');if(output)output.textContent=status.backend+' · '+status.sample_rate/1000+' kHz';
    const notice=this.main.querySelector('#output-notice');if(notice)notice.textContent=status.output_notice||'';
    const direct=this.main.querySelector('#direct-status');if(direct)direct.textContent=tr('Direct активен: ')+(status.direct_active?tr('да'):tr('нет'))+' · Underruns: '+status.underruns;
  }
  profiles(){this.run(async()=>{const profiles=await invoke('eq_profiles');const m=this.openDialog(tr('Профили EQ'),('<label class="tag-field">'+tr('Профиль')+'<select id="saved-profile">')+profiles.map(p=>'<option>'+esc(p.name)+'</option>').join('')+'</select></label><p class="parity-note" id="profile-origin">'+esc(systemMessage(profiles[0]?.origin))+('</p><div class="menu-actions"><button class="pill" id="profile-apply">'+tr('Применить')+'</button><button class="pill" id="profile-import">'+tr('Импорт AutoEQ / .sde / JSON')+'</button></div><label class="tag-field">'+tr('Сохранить текущую настройку')+'<input id="profile-name" type="text" placeholder="'+tr('Название профиля')+'"></label><button class="pill primary" id="profile-save">'+tr('Сохранить профиль')+'</button><button class="pill" id="profile-export-autoeq">'+tr('Экспорт AutoEQ .txt')+'</button><button class="pill" id="profile-export-json">'+tr('Экспорт EQ / DSP .json')+'</button><button class="pill" id="profile-delete">'+tr('Удалить пользовательский')+'</button>'));m.querySelector('#saved-profile').onchange=e=>m.querySelector('#profile-origin').textContent=systemMessage(profiles.find(p=>p.name===e.target.value)?.origin);m.querySelector('#profile-apply').onclick=()=>this.run(async()=>{const origin=await invoke('apply_eq_profile',{name:m.querySelector('#saved-profile').value});this.toast(origin);await this.refresh();});m.querySelector('#profile-import').onclick=()=>this.run(async()=>{const result=await invoke('import_file');if(result){this.toast(result);await this.refresh();}});m.querySelector('#profile-export-autoeq').onclick=()=>this.run(async()=>{const path=await invoke('export_autoeq');if(path)this.toast(tr('Сохранено: ')+path);});m.querySelector('#profile-export-json').onclick=()=>this.run(async()=>{const path=await invoke('export_eq_profile');if(path)this.toast(tr('Профиль сохранён: ')+path);});m.querySelector('#profile-delete').onclick=()=>this.run(async()=>{await invoke('delete_eq_profile',{name:m.querySelector('#saved-profile').value});this.profiles();});m.querySelector('#profile-save').onclick=()=>this.run(async()=>{await invoke('save_eq_profile',{name:m.querySelector('#profile-name').value});this.toast(tr('Профиль сохранён'));this.profiles();});});}
  loadLyrics(track,container){return this.lyricsViews.load(track,container);}
  syncLyrics(position){this.lyricsViews.sync(position);}
  addTheaterButton(){const actions=this.main.querySelector('.now-options');if(!actions)return;let b=actions.querySelector('#theater-open');if(!b){b=document.createElement('button');b.className='icon-button';b.id='theater-open';actions.append(b);}b.ariaLabel=this.theater?tr('Выйти из полноэкранного режима'):tr('На весь экран');b.title=b.ariaLabel+' · F11';b.setAttribute('aria-pressed',String(this.theater));b.innerHTML=icon(this.theater?'collapse':'expand');b.onclick=()=>this.setTheater(!this.theater);}
  applyTheater(enabled){this.theater=enabled;document.documentElement.classList.toggle('is-fullscreen',enabled);document.body.classList.toggle('theater',enabled);this.addTheaterButton();}
  setTheater(enabled){if(this.theaterBusy)return;return this.run(async()=>{const previous=this.theater;this.theaterBusy=true;this.applyTheater(enabled);try{await invoke('theater_mode',{enabled});if(enabled&&this.state.view!=='now')this.navTo('now');}catch(e){this.applyTheater(previous);throw e;}finally{this.theaterBusy=false;}});}
}
