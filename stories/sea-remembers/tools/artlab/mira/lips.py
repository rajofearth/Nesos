"""Build matching lip rims and a recessed oral surface on the face grid."""
import numpy as np


def split_lips(grid, skull, face, smooth, mesh, atlas):
    # Each half has its own boundary. Align both to the painted lip seam
    # before computing tangents, so the neutral mouth closes without a gap.
    rims = []
    for start, end, rows, edge in [(166, 415, 277, -1), (415, 479, 81, 0)]:
        u, v = grid(640, rows)
        y = start + (end - start) * v
        x, _, _, c = skull(u, (y - 166) / 313)
        line = 415 - 1.5*np.exp(-((abs(x)-10)/6)**2) + .8*np.sin(x/14)
        y += (line-415)*np.exp(-((y-415)/12)**2)*smooth(c*2)
        v = (y-166)/313
        x, y, z, c = skull(u, v)
        z += (face(x,y,z)-z)*smooth(c*2)
        mesh(x,y,z,u,v*.5+(.32 if edge==0 else -.32)/626,True)
        rims.append((x[edge], y[edge], z[edge], c[edge]))

    x,y,z,c = rims[0]
    keep = (abs(x)<43) & (c>.5)
    x,y,z = (a[keep][None,:] for a in (x,y,z))
    t = np.linspace(0,1,23)[:,None]
    # The hidden fold unfolds as the jaw drops. Keep its borders welded
    # visually to the skin and use a distinct UV strip for animation.
    depth = 3.6*np.sin(np.pi*t)**.42
    mesh(x+t*0, y+t*0, z-depth, (1300+210*(x+43)/86)/1536, (1160+110*t)/1536, True)
    u,v = grid(239,127)
    xx = ((1280+239*u-1300)/210-.5)*86
    vv = (128*v-8)/110
    # Soft incisor divisions and a curved edge in the shadow of the upper lip.
    joint = np.abs(np.sin(np.pi*xx/12))
    shade = .75+.23*smooth(joint*4)+.02*np.cos(xx*1.8)
    edge = .55-.13*(xx/37)**2+.042*smooth(joint*2)
    enamel = smooth((vv-.08)/.15)*smooth((edge-vv)/.048)*smooth((33-abs(xx))/12)
    cavity = np.array([57,22,20])+smooth((vv-.59)/.33)[...,None]*[42,13,11]
    atlas[1152:1280,1280:1520] = cavity + enamel[...,None]*(shade[...,None]*[224,198,165]-cavity)
