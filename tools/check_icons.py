from pathlib import Path
import ctypes as c,uuid
from ctypes import wintypes as w
from PIL import Image,ImageDraw
c.windll.ole32.CoInitialize(None)
folder=Path('target/icon-check')
folder.mkdir(parents=True,exist_ok=True)
sheet=Image.new('RGB',(800,220),'#191919')
for i,ext in enumerate(['zip','rar','7z','zst']):
    path=(folder/('icon.'+ext)).resolve()
    path.touch(exist_ok=True)
    ptr=c.c_void_p()
    hr=c.windll.shell32.SHCreateItemFromParsingName(str(path),None,uuid.UUID('bcc18b79-ba16-442f-80c4-8a59c30c463b').bytes_le,c.byref(ptr))
    assert not hr,(ext,hr)
    vtable=c.cast(ptr,c.POINTER(c.POINTER(c.c_void_p))).contents
    get=c.WINFUNCTYPE(c.c_long,c.c_void_p,c.c_uint64,c.c_uint,c.POINTER(c.c_void_p))(vtable[3])
    h=c.c_void_p()
    hr=get(ptr,160+(160<<32),5,c.byref(h))
    assert not hr,hr
    bmp=w.BITMAP if hasattr(w,'BITMAP') else None
    class Bitmap(c.Structure):
        _fields_=[('type',w.LONG),('width',w.LONG),('height',w.LONG),('stride',w.LONG),('planes',w.WORD),('depth',w.WORD),('data',c.c_void_p)]
    bm=Bitmap()
    assert c.windll.gdi32.GetObjectW(h,c.sizeof(bm),c.byref(bm))
    data=c.create_string_buffer(bm.stride*bm.height)
    assert c.windll.gdi32.GetBitmapBits(h,len(data),data)
    img=Image.frombytes('RGBA',(bm.width,bm.height),data.raw,'raw','BGRA')
    img.thumbnail((174,174))
    sheet.paste(img,(i*200+13,8),img)
    ImageDraw.Draw(sheet).text((i*200+76,187),'icon.'+ext,fill='white')
    print(ext,bm.width,bm.height)
    c.windll.gdi32.DeleteObject(h)
    c.WINFUNCTYPE(c.c_uint,c.c_void_p)(vtable[2])(ptr)
sheet.save('target/shell-icons.png')

