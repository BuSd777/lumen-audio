import {test} from 'node:test';
import assert from 'node:assert/strict';
import {albums,albumTracks,activeLine} from '../frontend/js/library_model.js';
test('album identity and disc order preserve every track without random playback',()=>{
 const tracks=[{id:9,album:'Same',album_artist:'A',disc:2,track_number:1},{id:2,album:'Same',album_artist:'A',disc:1,track_number:2},{id:1,album:'Same',album_artist:'A',disc:1,track_number:1},{id:3,album:'Same',album_artist:'B',track_number:1}];
 const result=albums(tracks);assert.equal(result.length,2);assert.deepEqual(result[0].map(t=>t.id),[1,2,9]);assert.equal(tracks[0].id,9);
 assert.deepEqual(albumTracks([{id:2},{id:1,track_number:1}]).map(t=>t.id),[1,2]);
});
test('lyrics seek backwards, fractional timestamps and blank intervals',()=>{
 const lines=[{at_ms:150},{at_ms:1250},{at_ms:2000}];
 assert.equal(activeLine(lines,0),-1);assert.equal(activeLine(lines,1.25),1);assert.equal(activeLine(lines,9),2);assert.equal(activeLine(lines,.2),0);assert.equal(activeLine([],2),-1);
});
