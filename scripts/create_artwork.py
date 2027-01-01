"""Original abstract artwork for Lumen's explicitly labelled test-signal collection."""
from pathlib import Path
import json, math
from PIL import Image, ImageDraw
ROOT=Path(__file__).resolve().parents[1]
PALETTES=[('tidal',(7,42,53),(192,221,204),(238,143,93)),('afterlight',(58,25,47),(239,151,112),(251,210,168)),('blue',(14,29,68),(84,151,219),(182,222,245)),('soft',(68,48,77),(201,176,203),(238,207,181)),('mineral',(34,57,49),(135,164,128),(226,211,153)),('orbit',(52,37,65),(171,140,204),(241,163,106))]
for k,(name,dark,light,accent) in enumerate(PALETTES):
 size=640
 im=Image.new('RGB',(size,size));pix=im.load()
 for y in range(size):
  for x in range(size):
   u=x/size;v=y/size
   field=.13+.36*(1-v)+.15*math.sin(u*3+v*4+k)
   dx=u-.53;dy=(v-.46)*1.02;r=math.hypot(dx,dy)
   orb=max(0,1-r/.35)
   rim=math.exp(-((r-.31)/.012)**2)*.42
   band=.5+.5*math.sin(v*21+math.sin(u*4+k)*3)
   inside=1 if r<.31 else 0
   glow=math.exp(-((u-.72)**2+(v-.68)**2)/.13)*.30
   a=max(0,min(1,field+orb*.45+rim+inside*band*.15))
   mix=max(0,min(.9,glow+inside*(.15+.3*u)*(.5+.5*math.sin(v*9+k))))
   pix[x,y]=tuple(int(max(0,min(255,(dark[c]*(1-a)+light[c]*a)*(1-mix)+accent[c]*mix))) for c in range(3))
 overlay=Image.new('RGBA',im.size);d=ImageDraw.Draw(overlay)
 for j in range(11):
  yy=350+j*12
  d.arc((-120,yy-130,790,yy+160),5,171,fill=(*light,35+j*2),width=1)
 d.ellipse((38,38,45,45),fill=(*light,235));d.line((58,42,104,42),fill=(*light,160),width=1)
 im=Image.alpha_composite(im.convert('RGBA'),overlay).convert('RGB')
 exif=Image.Exif();exif[270]='Original Lumen procedural artwork. Source: scripts/create_artwork.py. No external assets.'
 path=ROOT/'frontend/assets'/f'{name}.jpg';im.save(path,quality=91,exif=exif)
 path.with_suffix('.jpg.json').write_text(json.dumps({'origin':'Original procedural artwork','source':'scripts/create_artwork.py','author':'Lumen Audio project','purpose':'Artwork for labelled engineering test signals; no external assets'},ensure_ascii=False,indent=2)+'\n')
icon=Image.new('RGBA',(1024,1024),(0,0,0,0));d=ImageDraw.Draw(icon)
d.rounded_rectangle((30,30,994,994),radius=230,fill=(24,46,59,255))
for i in range(180,650,8):
 a=(i-180)/470
 d.arc((i/3,180,1024-i/3,860),195,345,fill=(int(115+125*a),int(200+24*a),int(222-60*a),255),width=6)
d.rounded_rectangle((470,206,554,645),radius=42,fill=(226,245,244,255))
d.ellipse((350,573,554,777),fill=(226,245,244,255))
icon.save(ROOT/'src-tauri/icons/icon.png');icon.save(ROOT/'src-tauri/icons/icon.ico',sizes=[(16,16),(32,32),(48,48),(64,64),(128,128),(256,256)]);icon.save(ROOT/'src-tauri/icons/icon.icns')
for name in ('icon.png','icon.ico','icon.icns'):
 (ROOT/'src-tauri/icons'/f'{name}.json').write_text(json.dumps({'origin':'Original procedural Lumen Audio icon','source':'scripts/create_artwork.py','author':'Lumen Audio project','purpose':'Application icon; no external assets'},ensure_ascii=False,indent=2)+'\n')
