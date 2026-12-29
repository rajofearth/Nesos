from pathlib import Path
import numpy as np, trimesh, math, random
random.seed(21)
OUT=Path(__file__).resolve().parents[3]/'assets/artlab/house/house.glb'
scene=trimesh.Scene()
def mat(name,color): return trimesh.visual.material.PBRMaterial(name=name,baseColorFactor=[*color,255],metallicFactor=0,roughnessFactor=.88)
M={n:mat(n,c) for n,c in {
'limestone':(207,174,126),'light_stone':(222,195,151),'shadow_stone':(174,139,99),'mortar':(133,111,83),'plaster':(224,201,162),'sunwash':(235,215,179),'green':(45,83,58),'green_hi':(72,111,70),'wood':(92,56,37),'wood_hi':(133,87,49),'tile':(154,72,43),'tile_hi':(187,96,57),'dark':(47,39,30),'glass':(51,86,82),'leaf':(50,91,44),'leaf_hi':(91,122,53),'flower':(222,112,91),'iron':(57,54,46)}.items()}
def add(mesh,name,material):
 mesh.visual=trimesh.visual.ColorVisuals(mesh,face_colors=np.tile(M[material].baseColorFactor,(len(mesh.faces),1)))
 scene.add_geometry(mesh,geom_name=name,node_name=name)
def box(name,loc,scale,material,bevel=0):
 m=trimesh.creation.box(extents=scale); m.apply_translation(loc)
 if bevel:
  # keep crisp architecture, rounded decorative stone corners only
  pass
 add(m,name,material)
def bar(name,a,b,r,material,sections=7):
 a=np.array(a,float); b=np.array(b,float); d=b-a; length=np.linalg.norm(d)
 m=trimesh.creation.cylinder(radius=r,height=length,sections=sections)
 m.apply_transform(trimesh.geometry.align_vectors([0,0,1],d)); m.apply_translation((a+b)/2); add(m,name,material)
def leaf(name,p,s,material,ang=0):
 m=trimesh.creation.icosphere(subdivisions=1,radius=1); m.apply_scale([s*.65,s*.22,s*.12]); m.apply_transform(trimesh.transformations.rotation_matrix(ang,[0,0,1])); m.apply_translation(p); add(m,name,material)
# footprint 6.4 x 4.8, facade +Z, ground y=0. Lower dressed stone and upper limewash.
box('stone_plinth',(0,.28,-.05),(6.45,.56,4.95),'shadow_stone')
# Wall volume, segmented masonry reads as cut limestone rather than a blank cube
box('masonry_core',(0,2.88,-.08),(6.2,5.25,4.7),'limestone')
# front coursed, varied hand-cut ashlar blocks
for row in range(9):
 y=.58+row*.56; x=-3.0
 while x<2.96:
  w=min(3.02-x,random.uniform(.56,1.08)); h=random.uniform(.526,.55)
  if row>=4: break
  box(f'front_ashlar_{row}_{x:.1f}',(x+w/2,y,-.08+2.39),(w-.014,h,.12),random.choice(['limestone','light_stone','shadow_stone']))
  x+=w
# upper plaster face and warm corner quoins
box('upper_limewash',(0,3.16,2.335),(6.14,2.65,.12),'plaster')
for side in (-1,1):
 for row in range(10):
  box(f'corner_quoin_{side}_{row}',(side*3.02,.42+row*.48,2.39),(.23,.448,.16),random.choice(['light_stone','limestone']))
# side returns, courses
for side in (-1,1):
 for row in range(8):
  for j in range(4): box(f'return_{side}_{row}_{j}',(side*3.12,.62+row*.51,-2.02+j*1.3),(.12,.49,1.24),random.choice(['limestone','light_stone','shadow_stone']))
# low pitched gabled roof, handmade rafters and tile rows, ridge along X. roof planes to eaves
# Side gables and continuous pitched roof
for side in (-1,1):
 x=side*3.1
 g=trimesh.Trimesh(vertices=[[x,5.45,-2.43],[x,5.45,2.27],[x,7.04,0]],faces=[[0,1,2],[2,1,0]],process=False)
 add(g,f'gable_{side}','plaster')
 pitch=math.atan2(1.61,2.69)
 def pitched(m,x,y,z):
  m.apply_transform(trimesh.transformations.rotation_matrix(side*pitch,[1,0,0]))
  m.apply_translation([x,y,z])
 pitched_base=trimesh.creation.box(extents=[6.82,.13,3.14])
 pitched(pitched_base,0,6.245,side*1.345)
 add(pitched_base,f'eaves_{side}','wood')
 for row in range(9):
  t=(row+.5)/9
  for col in range(34):
   x=-3.3+col*.2
   z=side*(2.69*t)
   y=7.145-1.61*t+random.uniform(-.009,.009)
   tile=trimesh.creation.box(extents=[.199,.065,.37])
   pitched(tile,x,y,z)
   add(tile,f'pan_{side}_{row}_{col}',random.choice(['tile','tile_hi']))
   cap=trimesh.creation.cylinder(radius=.062,height=.374,sections=12)
   pitched(cap,x-.10,y+.03,z)
   add(cap,f'roll_{side}_{row}_{col}',random.choice(['tile','tile_hi']))
for i in range(17):
 bar(f'ridge_{i}',(-3.4+i*.4,7.18,0),(-3+i*.4,7.18,0),.134,'tile_hi',14)
box('chimney',(-2.05,6.94,-.58),(.55,2,.5),'plaster')
box('chimney_cap',(-2.05,7.97,-.58),(.68,.16,.62),'tile')
# thick limestone window reveals / lintels and sills, two upper paired shutter windows
for wi,cx in enumerate((-1.48,1.48)):
 y=4.22; z=2.46
 # recessed dark opening and warm trim
 box(f'window_recess_{wi}',(cx,y,z),(1.25,1.55,.17),'dark')
 box(f'window_inner_{wi}',(cx,y,z+.10),(.92,1.25,.05),'glass')
 for dx in (-.61,.61): box(f'jamb_{wi}_{dx}',(cx+dx,y,z+.14),(.15,1.7,.24),'light_stone')
 box(f'lintel_{wi}',(cx,y+.82,z+.14),(1.42,.2,.25),'light_stone')
 box(f'sill_{wi}',(cx,y-.83,z+.22),(1.55,.22,.38),'limestone')
 # two shutters swung outward, each framed with 5 visible vertical boards
 for sx in (-1,1):
  shx=cx+sx*.96
  box(f'shutter_panel_{wi}_{sx}',(shx,y,z+.19),(.48,1.34,.12),'green')
  for k in range(5):
   box(f'shutter_board_{wi}_{sx}_{k}',(shx-.19+k*.095,y,z+.27),(.055,1.27,.045),'green_hi' if k%2==0 else 'green')
  for yy in (y-.42,y+.42): box(f'shutter_rail_{wi}_{sx}_{yy}',(shx,yy,z+.31),(.48,.09,.07),'wood_hi')
  # forged hinge and latch
  for yy in (y-.52,y+.52): bar(f'hinge_{wi}_{sx}_{yy}',(shx-sx*.2,yy,z+.34),(shx+sx*.2,yy,z+.34),.025,'iron',6)
 # transom and timber mullion
 box(f'mullion_{wi}',(cx,y,z+.2),(.065,1.24,.09),'wood_hi')
# ground floor arched door with polygon arch surround
box('door_shadow',(0,1.6,2.45),(1.42,2.35,.2),'dark')
box('door_leaf',(0,1.53,2.58),(1.1,2.18,.12),'wood')
for i in range(5): box(f'door_vertical_plank_{i}',(-.44+i*.22,1.53,2.67),(.212,2.1,.055),'wood_hi' if i%2==0 else 'wood')
for yy in (.68,2.34): box(f'door_crossbrace_{yy}',(0,yy,2.72),(1.08,.14,.08),'wood_hi')
# carved arch ring made of voussoir blocks following semi-circle
for i in range(11):
 ang=math.pi*i/10
 x=.82*math.cos(ang); y=2.77+.82*math.sin(ang)
 b=trimesh.creation.box(extents=[.28,.28,.27]); b.apply_transform(trimesh.transformations.rotation_matrix(ang,[0,0,1])); b.apply_translation([x,y,2.45]); add(b,f'arched_voussoir_{i}','light_stone')
# door hardware, limestone step, drain and small iron lantern
box('threshold',(0,.33,2.58),(1.65,.18,.5),'light_stone')
bar('door_pull',(0.36,1.55,2.77),(0.36,1.55,2.83),.07,'iron')
box('lantern_backplate',(-1.05,2.2,2.51),(.22,.34,.12),'iron')
bar('lantern_arm',(-1.05,2.45,2.58),(-1.05,2.63,2.62),.035,'iron')
box('lantern_glass',(-1.05,2.45,2.66),(.19,.24,.19),'tile_hi')
# vine trellis across upper lintels and down left facade; woody trained stems
pts=[(-2.9,2.8,2.52),(-2.75,3.35,2.54),(-2.84,3.9,2.55),(-2.55,4.35,2.55),(-2.0,4.52,2.55),(-1.42,4.48,2.55),(-.85,4.54,2.55),(-.25,4.48,2.55),(.35,4.57,2.55),(.92,4.45,2.55),(1.5,4.5,2.55),(2.1,4.42,2.55),(2.75,4.5,2.55),(2.84,4.0,2.55)]
for i in range(len(pts)-1): bar(f'vine_cane_{i}',pts[i],pts[i+1],.035,'wood_hi',6)
# thinner tendrils, heart shaped stylized paired leaves with varied size and rotations
for i in range(190):
 t=i/189; x=-2.85+5.7*t; y=5.02+.19*math.sin(t*23)+random.uniform(-.1,.1)
 leaf(f'vine_leaf_{i}',(x,y,2.82),random.uniform(.15,.31),random.choice(['leaf','leaf_hi']),random.uniform(-math.pi,math.pi))
 if i%6==0:
  # small terracotta flower clusters
  for j in range(3): leaf(f'bougainvillea_{i}_{j}',(x+random.uniform(-.07,.07),y+random.uniform(-.08,.08),2.88),.15,'flower',j*2.1)
# flower pots under windows, with brackets, tapered pot mesh and succulent leaves
for wi,cx in enumerate((-1.48,1.48)):
 box(f'window_box_{wi}',(cx,3.23,2.67),(1.25,.25,.28),'tile')
 for i in range(13):
  x=cx-.55+i*.092; h=random.uniform(.25,.55)
  bar(f'geranium_stem_{wi}_{i}',(x,3.32,2.71),(x+random.uniform(-.06,.06),3.32+h,2.72),.018,'leaf',5)
  for k in range(3): leaf(f'geranium_leaf_{wi}_{i}_{k}',(x+random.uniform(-.12,.12),3.34+h*.55+random.uniform(-.08,.08),2.74),.12,'leaf_hi',k*2.1)
# stone corner stair-like plinth blocks + aged drain pipe on right return
for i in range(4): box(f'foundation_course_{i}',(-2.4+i*1.6,.16,-2.55),(1.59,.31,.35),'light_stone')
bar('rain_chain',(2.93,5.25,2.44),(2.93,.48,2.44),.035,'iron')
for i in range(12):
 y=.7+i*.39; m=trimesh.creation.torus(major_radius=.075,minor_radius=.018,major_sections=8,minor_sections=5); m.apply_translation([2.93,y,2.44]); add(m,f'rain_chain_link_{i}','iron')
for i in range(2):
 box(f'step_{i}',(0,.07+i*.14,2.95-i*.2),(1.85-i*.1,.14,.52),'limestone')
for side in [-1,1]:
 box(f'frame_{side}',(.805*side,1.58,2.49),(.21,2.36,.27),'light_stone')
bar('arched_transom',(0,2.76,2.4),(0,2.76,2.51),.72,'dark',36)
for i in range(7):
 a=math.pi*i/6
 bar(f'fan_{i}',(0,2.76,2.54),(.69*math.cos(a),2.76+.69*math.sin(a),2.54),.022,'wood_hi')
# A cascade of bougainvillea at the sunny edge, tied to the downpipe.
for k,(cx,cy,r) in enumerate([(-2.78,4.86,.56),(-2.96,4.3,.41),(-2.88,3.85,.38),(-2.92,3.5,.27),(-2.83,3.2,.2),(-2.32,5.05,.34),(-1.86,5.09,.31),(.61,5.03,.3)]):
 for j in range(52):
  a=2.4*j; d=r*math.sqrt(j/52)
  x,y=cx+d*math.cos(a),cy+d*math.sin(a)
  z=2.72+.38*(r-d)+random.uniform(-.06,.06)
  leaf(f'canopy_{k}_{j}',(x,y,z),random.uniform(.13,.24),random.choice(['leaf','leaf_hi']),a)
  if j%3==0:
   for l in range(3):
    leaf(f'petal_{k}_{j}_{l}',(x+.04*math.cos(l*2),y+.04*math.sin(l*2),z+.075),.085,'flower',l*2)
# Bake the stationary facade into a single draw.
merged=trimesh.util.concatenate(tuple(scene.geometry.values()))
scene=trimesh.Scene(merged)
scene.export(OUT,file_type='glb')
print(f'wrote {OUT} with {len(scene.geometry)} authored meshes')
