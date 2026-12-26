"""Bake Poly Haven Forest Slope (CC0) and linear surface data for Bevy.
Run from the repo root with a path to forest_slope_1k.hdr. Requires numpy and Pillow.
"""
from pathlib import Path
import sys
import numpy as np
from PIL import Image


def panorama(path, raw_radiance=False):
    with open(path, "rb") as f:
        while f.readline().strip():
            pass
        y, height, x, width = f.readline().split()
        assert (y, x) == (b"-Y", b"+X")
        height, width = int(height), int(width)
        raw = np.empty((height, 4, width), dtype=np.uint8)
        for row in raw:
            assert f.read(4) == bytes([2, 2, width >> 8, width & 255])
            for channel in row:
                i = 0
                while i < width:
                    count = f.read(1)[0]
                    assert count
                    if count > 128:
                        count -= 128
                        channel[i:i+count] = f.read(1)[0]
                    else:
                        channel[i:i+count] = np.frombuffer(f.read(count), np.uint8)
                    i += count
    rgb = np.ldexp(raw[:, :3].transpose(0, 2, 1).astype(np.float32), raw[:, 3:, :].transpose(0, 2, 1).astype(int)-136)
    if raw_radiance:
        return rgb
    assert (width,height) == (1024,512)
    return np.minimum(rgb / np.mean(rgb), 40.)


def unit(v):
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def cube(src, size, diffuse):
    # Cosine-weighted diffuse and GGX half vectors for increasingly rough specular levels.
    rng = np.random.default_rng(711)
    levels = 1 if diffuse else int(np.log2(size))+1
    result = bytearray()
    for mip in range(levels):
        n = size >> mip
        y, x = (np.indices((n, n))+0.5)*2/n-1
        o = np.ones_like(x)
        for face in [(o,-y,-x),(-o,-y,x),(x,o,y),(x,-o,-y),(x,-y,o),(-x,-y,-o)]:
            normal = unit(np.stack(face, -1))
            tangent = unit(np.cross(normal, [0.01, 1, 0.015]))
            side = np.cross(normal, tangent)
            total, weight = 0, 0
            samples = 256 if diffuse else (1 if mip == 0 else 96)
            for j in range(samples):
                u = (j+0.5)/samples
                phi = j*2.399963 + rng.random()*0.01
                if diffuse:
                    z = np.sqrt(1-u)
                else:
                    z = 2*(1-u)/(1-u+u*(mip/(levels-1))**4)-1
                if z <= 0:
                    continue
                d = normal*z + (tangent*np.cos(phi)+side*np.sin(phi))*np.sqrt(1-z*z)
                ix = ((np.arctan2(d[...,2],d[...,0])/(2*np.pi)+0.5)*1024).astype(int)%1024
                iy = (np.arccos(np.clip(d[...,1],-1,1))*512/np.pi).astype(int).clip(0,511)
                w = 1 if diffuse else z
                total += src[iy, ix]*w
                weight += w
            result.extend(np.dstack((total/weight,o)).astype("<f2").tobytes())
    return result


def surface(name):
    a = np.asarray(Image.open("assets/"+name+".png").convert("L").resize((512,512)),dtype=float)/255
    dx, dy = [np.roll(a,1,i)-np.roll(a,-1,i) for i in (1,0)]
    packed = np.dstack((0.5+dx*0.7,0.5+dy*0.7,0.94-a*0.28,0.61+a*0.5))
    return (255*packed.clip(0,1)).astype(np.uint8).tobytes()


if __name__ == "__main__":
    src = panorama(sys.argv[1])
    Path("assets/forest_diffuse.bin").write_bytes(cube(src,16,True))
    Path("assets/forest_specular.bin").write_bytes(cube(src,128,False))
    for name in ["bark_brown_02","forest_ground_04","coast_sand_rocks_02"]:
        Path("assets/"+name+".surface").write_bytes(surface(name))
