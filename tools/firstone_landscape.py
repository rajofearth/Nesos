"""Bake private Unity terrain relief and textured rock LODs. Requires UnityPy, scipy, ufbx, trimesh and Pillow."""
from pathlib import Path
import sys
import numpy as np
import UnityPy
import ufbx
import trimesh
from PIL import Image
from scipy.ndimage import gaussian_filter

scene = Path(sys.argv[1]) / 'Assets/TerrainDemoScene_URP'
out = Path('src/firstone')
out.mkdir(exist_ok=True)
tile = max((scene/'Terrain/Data').glob('Terrain_1_1*.asset'), key=lambda f:f.stat().st_size)
env = UnityPy.load(str(tile))
data = next(o for o in env.objects if o.type.name == 'TerrainData').read_typetree()['m_Heightmap']
n = data['m_Resolution']
assert n == 2049
height = np.asarray(data['m_Heights'], dtype=np.float32).reshape(n,n)*data['m_Scale']['y']/32767
# Retain local folds, taking out the mountain's overall elevation and grade.
relief = (gaussian_filter(height, 1.6) - gaussian_filter(height, 32))[::4,::4]
print('relief in metres',np.percentile(relief,[1,50,99]))
np.clip(relief,-8,8).astype('<f4').tofile(out/'relief.bin')

def corners(attribute):
    return np.asarray(list(attribute.values))[list(attribute.indices)]

def rock(letter):
    rocks = scene/'Prefabs/Rocks'
    source = ufbx.load_file(str(rocks/f'Models/Rock_{letter}_01.fbx'))
    meshes = list(source.meshes)
    mesh = min(meshes,key=lambda m:abs(m.num_faces-1050))
    assert mesh.num_indices == mesh.num_faces*3
    xyz = corners(mesh.vertex_position)
    xyz -= (xyz.max(0)+xyz.min(0))*0.5
    xyz *= 1.6/np.ptp(xyz,axis=0).max()
    uv = corners(mesh.vertex_uv)
    image = Image.open(next(rocks.rglob(f'Rock_{letter}_Albedo.tif'))).convert('RGB')
    image.thumbnail((1024,1024))
    mat = trimesh.visual.material.PBRMaterial(baseColorTexture=image,metallicFactor=0.,roughnessFactor=0.91)
    geo = trimesh.Trimesh(vertices=xyz,faces=np.arange(len(xyz)).reshape(-1,3),
        vertex_normals=corners(mesh.vertex_normal),process=False,
        visual=trimesh.visual.TextureVisuals(uv=uv,material=mat))
    geo.export(out/f'rock{letter}.glb')
    print(letter,mesh.num_faces,xyz.max(0))
for letter in 'ABC':
    rock(letter)
