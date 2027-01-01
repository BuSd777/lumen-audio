// FFT magnitudes originate in Rust. Idle and paused states always decay to zero.
export class Visualizer {
 constructor(canvas,mode='wave') {this.canvas=canvas;this.mode=mode;this.values=new Float32Array(96);this.target=new Float32Array(96);this.last=0;this.active=false;this.reduced=matchMedia('(prefers-reduced-motion: reduce)');this.observer=new ResizeObserver(()=>this.resize());this.observer.observe(canvas);this.resize();this.frame=requestAnimationFrame(t=>this.draw(t));}
 resize() {const r=this.canvas.getBoundingClientRect();const dpr=Math.min(devicePixelRatio,2);this.canvas.width=Math.max(1,Math.round(r.width*dpr));this.canvas.height=Math.max(1,Math.round(r.height*dpr));}
 update(values,playing=true) {this.active=playing;this.last=performance.now();this.target.set(values.slice(0,96));}
 draw(now) {
  const c=this.canvas,ctx=c.getContext('2d'),w=c.width,h=c.height;ctx.clearRect(0,0,w,h);
  const idle=!this.active||now-this.last>300;const style=getComputedStyle(c);const color=style.getPropertyValue('--visualizer-color').trim()||'#bbdedb';
  const gradient=ctx.createLinearGradient(0,0,w,h);gradient.addColorStop(0,color);gradient.addColorStop(1,style.getPropertyValue('--visualizer-secondary').trim()||'#dfa78b');
  for(let i=0;i<96;i++) this.values[i]+=((idle?0:this.target[i])-this.values[i])*(this.reduced.matches?1:.22);
  if(this.mode==='bars') {
   const gap=w/96*.46,bw=w/96-gap;ctx.fillStyle=gradient;
   for(let i=0;i<96;i++){const v=Math.pow(this.values[i],.9),height=Math.max(2*devicePixelRatio,v*h*.9);ctx.globalAlpha=.35+.65*v;ctx.beginPath();ctx.roundRect(i*w/96,(h-height)/2,bw,height,bw/2);ctx.fill();}
   ctx.globalAlpha=1;
  }else{
   for(let layer=2;layer>=0;layer--){ctx.beginPath();ctx.moveTo(0,h/2);for(let i=0;i<96;i++){const v=this.values[i],envelope=Math.sin(Math.PI*i/95);const y=h/2-Math.pow(v,.9)*h*.42*envelope*(1-layer*.22);ctx.lineTo(i*w/95,y);}for(let i=95;i>=0;i--){const v=this.values[i],envelope=Math.sin(Math.PI*i/95);ctx.lineTo(i*w/95,h/2+Math.pow(v,.9)*h*.42*envelope*(1-layer*.22));}ctx.closePath();ctx.fillStyle=gradient;ctx.globalAlpha=.12+layer*.08;ctx.fill();ctx.lineWidth=1.3*devicePixelRatio;ctx.strokeStyle=color;ctx.globalAlpha=layer===0?.85:.24;ctx.stroke();}ctx.globalAlpha=1;
  }
  this.frame=requestAnimationFrame(t=>this.draw(t));
 }
 destroy(){cancelAnimationFrame(this.frame);this.observer.disconnect();}
}
