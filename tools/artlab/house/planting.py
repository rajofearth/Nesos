"""Hand-placed olive limbs and flowering branches for the courtyard."""
from math import cos, pi, sin

from PIL import Image, ImageFilter, ImageOps

import numpy as np
import trimesh as tm


def limb(points, add, *, textured=True):
    """Sweep a continuous tapered, fluted section through the authored knots."""
    knots = np.asarray(points)
    samples = []
    for i in range(len(knots)-1):
        a,b,c,d = knots[[max(i-1,0),i,i+1,min(i+2,len(knots)-1)]]
        for t in (0, .25, .5, .75):
            position = .5*((2*b[:3])+(-a[:3]+c[:3])*t
                          +(2*a[:3]-5*b[:3]+4*c[:3]-d[:3])*t*t
                          +(-a[:3]+3*b[:3]-3*c[:3]+d[:3])*t**3)
            samples.append((*position,b[3]*(1-t)+c[3]*t))
    points = [*samples, points[-1]]
    centers = np.array([k[:3] for k in points])
    sides = 22
    vertices = []
    for i, (center, knot) in enumerate(zip(centers, points)):
        along = centers[min(i + 1, len(points) - 1)] - centers[max(i - 1, 0)]
        along /= np.linalg.norm(along)
        cross = np.cross(along, [0, 0, 1])
        if np.linalg.norm(cross) < .1:
            cross = np.cross(along, [1, 0, 0])
        cross /= np.linalg.norm(cross)
        up = np.cross(along, cross)
        for j in range(sides):
            a = j * 2 * pi / sides
            radius = knot[3] * (1 + .09 * sin(5*a+i*.12) + .07 * cos(9*a-i*.19))
            vertices.append(center + radius * (cross*cos(a) + up*sin(a)))
    if textured:
        # Open the sweep at its texture seam, keeping both edges coincident.
        rows=np.asarray(vertices).reshape(-1,sides,3)
        rows=np.concatenate((rows, rows[:,:1]),axis=1)
        distance=np.r_[0,np.cumsum(np.linalg.norm(np.diff(centers,axis=0),axis=1))]
        uv = [[u+.038*sin(v*5+u*8), v*.61] for v in distance for u in np.linspace(0,1,sides+1)]
        faces=[]
        for i in range(len(points)-1):
            for j in range(sides):
                a=i*(sides+1)+j
                b=a+1
                c=a+sides+1
                faces.extend([[a,b,c],[b,c+1,c]])
        mesh=tm.Trimesh(vertices=rows.reshape(-1,3),faces=faces,process=False)
        mesh.visual=tm.visual.texture.TextureVisuals(uv=uv)
        add(mesh,"painted bark","bark")
        return
    faces = []
    for i in range(len(points)-1):
        for j in range(sides):
            a = i*sides + j
            b = i*sides + (j+1)%sides
            faces.extend([[a,b,a+sides],[b,b+sides,a+sides]])
    faces.extend([[0,j+1,j] for j in range(1,sides-1)])
    tip = (len(points)-1)*sides
    faces.extend([[tip,tip+j,tip+j+1] for j in range(1,sides-1)])
    add(tm.Trimesh(vertices=vertices, faces=faces, process=False), "olive twigs", "bark")


def bark_skin(meshes, atlas):
    """Reuse the oak pigment detail as weathered gray-brown bark."""
    with Image.open(atlas) as source:
        w,h=source.size
        wood=source.crop((int(w*.693),int(h*.65),int(w*.861),int(h*.995)))
        wood=ImageOps.grayscale(wood.resize((256,512)))
    grain=np.asarray(wood,dtype=float)-np.asarray(wood.filter(ImageFilter.GaussianBlur(17)),dtype=float)
    masks=np.asarray(wood,dtype=float)-128
    texture=Image.fromarray(np.clip(
        np.array([123,107,88])+(.52*grain+.16*masks)[:,:,None],0,255).astype(np.uint8))
    mesh=tm.util.concatenate(meshes)
    mesh.visual=tm.visual.texture.TextureVisuals(
        uv=np.concatenate([part.visual.uv for part in meshes]),
        material=tm.visual.material.PBRMaterial(
            name="Olive bark",baseColorTexture=texture,metallicFactor=0,roughnessFactor=.98))
    return mesh


def olive(add, spray):
    limb([
        (-3.45,.045,4.35,.265),(-3.46,.18,4.35,.25),(-3.52,.42,4.37,.195),
        (-3.58,.68,4.34,.162),(-3.62,.98,4.27,.148),(-3.57,1.24,4.22,.153),
        (-3.46,1.52,4.23,.157),(-3.42,1.79,4.28,.174),(-3.51,2.06,4.31,.14),
        (-3.72,2.3,4.33,.109),(-3.87,2.61,4.33,.092),(-4.02,2.87,4.29,.075),
        (-4.30,3.13,4.25,.054),(-4.64,3.31,4.14,.025),(-4.95,3.48,4.09,.008)
    ], add)
    for root in [
        [(-3.51,.22,4.35,.117),(-3.31,.13,4.46,.105),(-3.13,.09,4.60,.065),(-2.95,.063,4.66,.013)],
        [(-3.46,.23,4.34,.105),(-3.59,.13,4.54,.084),(-3.77,.09,4.59,.051),(-3.99,.064,4.64,.012)],
        [(-3.49,.18,4.36,.11),(-3.68,.09,4.23,.078),(-3.84,.068,4.07,.038),(-3.91,.056,3.91,.007)],
        [(-3.47,.17,4.34,.099),(-3.39,.11,4.19,.069),(-3.26,.067,4.01,.044),(-3.22,.05,3.85,.007)]
    ]:
        limb(root, add)

    # Each tip is an actual continuation of its supporting branch.
    boughs = [
        ((-4.28,3.12,4.25,.053),(-4.52,3.39,4.04,.033),(-4.68,3.79,3.86,.015),(-4.82,3.94,3.86,.005)),
        ((-4.55,3.27,4.18,.036),(-4.87,3.33,4.18,.023),(-5.15,3.43,4.37,.015),(-5.45,3.36,4.49,.005)),
        ((-3.76,2.4,4.33,.084),(-4.14,2.59,4.62,.061),(-4.51,2.67,4.79,.038),(-4.85,2.82,5.06,.008)),
        ((-3.62,2.21,4.32,.103),(-3.67,2.54,4.68,.062),(-3.88,2.86,4.99,.046),(-3.79,3.03,5.37,.011)),
        ((-3.48,1.57,4.25,.081),(-3.31,1.87,4.42,.107),(-3.02,2.05,4.58,.084),(-2.83,2.37,4.59,.065),
         (-2.48,2.58,4.62,.039),(-2.18,2.81,4.53,.025),(-1.92,2.89,4.69,.006)),
        ((-2.86,2.33,4.59,.062),(-2.71,2.67,4.33,.046),(-2.48,2.96,4.18,.025),(-2.38,3.29,4.24,.008)),
        ((-3.30,1.93,4.45,.059),(-3.18,2.26,4.83,.063),(-3.04,2.55,5.08,.033),(-2.74,2.69,5.23,.009)),
        ((-3.50,2.02,4.30,.126),(-3.37,2.37,4.22,.088),(-3.24,2.65,4.03,.067),(-3.27,2.99,3.91,.046),
         (-3.11,3.28,3.77,.029),(-2.94,3.62,3.75,.007)),
        ((-3.28,2.9,3.93,.044),(-3.51,3.15,3.84,.031),(-3.65,3.48,3.78,.017),(-3.52,3.84,3.75,.005)),
        ((-3.95,2.73,4.32,.061),(-3.92,3.0,4.48,.044),(-4.08,3.36,4.72,.021),(-4.27,3.66,4.76,.007)),
    ]
    fans = [
        ((.30,.11,-.14),(-.12,.19,.20),(.05,-.13,-.32)),
        ((-.25,.13,-.15),(-.24,.02,.23),(.16,.20,.14)),
        ((-.31,.06,-.15),(-.13,.20,.23),(.10,-.10,.35)),
        ((-.37,.13,.01),(-.03,.10,.29),(.23,-.06,.21)),
        ((.25,.13,.11),(.09,.14,-.31),(-.21,.18,.14)),
        ((.36,.18,.02),(.01,.16,-.27),(-.23,.20,.09)),
        ((.20,.08,.30),(-.08,.12,.25),(.21,.22,-.16)),
        ((.36,.12,-.06),(-.08,.24,-.20),(-.11,-.04,.28)),
        ((.27,.08,-.12),(-.22,.24,.07),(-.13,-.10,.21)),
        ((.13,.26,-.15),(-.31,.02,.05),(-.09,.12,.32)),
    ]
    palette = ("deep", "olive_mid", "sage", "olive_silver")
    for branch, fan in zip(boughs, fans):
        limb(branch, add)
        tip = np.array(branch[-1][:3])
        for j, offset in enumerate(fan):
            start = np.asarray(branch[-2][:3])*.58 + tip*.42
            end = tip + offset
            elbow = start*.43 + end*.57 + [0,.06,0]
            limb([(*start,.012),(*elbow,.008),(*end,.002)], add, textured=False)
            for center, size in ((elbow,.72),(end,1)):
                for i, color in enumerate(palette):
                    radius = np.array([.32,.151,.253]) * size
                    layer_center = center + [0,.034*i,0]
                    add(spray(layer_center, (97,124,85,39)[i], radius, .067),
                        "olive leaf pads", color)


def blossom(center, normal, size, phase, add, colors):
    """Five cupped petals with a recessed center."""
    normal = np.array(normal, dtype=float)
    normal /= np.linalg.norm(normal)
    side = np.cross(normal, [0, 1, 0])
    side /= np.linalg.norm(side)
    up = np.cross(side, normal)
    for i in range(5):
        a = phase + i*2*pi/5
        axis = cos(a)*side + sin(a)*up
        width = -sin(a)*side + cos(a)*up
        points = [center + axis*size*.12,
                  center+size*(axis*.58-width*.36+normal*.23),
                  center+size*(axis*.94-width*.25+normal*.32),
                  center+size*(axis+width*.11+normal*.37),
                  center+size*(axis*.65+width*.30+normal*.22),
                  center+size*(axis*.56+normal*.06)]
        faces = [[j,(j+1)%5,5] for j in range(5)]
        faces.extend([face[::-1] for face in faces[:]])
        add(tm.Trimesh(vertices=points,faces=faces,process=False), "flower petal",
            colors[(i + int(phase*2)) % len(colors)])
