"""CPU prototype: alpha-tested surface voxels and orthographic z-buffer views."""
from pathlib import Path
import numpy as np
from PIL import Image
import struct,time
root=Path("src/firstone")
for tree in "ABD":
 with (root/(tree+".bin")).open("rb") as f:
  parts=[]
  for name in ["bark",tree]:
   n,m=struct.unpack("<II",f.read(8))
   v=np.frombuffer(f.read(n*32),"<f4").reshape(-1,8)
   tri=np.frombuffer(f.read(m*2),"<u2").reshape(-1,3)
   tex=np.asarray(Image.open(root/(name+".png")).convert("RGBA"))
   parts.append((v[tri],tex))
 for res in [32,64,128]:
  start=time.perf_counter()
  scale=res/np.ptp(np.vstack([t.reshape(-1,8) for t,_ in parts])[:,1])
  pts=[]
  for triangles,tex in parts:
   for a,b,c in triangles:
    k=max(1,int(np.ceil(scale*max(np.linalg.norm(a[:3]-b[:3]),np.linalg.norm(a[:3]-c[:3]))*2)))
    i,j=np.triu_indices(k+1)
    s=a+(b-a)*i[:,None]/k+(c-a)*(k-j[:,None])/k
    col=tex[((s[:,7]%1)*len(tex)).astype(int)%len(tex),((s[:,6]%1)*tex.shape[1]).astype(int)%tex.shape[1]]
    pts.append(np.c_[np.floor(s[:,:3]*scale),col[:,:3]][col[:,3]>90])
  cloud=np.vstack(pts)
  xyz,idx=np.unique(cloud[:,:3].astype(int),axis=0,return_index=True)
  rgb=cloud[idx,3:].astype('uint8')
  bake=time.perf_counter()-start
  start=time.perf_counter()
  for angle in np.linspace(0,6.28,64,endpoint=False):
   u,y,z=xyz.T
   x=np.rint(u*np.cos(angle)+z*np.sin(angle)).astype(int)+res
   order=np.argsort(z*np.cos(angle)-u*np.sin(angle))
   im=np.full((res+3,res*2,3),210,dtype='uint8')
   im[(y.max()-y)[order],x[order]]=rgb[order]
  print(tree,res,len(xyz),round(bake,3),round((time.perf_counter()-start)*1000/64,3))
  Image.fromarray(im).save(f'target/voxel-{tree}-{res}.png')
