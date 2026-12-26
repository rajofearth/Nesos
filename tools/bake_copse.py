"""Bake three Poly Haven CC0 1k glTFs to near meshes and four azimuths per tree.

python tools/bake_copse.py tree_small_02.gltf island_tree_01.gltf island_tree_02.gltf
Requires the matching .bin files, numpy, pillow and scipy. No texture files needed.
"""
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-7)


def cluster(pos, normal, faces, cell):
    """Weld detail within small voxels while preserving source shading normals."""
    _, ids = np.unique(np.floor(pos / cell).astype(int), axis=0, return_inverse=True)
    ids = ids.ravel()
    f = ids[faces]
    valid = (f[:, 0] != f[:, 1]) & (f[:, 1] != f[:, 2]) & (f[:, 0] != f[:, 2])
    f = f[valid]
    # Thin branch cylinders can collapse onto the same face.
    f = f[np.unique(np.sort(f, axis=1), axis=0, return_index=True)[1]]
    def accumulate(values):
        return np.stack([np.bincount(ids, c) for c in values.T], axis=1)
    return (accumulate(pos) / np.bincount(ids)[:, None])[f], unit(accumulate(normal))[f]


def bake(src, species, atlas):
    g = json.loads(src.read_text())
    buf = (src.parent / g["buffers"][0]["uri"]).read_bytes()
    rng = np.random.default_rng(17 + species)

    def read(i):
        accessor = g["accessors"][i]
        b = g["bufferViews"][accessor["bufferView"]]
        dtype = {5123: "<u2", 5125: "<u4", 5126: "<f4"}[accessor["componentType"]]
        return np.frombuffer(buf, dtype, b["byteLength"] // np.dtype(dtype).itemsize,
                             b.get("byteOffset", 0)).reshape(accessor["count"], -1)

    # All three glTFs are Y-up. Preserve the natural crown offset, reducing
    # the strong lean only enough for the silhouettes to fit within the tiles.
    scale_y, scale_xz, lean = [(1., 1., .18), (.90, .91, -.03), (1.31, 1., .32)][species]
    def transform(v):
        p = v * [scale_xz, scale_y, scale_xz]
        p[:, 2] -= p[:, 1] * lean
        return p

    primitives = g["meshes"][0]["primitives"]
    trunk, branches, foliage = [primitives[j] for j in ((2, 0, 1) if species == 0 else (0, 2, 1))]
    parts, normals = [], []
    for part, cell in [(trunk, .027 if species == 0 else .035), (branches, .042 if species == 0 else .065)]:
        idx = read(part["indices"]).reshape(-1, 3)
        pos = transform(read(part["attributes"]["POSITION"]))
        normal = read(part["attributes"]["NORMAL"]).copy()
        normal[:, 1] = normal[:, 1] * scale_xz / scale_y + lean * normal[:, 2]
        tri, norm = cluster(pos, normal, idx, cell)
        parts.append(tri)
        normals.append(norm)
    bark = np.concatenate(parts)
    leaves = transform(read(foliage["attributes"]["POSITION"]))
    spacing = (.064, .084, .078)[species]
    _, ids = np.unique(np.floor(leaves[::4] / spacing).astype(int), axis=0, return_index=True)
    centres = leaves[ids * 4]
    n = len(centres)
    u = unit(rng.normal(size=(n, 3)))
    v = unit(np.cross(u, rng.normal(size=u.shape)))
    u *= rng.uniform(.96, 1.58, (n, 1)) * spacing
    v *= rng.uniform(.57, 1.03, (n, 1)) * spacing
    sprays = np.stack([centres - u, centres + u * .7 + v, centres + u * .7 - v], axis=1)
    # xyz + normal in three bytes. The last byte is zero for wood, otherwise
    # the leaf light level. Radial normals keep the sprays from looking faceted.
    tri = np.concatenate([bark, sprays])
    packed = np.zeros((len(tri), 3, 4), np.uint8)
    packed[:len(bark), :, :3] = (np.concatenate(normals) * 127 + 128).astype(np.uint8)
    radial = unit(centres - [0., 2.7, 0.])
    norm = unit(radial + unit(np.cross(u, v)) * .38)
    packed[len(bark):, :, :3] = (norm[:, None, :] * 127 + 128).astype(np.uint8)
    packed[len(bark):, :, 3] = (rng.uniform(.54, 1., (n, 1)) * 255).astype(np.uint8)
    data = np.empty(tri.shape[:2], dtype=[("pos", "<f4", 3), ("attrs", "u1", 4)])
    data["pos"], data["attrs"] = tri, packed
    data.tofile(out / ["copse.mesh", "copse_spreading.mesh", "copse_leaning.mesh"][species])
    print(src.name, len(bark), "wood triangles,", n, "sprays")

    wood = np.concatenate([bark.mean(axis=1), bark.reshape(-1, 3)] +
                          [(bark * rng.dirichlet([1., 1., 1.], len(bark))[:, :, None]).sum(axis=1)
                           for _ in range(16)])
    points = np.vstack([wood, leaves])
    light = rng.uniform(.52, 1., len(points))
    for i in range(4):
        a = i * np.pi / 4
        x, y, z = points.T
        dx = x * np.cos(a) + z * np.sin(a)
        dz = z * np.cos(a) - x * np.sin(a)
        xx = np.clip(np.int32(256 + dx * 96), 2, 509)
        yy = np.clip(np.int32(486 - y * 100), 2, 509)
        front = np.full((512, 512), -4.)
        np.maximum.at(front, (yy, xx), dz)
        keep = np.where(dz >= front[yy, xx] - .002)[0]
        mask = front > -4
        value = np.zeros_like(front)
        value[yy[keep], xx[keep]] = light[keep]
        leaf = np.zeros_like(front)
        leaf[yy[keep], xx[keep]] = keep >= len(wood)
        shade = .38 + .62 * np.clip(.62 + (front - gaussian_filter(np.maximum(front, 0.), 13)) * .65, 0., 1.)
        tile = np.stack([value * shade, leaf, np.clip(.5 + front * .2, 0, 1), mask], axis=2)
        row = species * 2 + i // 2
        atlas[row*512:(row+1)*512, i%2*512:(i%2+1)*512] = (tile * 255).astype(np.uint8)


if __name__ == "__main__":
    out = Path(__file__).resolve().parents[1] / "assets"
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    atlas = np.zeros((3072, 1024, 4), np.uint8)
    for species, source in enumerate(sys.argv[1:]):
        bake(Path(source), species, atlas)
    Image.fromarray(atlas).save(out / "copse.png")
