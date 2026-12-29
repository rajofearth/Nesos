from pathlib import Path
from tempfile import NamedTemporaryFile
import numpy as np, trimesh, math, random
from courtyard import chipped_block,courtyard,skin
from planting import bark_skin

random.seed(21)
OUT=Path(__file__).resolve().parents[3]/'assets/artlab/house/house.glb'
scene=trimesh.Scene()
def mat(name,color): return trimesh.visual.material.PBRMaterial(name=name,baseColorFactor=[*color,255],metallicFactor=0,roughnessFactor=.88)
M={n:mat(n,c) for n,c in {
'limestone':(207,174,126),'light_stone':(222,195,151),'shadow_stone':(174,139,99),'mortar':(133,111,83),'plaster':(224,201,162),'sunwash':(235,215,179),'green':(45,83,58),'green_hi':(72,111,70),'wood':(92,56,37),'wood_hi':(133,87,49),'tile':(152,77,52),'tile_hi':(174,92,62),'dark':(47,39,30),'glass':(24,49,74),'leaf':(50,91,44),'leaf_hi':(91,122,53),'flower':(222,112,91),'iron':(57,54,46)}.items()}
painted=[]
bark=[]
def add(mesh,name,material):
 if name=='painted bark':
  bark.append(mesh)
  return
 if name.startswith(('shutter_', 'door_leaf','door_vertical','door_cross','masonry_core','gable_','stone_plinth','window_box','threshold','step_','jamb','lintel','frame_','sill','paving','boundary','oak_','cut_stone_')):
  painted.append((mesh, name))
  return
 if not mesh.visual.defined:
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
for x in (-1.61,1.61):
 box('stone_plinth',(x,.18,-.05),(3.22,.36,4.95),'shadow_stone')
# Wall volume, segmented masonry reads as cut limestone rather than a blank cube
for x in (-1.57,1.57):
 for y in (1.5,4.125):
  box('masonry_core',(x,y,-.08),(3.14,2.625,4.86),'limestone')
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
 box(f'window_inner_{wi}',(cx,y,z+.10),(1.02,1.35,.05),'glass')
 for dx in (-.61,.61): box(f'jamb_{wi}_{dx}',(cx+dx,y,z+.14),(.15,1.7,.24),'light_stone')
 box(f'lintel_{wi}',(cx,y+.82,z+.14),(1.42,.2,.25),'light_stone')
 box(f'sill_{wi}',(cx,y-.83,z+.22),(1.55,.22,.38),'limestone')
 # two shutters swung outward, each framed with 5 visible vertical boards
 for sx in (-1,1):
  shx=cx+sx*.96
  box(f'shutter_panel_{wi}_{sx}',(shx,y,z+.19),(.48,1.34,.12),'green')
  for k in range(5):
   box(f'shutter_board_{wi}_{sx}_{k}',(shx-.19+k*.095,y,z+.27),(.088,1.27,.018),'green_hi' if k%2==0 else 'green')
  for yy in (y-.42,y+.42): box(f'shutter_rail_{wi}_{sx}_{yy}',(shx,yy,z+.31),(.48,.09,.07),'wood_hi')
  # forged hinge and latch
  for yy in (y-.52,y+.52): bar(f'hinge_{wi}_{sx}_{yy}',(shx-sx*.2,yy,z+.34),(shx+sx*.2,yy,z+.34),.025,'iron',6)
 # transom and timber mullion
 box(f'mullion_{wi}',(cx,y,z+.2),(.046,1.41,.08),'wood')
 for yy in (-.28,.25):
  box('sash',(cx,y+yy,z+.22),(1.08,.036,.07),'wood')
 for side in [-1,1]:
  box('window_reveal',(cx+side*.51,y,z+.18),(.056,1.42,.09),'wood')
# ground floor arched door with polygon arch surround
box('door_shadow',(0,1.6,2.45),(1.42,2.35,.2),'dark')
box('door_leaf',(0,1.53,2.58),(1.1,2.18,.12),'wood')
for i in range(5): box(f'door_vertical_plank_{i}',(-.44+i*.22,1.53,2.67),(.215,2.1,.025),'wood_hi' if i%2==0 else 'wood')
for x in (-.495,.495):
 box('oak_stile',(x,1.55,2.716),(.12,2.19,.05),'wood')
for yy in (.52,1.25,2.54): box(f'door_crossbrace_{yy}',(0,yy,2.72),(1.08,.14,.08),'wood_hi')
# Radial stone joints and chipped arrises follow the fanlight opening.
for i in range(11):
 start=math.pi*i/11+.006
 stop=math.pi*(i+1)/11-.006
 angles=np.linspace(start,stop,4)
 points=[]
 for z,radii in [(2.525,(.716,.907)),(2.650,(.721,.903))]:
  for radius in radii:
   for j,a in enumerate(angles):
    chip=.011 if (i+j)%9==0 else 0
    r=radius-chip if radius>.8 else radius+chip
    points.append([r*math.cos(a),2.765+r*math.sin(a),z])
 faces=[]
 for j in range(3):
  for a,b,c,d in [(j,j+1,j+5,j+4),(j+8,j+12,j+13,j+9),
                  (j,j+8,j+9,j+1),(j+4,j+5,j+13,j+12)]:
   faces.extend([[a,b,c],[a,c,d]])
 for a,b,c,d in [(0,4,12,8),(3,11,15,7)]:
  faces.extend([[a,b,c],[a,c,d]])
 voussoir=trimesh.Trimesh(vertices=points,faces=faces,process=False)
 voussoir.fix_normals()
 add(voussoir,f'cut_stone_arch_{i}','light_stone')
# door hardware, limestone step, drain and small iron lantern
box('threshold',(0,.33,2.58),(1.65,.18,.5),'light_stone')
bar('door_pull',(0.36,1.55,2.77),(0.36,1.55,2.83),.07,'iron')
box('lantern_backplate',(-1.05,2.2,2.51),(.22,.34,.12),'iron')
bar('lantern_arm',(-1.05,2.45,2.58),(-1.05,2.63,2.62),.035,'iron')
box('lantern_glass',(-1.05,2.45,2.72),(.19,.24,.19),'glass')
for y in (2.32,2.58):
 box('lantern_cap',(-1.05,y,2.72),(.24,.035,.24),'iron')
for dx in (-.096,.096):
 bar('lantern_corner',(-1.05+dx,2.32,2.82),(-1.05+dx,2.58,2.82),.011,'iron')
# flower pots under windows, with brackets, tapered pot mesh and succulent leaves
for wi,cx in enumerate((-1.48,1.48)):
 box(f'window_box_{wi}',(cx,3.23,2.67),(1.25,.25,.28),'tile')
 for i in range(13):
  x=cx-.55+i*.092; h=random.uniform(.25,.55)
  bar(f'geranium_stem_{wi}_{i}',(x,3.32,2.71),(x+random.uniform(-.06,.06),3.32+h,2.72),.018,'leaf',5)
  for k in range(3): leaf(f'geranium_leaf_{wi}_{i}_{k}',(x+random.uniform(-.12,.12),3.34+h*.55+random.uniform(-.08,.08),2.74),.12,'leaf_hi',k*2.1)
# stone corner stair-like plinth blocks + aged drain pipe on right return
for i in range(4): box(f'foundation_course_{i}',(-2.4+i*1.6,.16,-2.55),(1.59,.31,.35),'light_stone')
for i in range(46):
 y=.29+i*.107
 link=trimesh.creation.torus(major_radius=.048,minor_radius=.010,major_sections=16,minor_sections=6)
 link.apply_scale([.72,1.24,1])
 link.apply_transform(trimesh.transformations.rotation_matrix(math.pi*i/2,[0,1,0]))
 link.apply_translation([2.95+.018*math.sin(i*.36),y,2.54])
 add(link,'rain chain link','iron')
bar('eave collector',(2.95,5.13,2.54),(2.95,5.42,2.57),.034,'iron',10)
for j in range(5):
 x=-.44+j*.22
 for y in (.52,1.25,2.54):bar('stud',(x,y,2.765),(x,y,2.78),.018,'iron')
for y in (.78,2.22):
 box('hinge',(-.38,y,2.721),(.34,.049,.061),'iron')
box('lock',(.37,1.47,2.709),(.105,.26,.037),'iron')
for i in range(2):
 box(f'step_{i}',(0,.07+i*.14,2.95-i*.2),(1.85-i*.1,.14,.52),'limestone')
for side in (-1,1):
 heights=(.48,.60,.56,.728) if side==1 else (.55,.436,.61,.772)
 y=.4
 for i,height in enumerate(heights):
  chipped_block(add,'door_jamb',(.815*side,y+height*.5,2.53),(.213,height-.008,.23),.013,i+3)
  y+=height
bar('arched_transom',(0,2.76,2.4),(0,2.76,2.51),.72,'dark',36)
for i in range(7):
 a=math.pi*i/6
 bar(f'fan_{i}',(0,2.76,2.54),(.69*math.cos(a),2.76+.69*math.sin(a),2.54),.022,'wood_hi')
courtyard(box,bar,add,M,mat)
# Bake the stationary facade into a single draw.
merged=trimesh.util.concatenate(tuple(scene.geometry.values()))
scene=trimesh.Scene(merged)
atlas=OUT.with_name('atlas.png')
scene.add_geometry(skin(painted, atlas),geom_name='Painted surfaces')
scene.add_geometry(bark_skin(bark,atlas),geom_name='Olive bark')
with NamedTemporaryFile(dir=OUT.parent, prefix=".house-", suffix=".glb", delete=False) as staged:
 staged_path = Path(staged.name)
try:
 scene.export(staged_path,file_type='glb')
 staged_path.replace(OUT)
finally:
 staged_path.unlink(missing_ok=True)
print(f'wrote {OUT} with {len(scene.geometry)} authored meshes')
