import {t as tr} from './i18n.js';
import {albums} from './library_model.js';
/** @param {unknown} value */
export const fontScale=value=>Math.max(85,Math.min(150,Math.round((Number(value)||100)/5)*5));
/** @param {import('./library_model.js').LibraryTrack[]} tracks @param {string} query */
export function groupedSearch(tracks,query){
 const q=query.trim().normalize('NFKC').toLocaleLowerCase();
 /** @param {unknown} value */
 const match=value=>String(value||'').normalize('NFKC').toLocaleLowerCase().includes(q);
 if(!q)return {albums:[],artists:[],tracks:[]};
 /** @type {Map<string,import('./library_model.js').LibraryTrack[]>} */
 const artists=new Map();for(const track of tracks){for(const name of new Set([track.artist,track.album_artist].filter(Boolean))){const list=artists.get(name)||[];list.push(track);artists.set(name,list);}}
 return {albums:albums(tracks).filter(list=>match(list[0].album)||match(list[0].album_artist)),artists:[...artists].filter(([name])=>match(name)),tracks:tracks.filter(t=>[t.title,t.artist,t.album,t.album_artist].some(match))};
}
/** @param {{bit_perfect?:boolean}|null|undefined} path @param {{exclusive?:boolean}|null|undefined} status @param {boolean} requested */
export function bitPerfectAction(path,status,requested){
 if(path?.bit_perfect&&status?.exclusive)return {action:'disable',label:tr('Bit-Perfect: ВКЛ · Выключить')};
 if(requested&&!status?.exclusive)return {action:'enable',label:tr('Bit-Perfect недоступен (Shared) · Повторить')};
 return {action:'enable',label:tr('Включить Bit-Perfect (1 клик)')};
}
/** @param {Array<{at_ms:number}>} words @param {number} position */
export function activeWord(words,position){
 const at=position*1000;let active=-1,previous=-1;
 for(let i=0;i<words.length;i++){const stamp=Number(words[i].at_ms);if(!Number.isFinite(stamp)||stamp<previous)return -1;previous=stamp;if(stamp<=at)active=i;}
 return active;
}

/** @param {import('./library_model.js').LibraryTrack|null|undefined} track @param {import('./library_model.js').LibraryTrack[]} tracks */
export function nowAlbumTarget(track,tracks){
 if(!track||!Number.isSafeInteger(track.id)||track.id<=0||!track.album?.trim()||track.album==='Без альбома')return null;
 const artist=track.album_artist||track.artist;
 return tracks.some(t=>t.album===track.album&&(t.album_artist||t.artist)===artist)?{album:track.album,artist}:null;
}
