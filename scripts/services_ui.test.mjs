import {test} from 'node:test';
import assert from 'node:assert/strict';
import {snapshot,restore} from '../frontend/js/tabs.js';
test('workspace snapshots preserve independent playlist/filter/query states',()=>{
 const state={view:'playlist',tab:'tracks',query:'signal',filterAlbum:{album:'Test',artist:'Signals'},filterArtist:null,playlist:{id:5}};
 const saved=snapshot(state);state.query='changed';state.filterAlbum.album='changed';
 const back=restore(saved,{playlists:[{id:5,name:'Repeated',tracks:[1,1,2]}]});
 assert.equal(back.query,'signal');assert.equal(back.filterAlbum.album,'Test');assert.deepEqual(back.playlist.tracks,[1,1,2]);assert.equal(back.view,'playlist');
 assert.equal(restore(saved,{playlists:[]}).view,'library');
});
test('restoring damaged or obsolete tab state uses bounded defaults',()=>{
 assert.equal(restore(null,{playlists:[]}).view,'library');assert.equal(restore({view:'unknown',query:3},{playlists:[]}).query,'');
 assert.equal(restore({view:'online',query:'x'.repeat(2000),filterAlbum:'bad'},{playlists:[]}).query.length,1000);
 assert.equal(restore({filterAlbum:{album:2,artist:'a'}},{playlists:[]}).filterAlbum,null);
 assert.equal(snapshot({view:'files'}).view,'files');
});
