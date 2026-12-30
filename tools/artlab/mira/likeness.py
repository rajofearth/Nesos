"""Small, symmetric bind-space likeness pass for the game Mira mesh.

The control points are in the same metres and +Z-forward space as
``game_fit.py``.  They encode the shared landmarks visible in the concept's
front, three-quarter and profile panels: cheek width, jaw-to-chin transition,
bridge projection, and eye aperture.  Compact C2 falloffs keep each edit local
and make the joins vanish smoothly into the existing fitted mesh.
"""

import numpy as np


def _bump(points, center, radius):
    """Compact smooth radial weight, exactly zero outside its support."""
    q = (points - np.asarray(center, dtype=np.float32)) / np.asarray(
        radius, dtype=np.float32
    )
    r2 = np.einsum("ij,ij->i", q, q)
    t = np.clip(1.0 - r2, 0.0, 1.0)
    return t * t * t * (1.0 + 3.0 * r2)


def sculpt(name, rest):
    """Mutate Nx3 float32 bind positions for one named Mira face mesh."""
    if not isinstance(rest, np.ndarray) or rest.ndim != 2 or rest.shape[1] != 3:
        raise ValueError("rest must be a writable Nx3 numpy array")
    if rest.dtype != np.float32 or not rest.flags.writeable:
        raise ValueError("rest must be a writable float32 array")

    if name == "Fitted body":
        p = rest.copy()
        x, y, z = p.T

        # The frontal and three-quarter panels carry more cheek mass than the
        # game base.  Expand both malar pads and the back edge of each jaw.
        dx = np.zeros_like(x)
        dz = np.zeros_like(x)
        for side in (-1.0, 1.0):
            cheek = _bump(p, (side * .047, 1.563, .111), (.030, .030, .052))
            jaw = _bump(p, (side * .035, 1.526, .101), (.027, .025, .047))
            dx += side * (.0026 * cheek + .0014 * jaw)
            dz += .0022 * cheek + .0009 * jaw

        # Lift the soft central chin and give its profile a touch more round
        # projection.  The narrow y support avoids pulling the mouth seam.
        chin = _bump(p, (0.0, 1.482, .117), (.034, .026, .052))
        dy = .0021 * chin
        dz += .0014 * chin

        # Slight bridge definition, strongest between the eyes and tip.  Keep
        # the tip itself restrained so the profile remains youthful.
        bridge = _bump(p, (0.0, 1.567, .151), (.014, .035, .052))
        tip = _bump(p, (0.0, 1.558, .151), (.018, .019, .041))
        dz += -.0011 * bridge - .0031 * tip

        # Keep the seam closed. Add volume to the vermilion, fading out
        # before the mouth corners and the crease below the lower lip.
        lips = _bump(p, (0., 1.522, .138), (.031, .019, .019))
        dy += .105 * (y - 1.522) * lips
        dz += .0009 * lips

        rest[:, 0] += dx
        rest[:, 1] += dy
        rest[:, 2] += dz
        return

    if name == "Individual brow hairs":
        # Follow the fitted brow ridge, retaining the taper at the tail.
        x, y, _ = rest.T
        u = abs(x)
        ridge = np.polyval(np.polyfit(u, y, 3), u)
        arch = (1 - np.clip(((u-.040)/.030)**2, 0., 1.))**3
        inner = (1 - np.clip(((u-.026)/.039)**2, 0., 1.))**3
        y += (.16 + .22*inner)*(y-ridge) - .0009 - .0022*arch


def lids(points):
    """One field for the eyeballs, sockets, lashes and their animated targets."""
    x,y,_ = points.T
    # Keep the corners and lower rim nearly fixed as the upper arc settles.
    for side in (-1., 1.):
        upper = _bump(points, (side*.035, 1.605, .124), (.025, .017, .043))
        y -= .00135 * upper
