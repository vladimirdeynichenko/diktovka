import sys
from PIL import Image,ImageDraw
out,scale,*f=sys.argv[1:]; scale=float(scale); a=[]
for x in f:
    i=Image.open(x).convert('RGBA'); b=Image.new('RGBA',i.size); d=ImageDraw.Draw(b)
    for y in range(i.height): d.line([(0,y),(i.width,y)],fill=(30+60*y//i.height,70+70*y//i.height,60,255))
    b.alpha_composite(i); a.append(b.convert('RGB'))
s=Image.new('RGB',(sum(i.width+8 for i in a),max(i.height for i in a)),'white'); x=0
for i in a: s.paste(i,(x,0)); x+=i.width+8
s.resize((int(s.width*scale),int(s.height*scale))).save(out)
