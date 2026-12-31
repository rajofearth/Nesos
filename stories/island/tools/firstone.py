"""Bake Firstone's Unity 6000.7 pine LOD2 meshes and terrain maps into private build inputs."""
import mmap, re, struct, sys
from pathlib import Path
import numpy as np
from PIL import Image
root=Path(sys.argv[1])
scene=root/'Assets/TerrainDemoScene_URP'
out=Path('src/firstone')
out.mkdir(exist_ok=True)
for f in (root/'Library/DataStore').glob('UDSData_*.bin'):
 with f.open('rb') as handle, mmap.mmap(handle.fileno(),0,access=mmap.ACCESS_READ) as data:
  for hit in re.finditer(rb'Pine_([ABD])_LOD2\x00\x02\0\0\0\0\0\0\0',data):
   letter=hit.group(1).decode()
   a=hit.start()
   n=struct.unpack_from('<I',data,a+156)[0]
   v=a+160+(n+3)//4*4
   count,channels=struct.unpack_from('<II',data,v)
   assert channels==14 and struct.unpack_from('<I',data,v+64)[0]==count*108
   verts=np.ndarray((count,27),dtype='<f4',buffer=data,offset=v+68).copy()[:,[0,1,2,3,4,5,11,12]]
   verts[:,[0,3]]*=-1
   verts[:,7]=1-verts[:,7]
   with (out/(letter+'.bin')).open('wb') as dst:
    for off in [16,64]:
     start,size=struct.unpack_from('<II',data,a+off)
     idx=np.frombuffer(data,dtype='<u2',count=size,offset=a+160+start).copy()
     ids,local=np.unique(idx,return_inverse=True)
     assert ids.max()<count and size%3==0
     dst.write(struct.pack('<II',len(ids),size))
     dst.write(verts[ids].tobytes())
     dst.write(local.astype('<u2').tobytes())
   print(letter,count)
   base=scene/f'Prefabs/Trees/Pines/Pine_{letter}/Textures'
   for name in [f'Pine_{letter}_Color','Bark_Color']:
    im=Image.open(base/(name+'.png'))
    im.thumbnail((1024,1024))
    im.save(out/((letter if name!='Bark_Color' else 'bark')+'.png'))
for key,name in dict(gravel='Pebbles_B',moss='Cliff_Mossy_E',turf='Grass_Moss_A',soil='Grass_Soil_A',heather='Heather_A',rock='Black_Sand_Rocks_B').items():
 file=next((scene/'Terrain/Textures'/name).glob('*Albedo.tif' if key=='soil' else '*BaseColor.tif'))
 im=Image.open(file).convert('RGB')
 im.thumbnail((1024,1024))
 im.save(out/(key+'.png'))

# Pack the same two perpendicular views for each near mesh, keeping one draw material.
atlas=Image.new("RGBA",(2048,1024))
for i,kind in enumerate("ABD"):
 source=Image.open(scene/f"Prefabs/Trees/Pines/Pine_{kind}/Textures/Pine_{kind}_Billboard_Color.png")
 assert source.size==(2048,2048)
 for j in range(2):
  x=j*512
  atlas.paste(source.crop((x,1024,x+256,2048)),((2*i+j)*256,0))
atlas.save(out/"distant.png")
