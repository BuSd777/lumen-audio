import test from 'node:test';
import assert from 'node:assert/strict';
globalThis.window={};
const {formatGain,formatPeak,terminal}=await import('../frontend/js/audio.js');
test('loudness preview distinguishes silence, missing data and measured zero',()=>{
 assert.equal(formatGain(null),'—');assert.equal(formatGain(NaN),'—');assert.equal(formatGain(0),'+0.00 dB');assert.equal(formatGain(-5.25),'-5.25 dB');
 assert.equal(formatPeak(0),'0.000000 · −∞ dBTP');assert.match(formatPeak(1),/0.00 dBTP/);assert.match(formatPeak(0.5),/−?\-?6.02 dBTP/);assert.equal(formatPeak(undefined),'—');
});
test('converter keeps queued and running jobs cancellable',()=>{
 for(const state of ['completed','failed','cancelled'])assert.equal(terminal(state),true);
 for(const state of ['queued','running','unknown'])assert.equal(terminal(state),false);
});
