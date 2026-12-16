from PIL import Image, ImageDraw, ImageFont, ImageFilter
W,H=1280,337
img=Image.new('RGBA',(W,H),(0,0,0,0))
S=250; sun=Image.new('RGBA',(S,S),(0,0,0,0)); grad=Image.new('RGBA',(S,S)); gd=ImageDraw.Draw(grad)
for y in range(S):
    t=y/S; gd.line([(0,y),(S,y)],fill=(255,int(196-(196-70)*t),int(80+(150-80)*t),255))
mask=Image.new('L',(S,S),0); md=ImageDraw.Draw(mask); md.ellipse([5,5,S-5,S-5],fill=255)
for y,h in [(150,8),(172,10),(196,12),(222,14)]: md.rectangle([0,y,S,y+h],fill=0)
sun.paste(grad,(0,0),mask)
x0,y0=10,(H-S)//2
img.alpha_composite(sun.filter(ImageFilter.GaussianBlur(16)),(x0,y0)); img.alpha_composite(sun,(x0,y0))
f=ImageFont.truetype('/usr/share/fonts/truetype/google-fonts/ofl/montserrat/Montserrat-Italic[wght].ttf',205)
f.set_variation_by_name('Black Italic')
txt="SUNLINE"; tm=Image.new('L',(W,H),0); td=ImageDraw.Draw(tm)
bb=td.textbbox((0,0),txt,font=f); tw,th=bb[2]-bb[0],bb[3]-bb[1]
tx=x0+S+25-bb[0]; ty=(H-th)//2-bb[1]
td.text((tx,ty),txt,font=f,fill=255)
tg=Image.new('RGBA',(W,H)); d=ImageDraw.Draw(tg)
for x in range(W):
    t=min(1,max(0,(x-tx)/max(1,tw))); d.line([(x,0),(x,H)],fill=(255,int(160-(160-62)*t),int(70+(160-70)*t),255))
sm=tm.filter(ImageFilter.GaussianBlur(5)).transform((W,H),Image.AFFINE,(1,0,-5,0,1,-7))
img.alpha_composite(Image.composite(Image.new('RGBA',(W,H),(35,6,35,190)),Image.new('RGBA',(W,H),(0,0,0,0)),sm))
img.alpha_composite(Image.composite(tg,Image.new('RGBA',(W,H),(0,0,0,0)),tm))
print(img.getbbox())
img.save('banner.png')
bg=Image.new('RGBA',(W,H),(42,20,80,255)); bg.alpha_composite(img); bg.convert('RGB').save('preview.png')
