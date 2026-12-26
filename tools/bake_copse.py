"""Bake Poly Haven Tree Small 02 (CC0 glTF 1k) to runtime geometry and impostors.
Usage: python tools/bake_copse.py path/to/tree.gltf   (numpy, pillow, scipy)
"""
import json
import sys
from pathlib import Path
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

src = Path(sys.argv[1])
g = json.loads(src.read_text())
buf = (src.parent / g["buffers"][0]["uri"]).read_bytes()
rng = np.random.default_rng(17)
out = Path(__file__).resolve().parents[1] / "assets"


def read(i):
    a = g["accessors"][i]
    b = g["bufferViews"][a["bufferView"]]
    dtype = {5123: "<u2", 5125: "<u4", 5126: "<f4"}[a["componentType"]]
    return np.frombuffer(buf, dtype, b["byteLength"] // np.dtype(dtype).itemsize,
                         b.get("byteOffset", 0)).reshape(a["count"], -1)


def cluster(pos, faces, cell):
    _, first, ids = np.unique(np.floor(pos / cell).astype(int), axis=0,
                              return_index=True, return_inverse=True)
    f = ids.ravel()[faces]
    valid = (f[:, 0] != f[:, 1]) & (f[:, 1] != f[:, 2]) & (f[:, 0] != f[:, 2])
    return pos[first][f[valid]]


# Dense woody skeleton. Keep the actual branch forks for close views.
parts = []
for start, pitch in [(10, .024), (0, .036)]:
    p = read(start)
    idx = read(start + 4).reshape(-1, 3)
    parts.append(cluster(p, idx, pitch))
bark = np.concatenate(parts)
leaves = read(5)
# One two-sided leaf spray per occupied cell, aligned to the original foliage.
_, ids = np.unique(np.floor(leaves[::5] / .064).astype(int), axis=0, return_index=True)
centres = leaves[ids * 5]
n = len(centres)
u = rng.normal(size=(n, 3))
u /= np.linalg.norm(u, axis=1)[:, None]
v = np.cross(u, rng.normal(size=u.shape))
v /= np.linalg.norm(v, axis=1)[:, None]
u *= rng.uniform(.060, .105, (n, 1))
v *= rng.uniform(.035, .065, (n, 1))
sprays = np.stack([centres - u, centres + u * .7 + v, centres + u * .7 - v], axis=1)
# File contains xyz and packed leaf / light values, triangle list, no dependencies at runtime.
tri = np.concatenate([bark, sprays])
lit = rng.uniform(.42, 1., len(tri))
rgba = np.zeros((len(tri), 3, 4), np.uint8)
rgba[:, :, 0] = (lit[:, None] * 255).astype(np.uint8)
rgba[len(bark):, :, 1] = 255
data = np.empty(tri.shape[:2], dtype=[("pos","<f4",3),("attrs","u1",4)])
data["pos"], data["attrs"] = tri, rgba
data.tofile(out / "copse.mesh")
print(len(bark), "wood triangles,", n, "sprays")

# Project the original high-detail leaves plus sampled woody surfaces.
wood = np.concatenate([bark.mean(axis=1), bark.reshape(-1, 3)])
for _ in range(12):
    wood = np.vstack([wood, (bark * rng.dirichlet([1., 1., 1.], len(bark))[:, :, None]).sum(axis=1)])
points = np.vstack([wood, leaves])
light = rng.uniform(.46, 1., len(points))
atlas = np.zeros((1024, 1024, 4), np.uint8)
for i in range(4):
    a = i * np.pi / 4
    x, y, z = points.T
    # Centre the crown without moving the root.
    z = z - .18 * y
    dx = x * np.cos(a) + z * np.sin(a)
    dz = z * np.cos(a) - x * np.sin(a)
    xx = np.clip(np.int32(256 + dx * 96), 0, 511)
    yy = np.clip(np.int32(486 - y * 100), 0, 511)
    front = np.full((512, 512), -4.)
    np.maximum.at(front, (yy, xx), dz)
    keep = np.where(dz >= front[yy, xx] - .002)[0]
    mask = front > -4
    value = np.zeros_like(front)
    value[yy[keep], xx[keep]] = light[keep]
    leaf = np.zeros_like(front)
    leaf[yy[keep], xx[keep]] = keep >= len(wood)
    shade = .42 + .58 * np.clip(.7 + (front - gaussian_filter(np.maximum(front, 0.), 13)) * .65, 0., 1.)
    tile = np.stack([value * shade, leaf, np.clip(.5 + front * .2, 0, 1), mask], axis=2)
    atlas[i//2*512:(i//2+1)*512, i%2*512:(i%2+1)*512] = (tile * 255).astype(np.uint8)
Image.fromarray(atlas).save(out / "copse.png")
