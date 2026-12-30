"""Adapt a local Humanoit Game GLB for Artlab's CPU expression viewer."""
import json
import struct
import sys
from pathlib import Path

import numpy as np
from likeness import sculpt, lids

source, destination = map(Path, sys.argv[1:])
if source.resolve() == destination.resolve():
    raise ValueError("Keep the original Game GLB")
data = source.read_bytes()
size = struct.unpack_from("<I", data, 12)[0]
doc = json.loads(data[20:20+size])
binary = data[28+size:]


def array(entry, count, dtype, width=1):
    view = doc["bufferViews"][entry["bufferView"]]
    start = view.get("byteOffset", 0) + entry.get("byteOffset", 0)
    if "byteStride" in view and view["byteStride"] != width*np.dtype(dtype).itemsize:
        raise ValueError("Expected packed Humanoit attributes")
    return np.frombuffer(binary, dtype, count*width, start).reshape(count, width)


def positions(index):
    a = doc["accessors"][index]
    assert a["type"] == "VEC3" and a["componentType"] == 5126
    count = a["count"]
    result = (array(a, count, "<f4", 3).copy() if "bufferView" in a
              else np.zeros((count, 3), dtype="<f4"))
    if "sparse" in a:
        sparse = a["sparse"]
        ids = sparse["indices"]
        dtype = {5121:"u1", 5123:"<u2", 5125:"<u4"}[ids["componentType"]]
        rows = array(ids, sparse["count"], dtype).ravel()
        result[rows] = array(sparse["values"], sparse["count"], "<f4", 3)
    return result


def recolor(primitive, color):
    global binary
    primitive["attributes"]["COLOR_0"] = len(doc["accessors"])
    doc["accessors"].append(dict(bufferView=len(doc["bufferViews"]),
                                 componentType=5126, count=len(color), type="VEC4"))
    doc["bufferViews"].append(dict(buffer=0, byteOffset=len(binary),
                                  byteLength=color.nbytes, target=34962))
    binary += color.tobytes()
    doc["buffers"][0]["byteLength"] = len(binary)


def update_positions(index, points):
    global binary
    a = doc["accessors"][index]
    a.update(min=points.min(axis=0).tolist(), max=points.max(axis=0).tolist())
    start = doc["bufferViews"][a["bufferView"]].get("byteOffset",0)+a.get("byteOffset",0)
    binary = binary[:start]+points.tobytes()+binary[start+points.nbytes:]


def hair_slide(mesh):
    """Two curved enamel ribs across the gathered lock, in head bind space."""
    global binary
    def attribute(values, kind, component=5126):
        global binary
        values = np.asarray(values, dtype="<f4" if component == 5126 else "<u2")
        meta = dict(bufferView=len(doc["bufferViews"]), componentType=component,
                    count=len(values), type=kind)
        if kind == "VEC3":
            meta.update(min=values.min(axis=0).tolist(), max=values.max(axis=0).tolist())
        doc["accessors"].append(meta)
        doc["bufferViews"].append(dict(buffer=0, byteOffset=len(binary), byteLength=values.nbytes))
        binary += values.tobytes()
        doc["buffers"][0]["byteLength"] = len(binary)
        return len(doc["accessors"])-1

    base = mesh["primitives"][0]["attributes"]
    joint = doc["accessors"][base["JOINTS_0"]]
    head = array(joint, 1, "u1" if joint["componentType"] == 5121 else "<u2",4)[0]
    points, normals, indices = [], [], []
    across = np.array([.46,.81,-.36])
    out = np.array([.68,-.06,.73])
    axis = np.cross(across,out)
    for offset in [-.0022,.0022]:
        for j, u in enumerate(np.linspace(-1,1,17)):
            center = [.115,1.635,.061] + across*u*.014 + axis*offset - out*.006*u*u
            for k, angle in enumerate(np.linspace(0,2*np.pi,10,endpoint=False)):
                n = axis*np.cos(angle)+out*np.sin(angle)
                i = len(points)
                points.append(center+n*.0026*min(1,(1.02-abs(u))*9))
                normals.append(n)
                if j:
                    h = i+1 if k<9 else i-9
                    indices.extend([i-10,h-10,i,i,h-10,h])
    attrs = dict(POSITION=attribute(points,"VEC3"), NORMAL=attribute(normals,"VEC3"),
                 JOINTS_0=attribute([head]*len(points),"VEC4",5123),
                 WEIGHTS_0=attribute([[1,0,0,0]]*len(points),"VEC4"))
    mesh["primitives"].append(dict(attributes=attrs, indices=attribute(indices,"SCALAR",5123),
                                   material=len(doc["materials"])))
    doc["materials"].append(dict(name="Amber slide", doubleSided=True,
                                 pbrMetallicRoughness=dict(baseColorFactor=[.92,.35,.048,1],
                                                          metallicFactor=.16,roughnessFactor=.4)))


def dress_strands(primitive):
    # Each of Humanoit's 24 samples has a left and right ribbon edge.
    index = primitive["attributes"]["POSITION"]
    points = positions(index)
    strips = points.reshape(-1,24,2,3)
    from groom import groom
    color, normals = groom(strips)
    count = len(strips)
    update_positions(primitive["attributes"]["NORMAL"], normals.reshape(-1,3))
    mat = doc["materials"][primitive["material"]]
    mat["pbrMetallicRoughness"].update(baseColorFactor=[.23,.20,.18,1],roughnessFactor=.85)
    update_positions(index, points)
    recolor(primitive,color.reshape(-1,4))
    print(count, "hair strands")


records = bytearray()
for node in doc["nodes"]:
    if "mesh" not in node:
        continue
    part = node["mesh"]
    mesh = doc["meshes"][part]
    if node.get("name") == "Hair strands":
        dress_strands(mesh["primitives"][0])
        hair_slide(mesh)
    if node.get("name") == "Baked hair cards":
        # Broaden the bob and lift the part. Keep the roots at the temples.
        index = mesh["primitives"][0]["attributes"]["POSITION"]
        a = doc["accessors"][index]
        hair = positions(index)
        x, y, z = hair.T
        crown = np.clip((y-1.62)/.09, 0, 1)
        outer = np.clip((np.abs(x)-.063)/.046, 0, 1)
        x *= 1 + .14*outer + .06*crown
        z += .016*crown*np.clip(z/.068, 0, 1)
        y += crown*(.019+.006*np.sin(62*x)) - outer*.009
        update_positions(index, hair)
    if node["name"] in ("Tour tee","Sand track shorts"):
        # Fit all panels with the same deformation so seams stay welded.
        seen = {}
        for panel in mesh["primitives"]:
            idx=panel["attributes"]["POSITION"]
            if idx in seen:
                panel["attributes"]["COLOR_0"] = seen[idx]
                continue
            points=positions(idx)
            x,y,z=points.T
            tint=np.ones((len(points),4),dtype="<f4")
            if node["name"]=="Tour tee":
                hem=np.clip((1.19-y)/.19,0,1)
                x *= 1+.075*hem
                z += .013*hem*np.tanh(z*35)
                y -= hem*(.022+.039*np.clip((z+.025)/.14,0,1))
                tint[:,:3] *= [.76,.73,.82]
            else:
                lower = np.clip((.84-y)/.14,0,1)
                y -= .012*lower
                band = np.clip((.719-y)*420,0,1)
                tint[:,:3] *= [.93,.81,.72]
                tint[:,:3] += band[:,None]*[.63,.52,.38]
            update_positions(idx,points)
            recolor(panel,tint)
            seen[idx]=panel["attributes"]["COLOR_0"]
    if not mesh["primitives"][0].get("targets"):
        continue
    assert len(mesh["primitives"]) == 1
    primitive = mesh["primitives"][0]
    rest = positions(primitive["attributes"]["POSITION"])
    if node.get("name") in ("Fitted body", "Teeth"):
        # In the front study the chin sits 134 pixels below the eyes at
        # 77 px pupil separation. Taper the correction away into the neck.
        x,y,z = rest.T
        mask = np.clip((y-1.38)/.075,0,1)*np.clip((z+.015)/.071,0,1)
        x *= 1-.12*mask*np.exp(-((y-1.516)/.023)**2-(x/.041)**4)
        y += .087*np.maximum(1.596-y,0)*mask
        # The illustrated upper lip peaks either side of the philtrum.
        lip = np.exp(-(x/.024)**4-((y-1.523)/.012)**2)*np.clip((z-.093)/.014,0,1)
        y += lip*((y-1.523)*.36 + .00065*np.exp(-((abs(x)-.008)/.006)**2))
        z += .0016*lip
        update_positions(primitive["attributes"]["POSITION"],rest)
    if node.get("name") == "Individual brow hairs":
        x,y,z = rest.T
        arc = np.polyval(np.polyfit(abs(x),y,3),abs(x))
        y += 1.13*(y-arc) + .0015 - .001*np.exp(-((abs(x)-.019)/.011)**2)
        z += .0008
        update_positions(primitive["attributes"]["POSITION"],rest)
    sculpt(node["name"], rest)
    if node.get("name") == "Fitted body":
        # The editor supplies a root shadow under the groom. Restore it as
        # vertex pigment on the scalp, leaving ears and facial UVs intact.
        x, y, z = rest.T
        side = np.clip((.09-z)/.068, 0, 1)
        hairline = 1.674 - .050*side - .085*np.clip((-.005-z)/.063, 0, 1)
        hairline += .004*np.sin(118*x) - .007*np.exp(-(x/.025)**2)
        coverage = np.clip((y-hairline+.003)/.012, 0, 1)
        color = np.ones((len(rest),4), dtype="<f4")
        color[:,:3] -= coverage[:,None]*[.941,.938,.93]
        blush = np.exp(-((y-1.574)/.021)**2-((abs(x)-.041)/.033)**2)*np.clip((z-.06)/.03,0,1)
        color[:,1] *= 1-.066*blush
        color[:,2] *= 1-.055*blush
        stipple = np.random.default_rng(58).random(len(rest))
        freckles = np.where(stipple>.884,.55,.04)*np.exp(-((y-1.573)/.019)**2)
        freckles *= np.clip((z-.076)/.022,0,1)*np.clip((.079-abs(x))/.026,0,1)
        color[:,:3] *= 1-freckles[:,None]*[.65,.90,.86]
        # The face sheet emphasizes the nasal tip, chin and lower lip with
        # small warm highlights. Bake them in object space so they follow the rig.
        tip = np.exp(-(x/.006)**2-((y-1.561)/.0038)**2)*np.clip((z-.139)/.009,0,1)
        chin = np.exp(-(x/.021)**2-((y-1.489)/.016)**2)*np.clip((z-.094)/.026,0,1)
        lower = np.exp(-(x/.018)**2-((y-1.513)/.004)**2)*np.clip((z-.120)/.010,0,1)
        mouth = np.exp(-(x/.029)**4-((y-1.523)/.012)**4)*np.clip((z-.120)/.010,0,1)
        color[:,:3] *= 1 + (tip*1.5+chin*.26+lower*.23)[:,None]*[.77,1.,1.]
        color[:,1] *= 1+.15*mouth
        color[:,0] *= 1-.075*mouth
        orbit = np.exp(-((abs(x)-.036)/.023)**2-((y-1.589)/.005)**2)*np.clip((z-.074)/.025,0,1)
        line = np.exp(-((abs(x)-.013)/.006)**2-((y-1.548)/.0035)**2)*np.clip((z-.121)/.01,0,1)
        color[:,:3] *= (1-.15*orbit-.31*line)[:,None]
        recolor(primitive,color)
    targets = dict(zip(mesh["extras"].pop("targetNames"), primitive.pop("targets"), strict=True))

    def delta(name):
        target = targets[name]
        return positions(target["POSITION"]) if "POSITION" in target else np.zeros_like(rest)

    blink = delta("eyeBlinkLeft") + delta("eyeBlinkRight")
    smile = delta("mouthSmileLeft") + delta("mouthSmileRight")
    smile += .125*delta("jawOpen") + .09*(delta("mouthUpperUpLeft")+delta("mouthUpperUpRight"))
    smile += .20*(delta("eyeSquintLeft")+delta("eyeSquintRight"))
    smile += .48*(delta("cheekSquintLeft") + delta("cheekSquintRight"))
    gaze = delta("eyeLookInLeft") + delta("eyeLookOutRight")
    for displacement in (blink,smile,gaze):
        displacement += rest
        lids(displacement)
    lids(rest)
    for displacement in (blink,smile,gaze):
        displacement -= rest
    update_positions(primitive["attributes"]["POSITION"],rest)
    active = np.flatnonzero(np.any((blink != 0) | (smile != 0) | (gaze != 0), axis=1))
    for i in active:
        records.extend(struct.pack("<II12f", part, i, *rest[i], *blink[i], *smile[i], *gaze[i]))
    node["name"] = "MiraSkin" if part==0 else f"MiraMorph{part}"
    if doc["materials"][primitive["material"]]["name"] == "Cornea and iris":
        node["name"] = f"MiraEye{part}"
    node.pop("weights", None)
    mesh.pop("weights", None)

if not records:
    raise ValueError("Expected the Game GLB with facial morphs")
for m in doc["materials"]:
    if m.get("name") == "Enamel and gums":
        m["pbrMetallicRoughness"]["baseColorFactor"] = [.36,.28,.23,1.]
    if m.get("alphaMode") == "BLEND":
        m.update(alphaMode="MASK", alphaCutoff=.24, doubleSided=True)
    if m.get("name") == "Fitted cards":
        m.pop("extensions", None)
        m['alphaCutoff'] = .025
        m["pbrMetallicRoughness"]["roughnessFactor"] = 1.
        m["emissiveFactor"] = [.032, .014, .008]

header = json.dumps(doc, separators=(",", ":")).encode()
header += b" "*(-len(header)%4)
output = struct.pack("<4sIII4s", b"glTF", 2, 28+len(binary)+len(header), len(header), b"JSON")
destination.write_bytes(output + header + struct.pack("<I4s",len(binary),b"BIN\0") + binary)
destination.with_suffix(".shapes").write_bytes(records)
print(len(records)//56, "animated vertices")
