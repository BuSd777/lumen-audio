import {english} from './messages.js';
/** @typedef {'en'|'ru'} Locale */
export const LANGUAGE_KEY='lumen-language';
/** @type {Locale} */
let locale='en';
try{if(globalThis.localStorage?.getItem(LANGUAGE_KEY)==='ru')locale='ru';}catch{/* Storage may be unavailable. */}
/** @type {Set<()=>void>} */
const listeners=new Set();
export const getLocale=()=>locale;
/** @param {string} message */
export function t(message){
 if(locale==='ru')return message;
 const key=message.trim(),translated=/** @type {Record<string,string>} */(english)[key];
 if(translated===undefined)return message;
 return message.slice(0,message.indexOf(key))+translated+message.slice(message.indexOf(key)+key.length);
}
/** Translate the sentence before inserting user values, which must stay verbatim.
 * @param {string} message @param {Record<string,string|number>} values */
export function format(message,values){return t(message).replace(/\{(\w+)\}/g,(match,key)=>Object.hasOwn(values,key)?String(values[key]):match);}
/** @template {Record<string,string>} T @param {T} messages @returns {T} */
export function localizedLabels(messages){
 return /** @type {T} */(Object.freeze(Object.defineProperties({},Object.fromEntries(Object.entries(messages).map(([key,value])=>[key,{enumerable:true,get:()=>t(value)}])))));
}
/** @param {()=>void} listener */
export function onLocaleChange(listener){listeners.add(listener);return()=>listeners.delete(listener);}
/** @param {string} value @param {boolean} persist */
export function setLocale(value,persist=true){
 const next=value==='ru'?'ru':'en';
 if(persist)try{globalThis.localStorage?.setItem(LANGUAGE_KEY,next);}catch{/* Keep in-memory choice. */}
 if(next===locale)return;
 locale=next;
 if(typeof document!=='undefined')document.documentElement.lang=locale;
 for(const listener of listeners)listener();
}
if(typeof document!=='undefined')document.documentElement.lang=locale;
if(typeof window!=='undefined')window.addEventListener?.('storage',event=>{if(event.key===LANGUAGE_KEY)setLocale(event.newValue||'en',false);});
/** @param {number} count @param {string} one @param {string} many @param {[string,string,string]} russian */
export function countLabel(count,one,many,russian){
 if(locale==='en')return count+' '+(Math.abs(count)===1?one:many);
 const n=Math.abs(Math.trunc(count)),last=n%10,teen=n%100;
 return count+' '+(teen>=11&&teen<=14?russian[2]:last===1?russian[0]:last>=2&&last<=4?russian[1]:russian[2]);
}
