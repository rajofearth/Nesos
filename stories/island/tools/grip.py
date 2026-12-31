from pathlib import Path
import numpy as np, json,struct,io,trimesh
from PIL import Image
from scipy.spatial.transform import Rotation
for model in Path('assets').glob('*Adult*.glb'):
 b=model.read_bytes()
 offset=28+struct.unpack_from('<I',b,12)[0]
 d=json.loads(b[20:offset-8])
 def read(i):
    a=d['accessors'][i];v=d['bufferViews'][a['bufferView']]
    return np.frombuffer(b,dtype={5126:'f',5123:'H',5121:'B',5125:'I'}[a['componentType']],offset=offset+v.get('byteOffset',0)+a.get('byteOffset',0),count=a['count']*{'VEC3':3,'VEC2':2,'VEC4':4,'MAT4':16,'SCALAR':1}[a['type']]).reshape(a['count'],-1)
 s=d['skins'][0]; inv=read(s['inverseBindMatrices']).reshape(-1,4,4).transpose(0,2,1)
 names=[d['nodes'][i]['name'] for i in s['joints']]
 wrist=names.index('Bip01 R Hand')
 matrix=np.tile(inv[wrist],(len(names),1,1))
 for finger in range(5):
    world=np.eye(4)
    for k,angle in enumerate(([0.65,0.52,0.67] if finger==0 else [1.05,1.34,0.84])):
        j=names.index('Bip01 R Finger'+str(finger)+(str(k) if k else ''))
        local=np.eye(4)
        local[:3,3]=d['nodes'][s['joints'][j]]['translation']
        local[:3,:3]=Rotation.from_euler('z',angle).as_matrix()
        world=world@local
        matrix[j]=world@inv[j]
 prim=next(p for p in d['meshes'][0]['primitives'] if 'body' in d['materials'][p['material']]['name'].lower())
 a=prim['attributes'];pos=read(a['POSITION']);j=read(a['JOINTS_0']);w=read(a['WEIGHTS_0'])
 skin=(matrix[j]*w[:,:,None,None]).sum(axis=1)
 xyz=(skin@np.c_[pos,np.ones(len(pos))][:,:,None])[:,:3,0]
 good=np.array([name.startswith('Bip01 R Finger') or name in ['Bip01 R Hand','Bip01 R Forearm'] for name in names])[j]
 faces=read(prim['indices']).reshape(-1,3)
 faces=faces[((good*w).sum(1)>0.38)[faces].all(1)]
 ids,tri=np.unique(faces,return_inverse=True)
 xyz=xyz[ids]
 print(model,len(faces),xyz.min(0),xyz.max(0))
 # Palm space in centimetres. Index and little fingers wrap opposite ends of the barrel.
 xyz=(xyz-[8.2,3.45,0.])*0.01
 xyz=xyz[:,[1,0,2]]*[1,1,-1]
 tex=d['materials'][prim['material']]['pbrMetallicRoughness']['baseColorTexture']['index']
 v=d['bufferViews'][d['images'][d['textures'][tex]['source']]['bufferView']]
 start=offset+v['byteOffset']
 img=Image.open(io.BytesIO(b[start:start+v['byteLength']])).convert('RGB')
 img.thumbnail((1024,1024))
 uv=read(a['TEXCOORD_0'])[ids].copy();uv[:,1]=1-uv[:,1]
 mat=trimesh.visual.material.PBRMaterial(baseColorTexture=img,metallicFactor=0.,roughnessFactor=.86,emissiveFactor=[.032,.017,.009],doubleSided=True)
 mesh=trimesh.Trimesh(vertices=xyz,faces=tri.reshape(-1,3),visual=trimesh.visual.TextureVisuals(uv=uv,material=mat),process=False)
 mesh.export('assets/grip'+model.stem[-2:]+'.glb')
