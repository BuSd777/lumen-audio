(()=>{
 const root=document.querySelector('#mini-root');
 const sample=element=>{const s=getComputedStyle(element);return {background:s.backgroundColor,overflow:s.overflow,border:s.borderWidth,shadow:s.boxShadow};};
 const r=root.getBoundingClientRect();
 window.__TAURI__.core.invoke('smoke_mini_styles',{styles:{html:sample(document.documentElement),body:sample(document.body),capsule:sample(root),ambient_inside:root.contains(document.querySelector('.ambient')),outside:[[0,0],[innerWidth-1,0],[0,innerHeight-1],[innerWidth-1,innerHeight-1]].every(([x,y])=>!document.elementFromPoint(x,y)?.closest('.mini-capsule')),rect:{x:r.x,y:r.y,width:r.width,height:r.height}}});
})();
