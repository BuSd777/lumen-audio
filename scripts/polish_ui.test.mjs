import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const read=path=>readFileSync(new URL('../'+path,import.meta.url),'utf8');
globalThis.window={};
const {coverPalette,mutedColor}=await import('../frontend/js/appearance.js');
test('Ambient keeps real cover hues and never invents permuted blue or green channels',()=>{
 const colors=[[218,84,42],[104,48,92],[56,31,28]],pixels=new Uint8ClampedArray(colors.flatMap(c=>Array.from({length:90},()=>[...c,255]).flat()));
 const palette=coverPalette(pixels);assert.equal(palette.length,3);
 for(const rgb of palette)assert.ok(colors.some(c=>c.every((v,i)=>v===rgb[i])));
 for(const rgb of palette){const muted=mutedColor(rgb);assert.ok(muted.every(v=>v>=0&&v<=255));assert.equal(rgb.indexOf(Math.max(...rgb)),muted.indexOf(Math.max(...muted)));}
 assert.deepEqual(coverPalette(new Uint8ClampedArray([0,0,0,0]),[90,90,90]),[[90,90,90],[90,90,90],[90,90,90]]);
});
test('Mini transparency survives window builder, native backdrop and CSS composition',()=>{
 const rust=read('src-tauri/src/mini.rs'),main=read('src-tauri/src/main.rs'),win=read('src-tauri/src/windows.rs'),css=read('frontend/styles/mini.css'),html=read('frontend/mini.html');
 assert.match(rust,/transparent: true/);assert.match(rust,/decorations: false/);assert.match(rust,/shadow: false/);assert.match(rust,/background_color: Some\(Color\(0, 0, 0, 0\)\)/);assert.match(rust,/from_config\(&app, &window_config\(\)\)/);
 const start=main.indexOf('fn apply_backdrop('),guard=main.indexOf('if window.label() == "mini"',start),acrylic=main.indexOf('window_vibrancy::apply_acrylic',start);
 assert.ok(guard>start&&guard<acrylic);assert.match(main.slice(guard,acrylic),/set_shadow\(false\)/);assert.match(main.slice(guard,acrylic),/return "CSS Glass · transparent Mini"/);
 assert.match(win,/DWMWA_COLOR_NONE/);assert.match(win,/DWMWCP_DONOTROUND/);assert.match(css,/html,body,#app,#root\{background:transparent!important/);assert.match(css,/\.mini-capsule\{overflow:hidden/);assert.match(html,/id="mini-root"[^>]*><div class="ambient"/);
});
test('Search remains keyboard accessible and library scrolling excludes header chrome',()=>{
 const app=read('frontend/js/app.js'),css=read('frontend/styles/chrome.css');
 assert.ok(!app.includes('⌘'));assert.match(app,/e\.metaKey\|\|e\.ctrlKey/);assert.match(app,/key\.toLowerCase\(\)==='k'/);
 assert.match(app,/scroll\.append\(grid\);[\s\S]*return scroll;\}\);content\.append\(scroll\)/);assert.match(css,/\.workspace\.library-view\{[^}]*overflow:hidden/);assert.match(css,/\.library-scroll\{[^}]*overflow:auto/);assert.match(css,/\.topbar \.brand\{[^}]*width:var\(--sidebar-width\)[^}]*justify-content:center/);
});
