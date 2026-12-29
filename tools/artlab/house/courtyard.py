"""Courtyard dressing and unwrapped game geometry for the facade study."""
from math import sin,cos,pi
import trimesh as tm
import numpy as np
from PIL import Image

def skin(items,path):
    verts=[]; faces=[]; coords=[]
    for mesh,name in items:
        for tri,n in zip(mesh.triangles,mesh.face_normals):
            axis=np.argmax(abs(n))
            uv=tri[:,[[2,1],[0,2],[0,1]][axis]].copy()
            u,v=uv.T
            ox=oy=0
            if name=='masonry_core' and axis==2:
                u[:]=(u-u.min())/3.14
                v[:]=(v-v.min())/2.625
            elif name.startswith(('masonry','gable','boundary','stone_plinth')):
                u[:]=(u-(uv[:,0].min()+uv[:,0].max())*.5)/6.6+.5
                v[:]=(v-v.min())/max(3.2,v.max()-v.min())
            else:
                ox=int(name.startswith(('shutter','door','oak')))
                oy=int(not name.startswith('shutter'))
                size=1.25 if ox else 3.4
                u[:]=(u-(u.min()+u.max())*.5)/size+.5
                v[:]=(v-(v.min()+v.max())*.5)/max(size,2.8)+.5
                if name.startswith(('shutter','door')) and name!='shutter_side':
                    u[:]=(tri[:,0]-(round(tri[:,0].mean(),0) if name.startswith('shutter') else 0))/1.7+.5
                    v[:]=(tri[:,1]-(4.2 if name.startswith('shutter') else 1.53))/2.6+.5
                if name.startswith(('step','frame','sill','jamb','lintel','threshold')):
                    u[:]=(u-(u.min()+u.max())*.5)/2.2+.47
                    v[:]=(v-(v.min()+v.max())*.5)/max(1.2,(v.max()-v.min())*1.3)+.53
                if name.startswith('paving'):
                    u[:]=(u-(round((u.max()+u.min())/6)*3))/3+.5
                    v[:]=(v-(round((v.max()+v.min())/6)*3))/3+.5
            uv=.012+.976*np.abs((uv+1)%2-1)
            uv[:,0]=(uv[:,0]+ox)*.5
            uv[:,1]=(uv[:,1]+1-oy)*.5
            i=len(verts);verts.extend(tri);faces.append([i,i+1,i+2]);coords.extend(uv)
    m=tm.Trimesh(vertices=verts,faces=faces,process=False)
    tex=tm.visual.material.PBRMaterial(baseColorTexture=Image.open(path),metallicFactor=0.,roughnessFactor=.92)
    m.visual=tm.visual.texture.TextureVisuals(uv=np.array(coords),material=tex)
    return m

def courtyard(box,bar,add,M,mat):
    for x in range(-4,5):
        for z in range(-2,6):
            box(f'paving{x}_{z}',(x*3,-.036,z*3),(3,.07,3),'limestone')
    # A tagged distant canvas, lit in the fragment shader, behind the street.
    M['sky']=mat('sky',(116,172,227))
    box('sky',(0,13,-40),(180,72,.1),'sky')
    for x in [-6.5,6.5]:
        box('boundary',(x,.42,-.5),(3.15,.84,4.6),'limestone')
    M.update({k:mat(k,c) for k,c in [('rose',(183,33,75)),('pink',(248,78,115)),('bark',(74,55,39)),('sage',(107,130,56)),('deep',(29,62,29)),('lime',(146,151,47)),('soil',(45,29,21))]})
    rng=np.random.default_rng(15)
    def spray(p,count,r,width,colors):
        vs=[];fs=[];cs=[]
        for j in range(count):
            center=p+rng.normal(size=3)*r
            a=rng.uniform(0,2*pi); b=rng.uniform(-.9,1.25)
            w=width*rng.uniform(.45,1.14)
            d=np.array([cos(a)*cos(b),sin(b),sin(a)*cos(b)])*w
            f=np.array([-sin(a),0,cos(a)])*w*.29
            mid=center+[0,.13*w,0]
            k=len(vs);vs.extend([center-d*.7,mid-f,center+d,mid+f,center])
            c=M[rng.choice(colors)].baseColorFactor
            for i in range(4):
                fs.extend([[k+i,k+(i+1)%4,k+4],[k+4,k+(i+1)%4,k+i]])
                cs.extend([c,c])
        m=tm.Trimesh(vertices=vs,faces=fs,process=False)
        return m,np.array(cs)
    # Wind-bent olive at the edge of the small square.
    for i,(x,y,z) in enumerate([(-3.45,0,4.35),(-3.51,.85,4.24),(-3.47,1.55,4.28),(-3.56,2.32,4.34)]):
        if i:
            for k in range(8):
                t=k*pi/4
                off=np.array([cos(t),0,sin(t)])*.086
                bar('olive',prev+off,np.array((x,y,z))+off*.93,.078-i*.009,'bark',8)
        prev=(x,y,z)
    for j,end in enumerate([(-4.8,3,4),(-3.1,3.9,4.5),(-2.05,3.64,4.35),(-3.7,4.36,3.8),(-3.35,3.2,5.67),(-4.6,4.3,5.45)]):
        p=np.array(end); mid=(p+prev)*.5+[0,-.23,0]
        bar('bough',prev,mid,.093,'bark');bar('bough',mid,end,.065,'bark')
        for k in range(7):
            tip=p+rng.normal(size=3)*[.56,.32,.43]
            bar('branch',p,tip,.024,'bark')
            for col in ['deep','leaf','sage','lime']:
                leaves,_=spray(tip,100,[.32,.16,.27],.098,[col])
                add(leaves,'olive_spray',col)
    for x,y,z,h in [(-1.59,0,2.88,.79),(-1.13,0,3.16,.40),(1.28,0,2.85,.61),(2.42,0,2.94,.86),(2.04,0,3.24,.43)]:
        profile=np.array([[0,0],[.22,0],[.24,.04],[.25,.12],[.36,.56],[.35,.69],[.26,.84],[.26,.9],[.32,.94],[.31,1],[.245,1],[.23,.89],[0,.88]])*h
        pot=tm.creation.revolve(profile,sections=32)
        pot.apply_transform(tm.transformations.rotation_matrix(-pi/2,[1,0,0]));pot.apply_translation([x,y,z])
        add(pot,'amphora','tile')
        bar('soil',(x,h*.9,z),(x,h*.92,z),.24*h,'soil',24)
        for i in range(8):
            t=i*2.4; tip=np.array([x+.33*h*cos(t),h*(1.25+.35*sin(3*t)),z+.33*h*sin(t)])
            bar('sprig',(x,.92*h,z),tip,.009,'leaf')
            for col in ['deep','sage']:
                add(spray(tip,10,.066,.10,[col])[0],'leaf',col)
            if i%2==0: add(spray(tip+[0,.09,0],14,.044,.051,['rose'])[0],'flower','pink' if i%4 else 'rose')
    for p in [(-2.8,4.9,2.86),(-2.94,4.3,2.85),(-2.7,5.14,2.84),(-1.8,5.1,2.9),(-2.85,3.73,2.84),(-2.37,4.91,2.88)]:
        for col in ['deep','leaf','rose','pink']:
            add(spray(p,145,[.24,.19,.14],.082,[col])[0],'bracts',col)
    # Limewashed neighbouring houses follow the uphill lane. Keep the central facade readable.
    for cx,cz,h,w in [(-7.45,-5,5.8,5.65),(-10,-11,8.1,5.8),(7.32,-5.5,6.65,4.6),(11,-11,8,5.9)]:
        ox=cx
        box('masonry_wing',(ox,h*.5,cz),(w,h,4.6),'plaster')
        for side in (-1,1):
            roof=tm.creation.box(extents=[w+.44,.17,2.86])
            roof.apply_transform(tm.transformations.rotation_matrix(side*.42,[1,0,0]))
            roof.apply_translation([ox,h+.43,cz+side*1.28]);add(roof,'roof','tile')
            for j in range(int(w/.19)+3):
                x=ox-w*.5-.2+j*.19
                bar('tile',(x,h+1.09,cz),(x,h-.06,cz+side*2.61),.078,'tile_hi' if j%3 else 'tile',9)
        for xx in (ox-1.2,ox+1.2):
            box('window',(xx,h-1.55,cz+2.33),(1.04,1.59,.12),'glass')
            box('strut',(xx,h-1.55,cz+2.41),(.05,1.6,.05),'wood')
            box('strut',(xx,h-1.55,cz+2.41),(1.04,.045,.05),'wood')
            for sign in (-1,1):
                box('shutter_side',(xx+sign*.79,h-1.55,cz+2.42),(.5,1.58,.11),'green')
            box('balcony',(xx,h-2.4,cz+2.55),(1.34,.13,.58),'limestone')
            box('lintel',(xx,h-.73,cz+2.44),(1.35,.18,.18),'light_stone')
    for side in (-1,1):
        for i in range(18):
            box('step_lane',(side*3.90,.077+i*.154,1.89-i*.33),(1.52,.154,.34),'limestone')
        for i in range(6):
            box('boundary_lane',(side*4.69,.28+.24*i,1.72-i*.99),(.29,.56+.47*i,.995),'plaster')
    # Parallel terraces with cypress silhouettes.
    for x,z,h,r in [(-4.1,-9,10,.94),(-5.35,-8,8,.71),(4.36,-6,8,.68),(5.32,-7,9.5,.86),(9.4,-4,10,1.05),(-10.5,-5,9,1.1),(12,-6,8,.9)]:
        bar('stem',(x,0,z),(x,h*.86,z),.133,'bark')
        for j in range(17):
            t=j/17
            loc=np.array([x+.09*sin(j*2),2.2+(h-2.2)*t,z+.14*cos(j)])
            crown=tm.creation.icosphere(subdivisions=2,radius=1)
            size=r*(1-t**1.75)
            crown.apply_scale([size,.94,size]);crown.apply_translation(loc)
            crown.vertices+=rng.normal(size=crown.vertices.shape)*[.068,.11,.068]
            add(crown,'cypress','deep')
            for col in ('deep','leaf'):
                add(spray(loc,65,[size*.61,.28,size*.56],.115,[col])[0],'needle',col)
    for j in range(48):
        t=j/47; center=np.array([-2.96+5.76*t,4.99+.13*sin(22*t),2.86])
        for col in ['deep','leaf','sage']:
            add(spray(center,18,[.13,.094,.09],.103,[col])[0],'vine',col)
        if sin(t*28)>.06:
            add(spray(center+[0,.044,.09],17,[.086,.053,.063],.065,['pink'])[0],'bloom','pink' if j%3 else 'rose')
    # The vine is rooted in the narrow planting strip beside the doorway.
    for i in range(12):
        def cane(t):return [-2.82+.085*sin(9*t),t*4.2,2.68+.07*cos(12*t)]
        bar('vine',cane(i/12),cane((i+1)/12),.04,'bark')
        for col in ('deep','sage'):
            add(spray(cane(i/12),22,[.15,.18,.096],.091,[col])[0],'vine',col)
    # Return walls frame the square. The passage to the east stays open.
    for x in (-8.7,9.4):
        box('masonry_return',(x,2.57,2),(4.8,5.14,5.43),'limestone')
        for j in range(2):
            cx=x-.97+1.94*j
            box('glass',(cx,3.75,4.75),(.85,1.38,.09),'glass')
            for side in (-1,1):
                box('shutter_side',(cx+.66*side,3.75,4.8),(.42,1.43,.13),'green')
            box('sill',(cx,3.01,4.82),(1,.15,.29),'limestone')
        box('eave',(x,5.21,2),(5.26,.22,5.91),'tile')
    # Garden beyond stair.
    for x in (3.4,4.6,-4.7,-3.8):
        for j in range(6):
            tip=np.array([x+.5*sin(j),3.65+.57*cos(j*1.8),-3.65+.28*cos(j)])
            for col in ('deep','leaf','sage'):
                add(spray(tip,85,[.3,.26,.35],.131,[col])[0],'hedge',col)
    for cx in [-2.24,1.8]:
        for j in range(5):
            tip=np.array([cx+.15*j,3.58+.055*sin(4*j),2.86])
            add(spray(tip,17,.051,.071,['leaf'])[0],'leaf','leaf')
            add(spray(tip+[0,.05,0],15,.036,.045,['rose'])[0],'petals','rose')
    # Wrought-iron handrail and turned posts
    for sign in (1,-1):
        for i in (0,4,8,12,16):
            p=np.array([sign*4.51,.154*(i+1),1.89-i*.33])
            bar('post',p,p+[0,.86,0],.023,'iron',10)
        bar('rail',(sign*4.51,1.014,1.89),(sign*4.51,3.478,-3.39),.034,'iron',12)
    # A hand-laid ring of low edging stones around the olive.
    for i in range(23):
        a=i*2*pi/23
        stone=tm.creation.box(extents=[.228,.164,.16])
        stone.apply_transform(tm.transformations.rotation_matrix(a,[0,1,0]))
        stone.apply_translation([-3.45+.86*sin(a),.08,4.35+.86*cos(a)])
        add(stone,'curb','light_stone' if i%3 else 'limestone')
    bar('garden',(-3.45,.005,4.35),(-3.45,.076,4.35),.801,'soil',32)
    for i in range(26):
        a=i*2.4
        p=np.array([-3.45+.63*sin(a),.157,4.35+.63*cos(a)])
        add(spray(p,14,.062,.092,['sage'])[0],'herbs','sage' if i%3 else 'deep')
    # Garden canopy casts broken shade into the foreground.
    for j in range(10):
        center=np.array([-4+j*.77,6.5+sin(j)*.35,10+.34*cos(j)])
        for col in ('leaf','sage'):
            add(spray(center,200,[.42,.16,.55],.161,[col])[0],'canopy',col)
