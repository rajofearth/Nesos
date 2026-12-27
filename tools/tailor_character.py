"""Run blender -b -P tools/tailor_character.py from the repo root.

Fit panels to the evaluated idle pose in metres. Export ordered quads instead
of glTF triangles so the runtime can reconstruct warp, weft and bias springs.
"""
from math import sin, cos, pi
from pathlib import Path
import random
import struct

import bpy

assets = Path.cwd() / "assets"
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(assets / "Male_Adult_05.glb"))
rig = bpy.data.objects["Bip01"]
assert rig.animation_data.action.name.startswith("0idle")
bpy.context.view_layer.update()


def joint(name):
    return rig.matrix_world @ rig.pose.bones["Bip01 " + name].head


neck, head = joint("Neck"), joint("Head")
span = (joint("L UpperArm") - joint("R UpperArm")).length
assert .39 < span < .44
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


def cloak(u, t):
    a = 2*u-1
    phase = 30*u + 1.3*sin(6*u+3*t) + .6*sin(12*t+u*11)*t
    pleat = sin(phase) + .34*sin(phase*2+.8) + .43*sin(17*u-3*t)
    sweep = .016*sin(t*4+u*6)
    x = a*(span*.56+.155*t) + sweep*t
    y = back+.042 + .11*t - .067*a*a + (.014+.023*t)*pleat
    z = -.056 - .03*a*a - t*(1.025-.168*a*a+.043*sin(9*u)+.014*sin(26*u))
    return x, y, z, (.65+.27*pleat+.12*t)*(.32+.68*min(1, t*3.3))


def mantle(u, t):
    # Open front, bias-cut yoke and a scalloped back hem.
    a = (u-.5)*5.56
    f = sin(13*a+.4+3*t) + .46*sin(21*a-t)
    r = sin(t*1.44)
    x = sin(a)*(.105+(.232+.012*f)*r)
    y = cos(a)*(.104+(.167+.015*f)*r)
    z = .047 - .115*r - t**3*(.142+.089*cos(a)+.027*cos(3*a)) + .009*f*t
    return x, y, z, .79+.15*f-.15*(1-t)


def scarf(u, t):
    a = (u-.5)*2*pi
    fold = sin(19*t+1.6*sin(a*2)+.45*cos(5*a+7*t))
    r = .102+.05*t+.008*fold+.009*sin(a*3+4*t)
    return (r*sin(a), r*cos(a)*(1+.39*t),
            .079-.128*t-.041*t*cos(a)+.014*sin(2*a+5*t), .68+.24*fold)


def hood(u, t):
    # The empty hood falls in nested bias folds over the back of the yoke.
    a = 2*u-1
    fold = sin(t*17+2.2*a*a+.48*sin(a*7+t*4))
    x = a*(.102+.068*sin(t*pi)-.067*t**3)+.021*t*t
    y = .156+.169*(1-(1-t)**5)-.042*a*a+.011*fold
    z = .038-.302*t+.096*t*a*a-.023*sin(6*u+t*4)*t
    return x, y, z, (.66+.24*fold)*(.36+.64*min(1,t*3.6))


panel(4, "Folded hood", 39, 24, neck, hood)
panel(0, "Gored wool cloak", 49, 35, neck, cloak)
panel(1, "Shoulder mantle", 73, 16, neck, mantle)
panel(2, "Linen wrap", 81, 22, neck, scarf)

# Tapered overlapping locks, with shorter broken flyaways over the crown.
rng = random.Random(295)
for i in range(220):
    az = rng.uniform(-1.76, 1.76)
    start = rng.uniform(.08, 1.22)
    end = rng.uniform(1.69, 2.98) - .24*abs(az)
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

(assets / "downs_tailoring.bin").write_bytes(output)
