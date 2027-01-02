import {t as tr} from './i18n.js';
/** Positive offsets delay the displayed text; timing in the source stays untouched.
 * @param {unknown} value */
export function lyricsOffset(value){
 const number=Number(value);
 return Number.isFinite(number)?Math.max(-60000,Math.min(60000,Math.round(number/10)*10)):0;
}
/** @param {number} value @param {number} step */
export const shiftLyrics=(value,step)=>lyricsOffset(lyricsOffset(value)+step);
/** @param {number} position @param {number} offsetMs */
export const lyricsPosition=(position,offsetMs)=>(position*1000-lyricsOffset(offsetMs))/1000;
/** @param {number} value */
export function offsetLabel(value){const ms=lyricsOffset(value);return (ms>0?'+':'')+(ms/1000).toFixed(2)+tr('с');}
export function offsetControls(){
 return ('<div class="lyrics-offset-panel" id="lyrics-offset-panel" aria-label="'+tr('Сдвиг текста песни')+'" hidden><button type="button" data-lyrics-shift="-100" title="'+tr('Показывать текст на 0.10 с раньше')+'">'+tr('&lt; -0.10с')+'</button><button type="button" data-lyrics-reset title="'+tr('Сбросить сдвиг в 0.00с')+'" aria-label="'+tr('Текущий сдвиг 0.00с. Нажмите, чтобы сбросить')+'">'+tr('0.00с')+'</button><button type="button" data-lyrics-shift="100" title="'+tr('Показывать текст на 0.10 с позже')+'">'+tr('+0.10с &gt;')+'</button><span class="screen-reader-only" data-offset-status role="status"></span></div>');
}
