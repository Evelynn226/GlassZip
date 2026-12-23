"""Render app branding and folder art only. Requires resvg-py and Pillow."""
from pathlib import Path
from io import BytesIO
from PIL import Image
import resvg_py

root = Path(__file__).resolve().parents[1]
assets = root / 'assets'
for name in ['app', 'directory']:
    raw = resvg_py.svg_to_bytes(svg_path=str(assets / (name+'.svg')), width=1024, height=1024)
    icon = Image.open(BytesIO(raw)).convert('RGBA').resize((256, 256), Image.Resampling.LANCZOS)
    icon.save(assets / (name+'.png'), optimize=True)
    if name == 'app':
        icon.save(assets / 'app.ico', sizes=[(s,s) for s in (16,20,24,32,40,48,64,96,128,256)])
        icon.resize((150,150), Image.Resampling.LANCZOS).save(root/'package/Assets/Logo.png')
