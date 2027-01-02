import {localizedLabels} from './i18n.js';
export const spectrumModes = localizedLabels({
 bars:'Зеркальные столбики',
 fft:'FFT-столбики · пик-холд',
 wave:'Плавная волна',
 vu:'Стерео VU · L/R',
 curve:'Градиентный спектр',
 off:'Выключено',
});
const modes=Object.keys(spectrumModes),BINS=96,SAMPLES=256,FRAME_MS=1000/60;
export const normalizeSpectrumMode=mode=>Object.hasOwn(spectrumModes,mode)?mode:'bars';
export const nextSpectrumMode=mode=>modes[(modes.indexOf(normalizeSpectrumMode(mode))+1)%modes.length];
export function initialSpectrumMode(appearance={},storage=globalThis.localStorage){
 if(appearance.spectrum_mode!=null)return normalizeSpectrumMode(appearance.spectrum_mode);
 // The old "wave" setting was a filled FFT envelope, not an oscilloscope.
 try{const legacy=storage?.getItem('lumen-spectrum');return normalizeSpectrumMode(legacy==='wave'?'curve':legacy);}catch{return 'bars';}
}
const finite=(value,min=0,max=1)=>Number.isFinite(value)?Math.max(min,Math.min(max,value)):0;

// FFT and signed PCM come from the existing output meter, independently of DSP.
export class Visualizer {
 constructor(canvas,mode='bars') {
  this.canvas=canvas;this.ctx=canvas.getContext('2d');this._mode=normalizeSpectrumMode(mode);
  this.values=new Float32Array(BINS);this.target=new Float32Array(BINS);
  this.peaks=new Float32Array(BINS);this.holds=new Float64Array(BINS);
  this.waveform=new Float32Array(SAMPLES);this.levels=new Float32Array(2);this.levelTarget=new Float32Array(2);
  this.last=0;this.lastSignal=0;this._active=false;this.visible=true;this.destroyed=false;
  this.frame=null;this.timer=null;this.lastDraw=0;this.nextDraw=0;this.waveGain=0;
  this.reduced=matchMedia('(prefers-reduced-motion: reduce)');
  this.onFrame=now=>{this.frame=null;this.draw(now);};
  this.onMotion=()=>{this.cancel();this.lastDraw=0;this.requestPaint();};
  this.onVisibility=()=>{this.cancel();if(!document.hidden){this.lastDraw=0;this.requestPaint();}};
  this.reduced.addEventListener('change',this.onMotion);document.addEventListener('visibilitychange',this.onVisibility);
  this.observer=new ResizeObserver(()=>this.resize());this.observer.observe(canvas);
  this.intersection=new IntersectionObserver(entries=>{
   this.visible=entries[0].isIntersecting;this.cancel();if(this.visible){this.lastDraw=0;this.requestPaint();}
  });this.intersection.observe(canvas);
  this.styleObserver=new MutationObserver(()=>this.refreshStyle());
  this.styleObserver.observe(document.documentElement,{attributes:true,attributeFilter:['style','data-theme']});
  this.resize();
 }
 get mode(){return this._mode;}
 set mode(value){
  const mode=normalizeSpectrumMode(value);if(mode===this._mode)return;
  this.cancel();this._mode=mode;this.values.fill(0);this.target.fill(0);this.peaks.fill(0);this.holds.fill(0);
  this.waveform.fill(0);this.levels.fill(0);this.levelTarget.fill(0);this.waveGain=0;this.lastDraw=0;
  this.ctx.clearRect(0,0,this.canvas.width,this.canvas.height);this.requestPaint();
 }
 get active(){return this._active;}
 set active(value){this._active=Boolean(value);this.requestPaint();}
 resize(){
  const r=this.canvas.getBoundingClientRect();this.dpr=Math.min(globalThis.devicePixelRatio||1,2);
  const width=Math.max(1,Math.round(r.width*this.dpr)),height=Math.max(1,Math.round(r.height*this.dpr));
  if(this.canvas.width!==width)this.canvas.width=width;if(this.canvas.height!==height)this.canvas.height=height;
  this.refreshStyle();
 }
 refreshStyle(){
  const style=getComputedStyle(this.canvas),ctx=this.ctx;
  this.color=style.getPropertyValue('--visualizer-color').trim()||'#bbdedb';
  this.secondary=style.getPropertyValue('--visualizer-secondary').trim()||'#dfa78b';
  this.gradient=ctx.createLinearGradient(0,0,this.canvas.width,this.canvas.height);
  this.gradient.addColorStop(0,this.color);this.gradient.addColorStop(1,this.secondary);
  this.requestPaint();
 }
 canPaint(){return !this.destroyed&&this._mode!=='off'&&this.visible&&!document.hidden;}
 update(values,playing=true){
  if(!this.canPaint())return;
  this._active=playing;this.last=performance.now();
  for(let i=0;i<BINS;i++)this.target[i]=finite(values?.[i]);
  this.requestPaint();
 }
 updateSignal(signal,playing=true){
  if(!this.canPaint()||!signal)return;
  this._active=playing;this.lastSignal=performance.now();
  for(let i=0;i<SAMPLES;i++)this.waveform[i]=finite(signal.waveform?.[i],-1,1);
  for(let i=0;i<2;i++)this.levelTarget[i]=finite(signal.vu_peak?.[i]);
  this.requestPaint();
 }
 requestPaint(){
  if(!this.canPaint()||this.frame!==null||this.timer!==null)return;
  if(this.reduced.matches){
   this.timer=setTimeout(()=>{this.timer=null;this.draw(performance.now());},250);
  }else this.frame=requestAnimationFrame(this.onFrame);
 }
 cancel(){
  if(this.frame!==null)cancelAnimationFrame(this.frame);
  if(this.timer!==null)clearTimeout(this.timer);
  this.frame=null;this.timer=null;
 }
 draw(now){
  if(!this.canPaint())return;
  if(!this.reduced.matches&&now+.5<this.nextDraw){this.requestPaint();return;}
  const dt=this.lastDraw?Math.min(250,Math.max(1,now-this.lastDraw)):FRAME_MS;
  this.lastDraw=now;this.nextDraw=Math.max(now,this.nextDraw+FRAME_MS);
  const live=this._active&&now-this.last<300,signalLive=this._active&&now-this.lastSignal<300;
  const blend=this.reduced.matches?1:1-Math.exp(-dt/65);
  let moving=false;
  for(let i=0;i<BINS;i++){
   this.values[i]+=((live?this.target[i]:0)-this.values[i])*blend;
   if(this.values[i]<.0005)this.values[i]=0;
   if(this.values[i]>=this.peaks[i]){this.peaks[i]=this.values[i];this.holds[i]=now+650;}
   else if(now>this.holds[i])this.peaks[i]=Math.max(this.values[i],this.peaks[i]-dt/1800);
   moving||=this.values[i]>0||(this._mode==='fft'&&this.peaks[i]>0);
  }
  for(let i=0;i<2;i++){
   const target=signalLive?this.levelTarget[i]:0;
   this.levels[i]+=(target-this.levels[i])*(this.reduced.matches?1:1-Math.exp(-dt/(target>this.levels[i]?18:160)));
   if(this.levels[i]<.00001)this.levels[i]=0;
   moving||=this._mode==='vu'&&this.levels[i]>0;
  }
  this.waveGain+=((signalLive?1:0)-this.waveGain)*blend;
  if(this.waveGain<.0005)this.waveGain=0;
  moving||=this._mode==='wave'&&this.waveGain>0;
  const ctx=this.ctx,w=this.canvas.width,h=this.canvas.height;
  ctx.clearRect(0,0,w,h);ctx.fillStyle=this.gradient;ctx.strokeStyle=this.color;ctx.lineWidth=1.4*this.dpr;
  ctx.globalAlpha=1;
  if(this._mode==='bars')this.drawBars(w,h,true);
  else if(this._mode==='fft')this.drawBars(w,h,false);
  else if(this._mode==='wave'){
   this.smoothLine(this.waveform,w,i=>h/2-this.waveform[i]*this.waveGain*h*.46);ctx.stroke();
  }else if(this._mode==='vu')this.drawVu(w,h);
  else if(this._mode==='curve'){
   this.smoothLine(this.values,w,i=>h*(.96-this.values[i]*.9));ctx.lineTo(w,h);ctx.lineTo(0,h);ctx.closePath();
   ctx.globalAlpha=.26;ctx.fill();ctx.globalAlpha=1;
   this.smoothLine(this.values,w,i=>h*(.96-this.values[i]*.9));ctx.stroke();
  }
  ctx.globalAlpha=1;
  if(live||signalLive||moving)this.requestPaint();
 }
 drawBars(w,h,mirror){
  const ctx=this.ctx,step=w/BINS,bw=step*.6;
  for(let i=0;i<BINS;i++){
   const value=Math.pow(this.values[i],.9),height=Math.max(this.dpr,value*h*.9),x=i*step;
   ctx.globalAlpha=.3+.7*value;ctx.fillRect(x,mirror?(h-height)/2:h-height,bw,height);
   if(!mirror&&this.peaks[i]>0){ctx.globalAlpha=.95;ctx.fillRect(x,h-Math.pow(this.peaks[i],.9)*h*.9,bw,this.dpr);}
  }
  ctx.globalAlpha=1;
 }
 smoothLine(values,w,y){
  const ctx=this.ctx,last=values.length-1,step=w/last;
  ctx.beginPath();ctx.moveTo(0,y(0));
  for(let i=1;i<last;i++)ctx.quadraticCurveTo(i*step,y(i),(i+.5)*step,(y(i)+y(i+1))/2);
  ctx.lineTo(w,y(last));
 }
 drawVu(w,h){
  const ctx=this.ctx,d=this.dpr,left=20*d,right=w-9*d,segments=36,step=(right-left)/segments;
  const rowHeight=Math.max(4*d,Math.min(14*d,h*.2)),start=h*.2;
  ctx.font=10*d+'px sans-serif';ctx.textBaseline='middle';
  for(let channel=0;channel<2;channel++){
   const y=start+channel*(rowHeight+10*d);
   const level=Math.max(0,Math.min(1,(20*Math.log10(Math.max(1e-6,this.levels[channel]))+60)/60));
   ctx.fillStyle=this.color;ctx.fillText(channel?'R':'L',0,y+rowHeight/2);
   ctx.fillStyle=this.gradient;
   for(let i=0;i<segments;i++){ctx.globalAlpha=(i+.5)/segments<=level?.9:.1;ctx.fillRect(left+i*step,y,Math.max(1,step-2*d),rowHeight);}
  }
  ctx.globalAlpha=.65;ctx.fillStyle=this.color;ctx.textBaseline='top';
  const labelY=start+2*(rowHeight+10*d);
  for(const db of [-60,-30,-12,0]){ctx.textAlign=db===0?'right':'left';ctx.fillText(db===0?'0 dBFS':String(db),left+(db+60)/60*(right-left),labelY);}
  ctx.textAlign='left';ctx.globalAlpha=1;
 }
 destroy(){
  this.destroyed=true;this.cancel();this.observer.disconnect();this.intersection.disconnect();this.styleObserver.disconnect();
  this.reduced.removeEventListener('change',this.onMotion);document.removeEventListener('visibilitychange',this.onVisibility);
 }
}
