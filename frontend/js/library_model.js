export function albumTracks(tracks) {
 return [...tracks].sort((a,b)=>(a.disc||1)-(b.disc||1)||(a.track_number||Number.MAX_SAFE_INTEGER)-(b.track_number||Number.MAX_SAFE_INTEGER)||a.id-b.id);
}
export function albums(tracks) {
 const groups=new Map();
 for(const t of tracks){const key=t.album_artist+'\0'+t.album;if(!groups.has(key))groups.set(key,[]);groups.get(key).push(t);}
 return [...groups.values()].map(albumTracks).sort((a,b)=>a[0].album.localeCompare(b[0].album));
}
export function activeLine(lines,position) {
 let low=0,high=lines.length;
 while(low<high){const mid=(low+high)>>>1;if(lines[mid].at_ms<=position*1000)low=mid+1;else high=mid;}
 return low-1;
}
