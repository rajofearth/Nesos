"""Run from repo root. Sculpt coordinates follow the 1250-wide model sheet, y down."""
import numpy as np, trimesh
from numpy import sin,cos,pi,exp,sqrt
from pathlib import Path
from PIL import Image
from scipy.interpolate import PchipInterpolator,CubicSpline
from scipy.ndimage import map_coordinates
root=Path('assets/artlab/mira')
ref=np.asarray(Image.open(root/'mira-neutral-turnaround-v1.png').convert('RGB'),float)
rng=np.random.default_rng(27)
def smooth(t):
    t=np.clip(t,0,1)
    return t*t*(3-2*t)
def grid(n,m):
    return np.meshgrid(np.linspace(0,1,n+1),np.linspace(0,1,m+1))
def profile(y,rows):
    a=np.array(rows)
    return PchipInterpolator(a[:,0],a[:,1:])(y).T.swapaxes(-1,-2)
def pack(*a):return np.stack(np.broadcast_arrays(*a),-1)
def unit(a):return a/np.maximum(1e-9,np.linalg.norm(a,axis=-1,keepdims=True))
parts=[]
def mesh(x,y,z,u,v,flip=False):
    # Change the continuous facial envelope before deriving normals.
    front=smooth((z+80)/65)
    cheek=exp(-((y-392)/60)**2)*front
    eye=exp(-((abs(x)-49)/33)**4-((y-320)/21)**4)*front
    x=x*(1+.064*cheek)+.09*eye*(x-49*np.sign(x))
    y=y-15*smooth((y-323)/158)*front+.24*(y-320)*eye
    z=z-5*exp(-((y-361)/22)**2-(x/22)**2)*front+4*cheek
    p=pack(x,320-y,z)/1500+[0,1.48,0]
    n=unit(np.cross(np.gradient(p,axis=1),np.gradient(p,axis=0)))
    for row in (0,-1):
        bad=np.linalg.norm(n[row],axis=1)<.99
        n[row,bad]=n[1 if row==0 else -2,bad]
    bad=np.linalg.norm(n,axis=-1)<.99
    if bad.any():
        from scipy.ndimage import distance_transform_edt
        nearest=distance_transform_edt(bad,return_distances=False,return_indices=True)
        n[bad]=n[tuple(nearest[:,bad])]
    k=np.arange(x.size).reshape(x.shape)[:-1,:-1].ravel()
    w=x.shape[1]
    f=(k[:,None]+[0,1,w+1,0,w+1,w]).reshape(-1,3)
    if flip:n=-n;f=f[:,::-1]
    tri=p.reshape(-1,3)[f]
    f=f[np.linalg.norm(np.cross(tri[:,1]-tri[:,0],tri[:,2]-tri[:,0]),axis=1)>1e-14]
    parts.append((p.reshape(-1,3),n.reshape(-1,3),pack(u+x*0,1-v-y*0).reshape(-1,2),f))
def sample(x,y):
    return np.stack([map_coordinates(c,[y*1.2288,x*1.2288],order=1,mode='nearest') for c in ref.transpose(2,0,1)],-1)
# Bake a cylindrical face chart. Fade out the sheet before reaching hair or background.
def skull(u,v):
    a=(u-.5)*2*pi
    y=166+313*v
    w,front,back=profile(y,[(166,1,-107,-110),(182,64,-42,-193),(221,100,-3,-238),(260,107,11,-252),(294,105,10,-254),(318,104,3,-251),(350,102,8,-240),(385,95,10,-213),(418,87,12,-166),(435,77,10,-133),(452,57,9,-100),(468,32,6,-64),(479,1,-22,-24)])
    x=w*sin(a)
    c=cos(a)
    z=front-(front-back)*.5*(1-c)*(1-.44*np.maximum(c,0))
    return x,y,z,c
u,v=grid(1535,767)
x,y,z,c=skull(u,v)
r=abs(x)
fade=smooth((np.interp(y,[166,209,225,260,290,320,365,417,450,470,479],[0,4,32,58,82,90,95,86,53,25,0])-r)/15)*smooth((c-.12)*3)*smooth((474-y)/9)
orbit=exp(-((r-48)/29)**4-((y-320)/14)**4)
skin=sample(238.5+x,y+((y-320)*.10-2.15)*orbit+3.1*exp(-((r-26)/22)**2-((y-294)/11)**2))
skin+=orbit[...,None]*[19,18,17]
# Lower contrast in the brows, soften the baked cheek shadow.
brow=exp(-((r-48)/35)**4-((y-292)/11)**2)
skin+=(np.array([190,116,85])-skin)*brow[...,None]*.36
skin+=(np.array([230,152,130])-skin)*exp(-((r-64)/39)**2-((y-369)/40)**2)[...,None]*.23
skin+=exp(-((x+3-47*np.sign(x))/2.1)**2-((y-320)/1.65)**2)[...,None]*[145,152,155]
skin+=exp(-((y-376)/6)**2-(r/25)**4)[...,None]*[13,10,9]
base=sample(230+21*sin(u*35),249+11*sin(v*48+u*45))
base=base*.03+[203,132,101]
side=sample(np.clip(511-z*.83,531,611),np.clip(y-8,280,398))
blend=smooth((y-289)/50)*smooth((433-y)/55)*smooth((z+142)/55)*smooth((16-z)/43)
base+=(side-base)*blend[...,None]*.77
base*= (.94-.18*smooth((y-408)/46)+.07*c)[...,None]
atlas=np.zeros((1536,1536,3))
atlas[:768]=skin*fade[...,None]+base*(1-fade[...,None])
# Painted swatches for strand ribbons, linen and neck.
for i,color in enumerate([[59,42,38],[75,51,42],[44,32,31],[183,119,92],[181,96,74],[239,148,51],[52,29,23],[98,63,46],[101,66,49],[98,58,40],[184,100,75],[194,108,84]]):
    u,v=grid(1535,63)
    q=u+.007*sin(v*8+u*24)
    grain=.025*sin(q*142)+.035*sin(q*251)+.045*sin(q*60+v*6)+rng.normal(0,.022,q.shape)
    if i in (0,1,2,1):grain+=.18*sin(q*29+v*5)+.18*sin(v*11+u*9)+.21*np.maximum(0,sin(q*93))**10
    if i in (3,4,11):grain=grain*.12+.011*sin(u*170+v*38)*cos(u*98-v*52)
    atlas[768+i*64:832+i*64]=np.array(color)*(1+grain[...,None])
# Dedicated ear and neck charts in the unused lower atlas strips.
u,v=grid(255,127)
atlas[1152:1280,0:256]=sample(625+57*u,303+86*v)
u,v=grid(1023,127)
neck=sample(179+115*(.5-.49*cos(6*pi*u)),487+60*(.5+.48*sin(v*15+u*18)))
occlusion=.68+.32*smooth((v-.23)/.49)
atlas[1152:1280,256:1280]=(neck*.48+[99,64,49])*occlusion[...,None]
u,v=grid(1535,255)
cloth=sample(146+181*(.5+.49*sin(19*u+v*1.7)),653+37*(.5+.49*sin(14*v+9*u)))
atlas[1280:1536]=cloth*.62+[69,36,29]
atlas[1024:1088]*=(.87+.13*smooth(np.arange(64)/20))[:,None,None]
def sw(i,u,v):return .01+.98*u,(776+i*64+47*v)/1536
def relief(x,y):
    r=abs(x)
    def g(a,b,w,h):return exp(-((r-a)/w)**2-((y-b)/h)**2)
    # Orbital rim, cheek plane, glabella and nose cartilage.
    z=-5*g(48,318,32,18)+3*g(48,293,34,11)+6*g(55,350,29,23)
    z+=6*g(0,314,19,36)+14*g(0,344,17,28)+14*g(0,363,17,14)+8*g(18,371,9,10)
    z-=1.2*g(13,378,5,4)+1*g(26,375,4,8)
    z+=2*g(0,377,7,7)+.65*g(5,393,4,9)-.35*g(0,393,3,10)
    # Cupid's bow, lower vermilion and chin pad.
    line=415-1.5*exp(-((r-10)/6)**2)+.8*sin(x/14)
    z+=6*g(0,408,39,22)+3.2*g(9,409,21,7)+5*g(0,422,26,8)
    z-=1.6*exp(-((y-line)/1.65)**2-(r/31)**6)+1.4*g(35,416,7,6)+1.6*g(0,435,22,7)
    z+=5*g(0,458,25,15)
    return z
def eye(t):
    arch=np.maximum(0,1-t*t)**.72
    return 322-2.6*t-9*arch,322-2.6*t+5*arch
def face(x,y,z):
    t=(abs(x)-49)/24
    top,bot=eye(t)
    d=sqrt((t*9)**2+(y-320+2.6*t)**2+.02)-8.5
    ball=-.6-.017*(abs(x)-43)**2-.018*(y-320)**2
    lid=ball+.82*exp(-((d-1)/4.1)**2)-.4*exp(-((d-6)/2.5)**2)
    return z+relief(x,y)+(lid-z-relief(x,y))*smooth(1-d/11)*smooth((1.35-abs(t))/.45)
u,v=grid(540,340)
x,y,z,c=skull(u,v)
mesh(x,y,z+(face(x,y,z)-z)*smooth(c*2),u,v*.5,True)
def strand(points,width,depth,i,axis=(0,0,1),steps=48,sides=14,phase=0):
    u,v=grid(sides,steps)
    t=np.linspace(0,1,len(points))
    p=CubicSpline(t,points)(v)
    tangent=unit(np.gradient(p,axis=0))
    a=unit(np.cross(tangent,axis))
    b=np.cross(a,tangent)
    theta=2*pi*u+phase*v
    def size(w):return np.interp(v,t,w) if np.ndim(w) else w
    p+=a*(size(width)*cos(theta))[...,None]+b*(size(depth)*sin(theta))[...,None]
    mesh(*np.moveaxis(p,-1,0),*sw(i,u,v))
for s in (-1,1):
    u,v=grid(80,24)
    t=u*2-1
    x=s*(49+24*t)
    top,bot=eye(t)
    y=top+(bot-top)*v
    z=-.6-.017*(abs(x)-43)**2-.018*(y-320)**2+.85*(1-t*t)*sin(pi*v)
    # Corneal cap with its own registration to the painted iris.
    mesh(x,y,z,(np.arcsin(x/104)/2/pi+.5),(y-166)/626,s==1)
    for edge in [0,1]:
        t=np.linspace(-.98,.99,15)
        y=eye(t)[edge]
        x=s*(49+24*t)
        z=.25-.017*(abs(x)-43)**2-.018*(y-320)**2
        strand(pack(x,y,z),(.12 if edge else .6)*(1-t*t)**.45,.35,10 if edge else 2)
    for k in range(13):
        t=.02+k*.075
        y=eye(t)[0]
        x=s*(49+24*t)
        z=.25-.017*(abs(x)-43)**2-.018*(y-320)**2
        strand([(x,y,z),(x+s*2,y-1,z+2),(x+s*4,y-3-t*2,z+3)],[.46,.31,.02],.21,2,steps=6,sides=5)
    # Helix and inner ear.
    u,v=grid(90,60)
    a=2*pi*u
    h=v*2-1
    q=sin(a)*sqrt(1-h*h)
    b=cos(a)*sqrt(1-h*h)
    helix=exp(-((sqrt(q*q+h*h)-.82)/.119)**2)
    bowl=exp(-((q+.16)/.38)**2-((h-.04)/.39)**2)
    ridge=exp(-((q-.28)/.17)**2-((h+.12)/.55)**2)
    l=13*b+smooth(b*5)*(5*helix-6*bowl+3*ridge)
    x=s*(104+q*13+l*.8-5*h)
    y=357+39*h
    z=-112-q*20+l*.6+7*h
    mesh(x,y,z,(135+100*q)/1536,(1216+55*h)/1536,s==1)
# Neck, clavicles and draped jersey.
for garment in range(3):
    u,v=grid(180,75)
    a=(u-.5)*2*pi
    c=cos(a)
    if garment==0:
        w,d,mid=profile(v,[(0,67,67,-119),(.36,63,61,-120),(.57,70,70,-116),(.8,110,94,-109),(1,138,107,-105)])
        y=385+(220+64*np.maximum(c,0)**2)*v
        d+=2*exp(-((abs(a)-.49-.36*v)/.12)**2)
    else:
        w,d,mid=profile(v,[(0,108,93,-109),(.2,184,113,-105),(.42,243,132,-99),(.65,271,145,-97),(1,286,158,-93)])
        y=522+68*np.maximum(c,0)**2+v*(258-68*np.maximum(c,0)**2)
        d+=sqrt(v)*(8*sin(18*a+3*v)+2*sin(33*a-v*7)+4*sin(10*a))
        if garment==2:
            w=102+46*v+3*sin(pi*v)
            d=92+19*v+2*sin(pi*v)+1.25*cos(4*pi*v)
            y=517+68*np.maximum(c,0)**2+25*v
            mid=-109+3*v
    uv=((258+1018*u)/1536,(1154+123*v)/1536) if not garment else ((u,(1282+250*v)/1536) if garment==1 else sw(4,u,v))
    mesh(w*sin(a),y,mid+d*c,*uv,True)
# Undercoat and loose bob. Guide curves fan out from the off-centre part.
u,v=grid(180,90)
a=(u-.5)*2*pi
h=sin(v*pi)**.42
mesh(127*sin(a)*h,146+312*v,-205+122*cos(a)*h,*sw(2,u,v),True)
def lock(points,width,depth,i,axis):
    t=np.linspace(0,1,len(points))
    w=width*np.interp(t,[0,.18,.56,.81,1],[.05,1,.94,.68,.015])
    points=np.array(points,float)
    if points[0,1]>158:
        points[0]=[9,203,-27]
    strand(points,w,w*depth,i,axis,steps=46,sides=18,phase=.6)
    for j in range(4):
        off=rng.uniform(-.9,.9)
        p=np.array(points,float)
        b=unit(np.cross(unit(np.gradient(p,axis=0)),axis))
        p+=b*(off*w)[:,None]+np.array(axis)*(w*depth*sqrt(1-off**2))[:,None]
        p+=rng.normal(0,2.4,p.shape)
        strand(p,w*rng.uniform(.025,.11),w*.032,rng.choice([0,1,2,1]),axis,steps=32,sides=6)
for s in [-1,1]:
    for j in range(24):
        a=1.77+j*.062
        axis=(s*sin(a),0,cos(a))
        pts=[]
        wave=rng.uniform(0,6.28)
        end=rng.uniform(428,484)
        for k,(r,y) in enumerate([(9,147),(79,159),(127,203),(146,264),(159,314),(168,370),(154,end-23),(121,end)]):
            b=a+.115*sin(k*1.66+wave)
            r+=rng.uniform(-13,14)
            pts.append((s*r*sin(b)+18*(1-k/7),y+rng.uniform(-12,12),-130+(r+14)*cos(b)))
        lock(pts,rng.uniform(20,34),.68,rng.choice([0,0,1,2]),axis)
    for j in range(9):
        f=j/8
        pts=[(8,213,-5),(30,180,-1),(70,184,1),(97,222,-11),(121,257,-37),(145,271,-68),(139,313,-189),(150,388,-192),(121,450,-163),(99,432,-144)]
        if s<0:pts=[(-8,213,-6),(14,175,9),(61,187,12),(94,226,6),(136,257,-10),(147,304,-31),(177,343,-38),(155,397,-51),(134,434,-66),(110,413,-75)]
        p=np.array(pts,float)
        p[:,0]=s*p[:,0]+s*f*np.array([0,4,8,13,4,6,11,-9,4,7])
        p[:,1]-=f*np.array([24,36,32,39,28,5,23,21,13,24])
        p[:,2]-=f*np.array([80,85,93,82,66,38,60,74,64,51])
        p+=rng.normal(0,5,p.shape)
        lock(p,23+f*8,.68,rng.choice([0,1,2]),(.66*s,0,.75))
    for j in range(5):
        p=np.array([(11,211,-8),(31,188,9),(64,204,9),(77,232,0),(95,265,-15),(123,277,-37),(143,264,-76),(160,284,-112)],float)
        if s<0:p=np.array([(-7,213,-5),(13,193,13),(45,209,13),(67,245,5),(106,268,-4),(144,266,-27),(170,298,-47),(173,358,-60)],float)
        p[:,0]*=s
        p[:,1]-=j*6
        p[:,2]-=j*2
        p+=rng.normal(0,3,p.shape)
        lock(p,15,.65,0 if j%2 else 1,(.38*s,0,.92))
# Loose outer curls, lifted crown strands and soft temple wisps.
for s in [-1,1]:
    for j in range(32):
        f=rng.uniform()
        p=np.array([(10,201,-13),(35,155,-3),(97,166,-29),(134,220,-46),(154,254,-65),(174,316,-94),(184,384,-117),(151,439,-131),(121,434,-133)],float)
        p[:,0]*=s
        p[:,2]-=f*75
        p[:,1]+=f*28-12
        if s==1:p[4:7,2]-=[1,70,80]
        p+=rng.normal(0,8,p.shape)
        strand(p,[.1,.55,.9,.7,.6,.85,.75,.45,.05],.33,rng.choice([0,1,1]),steps=65,sides=6)
    for j in range(11):
        p=np.array([(8,207,-16),(30,188,14),(60,212,15),(80,246,3),(97,269,-14),(114,290,-52),(110,324,-69),(114,352,-77)],float)
        p[:,0]*=s
        p+=rng.normal(0,4,p.shape)
        p[:,2]-=12
        p[6:,1]-=j*3
        strand(p,[.1,1,1.8,1.3,1.4,1.7,.8,.03],.6,rng.choice([0,1,2]),steps=55,sides=6)
    for j in range(12):
        p=np.array([(8,208,-7),(24,193,14),(42,207,14),(57,239,8),(85,262,-1),(112,271,-19),(136,259,-38)],float)
        p[:,0]=s*p[:,0]
        p[:,1]-=j*2
        p+=rng.normal(0,4,p.shape)
        strand(p,[.06,1,1.7,1.2,1.4,.85,.06],.63,rng.choice([0,1,1]),steps=45,sides=7)
    # Curl under the jaw and cover the nape behind the ear.
    for j in range(7):
        p=np.array([(92,224,-110),(125,277,-132),(131,328,-166),(133,372,-160),(111,407,-134),(103,448,-117),(123,466,-121),(142,444,-128)],float)
        p[:,0]=s*(p[:,0]+j*4)
        p[:,2]-=j*9
        p+=rng.normal(0,6,p.shape)
        lock(p,16,.71,rng.choice([0,1,2]),(s*.8,0,.6))
for j in range(2):
    t=np.linspace(0,2*pi,21)
    strand(pack(142+j*5+18*cos(t)+11*sin(t),263+j*6-15*cos(t)+11*sin(t),-68-j*3+29*sin(t)),4.8,4.8,5,(.6,.7,-.35))
# Shorter waves behind the loose fringe.
for j in range(7):
    p=np.array([(-53,195,-69),(-99,225,-51),(-114,269,-46),(-122,308,-39),(-116,342,-53),(-146,375,-63),(-139,409,-77),(-121,403,-84)],float)
    p[:,2]-=j*10
    p+=rng.normal(0,5,p.shape)
    lock(p,16,.75,rng.choice([0,1,2]),(-.62,0,.78))
# Fine wisps on the fringe break the solid part and tuck behind the ear.
for side in (-1,1):
    for j in range(14):
        points=np.array([(8,192,0),(25,172,19),(61,185,23),(86,226,14),(104,254,2),(111,293,-8),(101,319,-4)],float)
        points[:,0]*=side
        points[:,0]+=side*(j-7)*1.8
        points[:,1]+=rng.normal(0,6,7)+j*.8
        points[:,2]+=rng.normal(0,3,7)
        if side>0: points[-3:,0]+=np.array([4,11,22])
        strand(points,[.32,.65,.87,.76,.54,.33,.025],.38,j%3,steps=36,sides=5)
    for j in range(19):
        pts=np.array([(89,207,-96),(145,258,-97),(147,310,-60),(174,359,-66),(171,410,-86),(148,450,-90),(125,438,-75)],float)
        pts+=rng.normal(0,11,pts.shape)
        pts[:,0]*=side
        strand(pts,[.33,.68,.85,.81,.65,.35,.03],.48,j%3,steps=44,sides=5)
# One atlas, one material, one draw.
positions,normals,uv,faces=zip(*parts)
faces=np.concatenate([f+k for f,k in zip(faces,np.cumsum([0]+list(map(len,positions))))])
material=trimesh.visual.material.PBRMaterial(baseColorTexture=Image.fromarray(np.clip(atlas,0,255).astype('uint8')),metallicFactor=0.,roughnessFactor=.79,doubleSided=True)
obj=trimesh.Trimesh(np.vstack(positions),faces,vertex_normals=np.vstack(normals),visual=trimesh.visual.TextureVisuals(uv=np.vstack(uv),material=material),process=False)
temporary=root/'mira.building.glb'
assert np.allclose(np.linalg.norm(obj.vertex_normals,axis=1),1,atol=.001)
obj.export(temporary)
temporary.replace(root/'mira.glb')
print(obj)
