"""Blender 5.3: blender -b --factory-startup --python-exit-code 1 -P tools/convert_wildlife.py

Pass -- <SurvivalProps directory> to override the FBX source. Each import starts
empty so another animal's actions can never be assigned to the current rig.
"""
import json
import math
from pathlib import Path
import struct
import sys

import bpy
import numpy as np
from mathutils import Quaternion, Vector

SOURCE = Path(sys.argv[sys.argv.index("--") + 1] if "--" in sys.argv else
              "P:/Unity-Projects/nesos/Assets/SurvivalProps")
OUT = Path(__file__).resolve().parents[1] / "assets/wildlife"
# Animation indices consumed by fauna.rs. The FBXs have 3, 3, 2, 2 actions.
ANIMALS = {
    "ForestDeer": ("deer", ["Idle", "Walk", "Run", "Graze", "Rest"]),
    "ForestFox": ("fox", ["Idle", "Walk", "Run"]),
    "ForestRabbit": ("rabbit", ["Idle", "Hop"]),
    "LakeDuck": ("duck", ["Idle", "Swim"]),
}


def deer_pose(rig, rest):
    """Author two slow looping poses on the original stag skeleton."""
    bones = rig.pose.bones
    action = bpy.data.actions.new("Rest" if rest else "Graze")
    rig.animation_data.action = action
    for b in bones:
        b.matrix_basis.identity()
    for frame in range(1, 98, 4):
        breath = math.sin((frame - 1) * math.tau / 96)

        def pitch(name, degrees):
            b = bones[name]
            axis = b.bone.matrix_local.to_quaternion().inverted() @ Vector((1, 0, 0))
            b.rotation_quaternion = Quaternion(axis, math.radians(degrees))
            b.keyframe_insert("rotation_quaternion", frame=frame)

        if rest:
            # Fold the knees back under the chest and tuck hocks forward.
            root = bones["Root"]
            root.location = root.bone.matrix_local.to_quaternion().inverted() @ Vector(
                (0, 0, -0.55 + breath * 0.005))
            root.keyframe_insert("location", frame=frame)
            for side in ("L", "R"):
                pitch("F" + side + "_Upper", 72)
                pitch("F" + side + "_Lower", -151)
                pitch("B" + side + "_Upper", -68)
                pitch("B" + side + "_Lower", 154)
            pitch("Neck1", -22 + 2 * breath)
            pitch("Head", -6 - breath)
        else:
            pitch("Spine1", -6)
            pitch("Spine2", -62)
            pitch("FL_Upper", 89)
            pitch("FR_Upper", 72)
            pitch("Neck1", -35 + 4 * breath)
            pitch("Neck2", -12 + 3 * breath)
            pitch("Head", 54 + 3 * math.sin((frame - 1) * math.tau / 24))
    action.use_fake_user = True


def textures(mesh):
    mat = mesh.active_material
    nodes = mat.node_tree.nodes
    bsdf = nodes.get("Principled BSDF")
    bsdf.inputs["Metallic"].default_value = 0
    bsdf.inputs["Specular IOR Level"].default_value = 0.28
    nodes.get("Normal Map").inputs["Strength"].default_value = 0.62
    mat.use_backface_culling = True
    for node in nodes:
        if node.type != "TEX_IMAGE":
            continue
        image = node.image
        assert image.packed_file and tuple(image.size) == (1024, 1024)
        # PNG is available in the stock Bevy build. Keep the albedo crisp,
        # downsample fine grain and use the original roughness as a matte mask.
        if "Roughness" in image.name:
            image.scale(256, 256)
            pixels = np.empty(256 * 256 * 4, np.float32)
            image.pixels.foreach_get(pixels)
            rgb = pixels.reshape(-1, 4)[:, :3]
            rgb[:] = 0.68 + 0.30 * rgb
            image.pixels.foreach_set(pixels)
        elif "Normal" in image.name:
            image.scale(512, 512)
        else:
            assert "Albedo" in image.name
            image.scale(768, 768)
        image.pack()


def order_clips(path, names):
    data = path.read_bytes()
    size, kind = struct.unpack_from("<I4s", data, 12)
    assert kind == b"JSON"
    doc = json.loads(data[20:20 + size])
    clips = {a["name"]: a for a in doc["animations"]}
    assert set(clips) == set(names), clips.keys()
    assert len(doc["skins"]) == 1 and len(doc["images"]) == 3
    doc["animations"] = [clips[n] for n in names]
    payload = json.dumps(doc, separators=(",", ":")).encode()
    payload += b" " * (-len(payload) % 4)
    binary = data[20 + size:]
    path.write_bytes(struct.pack("<4sIII4s", b"glTF", 2, 20 + len(payload) + len(binary),
                                 len(payload), kind) + payload + binary)


def convert(source, species, clips):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=str(SOURCE / (source + ".fbx")))
    rig = bpy.data.objects[source + "_Armature"]
    mesh = bpy.data.objects[source]
    # Metres, Blender +Y forward -> glTF/Bevy -Z. The mallard's feet
    # paddle below the water surface, so place its origin at the belly.
    assert rig.data.bones["Head"].head_local.y > rig.data.bones["Root"].head_local.y
    floor = min(v.co.z for v in mesh.data.vertices)
    print(source, len(mesh.data.loop_triangles), "tris", len(rig.data.bones), "bones", floor)
    origin = bpy.data.objects.new(species, None)
    bpy.context.scene.collection.objects.link(origin)
    rig.parent = origin
    origin.location.z -= 0.135 if species == "duck" else floor
    for a in list(bpy.data.actions):
        print(a.name, tuple(a.frame_range))
        a.name = a.name.split("|")[-1]
        a.use_fake_user = True
    if species == "deer":
        deer_pose(rig, False)
        deer_pose(rig, True)
    rig.animation_data.action = bpy.data.actions["Idle"]
    bpy.context.scene.frame_set(1)
    textures(mesh)
    path = OUT / (species + ".glb")
    bpy.ops.export_scene.gltf(
        filepath=str(path), export_format="GLB", export_yup=True,
        export_animation_mode="ACTIONS", export_anim_single_armature=True,
        export_anim_slide_to_zero=True, export_force_sampling=True,
        export_optimize_animation_size=True, export_frame_range=False,
        export_vertex_color="NONE", export_tangents=True,
    )
    order_clips(path, clips)


OUT.mkdir(exist_ok=True, parents=True)
for name, (animal, actions) in ANIMALS.items():
    convert(name, animal, actions)
