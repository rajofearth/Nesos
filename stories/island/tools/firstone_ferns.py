"""Convert Firstone's Unity YAML fern meshes into local GLB build inputs."""
from pathlib import Path
import re, sys, io, struct
import numpy as np
import trimesh
from PIL import Image

root = Path(sys.argv[1]) / "Assets/TerrainDemoScene_URP/Prefabs/Details"
# Unity uses the unspecified fourth TIFF sample as opacity. Expose it to Pillow.
raw = bytearray(next(root.rglob("Fern_BaseColor.tif")).read_bytes())
order = "<" if raw[:2] == b"II" else ">"
offset = struct.unpack_from(order+"I",raw,4)[0]
for i in range(struct.unpack_from(order+"H",raw,offset)[0]):
    entry = offset+2+i*12
    if struct.unpack_from(order+"HHI",raw,entry) == (338,3,1):
        struct.pack_into(order+"H",raw,entry+8,2)
image = Image.open(io.BytesIO(raw)).convert("RGBA")
assert image.getextrema()[3] == (0,255)
print(image.getextrema())
material = trimesh.visual.material.PBRMaterial(baseColorTexture=image, doubleSided=True,
    alphaMode="MASK", alphaCutoff=0.45, metallicFactor=0., roughnessFactor=1.)
for kind in "ABC":
    source = (root / f"Models/Fern_{kind}.asset").read_text()
    def field(name):
        return re.search(rf"{name}: (\w+)", source)[1]
    vertices = np.frombuffer(bytes.fromhex(field("_typelessdata")), "<f4").reshape(-1,14).copy()
    assert len(vertices) == int(field("m_VertexCount"))
    faces = np.frombuffer(bytes.fromhex(field("m_IndexBuffer")), "<u2").reshape(-1,3)
    vertices[:,[0,3]] *= -1
    mesh = trimesh.Trimesh(vertices=vertices[:,:3], faces=faces, vertex_normals=vertices[:,3:6],
        visual=trimesh.visual.TextureVisuals(uv=vertices[:,10:12],material=material),process=False)
    mesh.export(Path("src/firstone") / f"fern{kind}.glb")
    print(kind,len(faces),mesh.bounds)
