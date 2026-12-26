"""Bake WoodlandBirch.fbx into assets/birch.mesh, assets/birch_bark.png, and row 3 of assets/copse.png.

Run: python tools/bake_birch.py
Uses Blender CLI to extract smooth subdivided bark geometry and UV-mapped leaf cards from
P:/Unity-Projects/nesos/Assets/Resources/BiomeProps/WoodlandBirch.fbx, then samples real
opaque birch leaf positions through WoodlandBirch_Leaves_Albedo.png and appends the 4-azimuth
impostor tiles (rows 6-7) onto the existing 3-oak assets/copse.png atlas (making it 1024x4096).
"""
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageEnhance
from scipy.ndimage import gaussian_filter

BLENDER = Path(r"P:\Applications\Blender\blender.exe")
SRC_DIR = Path(r"P:\Unity-Projects\nesos\Assets\Resources\BiomeProps")
FBX_PATH = SRC_DIR / "WoodlandBirch.fbx"
BARK_TEX = SRC_DIR / "WoodlandBirch_Bark_Albedo.png"
LEAF_TEX = SRC_DIR / "WoodlandBirch_Leaves_Albedo.png"
ASSETS = Path(__file__).resolve().parents[1] / "assets"

BLENDER_EXTRACT = r"""
import sys, bpy, bmesh, numpy as np

argv = sys.argv[sys.argv.index("--") + 1:]
fbx_path, out_npz = argv[0], argv[1]

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.fbx(filepath=fbx_path)
obj = [o for o in bpy.data.objects if o.type == "MESH"][0]
mesh = obj.data
mw = obj.matrix_world

# Extract leaf triangles with UVs directly from raw mesh before subdividing bark.
uv_layer = mesh.uv_layers.active.data
leaf_pos = []
leaf_uv = []
for poly in mesh.polygons:
    if poly.material_index != 1:
        continue
    loops = list(poly.loop_indices)
    for k in range(1, len(loops) - 1):
        tri_loops = (loops[0], loops[k], loops[k + 1])
        tri_p = []
        tri_u = []
        for li in tri_loops:
            vi = mesh.loops[li].vertex_index
            p = mw @ mesh.vertices[vi].co
            # Blender Z-up -> Bevy Y-up: (x, z, -y)
            tri_p.append((p.x, p.z, -p.y))
            u = uv_layer[li].uv
            tri_u.append((u.x, u.y))
        leaf_pos.append(tri_p)
        leaf_uv.append(tri_u)

# Isolate bark polygons on a duplicate object and apply 1-level smooth subdivision
# so the close-up slender white trunk has a clean silhouette.
bm = bmesh.new()
bm.from_mesh(mesh)
for f in list(bm.faces):
    if f.material_index != 0:
        bm.faces.remove(f)
for v in list(bm.verts):
    if not v.link_faces:
        bm.verts.remove(v)
bark_mesh = bpy.data.meshes.new("BirchBarkOnly")
bm.to_mesh(bark_mesh)
bm.free()

bark_obj = bpy.data.objects.new("BirchBarkOnly", bark_mesh)
bark_obj.matrix_world = mw
bpy.context.collection.objects.link(bark_obj)
for p in bark_mesh.polygons:
    p.use_smooth = True

sub = bark_obj.modifiers.new("Subsurf", "SUBSURF")
sub.levels = 1
sub.render_levels = 1
sub.subdivision_type = "CATMULL_CLARK"

deps = bpy.context.evaluated_depsgraph_get()
eval_obj = bark_obj.evaluated_get(deps)
eval_mesh = eval_obj.to_mesh()
eval_mesh.calc_loop_triangles()

# Compute smooth vertex normals in world space (Blender Z-up -> Y-up).
n_mat = mw.to_3x3().inverted().transposed()
bark_pos = []
bark_nrm = []
for tri in eval_mesh.loop_triangles:
    tp = []
    tn = []
    for vi in tri.vertices:
        v = eval_mesh.vertices[vi]
        p = mw @ v.co
        n = (n_mat @ v.normal).normalized()
        tp.append((p.x, p.z, -p.y))
        tn.append((n.x, n.z, -n.y))
    bark_pos.append(tp)
    bark_nrm.append(tn)

eval_obj.to_mesh_clear()

np.savez(
    out_npz,
    bark_pos=np.array(bark_pos, dtype=np.float32),
    bark_nrm=np.array(bark_nrm, dtype=np.float32),
    leaf_pos=np.array(leaf_pos, dtype=np.float32),
    leaf_uv=np.array(leaf_uv, dtype=np.float32),
)
print(f"Extracted bark_tris={len(bark_pos)} leaf_tris={len(leaf_pos)}")
"""


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-7)


def sample_leaf_points(leaf_pos, leaf_uv, leaf_rgba, rng, target_samples=260000):
    """Sample 3D leaf points on authored leaf cards where WoodlandBirch_Leaves_Albedo is opaque."""
    e1 = leaf_pos[:, 1] - leaf_pos[:, 0]
    e2 = leaf_pos[:, 2] - leaf_pos[:, 0]
    areas = 0.5 * np.linalg.norm(np.cross(e1, e2), axis=-1)
    probs = areas / areas.sum()

    tri_idx = rng.choice(len(leaf_pos), size=target_samples, p=probs)
    r1 = np.sqrt(rng.random(target_samples, dtype=np.float32))
    r2 = rng.random(target_samples, dtype=np.float32)
    w0 = (1.0 - r1)[:, None]
    w1 = (r1 * (1.0 - r2))[:, None]
    w2 = (r1 * r2)[:, None]

    uv = (
        w0 * leaf_uv[tri_idx, 0]
        + w1 * leaf_uv[tri_idx, 1]
        + w2 * leaf_uv[tri_idx, 2]
    )
    h, w, _ = leaf_rgba.shape
    px = np.clip((np.mod(uv[:, 0], 1.0) * (w - 1)).astype(np.int32), 0, w - 1)
    py = np.clip(((1.0 - np.mod(uv[:, 1], 1.0)) * (h - 1)).astype(np.int32), 0, h - 1)
    rgba = leaf_rgba[py, px]

    # Keep opaque green leaf pixels (exclude dark twig stalks slightly when building airy leaf sprays,
    # while keeping all opaque pixels for dense foliage silhouette).
    keep = rgba[:, 3] >= 115
    pts = (
        w0[keep] * leaf_pos[tri_idx[keep], 0]
        + w1[keep] * leaf_pos[tri_idx[keep], 1]
        + w2[keep] * leaf_pos[tri_idx[keep], 2]
    )
    # Use leaf texture luminance variation to enrich internal leaf tone.
    rgb = rgba[keep, :3].astype(np.float32) / 255.0
    lum = 0.299 * rgb[:, 0] + 0.587 * rgb[:, 1] + 0.114 * rgb[:, 2]
    return pts, lum


def prepare_birch_bark():
    """Write a crisp tileable silver birch bark texture to assets/birch_bark.png."""
    im = Image.open(BARK_TEX).convert("RGB")
    # Mild contrast & sharpness boost so dark horizontal lenticels read cleanly at all viewing distances.
    im = ImageEnhance.Contrast(im).enhance(1.16)
    im = ImageEnhance.Sharpness(im).enhance(1.18)
    out_path = ASSETS / "birch_bark.png"
    im.save(out_path, optimize=True)
    print(f"Saved {out_path} ({im.size})")


def main():
    rng = np.random.default_rng(42)

    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        script_path = tmp / "extract_birch.py"
        npz_path = tmp / "birch_raw.npz"
        script_path.write_text(BLENDER_EXTRACT)
        subprocess.run(
            [str(BLENDER), "-b", "--python", str(script_path), "--", str(FBX_PATH), str(npz_path)],
            check=True,
        )
        with np.load(npz_path) as raw:
            bark_pos = raw["bark_pos"].astype(np.float32)
            bark_nrm = raw["bark_nrm"].astype(np.float32)
            leaf_pos = raw["leaf_pos"].astype(np.float32)
            leaf_uv = raw["leaf_uv"].astype(np.float32)

    # Center root base at XZ = (0, 0) and ground Y = 0.
    low = bark_pos[bark_pos[:, :, 1] < 0.8]
    root_xz = np.median(low[:, [0, 2]], axis=0)
    y_min = bark_pos[:, :, 1].min()

    # Scale into the copse coordinate space (height ~ 4.72 m, crown radius ~ 1.65 m,
    # fitting comfortably within the 5.333 x 5.12 billboard tiles).
    raw_height = leaf_pos[:, :, 1].max() - y_min
    scale_y = 4.72 / raw_height
    scale_xz = scale_y * 0.96

    def xform_pos(arr):
        p = arr.copy()
        p[..., 0] = (p[..., 0] - root_xz[0]) * scale_xz
        p[..., 1] = (p[..., 1] - y_min) * scale_y - 0.02
        p[..., 2] = (p[..., 2] - root_xz[1]) * scale_xz
        return p

    bark = xform_pos(bark_pos)
    normals = bark_nrm.copy()
    normals[..., 0] /= scale_xz
    normals[..., 1] /= scale_y
    normals[..., 2] /= scale_xz
    normals = unit(normals)

    # Gently reinforce the slender birch trunk/bough radius along outward normals so
    # white papery bark reads clearly both up close and on 512px impostor tiles.
    h_frac = np.clip(bark[..., 1] / 4.6, 0.0, 1.0)
    inflate = (0.024 * (1.0 - 0.62 * h_frac))[..., None]
    bark = bark + normals * inflate

    leaf_pos = xform_pos(leaf_pos)
    leaf_rgba = np.array(Image.open(LEAF_TEX).convert("RGBA"))
    leaves, leaf_lum = sample_leaf_points(leaf_pos, leaf_uv, leaf_rgba, rng, target_samples=320000)

    # Build airy, gently drooping birch leaf sprays for the close mesh.
    spacing = 0.078
    _, ids = np.unique(np.floor(leaves / spacing).astype(int), axis=0, return_index=True)
    centres = leaves[ids]
    n = len(centres)

    # Bias spray axes slightly downward along outer pendulous twigs (characteristic Betula pendula droop).
    u = unit(rng.normal(size=(n, 3)))
    u[:, 1] -= 0.42
    u = unit(u)
    v = unit(np.cross(u, rng.normal(size=u.shape)))
    u *= rng.uniform(0.88, 1.48, (n, 1)) * spacing
    v *= rng.uniform(0.55, 0.96, (n, 1)) * spacing
    sprays = np.stack([centres - u, centres + u * 0.72 + v, centres + u * 0.72 - v], axis=1)

    tri = np.concatenate([bark, sprays])
    packed = np.zeros((len(tri), 3, 4), np.uint8)
    packed[:len(bark), :, :3] = np.clip(normals * 127.0 + 128.0, 0, 255).astype(np.uint8)
    # Bark attribute[3] = 0 marks wood vertices in downs_woods.wgsl.
    radial = unit(centres - np.array([0.0, 2.75, 0.0], dtype=np.float32))
    spray_norm = unit(radial + unit(np.cross(u, v)) * 0.35)
    packed[len(bark):, :, :3] = np.clip(spray_norm[:, None, :] * 127.0 + 128.0, 0, 255).astype(np.uint8)
    leaf_tone = np.clip(rng.uniform(0.58, 1.0, (n, 1)) * (0.88 + 0.24 * leaf_lum[ids, None]), 0.45, 1.0)
    packed[len(bark):, :, 3] = (leaf_tone * 255.0).astype(np.uint8)

    data = np.empty(tri.shape[:2], dtype=[("pos", "<f4", 3), ("attrs", "u1", 4)])
    data["pos"], data["attrs"] = tri, packed
    mesh_out = ASSETS / "birch.mesh"
    data.tofile(mesh_out)
    print(f"Saved {mesh_out}: {len(bark)} wood tris, {n} leaf sprays, bounds Y=[{tri[:,:,1].min():.2f}, {tri[:,:,1].max():.2f}] XZ_max={np.abs(tri[:,:,[0,2]]).max():.2f}")

    # Dense wood sampling for 4-azimuth billboard tiles (ensures slender white trunk & boughs are solid).
    e1 = bark[:, 1] - bark[:, 0]
    e2 = bark[:, 2] - bark[:, 0]
    b_areas = 0.5 * np.linalg.norm(np.cross(e1, e2), axis=-1)
    b_probs = b_areas / b_areas.sum()
    n_wood_pts = 260000
    wi = rng.choice(len(bark), size=n_wood_pts, p=b_probs)
    r1 = np.sqrt(rng.random(n_wood_pts, dtype=np.float32))
    r2 = rng.random(n_wood_pts, dtype=np.float32)
    wood_pts = (
        (1.0 - r1)[:, None] * bark[wi, 0]
        + (r1 * (1.0 - r2))[:, None] * bark[wi, 1]
        + (r1 * r2)[:, None] * bark[wi, 2]
    )
    # Add tiny spray jitter to leaf points so airy birch leaves form crisp feathery clusters at 512px.
    leaf_cloud = np.vstack([
        leaves,
        leaves + rng.normal(0.0, 0.014, size=leaves.shape).astype(np.float32),
        leaves + rng.normal(0.0, 0.022, size=leaves.shape).astype(np.float32),
        leaves + rng.normal(0.0, 0.010, size=leaves.shape).astype(np.float32),
    ])

    points = np.vstack([wood_pts, leaf_cloud])
    # Slightly brighter wood tone (0.72..0.98) so distant silver birch trunks stand out cleanly.
    wood_light = rng.uniform(0.72, 0.98, len(wood_pts))
    # Subtle horizontal lenticel variation along the trunk height in the impostor!
    lenticel = np.sin(wood_pts[:, 1] * 38.0 + rng.uniform(0, 6.28, len(wood_pts)))
    wood_light *= np.where(lenticel > 0.88, 0.42, 1.0)
    leaf_light = rng.uniform(0.56, 1.0, len(leaf_cloud))
    light = np.concatenate([wood_light, leaf_light])

    # Load existing 3-oak atlas (top 3072 rows) and extend/replace rows 3072..4096 with birch (kind = 3).
    copse_path = ASSETS / "copse.png"
    existing = np.array(Image.open(copse_path).convert("RGBA"))
    assert existing.shape[1] == 1024 and existing.shape[0] >= 3072, f"Unexpected copse.png shape: {existing.shape}"
    atlas = np.zeros((4096, 1024, 4), np.uint8)
    atlas[:3072] = existing[:3072]

    species = 3
    for i in range(4):
        a = i * np.pi / 4.0
        x, y, z = points.T
        dx = x * np.cos(a) + z * np.sin(a)
        dz = z * np.cos(a) - x * np.sin(a)
        xx = np.clip(np.int32(256 + dx * 96), 2, 509)
        yy = np.clip(np.int32(486 - y * 100), 2, 509)
        front = np.full((512, 512), -4.0)
        np.maximum.at(front, (yy, xx), dz)
        keep = np.where(dz >= front[yy, xx] - 0.002)[0]
        mask = front > -4.0
        value = np.zeros_like(front)
        value[yy[keep], xx[keep]] = light[keep]
        leaf = np.zeros_like(front)
        leaf[yy[keep], xx[keep]] = keep >= len(wood_pts)
        shade = 0.42 + 0.58 * np.clip(0.64 + (front - gaussian_filter(np.maximum(front, 0.0), 13)) * 0.62, 0.0, 1.0)
        tile = np.stack([value * shade, leaf, np.clip(0.5 + front * 0.2, 0.0, 1.0), mask], axis=2)
        row = species * 2 + i // 2
        atlas[row * 512:(row + 1) * 512, (i % 2) * 512:(i % 2 + 1) * 512] = (tile * 255).astype(np.uint8)

    Image.fromarray(atlas).save(copse_path, optimize=True)
    print(f"Updated {copse_path} -> {atlas.shape[1]}x{atlas.shape[0]}")
    prepare_birch_bark()


if __name__ == "__main__":
    main()
