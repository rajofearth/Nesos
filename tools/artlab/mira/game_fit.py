"""Adapt a local Humanoit Game GLB for Artlab's CPU expression viewer."""
import json
import struct
import sys
from pathlib import Path

import numpy as np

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


records = bytearray()
for node in doc["nodes"]:
    if "mesh" not in node:
        continue
    part = node["mesh"]
    mesh = doc["meshes"][part]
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
        a.update(min=hair.min(axis=0).tolist(), max=hair.max(axis=0).tolist())
        start = doc["bufferViews"][a["bufferView"]].get("byteOffset",0)+a.get("byteOffset",0)
        binary = binary[:start]+hair.tobytes()+binary[start+hair.nbytes:]
    if not mesh["primitives"][0].get("targets"):
        continue
    assert len(mesh["primitives"]) == 1
    primitive = mesh["primitives"][0]
    rest = positions(primitive["attributes"]["POSITION"])
    if node.get("name") == "Fitted body":
        # The editor supplies a root shadow under the groom. Restore it as
        # vertex pigment on the scalp, leaving ears and facial UVs intact.
        x, y, z = rest.T
        side = np.clip((.09-z)/.068, 0, 1)
        hairline = 1.674 - .050*side - .085*np.clip((-.005-z)/.063, 0, 1)
        hairline += .004*np.sin(118*x) - .007*np.exp(-(x/.025)**2)
        coverage = np.clip((y-hairline+.005)/.011, 0, 1)
        color = np.ones((len(rest),4), dtype="<f4")
        color[:,:3] -= coverage[:,None]*[.941,.938,.93]
        primitive["attributes"]["COLOR_0"] = len(doc["accessors"])
        doc["accessors"].append(dict(bufferView=len(doc["bufferViews"]),
                                     componentType=5126, count=len(rest), type="VEC4"))
        doc["bufferViews"].append(dict(buffer=0, byteOffset=len(binary),
                                       byteLength=color.nbytes, target=34962))
        binary += color.tobytes()
        doc["buffers"][0]["byteLength"] = len(binary)
    targets = dict(zip(mesh["extras"].pop("targetNames"), primitive.pop("targets"), strict=True))

    def delta(name):
        target = targets[name]
        return positions(target["POSITION"]) if "POSITION" in target else np.zeros_like(rest)

    blink = delta("eyeBlinkLeft") + delta("eyeBlinkRight")
    smile = delta("mouthSmileLeft") + delta("mouthSmileRight")
    smile += .37*(delta("cheekSquintLeft") + delta("cheekSquintRight"))
    gaze = delta("eyeLookInLeft") + delta("eyeLookOutRight")
    active = np.flatnonzero(np.any((blink != 0) | (smile != 0) | (gaze != 0), axis=1))
    for i in active:
        records.extend(struct.pack("<II12f", part, i, *rest[i], *blink[i], *smile[i], *gaze[i]))
    node["name"] = f"MiraMorph{part}"
    node.pop("weights", None)
    mesh.pop("weights", None)

if not records:
    raise ValueError("Expected the Game GLB with facial morphs")
for m in doc["materials"]:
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
