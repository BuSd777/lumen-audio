import {test} from 'node:test';
import assert from 'node:assert/strict';
import {fontScale,groupedSearch,bitPerfectAction,activeWord} from '../frontend/js/beta2_model.js';
import {readFileSync} from 'node:fs';
const read=file=>readFileSync(new URL('../'+file,import.meta.url),'utf8');
test('independent font scales clamp, snap and preserve numeric profile round-trip',()=>{
 for(const [raw,expected]of [[0,100],[84,85],[88,90],[100,100],[129,130],[200,130],[NaN,100]])assert.equal(fontScale(raw),expected);
 const p=JSON.parse(JSON.stringify({ui_font_scale:85,lyrics_font_scale:130}));assert.equal(fontScale(p.ui_font_scale),85);assert.equal(fontScale(p.lyrics_font_scale),130);
});
test('grouped search returns whole albums, matching artists and songs with distinct album artists',()=>{
 const tracks=[{id:1,title:'One',artist:'Artist',album_artist:'Artist',album:'Album test',year:2020},{id:2,title:'Two',artist:'Artist',album_artist:'Artist',album:'Album test',year:2020},{id:3,title:'Other',artist:'Other',album_artist:'Other',album:'Album test',year:2021}];
 const result=groupedSearch(tracks,'ALBUM TEST');assert.equal(result.albums.length,2);assert.deepEqual(result.albums[0].map(t=>t.id),[1,2]);assert.equal(result.tracks.length,3);
 assert.equal(groupedSearch(tracks,'Artist').artists.length,1);assert.equal(groupedSearch(tracks,'one').tracks.length,1);assert.deepEqual(groupedSearch(tracks,'missing'),{albums:[],artists:[],tracks:[]});assert.equal(tracks.length,3);
});
test('Bit-Perfect action follows actual output, toggles off and exposes Shared retry',()=>{
 assert.equal(bitPerfectAction({bit_perfect:true},{exclusive:true},true).action,'disable');
 assert.match(bitPerfectAction({bit_perfect:true},{exclusive:false},true).label,/недоступен.*Shared.*Повторить/);
 assert.match(bitPerfectAction({bit_perfect:false},{exclusive:true},true).label,/Включить/);
 assert.equal(bitPerfectAction(null,{},false).action,'enable');
});
test('word highlight uses explicit timestamps, handles backward seek, rejects damaged order',()=>{
 const words=[{at_ms:1000},{at_ms:1600}];assert.equal(activeWord(words,.9),-1);assert.equal(activeWord(words,1.6),1);assert.equal(activeWord(words,1.1),0);assert.equal(activeWord([],9),-1);assert.equal(activeWord([{at_ms:2000},{at_ms:1000}],3),-1);
});
test('sticky navigation, optional services and native controls keep integration contracts',()=>{
 const app=read('frontend/js/app.js'),css=read('frontend/styles/beta2.css'),prefs=read('frontend/js/preferences.js'),connections=read('frontend/js/connections.js');
 assert.ok(app.includes('album-sticky-bar')&&app.includes('now-sticky-bar')&&app.includes('now-album-open')&&app.includes('now-artist-open'));
 assert.match(css,/album-sticky-bar[^}]*position:sticky/);assert.match(css,/prefers-reduced-motion/);assert.match(prefs,/set_font_preferences/);assert.match(prefs,/min="85" max="130" step="5"/);assert.match(connections,/data-lastfm-section/);
 assert.ok(app.includes("b.dataset.view==='online'&&!a.show_online_services"));assert.match(read('frontend/js/audio.js'),/signal-actions'\)\.hidden=false/);
});
