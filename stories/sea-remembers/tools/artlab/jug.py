"""Hand-thrown olive oil jug. Units in metres, Y up, front +Z."""
import math, struct, json
from pathlib import Path
from math import sin,cos,pi
out=Path('assets/artlab/jug.glb')
verts=[]; normals=[]; colors=[]; indices=[]
def mix(a,b,t):
    return tuple(x+(y-x)*max(0,min(1,t)) for x,y in zip(a,b))
clay=(.52,.157,.069)
cream=(.87,.69,.42)
indigo=(.022,.104,.167)
def surface(rows,cols,point,color):
    start=len(verts)
    for i in range(rows+1):
        for j in range(cols+1):
            u,v=j/cols,i/rows
            verts.append(point(u,v)); colors.append(color(u,v))
            a=point(u+.0001,v); b=point(u-.0001,v)
            c=point(u,min(1,v+.0001)); d=point(u,max(0,v-.0001))
            x,y,z=[m-n for m,n in zip(a,b)]
            l,m,n=[q-r for q,r in zip(c,d)]
            normal=(y*n-z*m,z*l-x*n,x*m-y*l)
            length=max(1e-15,math.hypot(*normal))
            normals.append(tuple(q/length for q in normal))
            if i and j:
                k=start+i*(cols+1)+j
                indices.extend([k-cols-2,k-cols-1,k,k-cols-2,k,k-1])
profile=[(.001,0),(.071,0),(.075,.006),(.074,.014),(.085,.025),(.106,.064),(.119,.116),(.121,.157),(.113,.196),(.094,.227),(.066,.249),(.049,.263),(.045,.284),(.048,.308),(.058,.317),(.059,.324),(.055,.329),(.049,.329),(.044,.322),(.039,.30),(.037,.265),(.046,.241),(.06,.208),(.001,.2)]
def section(v):
    t=v*(len(profile)-1); i=min(int(t),len(profile)-2); f=t-i
    return [b+.5*f*(c-a+f*(2*a-5*b+4*c-d+f*(3*(b-c)+d-a))) for a,b,c,d in zip(profile[max(0,i-1)],profile[i],profile[i+1],profile[min(len(profile)-1,i+2)])]
def body(u,v):
    r,h=section(v); a=u*2*pi
    r*=1+.009*sin(3*a+8*h)+.004*sin(120*h)
    lip=max(0,(h-.29)/.04)*max(0,-sin(a))**12
    return (r*sin(a)-.017*lip,h+.005*lip,r*cos(a))
def painted(u,v):
    a=u*2*pi; h=section(v)[1]+.0013*sin(a*3)+.0006*sin(9*a)
    base=mix(clay,cream,(h-.041)*900)
    if v>.79: return mix(clay,(.07,.022,.013),(v-.79)*7)
    for y,w in [(.052,.004),(.064,.0018),(.215,.002),(.224,.005),(.29,.002),(.322,.006)]:
        base=mix(base,indigo,(w-abs(h-y))*780+.5)
    if .076<h<.21:
        t=a*5; y=.139+.018*sin(t)
        ink=(.002-abs(h-y))*700
        for k in range(6):
            q=(t-k*pi/3+pi)%(2*pi)-pi
            s=1 if k%2 else -1
            dy=(h-.139-.018*sin(k*pi/3))*s
            ink=max(ink,(1-((q-.27)/.34)**2-((dy-.024-.054*(q-.27))/.012)**2)*4)
        base=mix(base,indigo,ink)
    return tuple(x*(.95+.034*sin(a*8+32*h)+.018*sin(h*411+sin(a*7))) for x in base)
surface(360,384,body,painted)
def handle(u,v):
    t=v*pi; a=u*2*pi
    x=.043+.072*v+.095*sin(t); y=.285-.155*v+.018*sin(t*2)
    dx=.072+.095*pi*cos(t);dy=-.155+.036*pi*cos(2*t);l=math.hypot(dx,dy)
    return (x-dy/l*.013*cos(a),y+dx/l*.013*cos(a),.019*sin(a))
surface(96,32,handle,lambda u,v:mix(indigo,cream,.14+.05*sin(6*pi*u)))
buf=bytearray();views=[];access=[]
for data in (verts,normals,colors,indices):
    idx=data is indices; start=len(buf)
    for item in data: buf.extend(struct.pack('<I',item) if idx else struct.pack('<3f',*item))
    views.append(dict(buffer=0,byteOffset=start,byteLength=len(buf)-start))
    access.append(dict(bufferView=len(views)-1,componentType=5125 if idx else 5126,count=len(data),type='SCALAR' if idx else 'VEC3'))
access[0].update(min=list(map(min,zip(*verts))),max=list(map(max,zip(*verts))))
g=dict(asset=dict(version='2.0'),scene=0,scenes=[dict(nodes=[0])],nodes=[dict(mesh=0)],meshes=[dict(primitives=[dict(attributes=dict(POSITION=0,NORMAL=1,COLOR_0=2),indices=3,material=0)])],materials=[dict(doubleSided=True,pbrMetallicRoughness=dict(metallicFactor=0,roughnessFactor=.39))],buffers=[dict(byteLength=len(buf))],bufferViews=views,accessors=access)
s=json.dumps(g).encode();s+=b' '*(-len(s)%4)
out.write_bytes(struct.pack('<4s4I',b'glTF',2,28+len(s)+len(buf),len(s),0x4E4F534A)+s+struct.pack('<I4s',len(buf),b'BIN\0')+buf)
