# Sunline's own hero picture: a sunset over the sea, drawn here (no outside art).
import cairocffi as c, math, random, numpy as np
W,H=1600,720; HOR=470; SX,SY,R=560,352,150
random.seed(11)
s=c.ImageSurface(c.FORMAT_RGB24,W,H); x=c.Context(s)
def rgb(h): return tuple(int(h[i:i+2],16)/255 for i in (0,2,4))
g=c.LinearGradient(0,0,0,HOR)
for p,h in [(0,'1b1033'),(.3,'41205c'),(.55,'8a2f6e'),(.76,'d9557a'),(.9,'ff8a72'),(1,'ffbd86')]: g.add_color_stop_rgb(p,*rgb(h))
x.set_source(g); x.rectangle(0,0,W,HOR); x.fill()
for _ in range(90):
    a=random.random(); x.set_source_rgba(1,.95,1,.15+.5*random.random()*(1-a)); x.arc(random.random()*W,a*190,.6+random.random()*1.1,0,7); x.fill()
g=c.RadialGradient(SX,SY,R*.6,SX,SY,R*4)
g.add_color_stop_rgba(0,1,.78,.55,.75); g.add_color_stop_rgba(.35,1,.5,.5,.28); g.add_color_stop_rgba(1,1,.4,.6,0)
x.set_source(g); x.rectangle(0,0,W,HOR); x.fill()
g=c.LinearGradient(0,SY-R,0,SY+R); g.add_color_stop_rgb(0,*rgb('fff0b8')); g.add_color_stop_rgb(.55,*rgb('ffb877')); g.add_color_stop_rgb(1,*rgb('ff7d7d'))
x.save(); x.rectangle(0,0,W,HOR); x.clip(); x.set_source(g); x.arc(SX,SY,R,0,7); x.fill(); x.restore()
def cloud(cx,cy,w,h,al,col):
    for i in range(26):
        t=random.random()*2-1; r=h*(1-t*t)*(.45+.6*random.random())+3
        x.save(); x.translate(cx+t*w,cy+random.uniform(-.12,.12)*h); x.scale(3.4,.5); g=c.RadialGradient(0,0,0,0,0,r)
        g.add_color_stop_rgba(0,*rgb(col),al); g.add_color_stop_rgba(1,*rgb(col),0); x.set_source(g); x.arc(0,0,r,0,7); x.fill(); x.restore()
for a in [(300,300,240,34,.16,'5a2360'),(760,250,300,30,.13,'ffd0a8'),(1180,210,330,44,.16,'5a2360'),(980,330,280,24,.16,'ffc79c'),(150,390,200,20,.16,'ffb28c'),(1400,360,240,26,.17,'7c2d66')]: cloud(*a)
def tower(px,w,h,col):
    x.set_source_rgb(*rgb(col)); x.rectangle(px,HOR-h,w,h+2); x.fill()
px=820
while px<W:
    w=random.randint(18,44); d=max(0,1-abs(px-1330)/520); tower(px,w,20+random.random()*40+d*110*random.uniform(.4,1),'7a2f62'); px+=w-2
px=880
while px<W:
    w=random.randint(22,50); d=max(0,1-abs(px-1390)/480); h=14+random.random()*30+d*120*random.uniform(.3,1); tower(px,w,h,'4a1c4c')
    for yy in range(int(HOR-h)+7,HOR-5,9):
        for xx in range(int(px)+5,int(px+w)-5,8):
            if random.random()<.24: x.set_source_rgba(1,.82,.55,.7); x.rectangle(xx,yy,3,3.4); x.fill()
    px+=w+random.choice([0,0,4,10])
g=c.LinearGradient(0,HOR,0,H)
for p,h in [(0,'e8707c'),(.12,'a83f72'),(.45,'52245f'),(1,'170e24')]: g.add_color_stop_rgb(p,*rgb(h))
x.set_source(g); x.rectangle(0,HOR,W,H-HOR); x.fill()
y=HOR+3
while y<H:
    d=(y-HOR)/(H-HOR); n=int(10+8*(1-d))
    for _ in range(n):
        w=random.uniform(14,90)*(0.5+d*1.7); cx=SX+random.gauss(0,1)*(70+150*d); x.set_source_rgba(1,.80,.6,(.62*(1-d)**1.4+.05)*random.uniform(.3,1)); x.rectangle(cx-w/2,y,w,1.2+d*3); x.fill()
    for _ in range(9):
        w=random.uniform(20,130)*(0.4+d); x.set_source_rgba(1,.6,.68,.10*(1-d)); x.rectangle(random.random()*W,y,w,1+d*1.6); x.fill()
    y+=4+d*13
def palm(bx,by,h,lean,s,flip=1):
    x.set_source_rgb(*rgb('140b20')); n=40; pts=[]
    for i in range(n+1):
        t=i/n; pts.append((bx+lean*t*t,by-h*t,(9-4.6*t)*s))
    x.move_to(pts[0][0]-pts[0][2],pts[0][1])
    for p in pts: x.line_to(p[0]-p[2],p[1])
    for p in reversed(pts): x.line_to(p[0]+p[2],p[1])
    x.fill(); tx,ty=pts[-1][:2]
    for ang in [-178,-158,-134,-108,-80,-54,-28,-4]:
        a=math.radians(ang); L=h*.44*random.uniform(.88,1.08); ex=tx+math.cos(a)*L; ey=ty+math.sin(a)*L*.62+L*.42; mx=tx+math.cos(a)*L*.55; my=ty+math.sin(a)*L*.95-L*.10
        for i in range(34):
            t=i/33; q=lambda t:((1-t)**2*tx+2*(1-t)*t*mx+t*t*ex,(1-t)**2*ty+2*(1-t)*t*my+t*t*ey)
            X,Y=q(t); X2,Y2=q(min(1,t+.03)); dx,dy=X2-X,Y2-Y; m=math.hypot(dx,dy) or 1; dx/=m; dy/=m
            l=L*.17*math.sin(math.pi*min(1,t*.86+.12))
            for sg in (1,-1):
                x.set_line_width(2.5*s); x.move_to(X,Y); x.line_to(X+dx*l*.75-sg*dy*l*.62,Y+dy*l*.75+sg*dx*l*.62+l*.38); x.stroke()
        x.set_line_width(3.6*s); x.move_to(tx,ty); x.curve_to((tx+2*mx)/3,(ty+2*my)/3,(ex+2*mx)/3,(ey+2*my)/3,ex,ey); x.stroke()
x.set_source_rgb(*rgb('140b20')); x.move_to(0,H); x.line_to(0,600); x.curve_to(120,585,240,620,420,H); x.fill()
palm(96,640,430,70,1.15); palm(214,668,300,-34,.9); palm(24,650,260,-18,.8)
s.write_to_png('hero.png')
from PIL import Image
im=Image.open('hero.png').convert('RGB'); im.save('hero.jpg',quality=88); import os; print(os.path.getsize('hero.jpg'))
