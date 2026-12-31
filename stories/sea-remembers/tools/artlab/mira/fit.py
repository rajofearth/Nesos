"""Fit the MPFB core human and transfer the game skeleton weights."""
from pathlib import Path
import json
import numpy as np

DATA = Path(__file__).with_name("mpfb")


def base():
    groups = {}
    pts = []
    for line in (DATA/"base.obj").read_text().splitlines():
        if line.startswith("v "):
            pts.append([float(c) for c in line.split()[1:]])
        if line.startswith("g "):
            group = groups.setdefault(line.split()[1], [])
        if line.startswith("f "):
            group.append([int(c.split("/")[0])-1 for c in line.split()[1:]])
    pts = np.asarray(pts)
    for age, factor in [("child", .57), ("young", .43)]:
        for name in ["african", "asian", "caucasian"]:
            d = np.loadtxt(DATA/f"{name}-female-{age}.target.gz")
            pts[d[:,0].astype(int)] += d[:,1:]*factor/3
    faces = np.asarray(groups['body'])
    pts -= [0,pts[faces,1].min(),0]
    pts *= 1.585/pts[faces,1].max()
    landmarks = {k:pts[np.unique(v)].mean(axis=0) for k,v in groups.items() if k.startswith("joint-")}
    weights = json.loads((DATA/"weights.game_engine.json").read_text())["weights"]
    return pts, faces, landmarks, weights


if __name__ == "__main__":
    pts, f, marks, weights = base()
    for k,v in marks.items():
        if k.startswith(('joint-l-', 'joint-neck', 'joint-spine')) and 'finger' not in k:
            print(k,v.round(3))
    for k in ['hand_l','upperarm_l','lowerarm_l','thigh_l','calf_l','foot_l','neck_01','head']:
        p=pts[[i for i,w in weights[k] if w>.3]]
        print(k,p.min(axis=0).round(3),p.max(axis=0).round(3))

def fit_body(add, joints, world):
    from scipy.spatial.transform import Rotation
    p, quads, markers, weights = base()
    raw = np.zeros((len(p),len(joints)))
    aliases = dict(upperarm="UpperArm", lowerarm="Forearm", hand="Hand",
                   thigh="Thigh", calf="Shin", foot="Foot", ball="Toe",
                   clavicle="Shoulder", thumb="Thumb", index="Index",
                   middle="Middle", ring="Ring", pinky="Pinky")
    for bone, values in weights.items():
        if not values:
            continue
        name = bone.split("_")[0]
        if name in aliases:
            key = aliases[name]+(".R" if bone.endswith("_l") else ".L")
        else:
            key = dict(pelvis="Pelvis", spine_01="Spine", spine_02="Spine",
                       spine_03="Chest", head="Head", neck_01="Neck").get(bone,"Chest")
        ids, w = np.asarray(values).T
        raw[ids.astype(int),joints[key]] += w

    def rotation(a,b):
        return Rotation.align_vectors([b/np.linalg.norm(b)], [a/np.linalg.norm(a)])[0]

    result = p.copy()
    keep = np.zeros(len(p), bool)
    for side, prefix, suffix in [(1,"joint-l-",".R"),(-1,"joint-r-",".L")]:
        a,b,c = [markers[prefix+n] for n in ("shoulder","elbow","hand")]
        direction = np.array([.053*side,-.225,.024])
        elbow = np.array([side*.211,1.024,.014])
        r1 = rotation(b-a,direction)
        r2 = rotation(c-b,np.array([side*.015,-.205,.062 if side<0 else .035]))
        def arm(points, blend):
            return elbow + r1.apply(points-b)*(1-blend) + r2.apply(points-b)*blend
        arm_keys = [joints[n+suffix] for n in ("UpperArm","Forearm","Hand","Thumb","Index","Middle","Ring","Pinky")]
        selection = raw[:,arm_keys].sum(axis=1)>.45
        strength = raw[:,arm_keys[1:]].sum(axis=1).clip(0,1)[:,None]
        result[selection] = arm(p,strength)[selection]
        keep |= selection & (result[:,1]<1.135)
        for bone, point in [("UpperArm",elbow-r1.apply(b-a)),("Forearm",elbow),("Hand",arm(c,1))]:
            world[joints[bone+suffix]] = point
        for finger in ("Thumb","Index","Middle","Ring","Pinky"):
            j = joints[finger+suffix]
            world[j] = np.average(result,weights=raw[:,j],axis=0)

        leg_keys = [joints[n+suffix] for n in ("Thigh","Shin","Foot","Toe")]
        leg = raw[:,leg_keys].sum(axis=1)>.45
        # Bring the broad reference stance in, keeping the knees over the feet.
        ankle = markers[prefix+"ankle"]
        dx = (-.112 if side<0 else .125)-ankle[0]
        dz = (.035 if side<0 else -.018)-ankle[2]
        def leg_fit(points):
            mix = np.clip((.815-points[...,1])/.746,0,1)[...,None]
            return points + mix*[dx,.026,dz] - [0,0,.026]*(1-mix)
        result[leg] = leg_fit(p[leg])
        keep |= leg & (result[:,1]>.067) & (result[:,1]<.701)
        for bone, name in zip(("Thigh","Shin","Foot","Toe"),("upper-leg","knee","ankle","foot-1")):
            world[joints[bone+suffix]] = leg_fit(markers[prefix+name])

    # Keep only visible anatomy. Faces hidden by clothes never enter the GLB.
    q = quads[keep[quads].all(axis=1)]
    used, ids = np.unique(q.ravel(),return_inverse=True)
    q = ids.reshape(-1,4)
    triangles = np.vstack((q[:,[0,1,2]], q[:,[0,2,3]]))
    ji = np.argsort(-raw[used],axis=1)[:,:4]
    wt = np.take_along_axis(raw[used],ji,axis=1)
    wt /= wt.sum(axis=1,keepdims=True)
    add(result[used],triangles,0,lambda _:(ji.astype(np.uint16),wt.astype(np.float32)))
