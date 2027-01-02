import {t,format} from './i18n.js';
import {trackCount} from './library_model.js';
// Only known application status fields enter here. Never run this on tags, lyrics or paths.
/** @param {unknown} value @returns {string} */
export function systemMessage(value){
 const message=String(value??'');
 const exact=t(message);if(exact!==message)return exact;
 let match;
 if((match=/^Импортировано (\d+) треков$/.exec(message)))return format('Импортировано: {count}',{count:trackCount(Number(match[1]))});
 if((match=/^CUE: (\d+) виртуальных треков$/.exec(message)))return format('CUE: {count}',{count:trackCount(Number(match[1]))});
 if((match=/^Идентичные байты · SHA-256 ([a-f0-9]+)$/.exec(message)))return format('Идентичные байты · SHA-256 {hash}',{hash:match[1]});
 if((match=/^Хоткеи недоступны: ([\s\S]+)$/.exec(message)))return format('Хоткеи недоступны: {error}',{error:match[1]});
 if((match=/^Watch Folders · (\d+)$/.exec(message)))return format('Отслеживаемых папок: {count}',{count:match[1]});
 if((match=/^([\s\S]+): (файл недоступен|не удалось прочитать файл целиком)$/.exec(message)))return match[1]+': '+t(match[2]);
 return message;
}
