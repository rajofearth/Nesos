"""Run blender -b -P tools/tailor_character.py from the repo root.

Fit panels to the evaluated idle pose in metres. Export ordered quads instead
of glTF triangles so the runtime can reconstruct warp, weft and bias springs.
"""
from math import sin, cos, pi
from pathlib import Path
import random
import struct

import bpy
import sys

ranger = "--ranger" in sys.argv

assets = Path.cwd() / "assets"
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(assets / ("Female_Adult_04.glb" if ranger else "Male_Adult_05.glb")))
rig = bpy.data.objects["Bip01"]
assert rig.animation_data.action.name.startswith("0idle")
bpy.context.view_layer.update()


def joint(name):
    return rig.matrix_world @ rig.pose.bones["Bip01 " + name].head


neck, head = joint("Neck"), joint("Head")
span = (joint("L UpperArm") - joint("R UpperArm")).length
assert .28 < span < .48
body = next(o for o in bpy.context.scene.objects if o.type == "MESH" and o.data.materials)
vertices = body.evaluated_get(bpy.context.evaluated_depsgraph_get()).data.vertices
points = [body.matrix_world @ v.co for v in vertices]
crown = max(p.z for p in points) - head.z
back = max(p.y for p in points if abs(p.x) < .19 and 1.1 < p.z < 1.48) - neck.y
print("Shoulders, crown, back", span, crown, back)
output = bytearray()


def panel(kind, name, width, rows, anchor, sample):
    # X across the back, Y pointing back, Z up. Rust consumes glTF coordinates.
    xyz, colors, faces = [], [], []
    for j in range(rows):
        for i in range(width):
            x, y, z, shade = sample(i/(width-1), j/(rows-1))
            xyz.append((x, y, z))
            colors.append(shade)
            a = j*width+i
            if i and j:
                faces.append((a-width-1, a-width, a, a-1))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(xyz, [], faces)
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.location = anchor
    output.extend(struct.pack("<BBB", kind, width, rows))
    for v, shade in zip(mesh.vertices, colors):
        x, y, z = v.co
        output.extend(struct.pack("<4f", x, z, -y, shade))


# Tapered overlapping locks, with shorter broken flyaways over the crown.
rng = random.Random(295)
for i in range(220):
    az = rng.uniform(-1.76, 1.76)
    start = rng.uniform(.08, 1.22)
    end = rng.uniform(1.62, 2.32) - .24*abs(az)
    thick = rng.uniform(.002, .011) * (1 if i < 148 else .36)
    shade = rng.uniform(.36, 1.34)
    phase = rng.uniform(0, 6.28)
    layer = rng.uniform(0, .012)

    def lock(u, t):
        angle = start + (end-start)*t
        arc = min(1.57, angle)
        a = az+.19*sin(2.6*angle+.8)+.055*sin(7*t+phase)
        r = (.098+layer+.004*sin(phase+9*t))*sin(arc)
        w = (2*u-1)*thick*(1-t**2.7)
        x = r*sin(a)+w*cos(a)
        y = r*cos(a)-w*sin(a)-.033+.036*sin(arc)+.009*t*t
        z = .096+(crown-.091+layer)*cos(arc)-.103*max(0,angle-1.57)
        return x, y, z, shade*(.66+.34*sin(pi*t))

    panel(3, "Lock", 2, 13, head, lock)
if ranger:
    for i in range(100):
        phase = rng.uniform(0,2*pi)
        length = rng.uniform(.49,.68)
        offset = rng.uniform(.008,.039)
        def tail(u,t):
            x = offset*cos(phase) + .058*sin(5*t)*t + .018*sin(8*t+phase)*t + (u-.5)*.017*(1-t**3)
            y = .091 + .19*(1-(1-t)**4) + offset*sin(phase) + .026*sin(7*t+phase)*t
            z = .175+.055*sin(pi*t)-length*t**1.25
            return x,y,z,.77+.19*cos(phase)
        panel(3, "Ponytail", 2, 21, head, tail)

(assets / ("downs_ranger.bin" if ranger else "downs_tailoring.bin")).write_bytes(output)
