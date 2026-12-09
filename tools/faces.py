# Taskbar icon faces (FIG, F for Facebook, IG for Instagram) and the red unread overlay badges.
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
for kind in ('f', 'ig'):  # the FIG face stays assets/logo48.rgba and logo36.rgba
    for n in (48, 36):
        open(f'assets/{kind}{n}.rgba', 'wb').write(face(kind, n).tobytes())
labels = [str(i) for i in range(1, 10)] + ['9+']
# Taskbar overlay badges: Windows draws these over the button's corner at the small-icon size,
# which follows display scaling (16 px at 100%, 20 at 125%, 24 at 150%, 32 at 200%, 40 at 250%).
def overlay(label, n):
    k = 16; Z = n * k; im = Image.new('RGBA', (Z, Z), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
    d.ellipse((0, 0, Z - 1, Z - 1), fill=(16, 18, 25, 255))
    w = max(1, round(n / 16)) * k; d.ellipse((w, w, Z - w, Z - w), fill=(255, 59, 48, 255))
    f = ImageFont.truetype('C:/Windows/Fonts/seguibl.ttf', int(Z * (0.66 if len(label) == 1 else 0.5)))
    d.text((Z / 2, Z / 2 + Z * 0.02), label, font=f, fill=(255, 255, 255, 255), anchor='mm')
    return im.resize((n, n), Image.LANCZOS)
for n in (16, 20, 24, 32, 40):
    open(f'assets/overlay{n}.rgba', 'wb').write(b''.join(overlay(l, n).tobytes() for l in labels))
if out:
    p = Image.new('RGB', (640, 300), (32, 36, 44)); x = 10
    for kind in ('fig', 'f', 'ig'):
        q = face(kind, 128); p.paste(q, (x, 10), q)
        x += 150
    for i, l in enumerate(['1', '9', '9+']):
        q = overlay(l, 24).resize((52, 52), Image.NEAREST); p.paste(q, (470 + (i % 2) * 70, 20 + (i // 2) * 70), q)
    p.save(out)
print('ok')
