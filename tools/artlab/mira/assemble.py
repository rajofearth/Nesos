"""Join the single-atlas head to the body without re-exporting its skeleton or clips."""
import json
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
TARGET = ROOT / "target"
MODEL = ROOT / "assets/artlab/mira/mira.glb"


def read(path):
    raw = path.read_bytes()
    magic, version, size, count, kind = struct.unpack_from("<4sIII4s", raw)
    assert (magic, version, size, kind) == (b"glTF", 2, len(raw), b"JSON")
    doc = json.loads(raw[20:20 + count])
    length, kind = struct.unpack_from("<I4s", raw, 20 + count)
    data = raw[28 + count:]
    assert kind == b"BIN\0" and length == len(data) and len(doc["buffers"]) == 1
    return doc, data


def write(path, doc, data):
    doc["buffers"] = [{"byteLength": len(data)}]
    meta = json.dumps(doc, separators=(",", ":")).encode()
    meta += b" " * (-len(meta) % 4)
    tmp = path.with_suffix(".building.glb")
    tmp.write_bytes(struct.pack("<4sIII4s", b"glTF", 2, 28 + len(meta) + len(data),
                                len(meta), b"JSON") + meta +
                    struct.pack("<I4s", len(data), b"BIN\0") + data)
    read(tmp)
    tmp.replace(path)


def assemble(body, head, out):
    scene, data = read(body)
    face, atlas = read(head)
    # Limit the attachment format deliberately. A changed exporter must not
    # silently leave a face accessor pointing into the garment's buffer.
    assert len(face["meshes"]) == len(face["materials"]) == len(face["textures"]) == 1
    assert len(face["images"]) == 1 and not face.get("animations") and not face.get("skins")
    assert not face.get("extensionsUsed") and not face.get("samplers")
    keys = ("bufferViews", "accessors", "images", "textures", "materials", "meshes")
    offset = {key: len(scene.setdefault(key, [])) for key in keys}
    for view in face["bufferViews"]:
        view["byteOffset"] = view.get("byteOffset", 0) + len(data)
    for acc in face["accessors"]:
        assert "sparse" not in acc
        acc["bufferView"] += offset["bufferViews"]
    face["images"][0]["bufferView"] += offset["bufferViews"]
    face["textures"][0]["source"] += offset["images"]
    face["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["index"] += offset["textures"]
    for prim in face["meshes"][0]["primitives"]:
        prim["material"] += offset["materials"]
        prim["indices"] += offset["accessors"]
        for key in prim["attributes"]:
            prim["attributes"][key] += offset["accessors"]
    for key in keys:
        scene[key].extend(face[key])
    nodes = scene["nodes"]
    scene["scenes"][scene.get("scene", 0)]["nodes"].append(len(nodes))
    nodes.extend([
        dict(name="MiraHead", translation=[0, 1.302, -0.055], scale=[1.065]*3, children=[len(nodes) + 1]),
        dict(name="MiraPortrait", translation=[0, -1.323, 0.055], mesh=offset["meshes"]),
    ])
    write(out, scene, data + atlas)
    print(out, len(nodes), "nodes,", len(scene["meshes"]), "meshes")


if __name__ == "__main__":
    assemble(TARGET / "mira-body.glb", TARGET / "mira-head.glb", MODEL)
