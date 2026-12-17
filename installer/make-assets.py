#!/usr/bin/env python3
"""Generates MUI bitmaps (24-bit BMP) for the bootstrapper. Needs Pillow."""
import os
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
OUT = os.path.join(HERE, "assets")
os.makedirs(OUT, exist_ok=True)
BG = (0x14, 0x15, 0x1A)
ACC = (0x10, 0xB9, 0x81)
FG = (0xE6, 0xE8, 0xEC)
MUTED = (0x8A, 0x90, 0x9C)
icon = Image.open(os.path.join(ROOT, "static", "app-icon.png")).convert("RGBA")

def font(size, bold=True):
    for p in ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf" if bold else "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
              "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"):
        if os.path.exists(p):
            return ImageFont.truetype(p, size)
    return ImageFont.load_default()

def paste_icon(img, size, xy):
    ic = icon.resize((size, size), Image.LANCZOS)
    img.paste(ic, xy, ic)

# Header 150x57
h = Image.new("RGB", (150, 57), BG)
d = ImageDraw.Draw(h)
d.rectangle([0, 54, 149, 56], fill=ACC)
paste_icon(h, 36, (104, 8))
d.text((10, 14), "Aegis", font=font(15), fill=FG)
d.text((10, 31), "VPN", font=font(13), fill=ACC)
h.save(os.path.join(OUT, "header.bmp"), "BMP")

# Welcome / finish 164x314
w = Image.new("RGB", (164, 314), BG)
d = ImageDraw.Draw(w)
d.rectangle([0, 0, 3, 313], fill=ACC)
paste_icon(w, 96, (34, 56))
d.text((82, 178), "Aegis VPN", font=font(19), fill=FG, anchor="mm")
d.line([(52, 198), (112, 198)], fill=ACC, width=2)
d.text((82, 216), "Secure. Private.", font=font(10, False), fill=MUTED, anchor="mm")
d.text((82, 232), "Fast.", font=font(10, False), fill=MUTED, anchor="mm")
w.save(os.path.join(OUT, "welcome.bmp"), "BMP")
print("ok")
