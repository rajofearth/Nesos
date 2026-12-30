"""Iona, a separate sculpt and comb for the fitted Humanoit rig."""
import numpy as np
from groom import spline, unit


def sculpt(name, points):
    # Smooth fields across the face, the eyes, tear lines and mouth interior.
    x, y, z = points.T
    a = np.abs(x)

    def feature(px, py, w, h):
        return np.exp(-((a - px) / w) ** 2 - ((y - py) / h) ** 2) * np.clip((z - 0.034) / 0.054, 0, 1)

    cheek = feature(0.049, 1.568, 0.032, 0.026)
    jaw = feature(0.056, 1.512, 0.039, 0.039)
    chin = feature(0.0, 1.479, 0.036, 0.022)
    mouth = feature(0.0, 1.515, 0.048, 0.021)
    corner = feature(0.03, 1.513, 0.012, 0.013)
    nose = feature(0.0, 1.557, 0.025, 0.020)
    bridge = feature(0.0, 1.582, 0.013, 0.028)
    eye = feature(0.036, 1.597, 0.031, 0.020)
    arch = feature(0.045, 1.616, 0.022, 0.012)
    brow = feature(0.026, 1.618, 0.029, 0.016)
    # Shorten the lower face with a continuous jaw-to-neck falloff.
    y += 0.113 * np.maximum(1.59 - y, 0) * np.clip((y - 1.377) / 0.08, 0, 1) * np.clip((z + 0.022) / 0.083, 0, 1)
    x += np.sign(x) * (-0.007 * jaw + 0.0008 * cheek - 0.0021 * eye - 0.0023 * chin)
    x *= 1 - 0.134 * nose + 0.026 * mouth
    y += 0.0018 * cheek + 0.0018 * chin - 0.001 * mouth + 0.0030 * corner + 0.0025 * arch + 0.0016 * brow
    y += eye * ((a - 0.036) * 0.083 + 0.0009)
    z -= 0.002 * cheek + 0.003 * nose + 0.0015 * bridge - 0.0016 * jaw + 0.0012 * chin + 0.007 * mouth
    z += 0.0008 * arch
    if name == "Individual brow hairs":
        y += 0.14 * (y - np.polyval(np.polyfit(a, y, 3), a)) + 0.001
        z += 0.001


def lids(p):
    x, y, z = p.T
    eye = np.exp(-((abs(x) - 0.034) / 0.025) ** 4 - ((y - 1.598) / 0.015) ** 4) * np.clip((z - 0.075) / 0.02, 0, 1)
    y += eye * (y - 1.598) * -0.045


# Scalp radii in mm from (0, 32, 12), sampled on the fitted head.
# Rows run from -15 to 90 degrees elevation, columns from forehead to nape.
_RADII = np.array([
    [119,110,112,106,98,93,92,95,98,102,106,109,109],
    [116,116,110,101,94,91,91,93,97,101,104,107,107],
    [112,111,106,99,94,91,92,94,98,101,104,105,105],
    [109,107,103,98,94,92,93,95,98,101,103,104,104],
    [104,103,100,97,94,93,94,96,98,101,102,103,103],
    [99,99,97,96,95,94,95,96,97,99,100,100,101],
    [96,96,96,96,96,95,96,96,96,97,98,98,98],
    [96] * 13,
])
_CENTER = np.array([0., 32., 12.])


def scalp(direction, lift):
    x, y, z = unit(np.asarray(direction))
    a = np.degrees(np.arctan2(abs(x), z)) / 15
    b = np.clip(1 + np.degrees(np.arcsin(y)) / 15, 0, 7)
    i, j = min(int(a), 11), min(int(b), 6)
    radius = np.array([1+j-b, b-j]) @ _RADII[j:j+2, i:i+2] @ [1+i-a, a-i]
    return _CENTER + (radius + lift) * np.array([x, y, z])


def polar(sign, azimuth, elevation, lift):
    a, b = np.radians([azimuth, elevation])
    return scalp([sign*np.sin(a)*np.cos(b), np.sin(b), np.cos(a)*np.cos(b)], lift)


def paths():
    for sign in (-1, 1):
        # Fan out from a slightly wandering part. Every meridian continues
        # through the same rings behind the ear, including at center back.
        for i in range(-8, 46):
            u = max(0, (i + .5) / 46)
            fringe = max(0, -i / 8)
            phi = 74 + 106*u
            phase = i*1.87 + sign
            part = np.radians(25 - 3*fringe + .55*np.sin(phase) + 84*(1 - (1-u)**1.55))
            start = np.array([.04 + .006*np.sin(9*u) - sign*.057,
                              np.sin(part), np.cos(part)])
            end = polar(sign, phi, 4, 0)
            sweep = unit(end - _CENTER)
            control = []
            for s, lift in zip([0,.045,.18,.32,.48,.68,.86,1], [-.55,8,10,10,10,10,9,9]):
                direction = (1-s)*start + s*sweep
                direction[1] += (.19 - .18*fringe)*np.sin(np.pi*s)*(1-u)**3
                lift += (5.5 + np.sin(phase)) * (1-u)**4 * np.interp(s, [0,.045,.18,.32], [0,1,.65,0])
                control.append(scalp(direction, lift))
            control.append(polar(sign, 96 + 84*u, -7, 9))
            control.append(polar(sign, 114 + 66*u, -21, 8))
            a = np.radians(66*(1-u))
            sx, cz = sign*np.sin(a), np.cos(a)
            tip = -209 + 14*np.sin(phase) + 9*np.cos(7*u+sign) + 14*(1-u)**4
            # Open the layers in depth without moving their shared nape.
            for x, y, z in [
                (96*sx, -43, -21 - 79*cz),
                (91*sx, -89, -38 - 57*cz),
                (88*sx, -135, -60 - 40*cz),
                (85*sx, -165, -79 - 29*cz),
                (82*sx + 4*np.sin(phase), tip, -97 - 18*cz + 3*np.cos(phase)),
            ]:
                body = np.interp(y, [-185,-135,-90,-43], [1.04,1,1,.65])
                wave = 5*np.sin((-y-40)/24 + .55*np.sin(phase))
                control.append((x, y, z + body*(5 - 19*u + wave)))
            yield "canopy", 8.5 - 2*fringe, control

        # Overlapping short sweeps follow the painted hairline down to the
        # sideburn. The lowest locks end in front of the ear.
        for i in range(26):
            v = i / 25
            az = 79*v
            el = np.interp(az, [0,18,30,42,55,67,80], [22,19,14,6,-3,-16,-30])
            el += 1.1*np.sin(i*1.6+sign)
            # Below the lowest ring, the temple stays nearly vertical.
            # Extend its radius as the elevation falls toward the ear.
            extension = np.interp(el, [-30, -25, -20, -15], [8, 4.5, 1.8, 0])
            root = polar(sign, az, el, extension - 1.5 + .85*np.cos(i*2+sign))
            if az > 60:
                yield "sideburn", 3.5, [
                    root, polar(sign, az+2, el-5, 5+extension),
                    (sign*99, root[1]-21, root[2]+2),
                    (sign*96, root[1]-39, root[2]-2),
                    (sign*86, root[1]-58-9*np.cos(i), root[2]-14),
                ]
                continue
            control = [root]
            for t, lift in [(.055,11),(.27,10),(.5,8),(.76,8),(1,7)]:
                control.append(polar(sign, az+(95-az)*t,
                                     el*(1-t)-7*t+(5-3*v)*np.sin(np.pi*t), lift))
            control.extend([
                (sign*93, -6, -32), (sign*87, -46, -50),
                (sign*83, -93, -65), (sign*80, -134-14*np.sin(i), -81),
                (sign*76, -173-14*np.cos(i+sign), -100),
            ])
            yield "temple", 6.5, control

        # Diagonal layers tuck behind the helix, below the long crown fan.
        for i in range(10):
            v = i/9
            yield "ear", 5, [
                polar(sign, 53+12*v, 1-17*v, -1),
                polar(sign, 64+7*v, -3-15*v, 6),
                (sign*99, 23-22*v, 30),
                (sign*101, 17-18*v, 10),
                (sign*100, 7-14*v, -10),
                (sign*96, -12-12*v, -29),
                (sign*89, -58-17*v, -48),
            ]

        for i in range(10):
            v = i/9
            yield "frame", 4.5, [
                polar(sign, 25+35*v, 17-21*v, -1.5),
                polar(sign, 31+32*v, 18-21*v, 10),
                polar(sign, 46+25*v, 12-17*v, 7),
                (sign*(85+10*v), 25-21*v, 78-36*v),
                (sign*(94+5*v), -14, 71-34*v),
                (sign*(98+3*v), -39, 64-30*v),
                (sign*(92+4*v), -58+8*v, 53-28*v),
                (sign*(78+8*v), -94+27*v+5*sign+6*np.sin(i*2), 34-19*v),
            ]


def groom(strips):
    rng = np.random.default_rng(433)
    keys = list(paths())
    weights = np.array([{"canopy": 1., "temple": .65, "ear": .55, "frame": .24, "sideburn": .25}[k] for k, _, _ in keys], float)
    lengths = rng.multinomial(len(strips), weights / weights.sum())
    colors = np.ones((*strips.shape[:-1], 4), dtype="<f4")
    normals = np.empty_like(strips)
    t = np.linspace(0, 1, 24)[None, :, None]
    k = 0
    for i, ((kind, thickness, control), n) in enumerate(zip(keys, lengths)):
        if n == 0:
            continue
        sl = slice(k, k + n)
        k += n
        line = spline(control)
        tangent = unit(np.gradient(line, axis=0))
        side = unit(np.cross(tangent, unit(line - [0, 0, -15])))
        for j in range(1, 24):
            if side[j] @ side[j - 1] < 0:
                side[j] *= -1
        out = unit(np.cross(side, tangent))

        def rand():
            return rng.random((n, 1, 1))

        phi = rand() * np.pi * 2
        loose = rand() < 0.045
        spread = .24 + .76 * np.clip(t * 3.6, 0, 1)
        r = (np.sqrt(rand()) + loose * .35) * thickness * spread
        short = kind in ("sideburn", "frame")
        if short:
            r *= 1 - .86*t*t*(3-2*t)
        angle = phi + .27 * np.sin(t * 5 + i)
        # Flatten each bundle against the head, then let it open at the ends.
        across = side * np.cos(angle)
        radial = out * np.sin(angle)
        p = line + r * (across + (.45 + .42*t) * radial)
        p += t**3 * tangent * (rand() - .5) * (28 if kind == "canopy" else 10)
        p += (.46 + loose * 2.4) * out * np.sin(13*t + phi) * spread
        p += t**2 * (1.3 if kind in ("frame", "sideburn") else 3.5) * np.concatenate([
            np.sin(9*t + i*.7 + .3*phi), np.zeros_like(p[:, :, 1:2]),
            np.sin(10*t + i*.9 + .3*phi)], axis=2)
        for _ in range(2):
            p[:, 1:-1] += .14 * (p[:, :-2] + p[:, 2:] - 2*p[:, 1:-1])
        # Scatter individual follicles along and across the hairline.
        root = line[0] + (rand()[:, 0] - .5) * side[0] * 5
        if kind != "canopy":
            root += (rand()[:, 0] - .5) * tangent[0] * 5
        p[:, 0] = root + (rand()[:, 0] - .5) * out[0] * 1.6
        normal = unit(out + .36 * (across + radial))

        axis = unit(side * np.cos(phi) + out * np.sin(phi))
        taper = t*t*(3-2*t) if short else t ** (5 if kind == "canopy" else 2)
        band = axis * (.22 + rand() * .24) * (1 - .96 * taper)
        strips[sl, :, 0, :] = (p - band) * 0.001 + [0, 1.596, 0]
        strips[sl, :, 1, :] = (p + band) * 0.001 + [0, 1.596, 0]
        normals[sl] = normal[:, :, None, :]

        # Root darkening (subtle AO) + rich dark espresso-chestnut variation.
        root_ao = 0.72 + 0.28 * np.clip(t * 3.8, 0, 1)
        aniso = .92 + (.5 + .5*np.cos(12*t + i*.31 + phi*.16))**4 * .52
        light = (0.64 + 0.78 * rand()) * root_ao * aniso
        chestnut = [.165, .092, .065] + rand() * [.055, .046, .033]
        colors[sl, :, :, :3] = (light * chestnut)[:, :, None, :]
    return colors, normals
