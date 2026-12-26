"""Bake Alder.fbx and WoodlandMaple.fbx into close meshes, bark textures, and rows 4-5 of assets/copse.png.

Run: python tools/bake_species.py
Uses Blender CLI to extract smooth bark geometry and UV-mapped leaf cards from:
  - P:/Unity-Projects/nesos/Assets/FieldAssets/Alder.fbx (BarkB, ClusterB, ClusterB2) -> kind = 4
  - P:/Unity-Projects/nesos/Assets/Resources/BiomeProps/WoodlandMaple.fbx              -> kind = 5
Preserves existing kinds 0..3 (3 oaks + Silver Birch, rows 0..7) in assets/copse.png and extends it
to 6 species (1024x6144, 12 rows = 4 azimuths per species, zero extra distant draw calls).
"""
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageEnhance
from scipy.ndimage import gaussian_filter

BLENDER = Path(r"P:\Applications\Blender\blender.exe")
ALDER_DIR = Path(r"P:\Unity-Projects\nesos\Assets\FieldAssets")
MAPLE_DIR = Path(r"P:\Unity-Projects\nesos\Assets\Resources\BiomeProps")

ALDER_FBX = ALDER_DIR / "Alder.fbx"
ALDER_BARK_TEX = ALDER_DIR / "BarkB.png"
ALDER_LEAF_TEX_1 = ALDER_DIR / "ClusterB.png"
ALDER_LEAF_TEX_2 = ALDER_DIR / "ClusterB2.png"

MAPLE_FBX = MAPLE_DIR / "WoodlandMaple.fbx"
MAPLE_BARK_TEX = MAPLE_DIR / "WoodlandMaple_Bark_Albedo.jpg"
MAPLE_LEAF_TEX = MAPLE_DIR / "WoodlandMaple_Leaves_Albedo.png"

ASSETS = Path(__file__).resolve().parents[1] / "assets"

BLENDER_EXTRACT_ALDER = r"""
import sys, bpy, bmesh, numpy as np

argv = sys.argv[sys.argv.index("--") + 1:]
fbx_path, out_npz = argv[0], argv[1]

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.fbx(filepath=fbx_path)

def extract_leaves(obj_name):
    obj = bpy.data.objects.get(obj_name)
    if obj is None or obj.type != "MESH":
        return np.zeros((0, 3, 3), dtype=np.float32), np.zeros((0, 3, 2), dtype=np.float32)
    mesh = obj.data
    mw = obj.matrix_world
    uv_layer = mesh.uv_layers.active.data
    pos_list, uv_list = [], []
    for poly in mesh.polygons:
        loops = list(poly.loop_indices)
        for k in range(1, len(loops) - 1):
            tri_loops = (loops[0], loops[k], loops[k + 1])
            tp, tu = [], []
            for li in tri_loops:
                vi = mesh.loops[li].vertex_index
                p = mw @ mesh.vertices[vi].co
                tp.append((p.x, p.z, -p.y))
                u = uv_layer[li].uv
                tu.append((u.x, u.y))
            pos_list.append(tp)
            uv_list.append(tu)
    return np.array(pos_list, dtype=np.float32), np.array(uv_list, dtype=np.float32)

leaf1_pos, leaf1_uv = extract_leaves("TreeGen_ClusterB_0")
leaf2_pos, leaf2_uv = extract_leaves("TreeGen_ClusterB2_0")

# Decimate the dense BarkB mesh to a lean ~4.8k triangles while preserving smooth trunk & bough curvature.
bark_src = bpy.data.objects["TreeGen_BarkB_0"]
mw = bark_src.matrix_world
for p in bark_src.data.polygons:
    p.use_smooth = True

dec = bark_src.modifiers.new("Decimate", "DECIMATE")
dec.decimate_type = "COLLAPSE"
dec.ratio = 0.38
dec.use_collapse_triangulate = True

deps = bpy.context.evaluated_depsgraph_get()
eval_obj = bark_src.evaluated_get(deps)
eval_mesh = eval_obj.to_mesh()
eval_mesh.calc_loop_triangles()

n_mat = mw.to_3x3().inverted().transposed()
bark_pos, bark_nrm = [], []
for tri in eval_mesh.loop_triangles:
    tp, tn = [], []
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
    leaf1_pos=leaf1_pos,
    leaf1_uv=leaf1_uv,
    leaf2_pos=leaf2_pos,
    leaf2_uv=leaf2_uv,
)
print(f"Alder extracted: bark_tris={len(bark_pos)} leaf1_tris={len(leaf1_pos)} leaf2_tris={len(leaf2_pos)}")
"""

BLENDER_EXTRACT_MAPLE = r"""
import sys, bpy, bmesh, numpy as np

argv = sys.argv[sys.argv.index("--") + 1:]
fbx_path, out_npz = argv[0], argv[1]

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.fbx(filepath=fbx_path)
obj = [o for o in bpy.data.objects if o.type == "MESH"][0]
mesh = obj.data
mw = obj.matrix_world

uv_layer = mesh.uv_layers.active.data
leaf_pos, leaf_uv = [], []
for poly in mesh.polygons:
    if poly.material_index != 1:
        continue
    loops = list(poly.loop_indices)
    for k in range(1, len(loops) - 1):
        tri_loops = (loops[0], loops[k], loops[k + 1])
        tp, tu = [], []
        for li in tri_loops:
            vi = mesh.loops[li].vertex_index
            p = mw @ mesh.vertices[vi].co
            tp.append((p.x, p.z, -p.y))
            u = uv_layer[li].uv
            tu.append((u.x, u.y))
        leaf_pos.append(tp)
        leaf_uv.append(tu)

# Isolate bark polygons, apply 1-level smooth Catmull-Clark subdivision, then light collapse decimation
# so the spreading maple trunk & primary boughs are silky smooth while staying ~4.8k triangles.
bm = bmesh.new()
bm.from_mesh(mesh)
for f in list(bm.faces):
    if f.material_index != 0:
        bm.faces.remove(f)
for v in list(bm.verts):
    if not v.link_faces:
        bm.verts.remove(v)
bark_mesh = bpy.data.meshes.new("MapleBarkOnly")
bm.to_mesh(bark_mesh)
bm.free()

bark_obj = bpy.data.objects.new("MapleBarkOnly", bark_mesh)
bark_obj.matrix_world = mw
bpy.context.collection.objects.link(bark_obj)
for p in bark_mesh.polygons:
    p.use_smooth = True

sub = bark_obj.modifiers.new("Subsurf", "SUBSURF")
sub.levels = 1
sub.render_levels = 1
sub.subdivision_type = "CATMULL_CLARK"

dec = bark_obj.modifiers.new("Decimate", "DECIMATE")
dec.decimate_type = "COLLAPSE"
dec.ratio = 0.62
dec.use_collapse_triangulate = True

deps = bpy.context.evaluated_depsgraph_get()
eval_obj = bark_obj.evaluated_get(deps)
eval_mesh = eval_obj.to_mesh()
eval_mesh.calc_loop_triangles()

n_mat = mw.to_3x3().inverted().transposed()
bark_pos, bark_nrm = [], []
for tri in eval_mesh.loop_triangles:
    tp, tn = [], []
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
print(f"Maple extracted: bark_tris={len(bark_pos)} leaf_tris={len(leaf_pos)}")
"""


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-7)


def sample_leaf_points(leaf_pos, leaf_uv, leaf_rgba, rng, target_samples, green_only=True):
    """Sample 3D leaf positions on authored leaf cards where texture is opaque green foliage."""
    if len(leaf_pos) == 0 or target_samples <= 0:
        return np.zeros((0, 3), dtype=np.float32), np.zeros((0,), dtype=np.float32)
    e1 = leaf_pos[:, 1] - leaf_pos[:, 0]
    e2 = leaf_pos[:, 2] - leaf_pos[:, 0]
    areas = 0.5 * np.linalg.norm(np.cross(e1, e2), axis=-1)
    total_area = areas.sum()
    if total_area <= 1e-9:
        return np.zeros((0, 3), dtype=np.float32), np.zeros((0,), dtype=np.float32)
    probs = areas / total_area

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

    keep = rgba[:, 3] >= 115
    if green_only:
        # Exclude dark brown twig stalks and stem-base alpha bleed so sprays sit on real leaves.
        r_ch = rgba[:, 0].astype(np.int32)
        g_ch = rgba[:, 1].astype(np.int32)
        b_ch = rgba[:, 2].astype(np.int32)
        keep &= (g_ch > r_ch + 4) & (g_ch > b_ch + 10)

    pts = (
        w0[keep] * leaf_pos[tri_idx[keep], 0]
        + w1[keep] * leaf_pos[tri_idx[keep], 1]
        + w2[keep] * leaf_pos[tri_idx[keep], 2]
    )
    rgb = rgba[keep, :3].astype(np.float32) / 255.0
    lum = 0.299 * rgb[:, 0] + 0.587 * rgb[:, 1] + 0.114 * rgb[:, 2]
    return pts, lum


def make_seamless_tile(patch_rgb: np.ndarray, out_size: int = 512) -> Image.Image:
    """Turn a clean rectangular bark crop into a seamless tileable texture via two-axis overlap blend."""
    h, w, _ = patch_rgb.shape
    a = patch_rgb.astype(np.float32)

    # First blend horizontally with a 28% overlap seam so left/right wrap cleanly.
    ow = max(16, int(w * 0.28))
    nw = w - ow
    t_x = np.linspace(0.0, 1.0, ow, dtype=np.float32)[None, :, None]
    t_x = t_x * t_x * (3.0 - 2.0 * t_x)
    h_tile = a[:, :nw].copy()
    h_tile[:, :ow] = a[:, :ow] * t_x + a[:, w - ow:] * (1.0 - t_x)

    # Then blend vertically with a 28% overlap seam so top/bottom wrap cleanly.
    oh = max(16, int(h * 0.28))
    nh = h - oh
    t_y = np.linspace(0.0, 1.0, oh, dtype=np.float32)[:, None, None]
    t_y = t_y * t_y * (3.0 - 2.0 * t_y)
    tile = h_tile[:nh, :].copy()
    tile[:oh, :] = h_tile[:oh, :] * t_y + h_tile[h - oh:, :] * (1.0 - t_y)

    # Roll half a period so any subtle residual tone gradient sits in the interior, then resize.
    tile = np.roll(np.roll(tile, nh // 2, axis=0), nw // 2, axis=1)
    im = Image.fromarray(np.clip(tile, 0, 255).astype(np.uint8))
    return im.resize((out_size, out_size), Image.Resampling.LANCZOS)


def prepare_alder_bark():
    """Extract clean furrowed mossy bark strips from BarkB.png and bake seamless assets/alder_bark.png."""
    raw = np.array(Image.open(ALDER_BARK_TEX).convert("RGB"), dtype=np.float32)
    # Three strictly interior vertical bark strips (avoiding the 13px UV island padding seams).
    strips = [raw[70:425, 492:596], raw[70:425, 616:720], raw[70:425, 740:844]]
    ov = 18
    t = np.linspace(0.0, 1.0, ov, dtype=np.float32)[None, :, None]
    t = t * t * (3.0 - 2.0 * t)
    stitched = strips[0]
    for nxt in strips[1:]:
        blend = stitched[:, -ov:] * (1.0 - t) + nxt[:, :ov] * t
        stitched = np.concatenate([stitched[:, :-ov], blend, nxt[:, ov:]], axis=1)
    im = make_seamless_tile(np.clip(stitched, 0, 255).astype(np.uint8), out_size=512)
    im = ImageEnhance.Contrast(im).enhance(1.18)
    im = ImageEnhance.Sharpness(im).enhance(1.15)
    out_path = ASSETS / "alder_bark.png"
    im.save(out_path, optimize=True)
    arr = np.array(im, dtype=np.float32) / 255.0
    lin = np.power(arr, 2.2).mean((0, 1))
    print(f"Saved {out_path} ({im.size}) mean_srgb={arr.mean((0,1)).round(3)} mean_lin={lin.round(4)}")


def prepare_maple_bark():
    """Write a crisp tileable warm gray-brown maple bark texture to assets/maple_bark.png."""
    im = Image.open(MAPLE_BARK_TEX).convert("RGB")
    im = im.resize((512, 512), Image.Resampling.LANCZOS)
    im = ImageEnhance.Contrast(im).enhance(1.12)
    im = ImageEnhance.Sharpness(im).enhance(1.15)
    out_path = ASSETS / "maple_bark.png"
    im.save(out_path, optimize=True)
    arr = np.array(im, dtype=np.float32) / 255.0
    lin = np.power(arr, 2.2).mean((0, 1))
    print(f"Saved {out_path} ({im.size}) mean_srgb={arr.mean((0,1)).round(3)} mean_lin={lin.round(4)}")


def bake_billboard_tiles(atlas, species_idx, bark, leaves, rng, wood_light_range=(0.60, 0.88), leaf_light_range=(0.56, 0.96), leaf_jitter=0.018):
    """Render 4-azimuth impostor tiles (2x2 of 512px) into atlas rows [species*2 .. species*2+2]."""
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

    leaf_cloud = np.vstack([
        leaves,
        leaves + rng.normal(0.0, leaf_jitter * 0.75, size=leaves.shape).astype(np.float32),
        leaves + rng.normal(0.0, leaf_jitter * 1.25, size=leaves.shape).astype(np.float32),
        leaves + rng.normal(0.0, leaf_jitter * 0.55, size=leaves.shape).astype(np.float32),
    ])

    points = np.vstack([wood_pts, leaf_cloud])
    wood_light = rng.uniform(wood_light_range[0], wood_light_range[1], len(wood_pts))
    leaf_light = rng.uniform(leaf_light_range[0], leaf_light_range[1], len(leaf_cloud))
    light = np.concatenate([wood_light, leaf_light])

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
        shade = 0.40 + 0.60 * np.clip(0.64 + (front - gaussian_filter(np.maximum(front, 0.0), 13)) * 0.62, 0.0, 1.0)
        tile = np.stack([value * shade, leaf, np.clip(0.5 + front * 0.2, 0.0, 1.0), mask], axis=2)
        row = species_idx * 2 + i // 2
        atlas[row * 512:(row + 1) * 512, (i % 2) * 512:(i % 2 + 1) * 512] = (tile * 255).astype(np.uint8)


def bake_alder(tmp: Path, atlas: np.ndarray, rng):
    """Bake Streamside Alder (kind = 4) into assets/alder.mesh and atlas rows 8-9."""
    script_path = tmp / "extract_alder.py"
    npz_path = tmp / "alder_raw.npz"
    script_path.write_text(BLENDER_EXTRACT_ALDER)
    subprocess.run(
        [str(BLENDER), "-b", "--python", str(script_path), "--", str(ALDER_FBX), str(npz_path)],
        check=True,
    )
    with np.load(npz_path) as raw:
        bark_pos = raw["bark_pos"].astype(np.float32)
        bark_nrm = raw["bark_nrm"].astype(np.float32)
        leaf1_pos = raw["leaf1_pos"].astype(np.float32)
        leaf1_uv = raw["leaf1_uv"].astype(np.float32)
        leaf2_pos = raw["leaf2_pos"].astype(np.float32)
        leaf2_uv = raw["leaf2_uv"].astype(np.float32)

    # Anchor ground collar at the trunk base (near raw Y=0 where roots flare) and center XZ.
    collar = bark_pos[(bark_pos[:, :, 1] > -0.2) & (bark_pos[:, :, 1] < 2.2)]
    root_xz = np.median(collar[:, [0, 2]], axis=0)
    y_ground = float(np.percentile(bark_pos[:, :, 1], 4.0))

    raw_y_max = max(float(leaf1_pos[:, :, 1].max()), float(bark_pos[:, :, 1].max()))
    raw_height = raw_y_max - y_ground

    # Compute raw max radial distance to ensure full crown fits cleanly inside 512px billboard width (R <= 2.45).
    all_x = np.concatenate([bark_pos[..., 0].ravel(), leaf1_pos[..., 0].ravel()]) - root_xz[0]
    all_z = np.concatenate([bark_pos[..., 2].ravel(), leaf1_pos[..., 2].ravel()]) - root_xz[1]
    raw_r99 = float(np.percentile(np.sqrt(all_x**2 + all_z**2), 99.6))

    scale_y = 4.64 / raw_height
    scale_xz = min(scale_y * 0.90, 2.38 / max(raw_r99, 1e-3))

    def xform(arr):
        p = arr.copy()
        p[..., 0] = (p[..., 0] - root_xz[0]) * scale_xz
        p[..., 1] = (p[..., 1] - y_ground) * scale_y - 0.02
        p[..., 2] = (p[..., 2] - root_xz[1]) * scale_xz
        return p

    bark = xform(bark_pos)
    normals = bark_nrm.copy()
    normals[..., 0] /= scale_xz
    normals[..., 1] /= scale_y
    normals[..., 2] /= scale_xz
    normals = unit(normals)

    # Clamp deep underground root tips to Y = -0.06 so they ground cleanly without clipping billboard bottom.
    bark[..., 1] = np.maximum(bark[..., 1], -0.06)

    leaf1_pos = xform(leaf1_pos)
    leaf2_pos = xform(leaf2_pos)
    rgba1 = np.array(Image.open(ALDER_LEAF_TEX_1).convert("RGBA"))
    rgba2 = np.array(Image.open(ALDER_LEAF_TEX_2).convert("RGBA"))

    pts1, lum1 = sample_leaf_points(leaf1_pos, leaf1_uv, rgba1, rng, target_samples=620000, green_only=True)
    pts2, lum2 = sample_leaf_points(leaf2_pos, leaf2_uv, rgba2, rng, target_samples=120000, green_only=True)
    leaves = np.vstack([pts1, pts2])
    leaf_lum = np.concatenate([lum1, lum2])

    # Keep all leaf points cleanly within billboard bounds.
    r_leaf = np.sqrt(leaves[:, 0]**2 + leaves[:, 2]**2)
    in_bounds = (r_leaf <= 2.52) & (leaves[:, 1] <= 4.74) & (leaves[:, 1] >= 0.35)
    leaves = leaves[in_bounds]
    leaf_lum = leaf_lum[in_bounds]

    # Dense, lush serrated streamside alder leaf sprays (target ~8.5k sprays -> ~13.3k total tris).
    spacing = 0.112
    _, ids = np.unique(np.floor(leaves / spacing).astype(int), axis=0, return_index=True)
    centres = leaves[ids]
    n = len(centres)

    u = unit(rng.normal(size=(n, 3)))
    u[:, 1] -= 0.14
    u = unit(u)
    v = unit(np.cross(u, rng.normal(size=u.shape)))
    u *= rng.uniform(0.86, 1.38, (n, 1)) * spacing
    v *= rng.uniform(0.58, 0.94, (n, 1)) * spacing
    sprays = np.stack([centres - u, centres + u * 0.72 + v, centres + u * 0.72 - v], axis=1)

    tri = np.concatenate([bark, sprays])
    packed = np.zeros((len(tri), 3, 4), np.uint8)
    packed[:len(bark), :, :3] = np.clip(normals * 127.0 + 128.0, 0, 255).astype(np.uint8)
    radial = unit(centres - np.array([0.0, 2.55, 0.0], dtype=np.float32))
    spray_norm = unit(radial + unit(np.cross(u, v)) * 0.36)
    packed[len(bark):, :, :3] = np.clip(spray_norm[:, None, :] * 127.0 + 128.0, 0, 255).astype(np.uint8)
    leaf_tone = np.clip(rng.uniform(0.56, 0.98, (n, 1)) * (0.86 + 0.28 * leaf_lum[ids, None]), 0.42, 1.0)
    packed[len(bark):, :, 3] = (leaf_tone * 255.0).astype(np.uint8)

    data = np.empty(tri.shape[:2], dtype=[("pos", "<f4", 3), ("attrs", "u1", 4)])
    data["pos"], data["attrs"] = tri, packed
    mesh_out = ASSETS / "alder.mesh"
    data.tofile(mesh_out)
    r_max = np.sqrt(tri[..., 0]**2 + tri[..., 2]**2).max()
    print(f"Saved {mesh_out}: {len(bark)} wood tris, {n} leaf sprays (total {len(tri)}), "
          f"Y=[{tri[:,:,1].min():.2f}, {tri[:,:,1].max():.2f}] R_max={r_max:.2f}")

    bake_billboard_tiles(
        atlas,
        species_idx=4,
        bark=bark,
        leaves=leaves,
        rng=rng,
        wood_light_range=(0.64, 0.88),
        leaf_light_range=(0.56, 0.94),
        leaf_jitter=0.022,
    )


def bake_maple(tmp: Path, atlas: np.ndarray, rng):
    """Bake Woodland Maple (kind = 5) into assets/maple.mesh and atlas rows 10-11."""
    script_path = tmp / "extract_maple.py"
    npz_path = tmp / "maple_raw.npz"
    script_path.write_text(BLENDER_EXTRACT_MAPLE)
    subprocess.run(
        [str(BLENDER), "-b", "--python", str(script_path), "--", str(MAPLE_FBX), str(npz_path)],
        check=True,
    )
    with np.load(npz_path) as raw:
        bark_pos = raw["bark_pos"].astype(np.float32)
        bark_nrm = raw["bark_nrm"].astype(np.float32)
        leaf_pos = raw["leaf_pos"].astype(np.float32)
        leaf_uv = raw["leaf_uv"].astype(np.float32)

    low = bark_pos[bark_pos[:, :, 1] < 1.2]
    root_xz = np.median(low[:, [0, 2]], axis=0)
    y_min = float(bark_pos[:, :, 1].min())
    raw_height = float(leaf_pos[:, :, 1].max()) - y_min

    all_x = np.concatenate([bark_pos[..., 0].ravel(), leaf_pos[..., 0].ravel()]) - root_xz[0]
    all_z = np.concatenate([bark_pos[..., 2].ravel(), leaf_pos[..., 2].ravel()]) - root_xz[1]
    raw_r99 = float(np.percentile(np.sqrt(all_x**2 + all_z**2), 99.6))

    # Spreading dome-crowned woodland maple (Y_max ~ 4.52 m, R_max ~ 2.40 m).
    scale_y = 4.52 / raw_height
    scale_xz = min(scale_y * 1.04, 2.38 / max(raw_r99, 1e-3))

    def xform(arr):
        p = arr.copy()
        p[..., 0] = (p[..., 0] - root_xz[0]) * scale_xz
        p[..., 1] = (p[..., 1] - y_min) * scale_y - 0.02
        p[..., 2] = (p[..., 2] - root_xz[1]) * scale_xz
        return p

    bark = xform(bark_pos)
    normals = bark_nrm.copy()
    normals[..., 0] /= scale_xz
    normals[..., 1] /= scale_y
    normals[..., 2] /= scale_xz
    normals = unit(normals)

    leaf_pos = xform(leaf_pos)
    rgba = np.array(Image.open(MAPLE_LEAF_TEX).convert("RGBA"))
    leaves, leaf_lum = sample_leaf_points(leaf_pos, leaf_uv, rgba, rng, target_samples=420000, green_only=True)

    r_leaf = np.sqrt(leaves[:, 0]**2 + leaves[:, 2]**2)
    in_bounds = (r_leaf <= 2.52) & (leaves[:, 1] <= 4.72) & (leaves[:, 1] >= 0.40)
    leaves = leaves[in_bounds]
    leaf_lum = leaf_lum[in_bounds]

    # Airy, layered spreading maple leaf sprays (target ~8.4k sprays -> ~13.4k total tris).
    spacing = 0.112
    _, ids = np.unique(np.floor(leaves / spacing).astype(int), axis=0, return_index=True)
    centres = leaves[ids]
    n = len(centres)

    u = unit(rng.normal(size=(n, 3)))
    # Maple sprays fan gently horizontally into layered tiers.
    u[:, 1] *= 0.65
    u = unit(u)
    v = unit(np.cross(u, rng.normal(size=u.shape)))
    u *= rng.uniform(0.84, 1.34, (n, 1)) * spacing
    v *= rng.uniform(0.58, 0.94, (n, 1)) * spacing
    sprays = np.stack([centres - u, centres + u * 0.70 + v, centres + u * 0.70 - v], axis=1)

    tri = np.concatenate([bark, sprays])
    packed = np.zeros((len(tri), 3, 4), np.uint8)
    packed[:len(bark), :, :3] = np.clip(normals * 127.0 + 128.0, 0, 255).astype(np.uint8)
    radial = unit(centres - np.array([0.0, 2.45, 0.0], dtype=np.float32))
    spray_norm = unit(radial + unit(np.cross(u, v)) * 0.34)
    packed[len(bark):, :, :3] = np.clip(spray_norm[:, None, :] * 127.0 + 128.0, 0, 255).astype(np.uint8)
    leaf_tone = np.clip(rng.uniform(0.58, 1.00, (n, 1)) * (0.86 + 0.26 * leaf_lum[ids, None]), 0.44, 1.0)
    packed[len(bark):, :, 3] = (leaf_tone * 255.0).astype(np.uint8)

    data = np.empty(tri.shape[:2], dtype=[("pos", "<f4", 3), ("attrs", "u1", 4)])
    data["pos"], data["attrs"] = tri, packed
    mesh_out = ASSETS / "maple.mesh"
    data.tofile(mesh_out)
    r_max = np.sqrt(tri[..., 0]**2 + tri[..., 2]**2).max()
    print(f"Saved {mesh_out}: {len(bark)} wood tris, {n} leaf sprays (total {len(tri)}), "
          f"Y=[{tri[:,:,1].min():.2f}, {tri[:,:,1].max():.2f}] R_max={r_max:.2f}")

    bake_billboard_tiles(
        atlas,
        species_idx=5,
        bark=bark,
        leaves=leaves,
        rng=rng,
        wood_light_range=(0.66, 0.90),
        leaf_light_range=(0.58, 0.96),
        leaf_jitter=0.022,
    )


def main():
    rng = np.random.default_rng(107)

    copse_path = ASSETS / "copse.png"
    existing = np.array(Image.open(copse_path).convert("RGBA"))
    assert existing.shape[1] == 1024 and existing.shape[0] >= 4096, f"Unexpected copse.png shape: {existing.shape}"

    # Preserve kinds 0..3 (3 oaks + Silver Birch = top 4096 rows) and extend to 6 species (6144 rows).
    atlas = np.zeros((6144, 1024, 4), np.uint8)
    atlas[:4096] = existing[:4096]

    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        bake_alder(tmp, atlas, rng)
        bake_maple(tmp, atlas, rng)

    Image.fromarray(atlas).save(copse_path, optimize=True)
    print(f"Updated {copse_path} -> {atlas.shape[1]}x{atlas.shape[0]}")

    prepare_alder_bark()
    prepare_maple_bark()


if __name__ == "__main__":
    main()
