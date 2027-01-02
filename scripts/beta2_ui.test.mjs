import {test} from 'node:test';
import assert from 'node:assert/strict';
import {Visualizer,spectrumModes,nextSpectrumMode,initialSpectrumMode} from '../frontend/js/visualizer.js';

function environment(t,{reduced=false}={}){
 const originals=new Map(),frames=new Map(),timers=new Map(),listeners=new Map(),observers=[],widgets=[];
 let clock=0,id=0,styleReads=0,gradients=0,paints=0;
 const install=(key,value)=>{originals.set(key,Object.getOwnPropertyDescriptor(globalThis,key));Object.defineProperty(globalThis,key,{configurable:true,writable:true,value});};
 t.after(()=>{for(const viz of widgets)if(!viz.destroyed)viz.destroy();for(const [key,descriptor]of originals)if(descriptor)Object.defineProperty(globalThis,key,descriptor);else delete globalThis[key];});
 const motion={matches:reduced,addEventListener:(_,cb)=>motion.callback=cb,removeEventListener:()=>motion.callback=null};
 class Observer{
  constructor(callback){this.callback=callback;observers.push(this);}
  observe(){} disconnect(){this.disconnected=true;}
 }
 const ctx={clearRect:()=>paints++,createLinearGradient:()=>{gradients++;return {addColorStop(){}};}};
 for(const method of ['fillRect','beginPath','moveTo','quadraticCurveTo','lineTo','stroke','fill','closePath','fillText'])ctx[method]=()=>{};
 const canvas={width:0,height:0,getContext:()=>ctx,getBoundingClientRect:()=>({width:360,height:100})};
 const doc={hidden:false,documentElement:{},addEventListener:(event,cb)=>listeners.set(event,cb),removeEventListener:event=>listeners.delete(event)};
 install('document',doc);install('performance',{now:()=>clock});install('devicePixelRatio',3);
 install('matchMedia',()=>motion);install('ResizeObserver',Observer);install('IntersectionObserver',Observer);install('MutationObserver',Observer);
 install('getComputedStyle',()=>{styleReads++;return {getPropertyValue:()=>''};});
 install('requestAnimationFrame',cb=>{const key=++id;frames.set(key,cb);return key;});
 install('cancelAnimationFrame',key=>frames.delete(key));
 install('setTimeout',(cb,ms)=>{const key=++id;timers.set(key,{cb,at:clock+ms});return key;});
 install('clearTimeout',key=>timers.delete(key));
 return {canvas,ctx,motion,frames,timers,doc,listeners,observers,create(mode){const viz=new Visualizer(canvas,mode);widgets.push(viz);return viz;},
  get styleReads(){return styleReads;},get gradients(){return gradients;},get paints(){return paints;},
  tick(now){clock=now;const ready=[...frames.values()];frames.clear();for(const cb of ready)cb(now);for(const [key,timer]of [...timers])if(timer.at<=now){timers.delete(key);timer.cb();}},
 };
}
const fft=value=>new Float32Array(96).fill(value);
const signal={waveform:Array.from({length:256},(_,i)=>Math.sin(i/8)*.5),vu_peak:[.8,.01]};

test('six modes cycle including Off; profile overrides legacy envelope safely',()=>{
 let mode='bars';const visited=[];
 for(let i=0;i<6;i++){visited.push(mode);mode=nextSpectrumMode(mode);}
 assert.deepEqual(visited,Object.keys(spectrumModes));assert.equal(mode,'bars');
 const storage={getItem:()=> 'wave'};
 assert.equal(initialSpectrumMode({},storage),'curve');
 assert.equal(initialSpectrumMode({spectrum_mode:'wave'},storage),'wave');
 assert.equal(initialSpectrumMode({spectrum_mode:'off'},storage),'off');
 assert.equal(initialSpectrumMode({spectrum_mode:'corrupt'},storage),'bars');
 assert.equal(initialSpectrumMode({}, {getItem(){throw Error('Storage disabled');}}),'bars');
});

test('signed waveform and independent stereo levels survive input validation',t=>{
 const env=environment(t),viz=env.create('wave');
 viz.updateSignal(signal);env.tick(17);
 assert.ok(viz.waveform.some(v=>v<0));assert.ok(viz.waveform.some(v=>v>0));
 assert.ok(viz.levels[0]>viz.levels[1]*50);
 viz.update([NaN,Infinity,-1,2]);assert.deepEqual([...viz.target.slice(0,4)],[0,0,0,1]);
 viz.updateSignal({waveform:[NaN,2,-2],vu_peak:[Infinity,-1]});
 assert.deepEqual([...viz.waveform.slice(0,4)],[0,1,-1,0]);assert.deepEqual([...viz.levelTarget],[0,0]);
});

test('FFT peak hold persists over a falling signal, then decays; pause settles and stops',t=>{
 const env=environment(t),viz=env.create('fft');
 for(let now=17;now<250;now+=17){viz.update(fft(.9));env.tick(now);}
 const peak=viz.peaks[0];viz.active=false;
 for(let now=255;now<600;now+=17)env.tick(now);
 assert.equal(viz.peaks[0],peak);assert.ok(viz.values[0]<peak/10);
 for(let now=612;now<5000;now+=17)env.tick(now);
 assert.equal(viz.peaks[0],0);assert.equal(viz.values[0],0);assert.equal(env.frames.size,0);
});

test('palette and DPR stay cached while live Canvas runs at at most 60 FPS',t=>{
 const env=environment(t),viz=env.create();
 assert.equal(env.canvas.width,720);assert.equal(env.canvas.height,200);
 const reads=env.styleReads,gradients=env.gradients;
 for(let now=7;now<=1000;now+=7){viz.update(fft(.5));env.tick(now);}
 assert.ok(env.paints>=58&&env.paints<=62,'paints: '+env.paints);
 assert.equal(env.styleReads,reads);assert.equal(env.gradients,gradients);
});

test('Off, background, offscreen and destroy cancel animation and listeners',t=>{
 const env=environment(t),viz=env.create();
 viz.update(fft(.5));env.tick(17);viz.mode='off';const paints=env.paints;
 for(let now=34;now<500;now+=17){viz.update(fft(1));viz.updateSignal(signal);env.tick(now);}
 assert.equal(env.frames.size,0);assert.equal(env.timers.size,0);assert.equal(env.paints,paints);
 viz.mode='vu';assert.equal(env.frames.size,1);
 env.doc.hidden=true;env.listeners.get('visibilitychange')();assert.equal(env.frames.size,0);
 env.doc.hidden=false;env.listeners.get('visibilitychange')();assert.equal(env.frames.size,1);
 env.observers[1].callback([{isIntersecting:false}]);assert.equal(env.frames.size,0);
 viz.update(fft(1));assert.equal(env.frames.size,0);
 env.observers[1].callback([{isIntersecting:true}]);assert.equal(env.frames.size,1);
 viz.destroy();assert.equal(env.frames.size,0);assert.equal(env.listeners.size,0);assert.ok(env.observers.every(o=>o.disconnected));
});

test('reduced motion uses at most four unsmoothed snapshots per second, with live changes',t=>{
 const env=environment(t,{reduced:true}),viz=env.create();
 for(let now=10;now<=1000;now+=10){viz.update(fft(.5));env.tick(now);}
 assert.equal(env.frames.size,0);assert.equal(env.paints,4);assert.equal(viz.values[0],.5);
 env.motion.matches=false;env.motion.callback();assert.equal(env.timers.size,0);assert.equal(env.frames.size,1);
 env.motion.matches=true;env.motion.callback();assert.equal(env.frames.size,0);assert.equal(env.timers.size,1);
 viz.mode='off';assert.equal(env.timers.size,0);
});
