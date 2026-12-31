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
    # The loose side crosses the outer brow, then rolls away from the cheek.
    yield 15, [(9,86,98),(-12,113,122),(-40,99,129),(-61,66,121),(-103,57,93),(-128,27,63),(-151,17,46),(-160,29,38)]
    yield 14, [(10,83,99),(-9,101,126),(-30,83,137),(-42,54,134),(-66,36,120),(-94,32,93),(-117,7,72),(-129,-30,62),(-145,-45,35)]
    yield 13, [(3,98,79),(-18,139,83),(-62,135,80),(-92,107,63),(-103,74,58),(-133,61,40),(-149,39,16),(-133,21,6)]
    yield 11, [(10,93,92),(-7,137,103),(-44,133,109),(-90,93,89),(-117,86,65),(-134,60,45)]
    # Gather the other curtain just under the two enamel ribs.
    yield 13, [(9,85,99),(33,108,119),(56,88,120),(74,55,105),(94,39,80),(108,39,55),(117,31,20),(126,9,-12),(120,-47,-35)]
    yield 12, [(12,87,96),(39,128,96),(82,120,76),(99,87,46),(103,48,45),(113,30,28),(129,20,4),(142,-11,-26)]
    yield 10, [(15,82,99),(32,94,123),(49,73,128),(60,48,119),(79,31,97),(98,30,71),(109,39,54),(118,39,15)]
    yield 12, [(-62,63,64),(-91,32,78),(-116,5,57),(-110,-32,45),(-127,-63,32),(-112,-97,15),(-84,-115,5),(-91,-89,17)]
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
            keys = [(part,128-.012*(part**2),18+28*np.sin(phase)),(part+np.sin(a)*39,141+8*np.cos(phase),-53*np.cos(a))]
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
            yield 5+k%3, [(8,128-.006*(43-k*12)**2,59-k*12),(side*42,136,depth),
                (side*81,106,depth-6),(side*107,66,depth+7),
                (side*(126+3*k),40-k*5,depth-11),
                (side*(135+2*k),4,depth-18),(side*150,-35,depth-33),
                (side*(139-k),-78,depth-24),(side*(113-k),-92,depth-11),
                (side*99,-77,depth-23)]
    yield 5, [(11,83,99),(-4,101,126),(-23,87,134),(-31,61,136),
              (-49,41,129),(-70,31,116),(-87,9,88),(-83,-19,76)]
    yield 4, [(14,84,97),(35,91,121),(47,66,126),(62,40,117),(83,21,91),(88,2,64)]

    # Shorter looped ends stop the bob narrowing into a wedge by the jaw.
    for side in (-1,1):
        for k in range(5):
            base = 42-26*k
            yield 9,[(side*(68-.006*base**2),79,base),(side*110,63,base+9),(side*117,11,base-7),
                     (side*(150-4*k),-28,base+8),(side*(145-k),-64,base-5),
                     (side*(118+4*k),-88,base-11),(side*106,-105,base+6),
                     (side*94,-95,base+10),(side*82,-80,base)]
    # Underlayer against the nape. Keep it under the free curls from behind.
    for i in range(10):
        a = (i-4.5)*.24
        yield 16, [(7,128,0),(50*np.sin(a),92,-80),(80*np.sin(a),38,-94*np.cos(a)),
                   (90*np.sin(a),-29,-104*np.cos(a)),(95*np.sin(a),-93,-100*np.cos(a)),
                   (66*np.sin(a),-116,-75*np.cos(a)),(52*np.sin(a),-91,-61*np.cos(a))]


def temples():
    # Layer the hairline over the pigmented scalp, leaving the helix visible.
    for side in (-1, 1):
        lift = 1 if side > 0 else -1
        for width, keys in (
            (10, [(47,62,95),(64,54,107),(78,28,96),(96,24,71),(106,36,53),(109,30,18),(113,11,-15)]),
            (10, [(61,49,82),(77,35,91),(88,16,74),(99,18,54),(104,29,33),(109,22,5),(112,0,-24)]),
            (9, [(71,32,65),(83,18,72),(91,4,56),(97,7,36),(101,19,15),(105,13,-11)]),
            (8, [(77,21,49),(88,9,54),(93,-6,42),(94,-10,28),(98,1,18),(101,11,0)]),
            (6, [(80,11,37),(90,4,41),(93,-10,34),(90,-23,36),(89,-34,29)]),
            (3, [(77,19,53),(89,4,56),(91,-9,49),(88,-21,48),(90,-30,41),(87,-39,40)]),
        ):
            yield width, [(side*x,y+lift*i,z) for i,(x,y,z) in enumerate(keys)]


def temple_bridges():
    # Fan from the buried part between the curtain and the crown. The
    # upper edge turns back earlier, following the dome above the temple.
    for side in (-1, 1):
        for k in range(8):
            f = k/7
            ripple = 2*np.sin(k*2.4)
            keys = [(8+side*(3+9*f), 90+15*f, 94-17*f),
                    (8+side*(5+5*f), 100+25*f, 113-22*f),
                    (8+side*(21+9*f), 99+31*f, 119-32*f),
                    (side*(49+12*f), 84+43*f+ripple, 116-41*f),
                    (side*(66+14*f), 62+52*f, 105-51*f+ripple),
                    (side*(85+10*f), 45+52*f, 84-58*f),
                    (side*(100+3*f), 42+31*f+ripple, 61-55*f)]
            if side > 0:
                keys.extend([(108, 40+6*f, 36-32*f), (115, 26, 11-29*f)])
            else:
                keys.extend([(-121, 32+14*f, 54-36*f), (-133, 12+17*f, 33-32*f)])
            yield 10+k%2, keys


def groom(strips):
    rng = np.random.default_rng(813)
    paths = list(guides())
    temple_start = len(paths)
    paths.extend(temples())
    bridge_start = len(paths)
    paths.extend(temple_bridges())
    sizes = np.array([w for w,_ in paths],float)
    weights = sizes**1.35
    weights[:8]*=1.55
    weights[temple_start:bridge_start]*=1.85
    weights[bridge_start:]*=1.55
    # Draw the extra density from the inner back layer and nape.
    weights[40:62]*=.68
    weights[86:temple_start]*=.68
    counts = rng.multinomial(len(strips), weights/weights.sum())
    colors = np.ones((*strips.shape[:-1],4), dtype='<f4')
    normals = np.empty_like(strips)
    t = np.linspace(0,1,24)[None,:,None]
    start = 0
    for j,((width,keys),n) in enumerate(zip(paths,counts)):
        sl = slice(start,start+n)
        start += n
        front = j < 8 or j in (74,75) or j >= temple_start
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
        size = width*(radius+.60*stray)*(1-.64*t**4)
        size *= .13+.87*np.clip(t*6,0,1)
        roll = a + t*(1.8+.5*np.sin(j)) + .15*np.sin(t*10+a)
        u = size*np.cos(roll)
        v = size*np.sin(roll)
        p = line + u*side + v*out
        p += (.45+1.2*stray)*np.sin(t*23+a)*out
        p += 8*stray*np.sin(t*5+a)*side*np.sin(np.pi*t)
        # A few smaller locks share the bend, then separate at the ends.
        phase = np.floor(a*5/(2*np.pi))*2*np.pi/5
        wave = np.sin(t*(13+j%4)+phase)
        p += width*t**1.4*(.42*wave*side+.32*np.cos(t*14+phase)*out)
        p += (rand()-.5)*min(27,width*2.3)*t**3*tangent
        x,y,z = p.transpose(2,0,1)
        y -= np.clip((y-70)/75,0,1)*12
        if j in (0, 1, 4, 6, 74, 75):
            # Round the point where the two curtains meet at the forehead.
            y += 4*np.exp(-((x-8)/10)**2-((y-86)/13)**2-((z-105)/19)**2)
        # Sweep the side locks behind both ears; a broad soft wave at the jaw.
        ear = np.exp(-((y+25)/54)**2)*np.clip((z+46)/46,0,1)*np.clip((abs(x)-63)/28,0,1)
        if not front:
            z -= ear*48
            x += np.sign(x)*np.exp(-((y+62)/47)**2)*6
        bend = np.sin(t*16+j*1.53)*np.sin(np.pi*t)
        x += (2 if front else 8)*bend[:,:,0]
        # Vary wavelength and silhouette along the back and under the ears.
        if 18<=j<62:
            motion = np.clip((70-y)/125,0,1)
            twist = (.78*j + t[:,:,0]*(21+j%4))
            x += motion*(14*np.sin(twist)+6*np.cos(twist*1.5))
            z += motion*(14*np.cos(twist)-7*np.cos(twist*1.5))
            y += motion*10*np.sin(twist+.7)
            x *= 1-.19*np.clip((-y-53)/68,0,1)
            z -= 19*np.clip((x-50)/35,0,1)*np.exp(-((y+27)/45)**2)
        # Only the back layers tuck behind the ear.
        # A smooth minimum avoids abruptly folding the strands back on themselves.
        if not front:
            earline = -42 + .010*(y+21)**2
            region = np.clip((abs(x)-58)/32,0,1)*np.clip((51-y)/37,0,1)
            z -= region*np.logaddexp(0,(z-earline)/10)*10
        # Fan out lower loops so the silhouette has several readable curls
        # rather than one continuous ridge. Short pieces sweep over the part.
        if 18<=j<40 or 62<=j<74:
            curl = np.clip((45-y)/92,0,1)
            x += 11*curl*np.sin(3.5*j+t[:,:,0]*19)
            y += 8*curl*np.cos(3.5*j+t[:,:,0]*19)
            z += 8*curl*np.sin(j+t[:,:,0]*18)
        for _ in range(3):
            p[:,1:-1] += .18*(p[:,:-2]+p[:,2:]-2*p[:,1:-1])
        z += (2 if front else 5)*bend[:,:,0]
        # Match each bundle to the head's binding scale. Taper the exposed
        # tips and spread their lengths so no blunt cut edge remains.
        p += np.sin(t*18+a)*1.55*(.3+.7*t)*side
        # Preserve the bundle while giving a subset of filaments their own
        # arc, so the contour doesn't look like the edge of a solid mesh.
        halo = rand()<(.025 if front else .047)
        p += halo*np.sin(t*np.pi)*((11+11*rand())*out+8*np.sin(11*t+a)*side)
        if j in (0,1,2,4,5,6):
            # A second, finer sweep follows the main clump with air between.
            accent = rand()<.12
            p += accent*(np.sin(t*6+1)*13*side+10*out)*np.sin(np.pi*t)
        # Limit outward lift at the slide in its own tangent plane.
        across = .46*(x-115)+.81*(y-39)-.36*(z-61)
        along = .57*(x-115)-.58*(y-39)-.58*(z-61)
        height = .68*(x-115)-.06*(y-39)+.73*(z-61)
        pin = np.exp(-(across/17)**4-(along/14)**2)
        press = pin*2*np.logaddexp(0,(height+3+.025*across**2)/2)
        x -= .68*press
        y += .06*press
        z -= .73*press
        # Ease the widest curls inward while preserving the ear and slide.
        x -= np.sign(x)*.25*np.maximum(abs(x)-118,0)
        rad = (.19+.29*rand())*(1-.48*halo)*(1-.88*t**7)*(1-.6*stray)
        ribbon = unit(side*np.cos(a)+out*np.sin(a))
        strips[sl,:,0,:] = (p-rad*ribbon)*.001+[0,1.596,0]
        strips[sl,:,1,:] = (p+rad*ribbon)*.001+[0,1.596,0]
        normal = unit(out*.82 + (np.cos(roll)*side+np.sin(roll)*out)*.56)
        normals[sl] = normal[:,:,None,:]
        sheen = (.5+.5*np.cos(roll*3+t*3))**5
        # Coherent warm bands on the outward crests of the actual curve.
        curvature = -np.gradient(unit(np.gradient(p,axis=1)),axis=1)
        crest = np.sum(curvature*out,axis=-1,keepdims=True)
        gloss = np.clip(.19+1.35*crest,0,1)**2
        value = (.39+.91*rand())*(.34+.50*radius+1.02*sheen+1.37*gloss)
        value *= 1+.72*halo
        value *= (.78+.22*np.sin(t*np.pi))*(1-.26*t**4)
        if 62<=j<86:
            value *= 1.32
        colors[sl,:,:,:3] = (np.minimum(value,3.125)*[.32,.16,.088])[:,:,None,:]
    return colors,normals
