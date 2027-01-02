/** @typedef {{id:number, album:string, album_artist:string, artist:string, title?:string, year?:number, disc?:number, track_number?:number}} LibraryTrack */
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
