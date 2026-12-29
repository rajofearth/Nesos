"""Build Mira's standalone, skinned body GLB. Run from the repository root."""
from __future__ import annotations

import json
import math
import struct
import zlib
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter, ImageDraw

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "target" / "mira-body.glb"
RNG = np.random.default_rng(1406)

# Joint indices are also the authored rig contract. Positions are bind-pose world positions.
JOINTS = [
    ("MiraRoot", -1, (0, 0, 0)),
    ("Pelvis", 0, (0, .79, 0)),
    ("Spine", 1, (0, .97, 0)),
    ("Chest", 2, (0, 1.17, 0)),
    ("Neck", 3, (0, 1.305, -.045)),
    ("Head", 4, (0, 1.305, -.045)),
    ("Shoulder.L", 3, (-.19, 1.205, 0)),
    ("UpperArm.L", 6, (-.22, 1.135, 0)),
    ("Forearm.L", 7, (-.285, .91, .025)),
    ("Hand.L", 8, (-.385, .725, .055)),
    ("Thumb.L", 9, (-.424, .695, .09)),
    ("Index.L", 9, (-.418, .655, .125)),
    ("Middle.L", 9, (-.396, .645, .13)),
    ("Ring.L", 9, (-.374, .649, .125)),
    ("Pinky.L", 9, (-.354, .662, .115)),
    ("Shoulder.R", 3, (.19, 1.205, 0)),
    ("UpperArm.R", 15, (.22, 1.135, 0)),
    ("Forearm.R", 16, (.285, .91, .025)),
    ("Hand.R", 17, (.385, .725, .055)),
    ("Thumb.R", 18, (.424, .695, .09)),
    ("Index.R", 18, (.418, .655, .125)),
    ("Middle.R", 18, (.396, .645, .13)),
    ("Ring.R", 18, (.374, .649, .125)),
    ("Pinky.R", 18, (.354, .662, .115)),
    ("Thigh.L", 1, (-.105, .715, .005)),
    ("Shin.L", 24, (-.112, .36, .015)),
    ("Foot.L", 25, (-.112, .105, .055)),
    ("Toe.L", 26, (-.112, .09, .135)),
    ("Thigh.R", 1, (.115, .715, .005)),
    ("Shin.R", 28, (.125, .36, -.015)),
    ("Foot.R", 29, (.125, .105, -.005)),
    ("Toe.R", 30, (.125, .09, .075)),
]
J = {x[0]: i for i, x in enumerate(JOINTS)}
PARENTS = {x[0]: x[1] for x in JOINTS}
WORLD = np.array([x[2] for x in JOINTS], dtype=np.float64)

MAT_NAMES = ["Sun-warmed skin", "Washed apricot cotton", "Apricot rib collar", "Worn indigo denim", "Dark leather shoes", "Canvas laces"]
parts: dict[int, list[tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray, np.ndarray]]] = {i: [] for i in range(len(MAT_NAMES))}


def smooth(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def add(vertices, faces, material, joints, weights=None, uv=None):
    v = np.asarray(vertices, dtype=np.float32)
    f = np.asarray(faces, dtype=np.uint32)
    if not len(v) or not len(f):
        return
    n = np.zeros_like(v)
    tri = v[f]
    fn = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
    for k in range(3):
        np.add.at(n, f[:, k], fn)
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-8)
    if uv is None:
        # Stable planar projection; surface grain stays attached to each piece.
        uv = np.stack((.5 + v[:, 0] * 1.6, .5 + v[:, 1] * 1.4), axis=1)
    ji = np.zeros((len(v), 4), dtype=np.uint16)
    wt = np.zeros((len(v), 4), dtype=np.float32)
    if callable(joints):
        ji, wt = joints(v)
    else:
        ji[:, 0] = J[joints]
        wt[:, 0] = 1
    parts[material].append((v, n, np.asarray(uv, dtype=np.float32), ji, wt, f))


def ellipsoid(center, scale, material, joint, seg=32, rings=20, uvrect=(0, 0, 1, 1)):
    c = np.array(center, float)
    s = np.array(scale, float)
    vertices, uvs, faces = [], [], []
    for iy in range(rings + 1):
        phi = -math.pi / 2 + math.pi * iy / rings
        for ix in range(seg + 1):
            th = 2 * math.pi * ix / seg
            vertices.append(c + s * np.array([math.cos(phi) * math.sin(th), math.sin(phi), math.cos(phi) * math.cos(th)]))
            uvs.append([uvrect[0] + (uvrect[2] - uvrect[0]) * ix / seg, uvrect[1] + (uvrect[3] - uvrect[1]) * iy / rings])
    for iy in range(rings):
        for ix in range(seg):
            a = iy * (seg + 1) + ix
            faces.extend(((a, a + 1, a + seg + 2), (a, a + seg + 2, a + seg + 1)))
    add(vertices, faces, material, joint, uv=uvs)


def chain_weights(chain, tvalues):
    # Smooth, normalized two-bone weights along a limb's centerline parameter.
    outj = np.zeros((len(tvalues), 4), dtype=np.uint16)
    outw = np.zeros((len(tvalues), 4), dtype=np.float32)
    if len(chain) == 1:
        outj[:, 0] = J[chain[0]]
        outw[:, 0] = 1
        return outj, outw
    for i, t in enumerate(tvalues):
        seg = min(len(chain) - 2, max(0, int(t * (len(chain) - 1))))
        local = t * (len(chain) - 1) - seg
        outj[i, :2] = (J[chain[seg]], J[chain[seg + 1]])
        outw[i, :2] = (1 - local, local)
    return outj, outw


def tube(points, widths, depths, material, chain, sides=20, steps_per=8, front=(0, 0, 1)):
    points = np.array(points, dtype=float)
    seglens = np.linalg.norm(np.diff(points, axis=0), axis=1)
    dist = np.r_[0, np.cumsum(seglens)]
    ts = np.linspace(0, 1, max(3, int(dist[-1] / .012)), dtype=float)
    ps = np.column_stack([np.interp(ts, dist / dist[-1], points[:, a]) for a in range(3)])
    ws, ds = np.interp(ts, np.linspace(0, 1, len(widths)), widths), np.interp(ts, np.linspace(0, 1, len(depths)), depths)
    vertices, uv, faces = [], [], []
    front = np.array(front, dtype=float)
    for i, (p, t, w, d) in enumerate(zip(ps, ts, ws, ds)):
        lo, hi = max(0, i - 1), min(len(ps) - 1, i + 1)
        tangent = ps[hi] - ps[lo]
        tangent /= max(np.linalg.norm(tangent), 1e-9)
        side = np.cross(tangent, front)
        if np.linalg.norm(side) < .05:
            side = np.array([1., 0., 0.])
        side /= np.linalg.norm(side)
        normal = np.cross(side, tangent)
        normal /= max(np.linalg.norm(normal), 1e-9)
        for j in range(sides + 1):
            a = 2 * math.pi * j / sides
            vertices.append(p + side * (w * math.cos(a)) + normal * (d * math.sin(a)))
            uv.append([j / sides, t])
        if i:
            for j in range(sides):
                a = (i - 1) * (sides + 1) + j
                faces.extend(((a, a + sides + 2, a + 1), (a, a + sides + 1, a + sides + 2)))
    ji, wt = chain_weights(chain, np.repeat(ts, sides + 1))
    add(vertices, faces, material, lambda _: (ji, wt), uv=uv)


def build_geometry():
    from clothes import clothes
    clothes(add)
    # Bare legs carry a restrained, believable weight shift and slight different foot angles.
    for side, suffix in ((-1,"L"),(1,"R")):
        xhip = -.102 if side < 0 else .116
        xknee = -.112 if side < 0 else .125
        xankle = -.112 if side < 0 else .125
        ztoe = .035 if side < 0 else -.018
        # Low leather shoe: stitched welt, rounded toe, tongue, and crossed laces.
        ellipsoid((xankle,.065,ztoe+.048),(.055,.047,.121),4,f"Foot.{suffix}",seg=32,rings=18)
        ellipsoid((xankle,.031,ztoe+.045),(.057,.014,.125),4,f"Foot.{suffix}",seg=32,rings=10)
        ellipsoid((xankle,.088,ztoe+.04),(.034,.018,.065),5,f"Foot.{suffix}",seg=20,rings=10)
        for k in range(4):
            yy=.116-k*.011; zz=ztoe+.015+k*.025
            # paired short diagonal bars across the shoe tongue
            tube([(xankle-.026,yy,zz),(xankle+.026,yy-.003,zz+.012)], [.0028,.0022], [.002,.0018], 5, [f"Foot.{suffix}"], sides=6, steps_per=2)
        # One tiny matte eyelet on each side of the tongue row.
        for k in range(3):
            yy=.116-k*.011; zz=ztoe+.012+k*.024
            for dx in (-.031,.031):
                ellipsoid((xankle+dx,yy,zz),(.004,.004,.004),5,f"Foot.{suffix}",seg=8,rings=6)

    from fit import fit_body
    fit_body(add,J,WORLD)


def texture(seed, base, size=512):
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:size,0:size]
    broad = rng.normal(0, 1, (size,size)).astype(np.float32)
    im = Image.fromarray(np.uint8(np.clip((broad+3)*42,0,255))).filter(ImageFilter.GaussianBlur(13))
    b = (np.asarray(im, dtype=np.float32)-128)/46
    fine = rng.normal(0, 1.2, (size,size))
    grain = b*2.1 + fine
    if seed == 11: # skin: broad warm/cool brush scumble, faint and non-photographic
        strokes = np.sin(x*.023 + np.sin(y*.014)*2)*1.4 + np.sin(y*.031+x*.008)*.8
        grain += strokes
    elif seed == 22: # cotton: low contrast irregular warp and weft
        grain += 5*np.sin(x*.056+y*.014)+3*np.cos(x*.14-y*.016)+.65*np.sin(x*.22) + .42*np.sin(y*.25) + .5*np.sin(x*.013+y*.02)
    elif seed == 33: # denim: soft diagonal twill with broad dye variation
        grain += 4*np.sin((x+y)*1.81)+3*np.sin(y*.054)+.55*np.sin((x+y)*.17) + .7*np.sin(x*.012-y*.009)
    elif seed == 44: # leather: sparse, long soft mottles
        grain += .75*np.sin(y*.026+x*.005)+.55*np.sin(y*.011-x*.021)
    elif seed == 55:
        grain += .45*np.sin(x*.2+y*.08)
    arr = np.empty((size,size,4), np.uint8)
    for c in range(3):
        arr[:,:,c]=np.uint8(np.clip(base[c] + grain*(.85 if c==1 else .72),0,255))
    arr[:,:,3]=255
    return Image.fromarray(arr,"RGBA")


def make_atlas():
    # Five broad hand-painted material tiles share a single glTF image.
    im=Image.new("RGBA",(1024,1024),(0,0,0,255))
    tiles=[(11,(202,136,103)),(22,(194,113,83)),(22,(167,88,67)),(33,(73,83,91)),(44,(49,43,39)),(55,(177,158,134))]
    for i,(seed,color) in enumerate(tiles):
        tx=(i%3)*341; ty=(i//3)*512
        tile=texture(seed,color,512).resize((341,512),Image.Resampling.LANCZOS)
        im.paste(tile,(tx,ty))
    # Sparse stitch flecks along hems are also available in the cotton tile; geometry supplies seam lines.
    return im


def material_uv(material, uv):
    # Map each authored material onto its own region in the packed atlas.
    tile = {0:(0,0),1:(1,0),2:(2,0),3:(0,1),4:(1,1),5:(2,1)}[material]
    col,row=tile
    uv=np.asarray(uv,float)
    return np.column_stack(((col+.04+np.mod(uv[:,0],1)*.92)/3, (row+.035+np.mod(uv[:,1],1)*.93)/2))


def pack_glb():
    build_geometry()
    blob=bytearray(); views=[]; accessors=[]
    def align(n=4):
        while len(blob)%n: blob.append(0)
    def view(data,target=None):
        align(4); start=len(blob); blob.extend(data)
        d={"buffer":0,"byteOffset":start,"byteLength":len(data)}
        if target is not None: d["target"]=target
        views.append(d); return len(views)-1
    def accessor(data,typ,component,target=None,minmax=False):
        a=np.ascontiguousarray(data,dtype={5126:np.float32,5123:np.uint16,5125:np.uint32}[component])
        k=view(a.tobytes(),target)
        ac={"bufferView":k,"componentType":component,"count":len(a),"type":typ}
        if minmax:
            ac["min"]=a.min(axis=0).astype(float).tolist(); ac["max"]=a.max(axis=0).astype(float).tolist()
        accessors.append(ac); return len(accessors)-1
    mats=[]; imgs=[]
    atlas=make_atlas()
    import io
    stream=io.BytesIO(); atlas.save(stream,format="PNG",optimize=True)
    image_view=view(stream.getvalue())
    imgs.append({"name":"Mira painterly material atlas","bufferView":image_view,"mimeType":"image/png"})
    gltf_textures=[{"sampler":0,"source":0}]
    colors=[(1,1,1,1)]*6
    rough=[.84,.88,.91,.90,.82,.91]
    for i,name in enumerate(MAT_NAMES):
        mats.append({"name":name,"pbrMetallicRoughness":{"baseColorFactor":list(colors[i]),"baseColorTexture":{"index":0},"metallicFactor":0,"roughnessFactor":rough[i]},"doubleSided":True})
    meshes=[]; mesh_nodes=[]
    for mi, group in parts.items():
        if not group: continue
        vs=np.concatenate([p[0] for p in group]); ns=np.concatenate([p[1] for p in group]); uvs=np.concatenate([material_uv(mi,p[2]) for p in group]); jis=np.concatenate([p[3] for p in group]); wts=np.concatenate([p[4] for p in group]); fs=[]; off=0
        for p in group:
            fs.append(p[5]+off); off+=len(p[0])
        ix=np.concatenate(fs).astype(np.uint32).reshape(-1)
        prim={"attributes":{"POSITION":accessor(vs,"VEC3",5126,34962,True),"NORMAL":accessor(ns,"VEC3",5126,34962),"TEXCOORD_0":accessor(uvs,"VEC2",5126,34962),"JOINTS_0":accessor(jis,"VEC4",5123,34962),"WEIGHTS_0":accessor(wts,"VEC4",5126,34962)},"indices":accessor(ix,"SCALAR",5125,34963),"material":mi,"mode":4}
        meshes.append({"name":f"MiraBody_{mi}","primitives":[prim]})
        mesh_nodes.append({"name":f"MiraBody_{mi}","mesh":len(meshes)-1,"skin":0})
    # Joints use local transforms from the authored global bind positions.
    nodes=[]
    for idx,(name,parent,pos) in enumerate(JOINTS):
        local=WORLD[idx] if parent<0 else WORLD[idx]-WORLD[parent]
        nodes.append({"name":name,"translation":local.tolist()})
    for idx,(_,parent,_) in enumerate(JOINTS):
        if parent>=0: nodes[parent].setdefault("children",[]).append(idx)
    firstmesh=len(nodes)
    nodes.extend(mesh_nodes)
    # Inverse bind matrices are column-major matrices that translate each joint origin to world origin.
    ibm=[]
    for p in WORLD:
        mat=np.eye(4); mat[:3,3]=-p; ibm.append(mat.T.reshape(-1))
    ibm_accessor=accessor(np.asarray(ibm,dtype=np.float32),"MAT4",5126)
    root_children=list(range(1,len(JOINTS))) + list(range(firstmesh,len(nodes)))
    nodes[0]["children"]=root_children
    # Reparent all bones correctly: remove the broad root links except actual root children.
    nodes[0]["children"]=[1]
    gltf={"asset":{"version":"2.0","generator":"Nesos Mira body.py"},"scene":0,"scenes":[{"nodes":[0]+list(range(firstmesh,len(nodes)))}],"nodes":nodes,"meshes":meshes,"skins":[{"name":"MiraBodyRig","inverseBindMatrices":ibm_accessor,"skeleton":0,"joints":list(range(len(JOINTS)))}],"materials":mats,"textures":gltf_textures,"images":imgs,"samplers":[{"magFilter":9729,"minFilter":9987,"wrapS":10497,"wrapT":10497}],"accessors":accessors,"bufferViews":views,"buffers":[{"byteLength":len(blob)}]}
    # Ensure each skin mesh node is a scene root and not accidentally in the skeleton hierarchy.
    raw=json.dumps(gltf,separators=(",",":"),ensure_ascii=False).encode("utf-8")
    raw += b" "*((4-len(raw)%4)%4)
    align(4); binary=bytes(blob)
    total=12+8+len(raw)+8+len(binary)
    OUT.parent.mkdir(parents=True,exist_ok=True)
    with OUT.open("wb") as f:
        f.write(struct.pack("<4sII",b"glTF",2,total));f.write(struct.pack("<I4s",len(raw),b"JSON"));f.write(raw);f.write(struct.pack("<I4s",len(binary),b"BIN\x00"));f.write(binary)
    return len(nodes), sum(len(p[0]) for group in parts.values() for p in group), sum(len(p[5]) for group in parts.values() for p in group)


if __name__ == "__main__":
    nodes, verts, tris = pack_glb()
    print(f"wrote {OUT.relative_to(ROOT)} | {nodes} nodes | {verts:,} vertices | {tris:,} triangles")
