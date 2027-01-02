import {fontScale} from './beta2_model.js';
import {artwork,invoke} from './bridge.js';
export const builtInFonts={nunito:'Nunito Sans',manrope:'Manrope',rubik:'Rubik',golos:'Golos Text',google:'Google Sans'};
const fontFamilies={nunito:'Lumen Nunito',manrope:'Lumen Manrope',rubik:'Lumen Rubik',golos:'Lumen Golos',google:'Lumen Google Sans'};
const palettes=new Map(),loadedFonts=new Map();let ambientRequest=0;
export function coverPalette(pixels,fallback=[132,132,132]){
 const buckets=new Map();
 for(let i=0;i<pixels.length;i+=4){if(pixels[i+3]<200)continue;const rgb=[pixels[i],pixels[i+1],pixels[i+2]],max=Math.max(...rgb),min=Math.min(...rgb);if(max<28||min>235)continue;const key=rgb.map(v=>v>>5).join(',');const b=buckets.get(key)||{weight:0,sum:[0,0,0]};const weight=.3+(max-min)/255;b.weight+=weight;rgb.forEach((v,j)=>b.sum[j]+=v*weight);buckets.set(key,b);}
 const colors=[...buckets.values()].sort((a,b)=>b.weight-a.weight).map(b=>b.sum.map(v=>Math.round(v/b.weight))),selected=[];
 for(const rgb of colors){if(selected.every(c=>Math.hypot(...c.map((v,j)=>v-rgb[j]))>68))selected.push(rgb);if(selected.length===3)break;}
 if(!selected.length)selected.push(fallback);while(selected.length<3)selected.push(selected[selected.length-1]);return selected;
}
export function mutedColor(rgb){const gray=rgb.reduce((a,b)=>a+b,0)/3;return rgb.map(v=>Math.round(v*.46+gray*.18+7));}
function paintPalette(palette){['--ambient-rgb','--ambient-second','--ambient-third'].forEach((key,i)=>document.documentElement.style.setProperty(key,mutedColor(palette[i]).join(',')));}
export async function applyCoverAmbient(track,enabled=true){
 const request=++ambientRequest,fallback=enabled?(track?.accent||[132,132,132]):[132,132,132];paintPalette([fallback,fallback,fallback]);
 if(!enabled||!track?.artwork)return;
 try{if(!palettes.has(track.artwork))palettes.set(track.artwork,(async()=>{const url=await artwork(track.artwork);if(!url)return [fallback,fallback,fallback];const img=new Image();img.src=url;await img.decode();const canvas=document.createElement('canvas');canvas.width=canvas.height=48;const ctx=canvas.getContext('2d',{willReadFrequently:true});ctx.drawImage(img,0,0,48,48);return coverPalette(ctx.getImageData(0,0,48,48).data,fallback);})());const palette=await palettes.get(track.artwork);if(request===ambientRequest)paintPalette(palette);}catch{palettes.delete(track.artwork);}
}
export const listFonts=()=>invoke('font_list');
export async function fontFamily(id){if(fontFamilies[id])return fontFamilies[id];if(!/^font-[a-f0-9]+\.(ttf|otf|woff2)$/.test(id||''))return fontFamilies.nunito;if(!loadedFonts.has(id))loadedFonts.set(id,(async()=>{const bytes=await invoke('font_data',{id}),name='Lumen '+id.replace(/[^a-z0-9]/g,'');const face=new FontFace(name,new Uint8Array(bytes));await face.load();document.fonts.add(face);return name;})().catch(()=>fontFamilies.nunito));return loadedFonts.get(id);}
let fontRequest=0;
export async function applyFonts(appearance={}){document.documentElement.style.setProperty('--ui-font-scale',String(fontScale(appearance.ui_font_scale)/100));document.documentElement.style.setProperty('--lyrics-font-scale',String(fontScale(appearance.lyrics_font_scale)/100));const request=++fontRequest;const [ui,lyrics]=await Promise.all([fontFamily(appearance.ui_font),fontFamily(appearance.lyrics_font)]);if(request!==fontRequest)return;document.documentElement.style.setProperty('--font-ui','"'+ui+'", sans-serif');document.documentElement.style.setProperty('--font-lyrics','"'+lyrics+'", sans-serif');}
