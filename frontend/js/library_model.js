import {countLabel,getLocale} from './i18n.js';
/** @typedef {{id:number, album:string, album_artist:string, artist:string, title?:string, year?:number, disc?:number, track_number?:number, artwork?:string|null}} LibraryTrack */
/** @param {number} count @param {string} one @param {string} few @param {string} many */
export function countRu(count,one,few,many){
 const n=Math.abs(Math.trunc(count)),last=n%10,teen=n%100;
 return count+' '+(teen>=11&&teen<=14?many:last===1?one:last>=2&&last<=4?few:many);
}
/** @param {number} count */
export const trackCount=count=>countLabel(count,'track','tracks',['трек','трека','треков']);
/** @param {number} count */
export const albumCount=count=>countLabel(count,'album','albums',['альбом','альбома','альбомов']);
/** @param {number} count */
export const fileCount=count=>countLabel(count,'file','files',['файл','файла','файлов']);
/** @param {number} count */
export const playCount=count=>countLabel(count,'play','plays',['прослушивание','прослушивания','прослушиваний']);
/** @param {number} count */
export const skipCount=count=>countLabel(count,'skip','skips',['пропуск','пропуска','пропусков']);
/** @template {LibraryTrack} T @param {T[]} tracks */
export function artistGroups(tracks){
 /** @type {Map<string,T[]>} */
 const groups=new Map();
 for(const track of tracks){const list=groups.get(track.artist)||[];list.push(track);groups.set(track.artist,list);}
 return [...groups].sort(([a],[b])=>a.localeCompare(b,getLocale())).map(([name,list])=>({name,tracks:list,cover:list.find(t=>t.artwork)||list[0],albums:new Set(list.map(t=>t.album_artist+'\0'+t.album)).size}));
}
/** @template {LibraryTrack} T @param {T[]} tracks @returns {T[]} */
export function albumTracks(tracks) {
 return [...tracks].sort((a,b)=>(a.disc||1)-(b.disc||1)||(a.track_number||Number.MAX_SAFE_INTEGER)-(b.track_number||Number.MAX_SAFE_INTEGER)||a.id-b.id);
}
/** @template {LibraryTrack} T @param {T[]} tracks @returns {T[][]} */
export function albums(tracks) {
 /** @type {Map<string,T[]>} */
 const groups=new Map();
 for(const t of tracks){const key=t.album_artist+'\0'+t.album,list=groups.get(key)||[];list.push(t);groups.set(key,list);}
 return [...groups.values()].map(list=>albumTracks(list)).sort((a,b)=>a[0].album.localeCompare(b[0].album));
}
/** @param {Array<{at_ms:number}>} lines @param {number} position */
export function activeLine(lines,position) {
 let low=0,high=lines.length;
 while(low<high){const mid=(low+high)>>>1;if(lines[mid].at_ms<=position*1000)low=mid+1;else high=mid;}
 return low-1;
}
