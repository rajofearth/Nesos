"""Courtyard dressing and unwrapped game geometry for the facade study."""
from math import sin,cos,pi
import trimesh as tm
import numpy as np
from PIL import Image
from planting import blossom, olive

# Sample individual stone faces from the painted atlas, avoiding its mortar lines.
STONE_SWATCHES = [(.204,.951,.105,.019),(.489,.952,.117,.018),(.779,.954,.104,.018),
                 (.245,.449,.094,.021),(.493,.447,.093,.019),(.805,.450,.087,.019)]


def chipped_block(add, name, center, size, cut, variant=0):
    """A cut stone with softened edges and a heavier chip on one corner."""
    half = np.asarray(size)*.5
    vertices = []
    for i, corner in enumerate(np.ndindex(2,2,2)):
        sign = np.array(corner)*2-1
        edge = cut*(1.9 if i == variant % 8 else .75+.09*((i+variant)%4))
        inset = np.minimum(edge, half*.46)
        for axis in range(3):
            v = half-inset
            v[axis] = half[axis]
            vertices.append(sign*v)
    mesh = tm.convex.convex_hull(np.asarray(vertices)+center)
    add(mesh, f"cut_stone_{name}_{variant}", "limestone")


def skin(items,path):
    verts=[]; faces=[]; coords=[]
    for mesh,name in items:
        bounds = mesh.bounds
        for tri,n in zip(mesh.triangles,mesh.face_normals):
            axis=np.argmax(abs(n))
            uv=tri[:,[[2,1],[0,2],[0,1]][axis]].copy()
            u,v=uv.T
            ox=oy=0
            if name.startswith("cut_stone_"):
                axes = [[2,1],[0,2],[0,1]][axis]
                span = bounds[1,axes]-bounds[0,axes]
                local = (uv-.5*(bounds[0,axes]+bounds[1,axes]))/span
                su,sv,du,dv = STONE_SWATCHES[int(name.rsplit("_",1)[1])%len(STONE_SWATCHES)]
                # Fit the face into the swatch without stretching the stone grain.
                scale = min(2*du/span[0], 2*dv/span[1])
                uv = np.column_stack((su+local[:,0]*span[0]*scale, sv+local[:,1]*span[1]*scale))
            elif name.startswith('paving'):
                oy=1
                u[:]=u/1.92-round(u.mean()/1.92)+.5
                v[:]=v/1.92-round(v.mean()/1.92)+.5
            elif name=='masonry_core' and axis==2:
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
            uv=.012+.976*np.abs((uv+1)%2-1)
            uv[:,0]=(uv[:,0]+ox)*.5
            uv[:,1]=(uv[:,1]+1-oy)*.5
            i=len(verts);verts.extend(tri);faces.append([i,i+1,i+2]);coords.extend(uv)
    m=tm.Trimesh(vertices=verts,faces=faces,process=False)
    tex=tm.visual.material.PBRMaterial(baseColorTexture=Image.open(path),metallicFactor=0.,roughnessFactor=.92)
    m.visual=tm.visual.texture.TextureVisuals(uv=np.array(coords),material=tex)
    return m

def courtyard(box,bar,add,M,mat):
    for x in range(-6,7):
        for z in range(-3,9):
            box(f'paving{x}_{z}',(x*1.92,-.041,z*1.92),(1.92,.08,1.92),'limestone')
    # A tagged distant canvas, lit in the fragment shader, behind the street.
    M['sky']=mat('sky',(116,172,227))
    box('sky',(0,13,-40),(180,72,.1),'sky')
    for x in [-6.5,6.5]:
        box('boundary',(x,.42,-.5),(3.15,.84,4.6),'limestone')
    M.update({k:mat(k,c) for k,c in [('rose',(183,33,75)),('pink',(248,78,115)),('bark',(95,78,60)),('olive_mid',(63,83,48)),('olive_silver',(123,137,103)),('petal_high',(221,103,125)),('petal_mid',(194,54,84)),('sage',(100,119,68)),('deep',(29,62,29)),('lime',(146,151,47)),('soil',(45,29,21))]})
    rng=np.random.default_rng(15)
    def spray(p,count,r,width):
        vs=[];fs=[]
        for j in range(count):
            offset = rng.normal(size=3)
            offset /= max(1, np.linalg.norm(offset) / 1.6)
            center=p+offset*r
            a=rng.uniform(0,2*pi); b=rng.uniform(-.9,1.25)
            w=width*rng.uniform(.45,1.14)
            d=np.array([cos(a)*cos(b),sin(b),sin(a)*cos(b)])*w
            f=np.array([-sin(a),0,cos(a)])*w*.29
            mid=center+[0,.13*w,0]
            k=len(vs);vs.extend([center-d*.7,mid-f,center+d,mid+f,center])
            for i in range(4):
                fs.extend([[k+i,k+(i+1)%4,k+4],[k+4,k+(i+1)%4,k+i]])
        return tm.Trimesh(vertices=vs,faces=fs,process=False)
    olive(add, spray)
    for x,y,z,h in [(-1.59,0,2.88,.79),(-1.13,0,3.16,.40),(1.28,0,2.85,.61),(2.42,0,2.94,.86),(2.04,0,3.24,.43)]:
        profile = np.array([[0,0],[.20,0],[.228,.023],[.234,.080],
            [.255,.14],[.290,.29],[.331,.48],[.337,.60],[.329,.70],
            [.300,.79],[.271,.85],[.269,.895],[.284,.922],[.307,.935],
            [.310,.963],[.301,.989],[.272,.995],[.250,.978],[.243,.901],[0,.88]])*h
        pot=tm.creation.revolve(profile,sections=48)
        pot.apply_transform(tm.transformations.rotation_matrix(-pi/2,[1,0,0]))
        pot.vertices[:,0] *= 1.02
        height=pot.vertices[:,1]/h
        angle=np.arctan2(pot.vertices[:,2],pot.vertices[:,0])
        base=np.array([163,89,61])
        shade=np.interp(height,[0,.06,.22,.50,.82,.94,1],[-26,-18,-6,5,1,-4,8])
        shade+=3.0*np.sin(94*height+2*angle)+2.4*np.sin(5*angle+23*height)
        pot.visual.vertex_colors=np.column_stack((base+shade[:,None],np.full(len(height),255))).astype(np.uint8)
        pot.apply_translation([x,y,z])
        add(pot,"wheel-thrown pot","tile")
        bar('soil',(x,h*.891,z),(x,h*.906,z),.244*h,'soil',32)
        for i, (radius, elevation) in enumerate([
            (.43,1.19),(.30,1.38),(.50,1.12),(.29,1.51),(.45,1.27),
            (.35,1.45),(.47,1.13),(.25,1.59),(.39,1.34),(.44,1.19)
        ]):
            t=i*2.4
            start=np.array([x,.90*h,z])
            tip=start+h*np.array([radius*cos(t),elevation-.9,radius*sin(t)])
            joint=start*.53+tip*.47+[0,.09*h,0]
            bar('sprig',start,joint,.009*h,'leaf')
            bar('sprig',joint,tip,.006*h,'leaf')
            for center in (joint, joint*.40+tip*.60):
                for col in ('olive_mid','sage'):
                    add(spray(center,8,.052*h,.12*h),'geranium leaf',col)
            if i in (0,1,3,4,5,7,8):
                for dx,dy,dz in ((0,0,0),(-.064,-.035,.033),(.062,-.025,.023),(.024,-.047,.057)):
                    center=tip+h*np.array([dx,dy,dz])
                    bar('flower stem',joint*.36+tip*.64,center,.003*h,'leaf',5)
                    blossom(center,(.22*cos(t),.35+.10*sin(t),.8),.066*h,t,add,
                            ('rose','petal_mid','petal_high'))
    # Houses sit on the grade of each lane, with a landing and a side entry.
    for cx,cz,base,h,w in [(-7.45,-5,.65,5.8,5.65),(-10,-11,2.74,8.1,5.8),
                            (7.32,-5.5,.64,6.65,4.6),(11,-11,2.74,8,5.9)]:
        facade = cz+2.3
        inner = cx-np.sign(cx)*w*.5
        box('boundary_wing_footing',(cx,base*.5,cz),(w+.08,base,4.66),'limestone')
        box('masonry_wing',(cx,(h+base)*.5,cz),(w,h-base,4.6),'plaster')
        pitch = .40
        for side in (-1,1):
            gable = tm.Trimesh(vertices=[[inner,h,cz-2.3],[inner,h,cz+2.3],[inner,h+1.04,cz]],
                              faces=[[0,1,2],[2,1,0]],process=False)
            if side == -1:
                add(gable,'gable_wing','plaster')
                outer_gable = gable.copy()
                outer_gable.apply_translation([np.sign(cx)*w,0,0])
                add(outer_gable,'gable_wing','plaster')
            roof=tm.creation.box(extents=[w+.44,.16,2.83])
            roof.apply_transform(tm.transformations.rotation_matrix(side*pitch,[1,0,0]))
            roof.apply_translation([cx,h+.49,cz+side*1.29]);add(roof,'roof','tile')
            for j in range(int(w/.19)+3):
                x=cx-w*.5-.2+j*.19
                bar('tile',(x,h+1.11,cz),(x,h+.025,cz+side*2.61),.077,
                    'tile_hi' if j%5 in (0,1) else 'tile',10)
        for j, xx in enumerate((cx-1.2,cx+1.2)):
            wy=h-1.54-(.14 if j else 0)
            box('casement backing',(xx,wy,facade+.033),(1.13,1.61,.08),'dark')
            box('window',(xx,wy,facade+.082),(.96,1.45,.052),'glass')
            box('strut',(xx,wy,facade+.132),(.055,1.5,.064),'wood')
            box('strut',(xx,wy-.14,facade+.132),(1.02,.055,.064),'wood')
            for sign in (-1,1):
                box('shutter_side',(xx+sign*.88,wy,facade+.12),(.48,1.5,.12),'green')
                for offset in (-.46,.43):
                    box('shutter strap',(xx+sign*.88,wy+offset,facade+.193),(.44,.041,.04),'iron')
                chipped_block(add,'window_jamb',(xx+sign*.56,wy,facade+.14),(.13,1.57,.27),.009,j+sign)
            chipped_block(add,'window_sill',(xx,wy-.82,facade+.24),(1.34,.17,.51),.017,j+2)
            chipped_block(add,'window_head',(xx,wy+.82,facade+.15),(1.37,.18,.30),.019,j+3)
        # Stonework exposed at the base where splashback wears the lime finish.
        for row in range(3):
            for j in range(6):
                xx=cx-w/2+w/6*(j+.5)
                height=.27-.04*(row==2)*(j%3)
                chipped_block(add,'plinth',(xx,base+.134+row*.254,facade+.044),
                              (w/6-.012,height,.12),.019,row+2*j)
        side = int(np.sign(cx))
        entry_y = 2.76 if cz > -8 else base
        entry_z = cz+.29
        box('side entry shadow',(inner-side*.044,entry_y+1.03,entry_z),(.094,2.12,1.04),'dark')
        for j in range(5):
            box('entry board',(inner-side*.102,entry_y+1.01,entry_z-.40+j*.2),
                (.055,1.99,.194),'green_hi' if j in (0,3) else 'green')
        for edge in (-1,1):
            chipped_block(add,'entry_jamb',(inner-side*.09,entry_y+1.05,entry_z+edge*.58),
                          (.25,2.1,.17),.014,edge)
        chipped_block(add,'entry_head',(inner-side*.10,entry_y+2.17,entry_z),(.29,.22,1.37),.024,4)

    for side in (-1,1):
        sx = side*3.90
        for i in range(18):
            top=.154*(i+1)
            z=1.89-i*.33
            box('boundary_step_fill',(sx,(top-.055)*.5,z),(1.49,top-.055,.332),'limestone')
            split = (-.26,.19,.33,-.05,-.36,.10)[i%6]
            ends = [-.76,split,.76]
            for j,(left,right) in enumerate(zip(ends, ends[1:])):
                chipped_block(add,'tread',(sx+(left+right)*.5,top-.05,z+.012),
                              (right-left-.007,.10,.356),.012+(i%3)*.003,2*i+j)
        # Paved upper landing wraps around the side door and carries on uphill.
        for cx,cz,w,d,y in [(side*4.08,-5.0,1.91,2.98,2.772),
                            (side*4.42,-8.27,2.25,3.57,2.772),
                            (side*5.09,-11.2,2.60,2.3,2.772)]:
            box('boundary_landing',(cx,y*.5,cz),(w,y,d),'limestone')
            box('paving_landing',(cx,y+.002,cz),(w,.012,d),'limestone')
        for i in range(6):
            z=1.72-i*.99
            height=.32+.463*i
            box('boundary_lane',(side*4.80,height*.5,z),(.29,height,.997),'limestone')
            chipped_block(add,'coping',(side*4.80,height+.046,z),(.375,.105,.981),.024,i)
    # A house across the next terrace closes the sightline beyond the open landing.
    box('boundary_upper_terrace',(1.8,1.39,-13.45),(8.6,2.78,2.2),'limestone')
    for y in (3.99,6.415):
        box('masonry_core',(3.4,y,-15.72),(3.14,2.425,3.1),'limestone')
    for side in (-1,1):
        z = -15.72+side*.82
        roof = tm.creation.box(extents=[3.5,.15,2.0])
        roof.apply_transform(tm.transformations.rotation_matrix(side*.43,[1,0,0]))
        roof.apply_translation([3.40,7.92,z])
        add(roof,'upper terrace roof','tile')
        for j in range(18):
            xx=1.79+j*.19
            bar('upper terrace tile',(xx,8.37,-15.72),(xx,7.57,z+side*.88),
                .069,'tile_hi' if j%4 else 'tile',9)
    box('casement backing',(4.01,6.14,-14.13),(.8,1.19,.13),'dark')
    box('shutter_side',(4.01,6.14,-14.04),(.66,1.05,.13),'green')
    chipped_block(add,'upper_sill',(4.01,5.50,-14.01),(.92,.14,.3),.015,4)
    # Deep cypress volumes break into small sprays along the margins.
    for x,z,h,r in [(-4.1,-9,10,.94),(-5.35,-8,8,.71),(5.32,-8,9.5,.86),
                    (9.4,-4,10,1.05),(-10.5,-5,9,1.1),(12,-6,8,.9)]:
        bar('stem',(x,0,z),(x,h*.95,z),.112,'bark')
        for j in range(13):
            t=j/13
            y=2.28+(h-2.28)*t
            size=r*(1-t**1.72)
            loc=np.array([x+.095*sin(j*.72),y,z+.13*cos(j*.63)])
            for k in range(6):
                a=k*pi/3+j*.85
                off=np.array([cos(a)*size*.48,.17*sin(a*2),sin(a)*size*.45])
                pad=loc+off
                core=tm.creation.icosphere(subdivisions=1)
                core.apply_scale([size*.49,.43,size*.45])
                core.apply_translation(pad)
                add(core,'cypress interior','deep')
                for col,count in [('deep',33),('olive_mid',44),('leaf',28)]:
                    add(spray(pad,count,[size*.47,.43,size*.44],.118),'cypress sprays',col)
    # The climber follows a single rooted cane, with discrete flowering spur clusters.
    cane=[(-2.82,.01,2.69),(-2.77,.63,2.74),(-2.86,1.29,2.69),(-2.91,2.02,2.74),
          (-2.83,2.79,2.76),(-2.73,3.54,2.78),(-2.92,4.19,2.83),(-2.77,4.78,2.84),
          (-2.25,4.99,2.82),(-1.50,5.08,2.81),(-.73,4.96,2.85),(.08,5.04,2.83),
          (.88,4.97,2.80),(1.52,5.14,2.81),(2.28,5.07,2.82),(2.77,4.97,2.78)]
    sprays=[
        ((-.08,.04,.07),(.13,.25,.10)),((.12,.08,.07),(.16,.24,.11)),
        ((-.16,.17,.08),(.21,.28,.12)),((.17,.20,.06),(.22,.34,.11)),
        ((-.15,.09,.11),(.30,.33,.18)),((.12,.01,.09),(.29,.26,.19)),
        ((-.14,.16,.11),(.33,.29,.18)),((.10,.04,.10),(.34,.18,.16)),
        ((-.09,-.03,.09),(.30,.19,.12)),((.07,.04,.11),(.26,.15,.11)),
        ((.17,-.04,.12),(.38,.20,.16)),((.03,.03,.09),(.25,.13,.15)),
        ((.15,.01,.11),(.32,.19,.15)),((.18,-.09,.06),(.23,.13,.12)),
        ((.04,-.16,.04),(.13,.13,.10)),
    ]
    for i,(a,b) in enumerate(zip(cane,cane[1:])):
        bar('vine cane',a,b,.034-.00135*i,'bark',8)
        offset,radius=sprays[i]
        node=np.array(a)*.39+np.array(b)*.61
        tip=node+np.array(offset)
        bar('vine spur',node,tip,.009,'bark',6)
        for col in ('deep','olive_mid','sage'):
            add(spray(tip,33+3*i,radius,.103),'vine leaves',col)
        if i in (3,4,5,6,7,8,11,12,14):
            for k,(dx,dy,dz) in enumerate(((-.13,-.08,.10),(.07,.12,.11),(.16,-.07,.085),
                                           (-.03,-.19,.13),(.26,.03,.05))):
                cluster=tip+[dx,dy,dz]
                bar('flowering shoot',node,cluster,.005,'olive_mid',5)
                for col in ('rose','petal_mid','petal_high'):
                    add(spray(cluster,19,[.105,.078,.088],.069),'bougainvillea bracts',col)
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
    # Fit a rough masonry bench into the left return at courtyard grade.
    for j in range(4):
        chipped_block(add,'bench_foot',(-6.12,.192,3.56+j*.36),(.51,.384,.35),.03,j)
    for j in range(2):
        chipped_block(add,'bench_slab',(-6.08,.43,3.72+j*.73),(.61,.16,.73),.03,j+2)
    # Garden beyond stair.
    for x in (5.15, -5.4):
        for j in range(6):
            tip=np.array([x+.5*sin(j),3.18+.31*cos(j*1.8),-6.85+.28*cos(j)])
            for col in ('deep','leaf','sage'):
                add(spray(tip,85,[.3,.26,.35],.131),'hedge',col)
    for cx in [-2.24,1.8]:
        for j in range(5):
            tip=np.array([cx+.15*j,3.58+.055*sin(4*j),2.86])
            add(spray(tip,17,.051,.071),'leaf','leaf')
            add(spray(tip+[0,.05,0],15,.036,.045),'petals','rose')
    # Wrought-iron handrail and turned posts
    for sign in (1,-1):
        for i in (0,4,8,12,16):
            p=np.array([sign*4.51,.154*(i+1),1.89-i*.33])
            bar('post',p,p+[0,.86,0],.023,'iron',4)
            bar('post shoe',p,p+[0,.039,0],.041,'iron',8)
        bar('rail',(sign*4.51,1.014,1.89),(sign*4.51,3.478,-3.39),.034,'iron',12)
    # A hand-laid ring of low edging stones around the olive.
    for i in range(23):
        a=i*2*pi/23
        center=np.array([-3.45+.86*sin(a),.074,4.35+.86*cos(a)])
        def rotate_curb(mesh, name, material):
            mesh.apply_translation(-center)
            mesh.apply_transform(tm.transformations.rotation_matrix(a,[0,1,0]))
            mesh.apply_translation(center)
            add(mesh,name,material)
        chipped_block(rotate_curb,'garden_edging',center,(.225,.15+.015*cos(3*a),.176),.021,i)
    bar('garden',(-3.45,.005,4.35),(-3.45,.076,4.35),.801,'soil',32)
    for i in range(26):
        a=i*2.4
        p=np.array([-3.45+.63*sin(a),.157,4.35+.63*cos(a)])
        add(spray(p,14,.062,.092),'herbs','sage' if i%3 else 'deep')
