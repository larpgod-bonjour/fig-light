# Taskbar icon faces (FIG, F for Facebook, IG for Instagram) and the red number badges.
# Run from the project folder: python tools/faces.py preview.png
import sys
from PIL import Image, ImageDraw, ImageFont, ImageFilter
sys.argv, out = sys.argv[:1], sys.argv[1] if len(sys.argv) > 1 else None
exec(open('tools/icon.py', encoding='utf-8').read().split('sizes=[')[0])  # grad, BLUE, IGS, icon()
S = 512
def face(kind, n):
    if kind == 'fig': return icon(n)
    im = Image.new('RGBA', (S, S), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    d.rounded_rectangle((8, 8, S - 8, S - 8), 118, fill=(16, 18, 25, 255))
    def text(t, font, x, y, fill):
        m = Image.new('L', (S, S), 0); ImageDraw.Draw(m).text((x, y), t, font=font, fill=255, anchor='ls')
        g = m.filter(ImageFilter.GaussianBlur(26)).point(lambda v: int(v * .75))
        im.alpha_composite(Image.merge('RGBA', (*fill.split(), g)))
        im.alpha_composite(Image.merge('RGBA', (*fill.split(), m)))
    if kind == 'f':
        f = ImageFont.truetype('C:/Windows/Fonts/seguibl.ttf', 400); w = f.getlength('F')
        text('F', f, (S - w) / 2, 400, Image.new('RGB', (S, S), BLUE))
    else:
        f = ImageFont.truetype('C:/Windows/Fonts/seguibl.ttf', 300); w = f.getlength('IG'); x = (S - w) / 2
        g = Image.new('RGB', (S, S), IGS[0][1]); g.paste(IGS[-1][1], (S // 2, 0, S, S)); g.paste(grad(int(w), S, IGS), (int(x), 0))
        text('IG', f, x, 364, g)
    mask = Image.new('L', (S, S), 0); ImageDraw.Draw(mask).rounded_rectangle((8, 8, S - 8, S - 8), 118, fill=255)
    o = Image.new('RGBA', (S, S), (0, 0, 0, 0)); o.paste(im, (0, 0), mask)
    return o.resize((n, n), Image.LANCZOS)
B = 26  # badge size on the 48 px taskbar icon
def badge(label):
    k = 16; Z = B * k; im = Image.new('RGBA', (Z, Z), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    d.ellipse((k, k, Z - k, Z - k), fill=(255, 59, 48, 255), outline=(16, 18, 25, 255), width=2 * k)
    f = ImageFont.truetype('C:/Windows/Fonts/seguibl.ttf', int(Z * (0.62 if len(label) == 1 else 0.46)))
    d.text((Z / 2, Z / 2 + Z * 0.02), label, font=f, fill=(255, 255, 255, 255), anchor='mm')
    return im.resize((B, B), Image.LANCZOS)
for kind in ('f', 'ig'):  # the FIG face stays assets/logo48.rgba and logo36.rgba
    for n in (48, 36):
        open(f'assets/{kind}{n}.rgba', 'wb').write(face(kind, n).tobytes())
labels = [str(i) for i in range(1, 10)] + ['9+']
open('assets/badges.rgba', 'wb').write(b''.join(badge(l).tobytes() for l in labels))
if out:
    p = Image.new('RGB', (640, 300), (32, 36, 44)); x = 10
    for kind in ('fig', 'f', 'ig'):
        q = face(kind, 128); p.paste(q, (x, 10), q)
        q48 = face(kind, 48).copy(); b = badge('3'); q48.alpha_composite(b, (48 - B, 0)); q48 = q48.resize((96, 96), Image.NEAREST); p.paste(q48, (x + 16, 160), q48)
        x += 150
    for i, l in enumerate(['1', '9', '9+']):
        q = badge(l).resize((52, 52), Image.NEAREST); p.paste(q, (470 + (i % 2) * 70, 20 + (i // 2) * 70), q)
    p.save(out)
print('ok')
