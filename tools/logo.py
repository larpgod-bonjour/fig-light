# Makes assets/logo.bin (shape + glow masks for the start-up logo). Run from the project folder: python tools/logo.py
import struct
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

BLACK = ImageFont.truetype('C:/Windows/Fonts/seguibl.ttf', 210)
LIGHT = ImageFont.truetype('C:/Windows/Fonts/seguisb.ttf', 200)
PAD, STEP = 150, 4  # room around the letters for the glow; the glow is stored at 1/4 size
parts = [('F', BLACK), ('IG', BLACK), ('Light', LIGHT)]
gaps = [0, 0, 56]

total = sum(f.getlength(t) for t, f in parts) + sum(gaps)
x, out = -total / 2, b''
for (text, font), gap in zip(parts, gaps):
    x += gap
    l, t, r, b = font.getbbox(text, anchor='ls')
    l, t, r, b = l - 3, t - 3, r + 3, b + 3
    w, h = r - l, b - t
    shape = Image.new('L', (w, h))
    ImageDraw.Draw(shape).text((-l, -t), text, font=font, fill=255, anchor='ls')
    big = Image.new('L', (w + PAD * 2, h + PAD * 2))
    big.paste(shape, (PAD, PAD))
    wide = big.filter(ImageFilter.GaussianBlur(46)).point(lambda v: min(255, int(v * 1.0)))
    tight = big.filter(ImageFilter.GaussianBlur(14)).point(lambda v: int(v * 0.7))
    glow = ImageChops.lighter(wide, tight)
    glow = glow.resize((glow.width // STEP, glow.height // STEP), Image.BILINEAR)
    cx, cy = round(x + (l + r) / 2), round((t + b) / 2 + 72)  # 72: half a capital letter, to centre vertically
    out += struct.pack('<7h', w, h, cx, cy, glow.width, glow.height, STEP) + shape.tobytes() + glow.tobytes()
    x += font.getlength(text)
open('assets/logo.bin', 'wb').write(out)
print(len(out), 'bytes, logo width', round(total))
