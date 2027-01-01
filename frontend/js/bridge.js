export const native = Boolean(window.__TAURI__);
export async function invoke(command,args={}) {
 if(!native) throw new Error('Откройте Lumen Audio как приложение Tauri.');
 return window.__TAURI__.core.invoke(command,args);
}
export async function listen(event,handler) { if(native) return window.__TAURI__.event.listen(event,e=>handler(e.payload)); return ()=>{}; }
const cache = new Map();
export async function artwork(name) {
 if(!name) return null;
 if(!cache.has(name)) cache.set(name,invoke('cover',{name}).then(bytes=>URL.createObjectURL(new Blob([bytes],{type:'image/jpeg'}))).catch(()=>null));
 return cache.get(name);
}
export function time(seconds=0) {seconds=Math.max(0,Math.floor(seconds));return Math.floor(seconds/60)+':'+String(seconds%60).padStart(2,'0');}
export function initTheme() {
 const theme=localStorage.getItem('lumen-theme')||'dark';document.documentElement.dataset.theme=theme;return theme;
}
export function setTheme(theme) {document.documentElement.dataset.theme=theme;localStorage.setItem('lumen-theme',theme);}
