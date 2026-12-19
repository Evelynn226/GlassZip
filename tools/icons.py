"""Generate the GlassZip archive icon family with Pillow and NumPy on Windows."""
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageColor, ImageChops

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'assets' / 'formats'
OUT.mkdir(exist_ok=True)
S = 3
SIZE = (256*S,)*2
Y,X = np.indices(SIZE,dtype=np.float32)/S
def px(v): return tuple(round(n*S) for n in v)
def shape(*points):
    m=Image.new('L',SIZE)
    path=[]
    for p in points:
        if len(p)==2: path.append(p)
        else:
            x,y=path[-1]
            a,b,c,d=p
            path.extend(((1-t)**2*x+2*t*(1-t)*a+t*t*c,(1-t)**2*y+2*t*(1-t)*b+t*t*d) for t in np.linspace(0,1,25))
    ImageDraw.Draw(m).polygon([px(p) for p in path],255)
    return m
def rect(box,r):
    m=Image.new('L',SIZE)
    ImageDraw.Draw(m).rounded_rectangle(px(box),S*r,255)
    return m
def layer(mask,color,alpha=255):
    fill=Image.new('RGBA',SIZE,color) if isinstance(color,str) else color
    fill.putalpha(mask.point(lambda p: p*alpha//255))
    canvas.alpha_composite(fill)
def shadow(m,dy,blur,c='#9b400a',opacity=98):
    layer(ImageChops.offset(m,0,round(dy*S)).filter(ImageFilter.GaussianBlur(S*blur)),c,opacity)
def gradient(m,stops,axis=Y):
    colors=[ImageColor.getrgb(c) for c in stops.values()]
    rgb=np.stack([np.interp(axis,list(stops),ch) for ch in zip(*colors)],axis=-1)
    layer(m,Image.fromarray(rgb.astype('uint8')))
def bevel(m,h=1.7):
    layer(ImageChops.subtract(m,ImageChops.offset(m,0,round(h*S))),'#ffffff',204)
    layer(ImageChops.subtract(m,ImageChops.offset(m,0,-round(h*S))),'#a84c00',65)
canvas=Image.new('RGBA',SIZE)
back=shape((16,187),(16,50),(16,27,39,27),(84,27),(95,27,104,36),(115,46),(122,54,136,54),(215,54),(239,54,239,78),(239,187))
shadow(back,4,5)
gradient(back,{25:'#ffdf78',68:'#ffad20',146:'#e76805'},Y+X*.11)
bevel(back,2)
paper=rect((29,63,228,171),16)
shadow(paper,0,3,'#73300d')
gradient(paper,{63:'#ffffff',84:'#ecf6ff',101:'#b6cee9'})
bevel(paper)
front=shape((8,119),(5,96,29,96),(95,96),(108,96,117,87),(125,79),(132,71,146,71),(228,71),(251,71,248,96),(235,198),(232,220,211,220),(45,220),(24,220,21,198))
shadow(front,4,5,opacity=116)
gradient(front,{69:'#fffbc7',127:'#fff19b',196:'#ffd65d',252:'#ffa323'},Y*.8+X*.39)
bevel(front,2.5)
canvas.resize((192,192),Image.Resampling.LANCZOS).save(ROOT/'assets'/'directory.png',optimize=True)
# Interlocking zipper and enamel pull
for i in range(7):
    x=114 if i%2==0 else 126
    tooth=rect((x,100+i*8,x+16,106+i*8),2)
    shadow(tooth,1,1,opacity=70)
    gradient(tooth,{113:'#d08825',126:'#aa5e0c',142:'#e99f30'},X)
    bevel(tooth,1)
slider=rect((109,151,147,177),9)
shadow(slider,2,3)
gradient(slider,{107:'#9aabc2',116:'#fcffff',129:'#f2f6ff',147:'#93a1b7'},X)
bevel(slider)
layer(rect((119,158,137,163),2),'#ba8335')
base=canvas
colors={
'ZIP':('#66eaff','#189aff','#1451cf'),
'7Z':('#8bafff','#575eff','#3326ba'),
'RAR':('#f4a1ff','#ae51ff','#6a1bc1'),
'TAR':('#64f6dd','#00b8a1','#047469'),
'GZ':('#ffafa4','#fa525a','#bf1545'),
'BZ2':('#ffabdc','#ee4398','#ae1464'),
'XZ':('#b0ea70','#51b947','#127534'),
'ZST':('#88dcff','#248bad','#00527e')}
sheet=Image.new('RGB',(1000,520),'#f0f5fe')
for idx,(name,(top,mid,low)) in enumerate(colors.items()):
    canvas=base.copy()
    label=rect((61,166,195,237),22)
    shadow(label,5,6,'#47221f',125)
    gradient(label,{166:top,197:mid,237:low})
    bevel(label,2)
    font=ImageFont.truetype('C:/Windows/Fonts/seguibl.ttf',S*49)
    mask=Image.new('L',SIZE)
    d=ImageDraw.Draw(mask)
    l,t,r,b=d.textbbox((0,0),name,font=font)
    d.text((128*S-(l+r)//2,201*S-(t+b)//2),name,font=font,fill=255)
    shadow(mask,2,1.2,low,170)
    layer(mask,'#ffffff')
    icon=canvas.resize((256,256),Image.Resampling.LANCZOS)
    icon.save(OUT/(name.lower()+'.ico'),sizes=[(i,i) for i in (16,20,24,32,40,48,64,96,128,256)])
    icon.resize((144,144),Image.Resampling.LANCZOS).save(OUT/(name.lower()+'.png'),optimize=True)
    img=icon.resize((202,202),Image.Resampling.LANCZOS)
    x=idx%4*250
    y=idx//4*260
    sheet.paste(img,(x+24,y+8),img)
    if idx==3: ImageDraw.Draw(sheet).rectangle((0,260,1000,520),'#1b263a')
    for j,size in enumerate([16,24,32,40]):
        sm=icon.resize((size,size),Image.Resampling.LANCZOS)
        sheet.paste(sm,(x+55+44*j-size//2,y+229-size//2),sm)
sheet.save(ROOT/'assets'/'formats.png')
