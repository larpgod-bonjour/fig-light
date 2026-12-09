import sys
from PIL import Image, ImageDraw, ImageFont, ImageFilter
# ---- icon ----
def grad(w,h,stops):
    im=Image.new('RGB',(w,h))
    for x in range(w):
        t=x/max(1,w-1)
        for (a,ca),(b,cb) in zip(stops,stops[1:]):
            if a<=t<=b:
                k=(t-a)/(b-a); c=tuple(round(ca[i]+(cb[i]-ca[i])*k) for i in range(3)); break
        im.paste(c,(x,0,x+1,h))
    return im
BLUE=(45,136,255); IGS=[(0,(139,61,255)),(.5,(225,48,108)),(1,(255,154,61))]
def icon(n):
    S=512; im=Image.new('RGBA',(S,S),(0,0,0,0)); d=ImageDraw.Draw(im)
    d.rounded_rectangle((8,8,S-8,S-8),118,fill=(16,18,25,255))
    def text(t,font,x,y,fill,glow):
        m=Image.new('L',(S,S),0); ImageDraw.Draw(m).text((x,y),t,font=font,fill=255,anchor='ls')
        g=m.filter(ImageFilter.GaussianBlur(26)).point(lambda v:int(v*.75))
        im.alpha_composite(Image.merge('RGBA',(*glow.resize((S,S)).split(),g)))
        src=fill if isinstance(fill,Image.Image) else Image.new('RGB',(S,S),fill)
        im.alpha_composite(Image.merge('RGBA',(*src.resize((S,S)).split(),m)))
    if n>=40:
        f=ImageFont.truetype('C:/Windows/Fonts/seguibl.ttf',228)
        wf,wi=f.getlength('F'),f.getlength('IG'); x=(S-wf-wi)/2; y=338
        text('F',f,x,y,BLUE,Image.new('RGB',(S,S),BLUE))
        g=Image.new('RGB',(S,S),IGS[0][1]); g.paste(IGS[-1][1],(S//2,0,S,S)); g.paste(grad(int(wi),S,IGS),(int(x+wf),0))
        text('IG',f,x+wf,y,g,g)
    else:
        f=ImageFont.truetype('C:/Windows/Fonts/seguibl.ttf',400); w=f.getlength('F')
        text('F',f,(S-w)/2,380,BLUE,Image.new('RGB',(S,S),BLUE))
        bar=grad(300,44,IGS); m=Image.new('L',(300,44),0); ImageDraw.Draw(m).rounded_rectangle((0,0,299,43),22,fill=255); im.paste(bar,(106,416),m)
    mask=Image.new('L',(S,S),0); ImageDraw.Draw(mask).rounded_rectangle((8,8,S-8,S-8),118,fill=255)
    o=Image.new('RGBA',(S,S),(0,0,0,0)); o.paste(im,(0,0),mask)
    return o.resize((n,n),Image.LANCZOS)
sizes=[16,20,24,32,40,48,64,128,256]
ims=[icon(n) for n in sizes]
ims[-1].save('assets/fblite.ico',format='ICO',append_images=ims[:-1],sizes=[(n,n) for n in sizes])
open('assets/icon32.rgba','wb').write(icon(32).tobytes())
prev=Image.new('RGB',(600,280),(60,64,72)); x=10
for n in (256,64,48,32,24,16): q=icon(n); prev.paste(q,(x,10),q); x+=n+14
prev.save(sys.argv[1])
print('ok')
