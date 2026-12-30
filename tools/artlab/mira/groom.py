"""Fit curved 3D locks to the eight-view sheet. Local coordinates in mm at eye height."""
import numpy as np


def unit(a):
    return a / np.maximum(1e-9, np.linalg.norm(a, axis=-1, keepdims=True))


def spline(keys):
    # Chordal parameterization preserves the bends at the temples and nape.
    p = np.asarray(keys, dtype=float)
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    t = np.interp(np.linspace(0, d[-1], 24), d, np.arange(len(p)))
    i = np.minimum(t.astype(int), len(p)-2)
    u = (t-i)[:,None]
    a,b,c,e = np.vstack([p[0],p,p[-1]])[i+np.arange(4)[:,None]]
    return b + .5*u*((c-a)+u*(2*a-5*b+4*c-e+u*(3*b-a-3*c+e)))


def guides():
    # Front sweep, split above the model's left brow. Shape the forehead
    # opening independently from the back mass and the tucked side.
    yield 15, [(9,86,98),(-9,116,114),(-39,107,119),(-69,80,106),(-110,66,77),(-129,31,57),(-156,20,48),(-166,28,40),(-164,39,37)]
    yield 14, [(10,85,99),(-8,106,123),(-28,93,126),(-45,63,120),(-83,44,104),(-103,20,79),(-128,6,70),(-133,-36,66),(-155,-55,35)]
    yield 13, [(3,98,79),(-18,139,83),(-62,135,80),(-92,107,63),(-103,74,58),(-133,61,40),(-149,39,16),(-133,21,6)]
    yield 11, [(10,93,92),(-7,137,103),(-44,133,109),(-90,93,89),(-117,86,65),(-134,60,45)]
    yield 13, [(9,85,103),(34,111,110),(62,97,104),(83,64,88),(105,43,57),(103,23,24),(124,-19,2),(120,-56,-15)]
    yield 12, [(12,90,101),(39,128,96),(82,120,76),(99,87,46),(103,48,45),(113,30,28),(129,20,4),(142,-11,-26)]
    yield 9, [(15,86,99),(33,98,114),(54,84,116),(76,50,97),(98,35,61),(107,32,32),(118,38,-1)]
    yield 12, [(-74,66,64),(-91,32,78),(-116,5,57),(-110,-32,45),(-127,-63,32),(-112,-97,15),(-84,-115,5),(-91,-89,17)]
    # Layers around the head. Each follows a different meridian. The two
    # temples are deliberately asymmetric around the amber fastener.
    # Bridge from the part to the occiput. The roots stay buried in the
    # crown while the outer edge makes a continuous arc in profile.
    for side in [-1,1]:
        for k in range(5):
            w = 20+14*k
            yield 15, [(7,97,88),(side*w*.52,137-3*k,78),
                       (side*w,149-4*k,34),(side*(w+7),143-5*k,-12),
                       (side*(w+18),112-5*k,-72),(side*(w+21),52,-108),
                       (side*w,15,-127),(side*(w+19),-52,-113)]
    for layer in range(2):
        for j,a in enumerate(np.linspace(-1.83,1.60,22)):
            sign = np.sign(a)
            phase = j*2.4+layer*1.37
            r = 1-.14*layer
            part = 12 + 8*np.cos(phase)
            keys = [(part,108,34*np.sin(phase)),(part+np.sin(a)*39,141+8*np.cos(phase),-53*np.cos(a))]
            for k,(radius,h) in enumerate([(91,115),(109,79),(116,36),(133,-6),(134,-53),(119,-89),(97,-111),(83,-103)]):
                theta=a+.119*np.sin(phase+1.58*k)
                rad=r*(radius+11*np.sin(phase+1.84*k))
                keys.append((rad*np.sin(theta),h+9*np.cos(phase+1.54*k)-9*layer,
                             -rad*np.cos(theta)*1.08-9+6*np.sin(phase+2*k)))
            yield 14 if not layer else 18,keys
    # Narrow, separately rooted surface curls interrupt the larger masses.
    for side in (-1,1):
        for k in range(6):
            depth = 83-23*k
            yield 5+k%3, [(8,114,62-k*12),(side*42,136,depth),
                (side*81,106,depth-6),(side*107,66,depth+7),
                (side*(126+3*k),40-k*5,depth-11),
                (side*(135+2*k),4,depth-18),(side*150,-35,depth-33),
                (side*(139-k),-78,depth-24),(side*(113-k),-92,depth-11),
                (side*99,-77,depth-23)]
    yield 4, [(11,87,103),(-4,108,119),(-24,95,125),(-29,68,126),
              (-44,47,122),(-67,36,111),(-84,9,86),(-79,-20,73)]
    yield 3, [(14,92,98),(36,89,112),(49,68,117),(70,48,102),(83,24,77),(78,9,80)]


    # Shorter looped ends stop the bob narrowing into a wedge by the jaw.
    for side in (-1,1):
        for k in range(5):
            base = 42-26*k
            yield 9,[(side*77,83,base),(side*110,63,base+9),(side*117,11,base-7),
                     (side*(150-4*k),-28,base+8),(side*(145-k),-64,base-5),
                     (side*(118+4*k),-88,base-11),(side*106,-105,base+6),
                     (side*94,-95,base+10),(side*82,-80,base)]
    # Underlayer against the nape. Keep it under the free curls from behind.
    for i in range(10):
        a = (i-4.5)*.24
        yield 16, [(7,110,0),(50*np.sin(a),92,-80),(80*np.sin(a),38,-94*np.cos(a)),
                   (90*np.sin(a),-29,-104*np.cos(a)),(95*np.sin(a),-93,-100*np.cos(a)),
                   (66*np.sin(a),-116,-75*np.cos(a)),(52*np.sin(a),-91,-61*np.cos(a))]


def groom(strips):
    rng = np.random.default_rng(813)
    paths = list(guides())
    sizes = np.array([w for w,_ in paths],float)
    weights = sizes**1.35
    weights[:8]*=1.55
    counts = rng.multinomial(len(strips), weights/weights.sum())
    colors = np.ones((*strips.shape[:-1],4), dtype='<f4')
    normals = np.empty_like(strips)
    t = np.linspace(0,1,24)[None,:,None]
    start = 0
    for j,((width,keys),n) in enumerate(zip(paths,counts)):
        sl = slice(start,start+n)
        start += n
        line = spline(keys)
        tangent = unit(np.gradient(line,axis=0))
        side = unit(np.cross(tangent,unit(line-[0,0,-8])))
        for i in range(1,24):
            if side[i]@side[i-1]<0:
                side[i]*=-1
        out = unit(np.cross(side,tangent))
        # Keep fibres bundled through the bends with just a few loose ends.
        def rand(): return rng.random((n,1,1))
        a = rand()*2*np.pi
        radius = np.sqrt(rand())
        stray = rand()<.033
        size = width*(radius+.72*stray)*(1-.90*t**4)
        size *= .28+.72*np.clip(t*9,0,1)
        roll = a + t*(1.8+.5*np.sin(j)) + .15*np.sin(t*10+a)
        u = size*np.cos(roll)
        v = size*np.sin(roll)
        p = line + u*side + v*out
        p += (.45+1.2*stray)*np.sin(t*23+a)*out
        p += 10*stray*np.sin(t*5+a)*side
        p += (rand()-.5)*13*t**3*tangent
        x,y,z = p.transpose(2,0,1)
        y -= np.clip((y-70)/75,0,1)*12
        # Sweep the side locks behind both ears; a broad soft wave at the jaw.
        ear = np.exp(-((y+25)/54)**2)*np.clip((z+46)/46,0,1)*np.clip((abs(x)-63)/28,0,1)
        z -= ear*48
        x += np.sign(x)*np.exp(-((y+62)/47)**2)*9
        bend = np.sin(t*16+j*1.53)*np.sin(np.pi*t)
        x += 8*bend[:,:,0]
        # Vary wavelength and silhouette along the back and under the ears.
        if 18<=j<62:
            motion = np.clip((70-y)/125,0,1)
            twist = (.78*j + t[:,:,0]*(21+j%4))
            x += motion*(14*np.sin(twist)+6*np.cos(twist*1.5))
            z += motion*(14*np.cos(twist)-7*np.cos(twist*1.5))
            y += motion*10*np.sin(twist+.7)
            x *= 1-.19*np.clip((-y-53)/68,0,1)
            z -= 19*np.clip((x-50)/35,0,1)*np.exp(-((y+27)/45)**2)
        # Pull the roots into the scalp and curl tips into the shoulder line.
        if j<8:
            p[:,0] = [8,84,92] if j!=7 else [-65,59,55]
            y -= 6*np.clip((z-97)/18,0,1)*np.clip((y-74)/18,0,1)
        # The temple curves pass above the ear, then follow its rear edge.
        # A smooth minimum avoids abruptly folding the strands back on themselves.
        if j != 75:
            earline = -42 + .010*(y+21)**2
            region = np.clip((abs(x)-58)/32,0,1)*np.clip((51-y)/37,0,1)
            z -= region*np.logaddexp(0,(z-earline)/10)*10
        # Soft bends through the first and last samples.
        if j<8:
            y -= 4*np.clip((z-91)/26,0,1)
            z -= 11*np.clip((y-62)/54,0,1)
        if 62<=j<86:
            x += 5*np.sin(t[:,:,0]*21+j)
            z += 9*np.sin(t[:,:,0]*12+j)
        # Fan out lower loops so the silhouette has several readable curls
        # rather than one continuous ridge. Short pieces sweep over the part.
        if 18<=j<40 or 62<=j<74:
            curl = np.clip((45-y)/92,0,1)
            x += 11*curl*np.sin(3.5*j+t[:,:,0]*19)
            y += 8*curl*np.cos(3.5*j+t[:,:,0]*19)
            z += 8*curl*np.sin(j+t[:,:,0]*18)
        if j==1:
            y += 10*np.sin(t[:,:,0]*np.pi)
        for _ in range(3):
            p[:,1:-1] += .18*(p[:,:-2]+p[:,2:]-2*p[:,1:-1])
        z += 5*bend[:,:,0]
        # Match each bundle to the head's binding scale. Taper the exposed
        # tips and spread their lengths so no blunt cut edge remains.
        p += np.sin(t*18+a)*1.55*(.3+.7*t)*side
        # Preserve the bundle while giving a subset of filaments their own
        # arc, so the contour doesn't look like the edge of a solid mesh.
        halo = rand()<.061
        p += halo*np.sin(t*np.pi)*((11+11*rand())*out+8*np.sin(11*t+a)*side)
        if j in (0,1,2,4,5,6):
            # A second, finer sweep follows the main clump with air between.
            accent = rand()<.12
            p += accent*(np.sin(t*6+1)*13*side+10*out)*np.sin(np.pi*t)
        rad = (.19+.29*rand())*(1-.48*halo)*(1-.88*t**7)*(1-.6*stray)
        ribbon = unit(side*np.cos(a)+out*np.sin(a))
        strips[sl,:,0,:] = (p-rad*ribbon)*.001+[0,1.596,0]
        strips[sl,:,1,:] = (p+rad*ribbon)*.001+[0,1.596,0]
        normal = unit(out*.82 + (np.cos(roll)*side+np.sin(roll)*out)*.56)
        normals[sl] = normal[:,:,None,:]
        sheen = (.5+.5*np.cos(roll*3+t*3))**5
        gloss = (.5+.5*np.sin(t*16+j*7+u*.06))**4
        value = (.39+.91*rand())*(.34+.50*radius+1.18*sheen+1.53*gloss)
        value *= 1+1.15*halo
        value *= (.78+.22*np.sin(t*np.pi))*(1-.26*t**4)
        if 62<=j<86:
            value *= 1.55
        colors[sl,:,:,:3] = (value*[.32,.16,.088])[:,:,None,:]
    return colors,normals
