from PIL import Image,ImageDraw
import random,math
random.seed(7)
img=Image.new('RGBA',(512,768),(38,55,34,0))
d=ImageDraw.Draw(img)
def twig(x,y,a,l,level):
    dx,dy=math.sin(a)*l,math.cos(a)*l
    d.line((x,y,x+dx,y+dy),(76,61,43,255),[2,4,8][level])
    for j in range(1,[36,21,44][level]):
        t=j/[36,21,44][level]
        side=(-1)**j
        angle=a+side*random.uniform(.55,1.22)
        if level:
            twig(x+dx*t,y+dy*t,angle,l*(.41 if level==2 else .38)*(1-.78*t)*random.uniform(.62,1.08),level-1)
        else:
            k=random.uniform(.68,1.36)
            r=random.uniform(5,14)
            d.line((x+dx*t,y+dy*t,x+dx*t+r*math.sin(angle),y+dy*t+r*math.cos(angle)),(int(68*k),int(91*k),int(54*k),255),3)
twig(256,0,0,747,2)
img.save('assets/bough.png')
