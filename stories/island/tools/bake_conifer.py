"""Bake mature Highland Spruce / Fir conifer (kind = 6):
  - assets/pine.mesh      (16 bytes/vert: 3xf32 pos + 3xu8 normal + u8 tone; 0 = bark, 1..255 = needle spray)
  - assets/pine_bark.png  (512x512 seamless deep-fissured reddish-brown conifer bark)
  - assets/copse.png      (preserve rows 0..11 verbatim, extend 1024x6144 -> 1024x7168 with rows 12..13)

Run: python tools/bake_conifer.py
"""
from pathlib import Path
import numpy as np
from PIL import Image, ImageEnhance
from scipy.ndimage import gaussian_filter

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "assets"
FIR_BARK_DIFF = ASSETS / "rocks" / "fir_sapling" / "textures" / "fir_sapling_branches_diff_1k.png"
OAK_BARK_DIFF = ASSETS / "bark_brown_02.png"


def unit(v: np.ndarray) -> np.ndarray:
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-7)


def periodic_fbm(h: int, w: int, octaves: list[tuple[int, int, float]], rng: np.random.Generator) -> np.ndarray:
    """Generate a strictly periodic 2D fractal noise field in [0, 1] with independent (fy, fx) frequencies."""
    yy = np.linspace(0.0, 1.0, h, endpoint=False, dtype=np.float32)
    xx = np.linspace(0.0, 1.0, w, endpoint=False, dtype=np.float32)
    acc = np.zeros((h, w), dtype=np.float32)
    weight_sum = 0.0
    for fy, fx, amp in octaves:
        grid = rng.random((fy, fx), dtype=np.float32)
        gy = yy * fy
        gx = xx * fx
        y0 = np.floor(gy).astype(np.int32) % fy
        x0 = np.floor(gx).astype(np.int32) % fx
        y1 = (y0 + 1) % fy
        x1 = (x0 + 1) % fx
        ty = gy - np.floor(gy)
        tx = gx - np.floor(gx)
        ty = ty * ty * (3.0 - 2.0 * ty)
        tx = tx * tx * (3.0 - 2.0 * tx)
        c00 = grid[y0[:, None], x0[None, :]]
        c10 = grid[y0[:, None], x1[None, :]]
        c01 = grid[y1[:, None], x0[None, :]]
        c11 = grid[y1[:, None], x1[None, :]]
        lo = c00 + (c10 - c00) * tx[None, :]
        hi = c01 + (c11 - c01) * tx[None, :]
        acc += (lo + (hi - lo) * ty[:, None]) * amp
        weight_sum += amp
    return acc / max(weight_sum, 1e-6)


def make_seamless_rgb(img: np.ndarray, size: int = 512) -> np.ndarray:
    """Two-axis overlap blend to guarantee periodic wrap on a texture crop."""
    h, w, _ = img.shape
    a = img.astype(np.float32)
    ow = max(16, int(w * 0.25))
    nw = w - ow
    tx = np.linspace(0.0, 1.0, ow, dtype=np.float32)[None, :, None]
    tx = tx * tx * (3.0 - 2.0 * tx)
    ht = a[:, :nw].copy()
    ht[:, :ow] = a[:, :ow] * tx + a[:, w - ow:] * (1.0 - tx)

    oh = max(16, int(h * 0.25))
    nh = h - oh
    ty = np.linspace(0.0, 1.0, oh, dtype=np.float32)[:, None, None]
    ty = ty * ty * (3.0 - 2.0 * ty)
    tile = ht[:nh, :].copy()
    tile[:oh, :] = ht[:oh, :] * ty + ht[h - oh:, :] * (1.0 - ty)
    tile = np.roll(np.roll(tile, nh // 2, axis=0), nw // 2, axis=1)
    im = Image.fromarray(np.clip(tile, 0, 255).astype(np.uint8)).resize((size, size), Image.Resampling.LANCZOS)
    return np.array(im, dtype=np.float32) / 255.0


def bake_pine_bark(rng: np.random.Generator) -> np.ndarray:
    """Create a photographic 512x512 seamless deep-fissured reddish-brown conifer bark texture.

    Combines high-frequency scaly detail from the repo's CC0 Poly Haven fir bark and deep scanned
    vertical fissures from bark_brown_02.png, graded into warm reddish-brown spruce/fir bark plates
    with sharp cinnamon-tinted fissure walls and dark furrowed crevices.
    """
    size = 512
    # 1. Load real Poly Haven scanned bark (deep natural furrows) and fir bark (fine conifer scales).
    oak_raw = np.array(Image.open(OAK_BARK_DIFF).convert("RGB").resize((size, size), Image.Resampling.LANCZOS), dtype=np.float32) / 255.0
    fir_raw = np.array(Image.open(FIR_BARK_DIFF).convert("RGB"))
    fir_tile = make_seamless_rgb(fir_raw, size=size)

    # Extract multi-scale real photographic luminance relief from both scanned barks
    oak_lum = 0.299 * oak_raw[..., 0] + 0.587 * oak_raw[..., 1] + 0.114 * oak_raw[..., 2]
    fir_lum = 0.299 * fir_tile[..., 0] + 0.587 * fir_tile[..., 1] + 0.114 * fir_tile[..., 2]

    # Normalize scanned furrow height cleanly into [0, 1] with sharp plate contrast
    oak_lo, oak_hi = np.percentile(oak_lum, [4.0, 96.0])
    oak_h = np.clip((oak_lum - oak_lo) / max(oak_hi - oak_lo, 1e-4), 0.0, 1.0)
    fir_micro = fir_lum - gaussian_filter(fir_lum, 6.0, mode="wrap")

    # Add crisp periodic conifer horizontal/diagonal plate breaks (flaky spruce/fir bark plates)
    plate_noise = periodic_fbm(size, size, [(14, 24, 0.52), (28, 48, 0.30), (56, 96, 0.18)], rng)
    plate_crack = np.clip((plate_noise - 0.26) / 0.18, 0.0, 1.0)
    macro_var = periodic_fbm(size, size, [(2, 4, 0.65), (5, 9, 0.35)], rng)

    # Combine deep scanned vertical fissures + conifer plate cracks + real scaly micro-relief
    height = np.clip(oak_h * (0.74 + 0.26 * plate_crack) + 1.15 * fir_micro, 0.0, 1.0)
    # Sharpen fissure edges so Sobel normal mapping carves crisp deep vertical plates
    ridge = np.power(height, 1.12)

    # Rich reddish-brown Highland spruce / Douglas fir bark palette:
    # deep umber crevices -> warm cinnamon-red inner bark -> scaly reddish-brown/weathered-taupe plates
    col_deep = np.array([0.082, 0.048, 0.036], dtype=np.float32)
    col_cinnamon = np.array([0.395, 0.205, 0.125], dtype=np.float32)
    col_plate = np.array([0.345, 0.232, 0.172], dtype=np.float32)
    col_scale_hi = np.array([0.485, 0.365, 0.282], dtype=np.float32)

    t_wall = np.clip(ridge / 0.42, 0.0, 1.0)
    t_plate = np.clip((ridge - 0.30) / 0.46, 0.0, 1.0)
    t_hi = np.clip((ridge - 0.72) / 0.28, 0.0, 1.0)

    rgb = col_deep * (1.0 - t_wall[..., None]) + col_cinnamon * t_wall[..., None]
    plate_tint = col_plate * (0.86 + 0.28 * macro_var[..., None])
    rgb = rgb * (1.0 - t_plate[..., None]) + plate_tint * t_plate[..., None]
    rgb = rgb * (1.0 - 0.68 * t_hi[..., None]) + col_scale_hi * (0.68 * t_hi[..., None])

    # Blend subtle real scanned color variation + fine dark-olive lichen specks on raised plates
    scanned_chroma = (oak_raw / np.maximum(oak_lum[..., None], 0.08))
    scanned_chroma = np.clip(scanned_chroma, 0.75, 1.25)
    rgb = rgb * (0.82 + 0.18 * scanned_chroma)

    lichen_n = periodic_fbm(size, size, [(12, 16, 0.55), (28, 36, 0.45)], rng)
    lichen = np.clip((lichen_n - 0.72) / 0.18, 0.0, 1.0) * t_plate * 0.22
    rgb = rgb * (1.0 - lichen[..., None]) + np.array([0.36, 0.39, 0.31], dtype=np.float32) * lichen[..., None]

    # Ensure crisp high-frequency bark grain survives downsampling
    rgb = np.clip(rgb * (1.0 + 0.55 * fir_micro[..., None]), 0.0, 1.0)

    im = Image.fromarray((rgb * 255.0).astype(np.uint8))
    im = ImageEnhance.Contrast(im).enhance(1.18)
    im = ImageEnhance.Sharpness(im).enhance(1.30)
    out_path = ASSETS / "pine_bark.png"
    im.save(out_path, optimize=True)

    arr = np.array(im, dtype=np.float32) / 255.0
    lin = np.power(arr, 2.2).mean((0, 1))
    print(f"Saved {out_path} ({im.size}) mean_srgb={arr.mean((0, 1)).round(3)} mean_lin={lin.round(4)}")
    return lin


def append_tube(
    bark_pos: list,
    bark_nrm: list,
    spine: np.ndarray,
    radii: np.ndarray,
    n_seg: int,
    root_flare: bool = False,
    flare_phase: float = 0.0,
):
    """Build a smooth-normal tapered tube along a 3D spine, optionally with 5-lobe root buttresses."""
    m = len(spine)
    # Compute smooth parallel-transport frame along the spine.
    tangents = np.zeros_like(spine)
    tangents[0] = unit(spine[1] - spine[0])
    tangents[-1] = unit(spine[-1] - spine[-2])
    if m > 2:
        tangents[1:-1] = unit(spine[2:] - spine[:-2])

    ref = np.array([1.0, 0.0, 0.0], dtype=np.float32)
    if abs(float(np.dot(tangents[0], ref))) > 0.9:
        ref = np.array([0.0, 0.0, 1.0], dtype=np.float32)
    b1 = unit(np.cross(tangents[0], ref))
    b2 = unit(np.cross(tangents[0], b1))

    angles = np.linspace(0.0, 2.0 * np.pi, n_seg, endpoint=False, dtype=np.float32)
    rings_p = np.zeros((m, n_seg, 3), dtype=np.float32)
    rings_n = np.zeros((m, n_seg, 3), dtype=np.float32)

    for i in range(m):
        if i > 0:
            # Parallel transport b1 onto plane orthogonal to tangents[i]
            b1 = b1 - np.dot(b1, tangents[i]) * tangents[i]
            b1 = unit(b1)
            b2 = unit(np.cross(tangents[i], b1))

        y = float(spine[i, 1])
        r0 = float(radii[i])
        ca = np.cos(angles)
        sa = np.sin(angles)
        rad_dir = ca[:, None] * b1[None, :] + sa[:, None] * b2[None, :]
        tan_dir = -sa[:, None] * b1[None, :] + ca[:, None] * b2[None, :]

        r_seg = np.full(n_seg, r0, dtype=np.float32)
        dr_dtheta = np.zeros(n_seg, dtype=np.float32)
        dr_ds = 0.0
        if i == 0:
            dr_ds = (radii[1] - radii[0]) / max(np.linalg.norm(spine[1] - spine[0]), 1e-4)
        elif i == m - 1:
            dr_ds = (radii[-1] - radii[-2]) / max(np.linalg.norm(spine[-1] - spine[-2]), 1e-4)
        else:
            dr_ds = (radii[i + 1] - radii[i - 1]) / max(np.linalg.norm(spine[i + 1] - spine[i - 1]), 1e-4)

        y_off = np.zeros(n_seg, dtype=np.float32)
        if root_flare and y < 0.85:
            fh = np.clip((0.85 - y) / 0.93, 0.0, 1.0)
            fc = fh * fh * (0.40 + 0.60 * fh)
            th = angles + flare_phase + y * 0.45
            lobe = 0.55 + 0.45 * np.cos(5.0 * th) + 0.16 * np.cos(3.0 * th + 1.3)
            dlobe = -2.25 * np.sin(5.0 * th) - 0.48 * np.sin(3.0 * th + 1.3)
            amp = 0.105 * fc
            r_seg = r_seg + amp * lobe
            dr_dtheta = amp * dlobe
            # Root toes grip gently into the ground
            y_off = -0.025 * fc * np.clip(lobe - 0.4, 0.0, 1.0)

        pts = spine[i][None, :] + rad_dir * r_seg[:, None]
        pts[:, 1] += y_off
        # Analytic smooth surface normal accounting for taper and root flutes
        nrm = rad_dir - tan_dir * (dr_dtheta / np.maximum(r_seg, 0.015))[:, None] - tangents[i][None, :] * dr_ds
        rings_p[i] = pts
        rings_n[i] = unit(nrm)

    for i in range(m - 1):
        for j in range(n_seg):
            jn = (j + 1) % n_seg
            p00, p01 = rings_p[i, j], rings_p[i, jn]
            p10, p11 = rings_p[i + 1, j], rings_p[i + 1, jn]
            n00, n01 = rings_n[i, j], rings_n[i, jn]
            n10, n11 = rings_n[i + 1, j], rings_n[i + 1, jn]
            bark_pos.append([p00, p01, p11])
            bark_nrm.append([n00, n01, n11])
            bark_pos.append([p00, p11, p10])
            bark_nrm.append([n00, n11, n10])


def build_conifer_geometry(rng: np.random.Generator):
    """Construct a tall mature Highland Spruce / Fir (Y in [-0.08, 4.78], R <= 1.85, ~14.5k tris)."""
    bark_pos = []
    bark_nrm = []

    # 1. Sturdy tapering trunk with gentle organic S-curve and built-in 5-lobe root collar.
    # Finer rings near bottom for crisp root buttresses.
    y_trunk = np.concatenate([
        np.linspace(-0.08, 0.80, 14, dtype=np.float32),
        np.linspace(0.92, 3.60, 18, dtype=np.float32),
        np.linspace(3.75, 4.74, 8, dtype=np.float32),
    ])
    t_tr = np.clip((y_trunk + 0.08) / 4.82, 0.0, 1.0)
    trunk_spine = np.stack([
        0.036 * np.sin(t_tr * np.pi * 1.15) + 0.012 * np.sin(t_tr * 5.2),
        y_trunk,
        0.028 * np.sin(t_tr * np.pi * 0.95 + 0.7) - 0.010 * np.cos(t_tr * 4.4),
    ], axis=1)
    # Taper from sturdy 0.148 m base collar down to 0.012 m spire leader.
    trunk_rad = 0.146 * np.power(1.0 - 0.92 * t_tr, 0.82) + 0.010 * (1.0 - t_tr) ** 4
    append_tube(bark_pos, bark_nrm, trunk_spine, trunk_rad, n_seg=20, root_flare=True, flare_phase=0.35)

    def trunk_center(y_val: float) -> np.ndarray:
        tv = float(np.clip((y_val + 0.08) / 4.82, 0.0, 1.0))
        return np.array([
            0.036 * np.sin(tv * np.pi * 1.15) + 0.012 * np.sin(tv * 5.2),
            y_val,
            0.028 * np.sin(tv * np.pi * 0.95 + 0.7) - 0.010 * np.cos(tv * 4.4),
        ], dtype=np.float32)

    def trunk_r_at(y_val: float) -> float:
        tv = float(np.clip((y_val + 0.08) / 4.82, 0.0, 1.0))
        return float(0.146 * np.power(1.0 - 0.92 * tv, 0.82) + 0.010 * (1.0 - tv) ** 4)

    # 2. Lower dead weathered branch stubs (y = 0.56..1.00) - classic mature spruce silhouette detail.
    for k in range(7):
        ys = 0.56 + k * 0.062 + float(rng.uniform(-0.02, 0.02))
        ang = k * 2.39996 + float(rng.uniform(-0.35, 0.35))
        d = np.array([np.cos(ang), 0.0, np.sin(ang)], dtype=np.float32)
        c0 = trunk_center(ys) + d * (trunk_r_at(ys) * 0.65)
        stub_len = float(rng.uniform(0.18, 0.36))
        s_t = np.linspace(0.0, 1.0, 3, dtype=np.float32)
        spine = c0[None, :] + (d * stub_len)[None, :] * s_t[:, None]
        spine[:, 1] -= stub_len * (0.28 * s_t + 0.14 * s_t * s_t)
        rad = np.linspace(0.018, 0.005, 3, dtype=np.float32)
        append_tube(bark_pos, bark_nrm, spine, rad, n_seg=4)

    # 3. Tiered slightly drooping branch whorls + dense feathery needle sprays (~3.5k bark, ~10.8k sprays).
    sprays_pos = []
    sprays_nrm = []
    sprays_tone = []

    def add_spray(
        base_pt: np.ndarray,
        dir_fwd: np.ndarray,
        up_hint: np.ndarray,
        length: float,
        half_w: float,
        crown_exposure: float,
        tier_top: float,
    ):
        u_dir = unit(dir_fwd)
        side = np.cross(u_dir, up_hint)
        if np.linalg.norm(side) < 1e-4:
            side = np.cross(u_dir, np.array([1.0, 0.0, 0.0], dtype=np.float32))
        v_dir = unit(side)
        # Rotate slightly around u_dir for 3D bottle-brush fullness from any viewing angle
        roll = float(rng.uniform(-0.68, 0.68))
        n_plane = unit(np.cross(u_dir, v_dir))
        v_rot = v_dir * np.cos(roll) + n_plane * np.sin(roll)
        n_rot = unit(np.cross(u_dir, v_rot))
        if n_rot[1] < 0.0:
            n_rot = -n_rot

        # Vertex 0 = (0,0) stem attachment on branch; Vertex 1,2 = (1,1), (1,-1) feathery fan tip
        p0 = base_pt
        p1 = base_pt + u_dir * length + v_rot * half_w
        p2 = base_pt + u_dir * length - v_rot * half_w
        sprays_pos.append([p0, p1, p2])

        # Volumetric crown normal: blends conical outward+upward macro normal with shoot facet normal.
        center = (p0 + p1 + p2) / 3.0
        radial = unit(np.array([center[0], max(center[1] - 2.0, -0.35) * 0.42 + 0.35, center[2]], dtype=np.float32))
        n_final = unit(radial * 0.58 + n_rot * 0.42)
        sprays_nrm.append([n_final, n_final, n_final])

        # Rich tonal stratification: bright sunlit outer/upper shoots vs shadowed inner/underneath needles.
        tone_val = (0.38 + 0.50 * crown_exposure) * (0.76 + 0.30 * tier_top) * float(rng.uniform(0.86, 1.08))
        sprays_tone.append(float(np.clip(tone_val, 0.34, 1.0)))

    # 21 main whorls from y = 1.04 up to 4.62 (leaves sturdy flared mossy lower trunk visible!)
    n_whorls = 21
    whorl_ys = np.linspace(1.04, 4.60, n_whorls, dtype=np.float32)
    golden = 2.3999632

    for wi, wy_base in enumerate(whorl_ys):
        t_h = float((wy_base - 1.04) / (4.60 - 1.04))  # 0 at bottom skirt, 1 at spire top

        # Conical Highland Spruce envelope with lush tiered lower boughs & narrow pointed spire.
        skirt_ramp = min(1.0, (t_h + 0.10) / 0.16)
        env_r = (0.08 + 1.66 * np.power(max(1.0 - t_h, 0.0), 0.94)) * (0.78 + 0.22 * skirt_ramp)
        # Subtle whorl-to-whorl tier variation so dark gaps peek between bough layers.
        tier_pulse = 0.87 + 0.24 * (0.5 + 0.5 * np.sin(wi * 2.25 + 0.35))
        whorl_r = env_r * tier_pulse

        n_boughs = 6 if t_h < 0.34 else (5 if t_h < 0.72 else (4 if t_h < 0.90 else 3))
        base_az = wi * golden

        for bi in range(n_boughs):
            az = base_az + (bi / n_boughs) * 2.0 * np.pi + float(rng.uniform(-0.24, 0.24))
            y_start = float(wy_base + rng.uniform(-0.045, 0.045))
            b_len = whorl_r * float(rng.uniform(0.84, 1.12))
            b_len = min(b_len, 1.80)
            if b_len < 0.09:
                continue

            d_xz = np.array([np.cos(az), 0.0, np.sin(az)], dtype=np.float32)
            side_xz = np.array([-np.sin(az), 0.0, np.cos(az)], dtype=np.float32)
            c0 = trunk_center(y_start) + d_xz * (trunk_r_at(y_start) * 0.55)

            # Classic Sitka/Norway spruce bough curve:
            # lower boughs sweep downward under weight, then curl gracefully up at the growing tip;
            # upper boughs sweep progressively upward into the spire.
            droop = (1.0 - t_h) * 0.32 - t_h * 0.24
            tip_lift = 0.15 * (1.0 - 0.38 * t_h)
            n_pts = 5 if b_len > 0.65 else 4
            s = np.linspace(0.0, 1.0, n_pts, dtype=np.float32)
            bend = float(rng.uniform(-0.08, 0.08)) * b_len

            spine = (
                c0[None, :]
                + d_xz[None, :] * (s * b_len)[:, None]
                + side_xz[None, :] * (bend * s * s)[:, None]
            )
            spine[:, 1] += (-droop * np.sin(s * np.pi * 0.82) + tip_lift * s * s * s + (t_h - 0.35) * 0.20 * s) * b_len

            # Lean smooth woody primary bough cylinder (only 4-5 segs; saves ~7k tris for lush foliage!)
            r_base = max(0.008, min(0.036, 0.011 + 0.017 * b_len))
            b_rad = np.linspace(r_base, 0.0045, n_pts, dtype=np.float32)
            if t_h < 0.78:
                append_tube(bark_pos, bark_nrm, spine, b_rad, n_seg=4)

            # Dense feathered conifer needle sprays along the bough + lateral sub-shoots (~9.5k sprays -> ~13.8k total tris).
            n_stations = max(5, int(round(b_len * 16.5)))
            for si in range(n_stations):
                u_st = (si + 0.25) / n_stations
                if u_st < 0.10 and t_h < 0.30:
                    # Subtle glimpse of woody bough forks near lower trunk
                    continue
                idx_f = u_st * (n_pts - 1)
                i0 = min(n_pts - 2, int(np.floor(idx_f)))
                fr = idx_f - i0
                pt = spine[i0] * (1.0 - fr) + spine[i0 + 1] * fr
                b_tan = unit(spine[i0 + 1] - spine[i0])
                b_side = unit(np.cross(b_tan, np.array([0.0, 1.0, 0.0], dtype=np.float32)))
                b_up = unit(np.cross(b_side, b_tan))

                r_pt = float(np.hypot(pt[0], pt[2]))
                rad_exp = float(np.clip(r_pt / max(env_r, 0.22), 0.14, 1.0))
                exp_val = 0.64 * rad_exp + 0.36 * t_h

                scale_s = (0.68 + 0.44 * (1.0 - t_h)) * (1.0 - 0.28 * u_st)
                sp_len = float(rng.uniform(0.20, 0.30)) * scale_s
                sp_w = sp_len * float(rng.uniform(0.46, 0.64))

                # Left & right feathered lateral shoots fanning outward along the bough
                for sgn in (-1.0, 1.0):
                    fan_ang = float(rng.uniform(0.45, 0.96))
                    shoot_dir = (
                        b_tan * np.cos(fan_ang)
                        + b_side * (sgn * np.sin(fan_ang))
                        + b_up * float(rng.uniform(-0.20, 0.18))
                    )
                    add_spray(
                        pt + b_side * (sgn * 0.012),
                        shoot_dir,
                        b_up,
                        sp_len,
                        sp_w,
                        exp_val,
                        tier_top=0.76,
                    )
                    # Secondary sub-shoot fanning off the lateral branchlet for genuine 3D bough depth
                    if b_len > 0.26 and u_st > 0.16:
                        sub_pt = pt + unit(shoot_dir) * (sp_len * 0.45)
                        sub_dir = (
                            shoot_dir * 0.70
                            + b_tan * 0.32
                            + np.array([0.0, float(rng.uniform(-0.48, -0.04)), 0.0], dtype=np.float32)
                        )
                        add_spray(
                            sub_pt,
                            sub_dir,
                            b_up,
                            sp_len * 0.88,
                            sp_w * 0.86,
                            exp_val * 0.82,
                            tier_top=0.35,
                        )
                        # Plush upper-surface needle tuft catching sunlight along the top of every bough
                        if rng.random() < 0.78:
                            top_dir = shoot_dir * 0.76 + b_up * float(rng.uniform(0.20, 0.48))
                            add_spray(
                                pt + b_up * 0.016,
                                top_dir,
                                b_up,
                                sp_len * 0.82,
                                sp_w * 0.78,
                                min(1.0, exp_val * 1.14),
                                tier_top=1.0,
                            )

                # Inner-crown core tufts around upper/mid trunk so the trunk peeks through organically
                # instead of leaving an exposed straight vertical stripe
                if si == 0 and t_h > 0.28:
                    core_dir = d_xz * 0.75 + side_xz * float(rng.uniform(-0.5, 0.5)) + np.array([0.0, 0.25, 0.0], dtype=np.float32)
                    add_spray(
                        c0,
                        core_dir,
                        np.array([0.0, 1.0, 0.0], dtype=np.float32),
                        sp_len * 0.85,
                        sp_w * 0.85,
                        exp_val * 0.55,
                        tier_top=0.60,
                    )

            # Lush upturned terminal tip shoot crowning the end of every primary bough
            tip_pt = spine[-1]
            tip_tan = unit(spine[-1] - spine[-2])
            tip_up = np.array([0.0, 1.0, 0.0], dtype=np.float32)
            tip_len = float(rng.uniform(0.18, 0.26)) * (0.64 + 0.38 * (1.0 - t_h))
            for k_tip in range(4):
                ang_off = (k_tip - 1.5) * 0.34
                b_side_tip = unit(np.cross(tip_tan, tip_up))
                t_dir = tip_tan * np.cos(ang_off) + b_side_tip * np.sin(ang_off) + tip_up * (0.16 if k_tip in (1, 2) else -0.06)
                add_spray(tip_pt - tip_tan * 0.04, t_dir, tip_up, tip_len, tip_len * 0.50, 1.0, tier_top=0.95)

    # 4. Crisp narrow pointed spruce spire leader crown (y = 4.46..4.82)
    for k in range(36):
        frac = k / 35.0
        yk = 4.44 + frac * 0.35
        ang = k * golden
        r_off = max(0.005, (1.0 - frac) * 0.065)
        p0 = trunk_center(yk) + np.array([np.cos(ang) * r_off, 0.0, np.sin(ang) * r_off], dtype=np.float32)
        up_pitch = 0.42 + 0.56 * frac
        s_dir = np.array([np.cos(ang) * (1.0 - up_pitch * 0.72), up_pitch, np.sin(ang) * (1.0 - up_pitch * 0.72)], dtype=np.float32)
        sp_l = 0.145 * (1.0 - 0.62 * frac)
        add_spray(p0, s_dir, np.array([0.0, 1.0, 0.0], dtype=np.float32), sp_l, sp_l * 0.44, 1.0, tier_top=1.0)

    bark_arr = np.array(bark_pos, dtype=np.float32)
    bark_nrm_arr = np.array(bark_nrm, dtype=np.float32)
    sprays_arr = np.array(sprays_pos, dtype=np.float32)
    sprays_nrm_arr = np.array(sprays_nrm, dtype=np.float32)
    sprays_tone_arr = np.array(sprays_tone, dtype=np.float32)

    return bark_arr, bark_nrm_arr, sprays_arr, sprays_nrm_arr, sprays_tone_arr


def sample_needle_spray_points(sprays: np.ndarray, tones: np.ndarray, rng: np.random.Generator, total_pts: int):
    """Sample dense 3D points on needle spray triangles respecting the shader's feathery conifer cutout."""
    e1 = sprays[:, 1] - sprays[:, 0]
    e2 = sprays[:, 2] - sprays[:, 0]
    areas = 0.5 * np.linalg.norm(np.cross(e1, e2), axis=-1)
    probs = areas / areas.sum()

    # Oversample and filter through the same feathery needle silhouette as downs_woods.wgsl
    n_raw = int(total_pts * 1.9)
    idx = rng.choice(len(sprays), size=n_raw, p=probs)
    r1 = np.sqrt(rng.random(n_raw, dtype=np.float32))
    r2 = rng.random(n_raw, dtype=np.float32)
    w0 = 1.0 - r1
    w1 = r1 * (1.0 - r2)
    w2 = r1 * r2

    # In UV space: v0=(0,0), v1=(1,1), v2=(1,-1) => u = w1+w2, v = w1-w2
    u = w1 + w2
    v = w1 - w2
    span = np.abs(v)
    shoot_u = u - span * 0.62
    needle_phase = shoot_u * 22.0 + np.where(v > 0.0, 0.42, 0.0)
    needle_tooth = 1.0 - np.abs(np.mod(needle_phase, 1.0) * 2.0 - 1.0)
    env = np.clip((u - 0.02) / 0.16, 0.0, 1.0) * np.power(np.maximum(1.0 - u * 0.94, 0.0), 0.55) * 0.90
    tuft = 0.78 + 0.22 * np.sin(u * 13.5)
    stem_w = 0.055 * (1.0 - 0.72 * u)
    keep = (span <= stem_w) | ((span <= env * tuft * (0.44 + 0.56 * needle_tooth)) & (u <= 0.985))

    idx = idx[keep]
    w0, w1, w2 = w0[keep, None], w1[keep, None], w2[keep, None]
    pts = w0 * sprays[idx, 0] + w1 * sprays[idx, 1] + w2 * sprays[idx, 2]
    t_vals = tones[idx] * (0.78 + 0.28 * u[keep])
    return pts, np.clip(t_vals, 0.35, 1.0)


def bake_pine_billboard_tiles(
    atlas: np.ndarray,
    species_idx: int,
    bark: np.ndarray,
    sprays: np.ndarray,
    tones: np.ndarray,
    rng: np.random.Generator,
):
    """Render 4-azimuth impostor tiles (2x2 of 512px) into atlas rows [species*2 .. species*2+2]."""
    e1 = bark[:, 1] - bark[:, 0]
    e2 = bark[:, 2] - bark[:, 0]
    b_areas = 0.5 * np.linalg.norm(np.cross(e1, e2), axis=-1)
    b_probs = b_areas / b_areas.sum()
    n_wood_pts = 240000
    wi = rng.choice(len(bark), size=n_wood_pts, p=b_probs)
    r1 = np.sqrt(rng.random(n_wood_pts, dtype=np.float32))
    r2 = rng.random(n_wood_pts, dtype=np.float32)
    wood_pts = (
        (1.0 - r1)[:, None] * bark[wi, 0]
        + (r1 * (1.0 - r2))[:, None] * bark[wi, 1]
        + (r1 * r2)[:, None] * bark[wi, 2]
    )

    leaf_pts, leaf_tone = sample_needle_spray_points(sprays, tones, rng, total_pts=720000)
    # Add light jittered passes to fill needle clusters cleanly without blocky edges
    leaf_cloud = np.vstack([
        leaf_pts,
        leaf_pts + rng.normal(0.0, 0.011, size=leaf_pts.shape).astype(np.float32),
        leaf_pts + rng.normal(0.0, 0.019, size=leaf_pts.shape).astype(np.float32),
    ])
    leaf_light = np.concatenate([
        leaf_tone,
        leaf_tone * rng.uniform(0.88, 1.05, len(leaf_tone)),
        leaf_tone * rng.uniform(0.82, 1.02, len(leaf_tone)),
    ])
    wood_light = rng.uniform(0.62, 0.88, len(wood_pts))

    points = np.vstack([wood_pts, leaf_cloud])
    light = np.concatenate([wood_light, np.clip(leaf_light, 0.35, 1.0)])

    for i in range(4):
        a = i * np.pi / 4.0
        x, y, z = points.T
        dx = x * np.cos(a) + z * np.sin(a)
        dz = z * np.cos(a) - x * np.sin(a)
        xx = np.clip(np.int32(256 + dx * 96), 2, 509)
        yy = np.clip(np.int32(486 - y * 100), 2, 509)
        front = np.full((512, 512), -4.0)
        np.maximum.at(front, (yy, xx), dz)
        keep = np.where(dz >= front[yy, xx] - 0.002)[0]
        mask = front > -4.0
        value = np.zeros_like(front)
        value[yy[keep], xx[keep]] = light[keep]
        leaf = np.zeros_like(front)
        leaf[yy[keep], xx[keep]] = keep >= len(wood_pts)
        # Preserve tiered bough shadow depth across spruce whorls
        shade = 0.36 + 0.64 * np.clip(
            0.62 + (front - gaussian_filter(np.maximum(front, 0.0), 11)) * 0.72,
            0.0,
            1.0,
        )
        tile = np.stack([value * shade, leaf, np.clip(0.5 + front * 0.2, 0.0, 1.0), mask], axis=2)
        row = species_idx * 2 + i // 2
        atlas[row * 512:(row + 1) * 512, (i % 2) * 512:(i % 2 + 1) * 512] = (tile * 255).astype(np.uint8)


def main():
    rng = np.random.default_rng(2026)

    # 1. Bake seamless 512x512 reddish-brown conifer bark
    bake_pine_bark(rng)

    # 2. Build mature Highland Spruce / Fir 3D mesh
    bark, bark_nrm, sprays, sprays_nrm, sprays_tone = build_conifer_geometry(rng)

    tri = np.concatenate([bark, sprays], axis=0)
    nrm = np.concatenate([bark_nrm, sprays_nrm], axis=0)
    packed = np.zeros((len(tri), 3, 4), dtype=np.uint8)
    packed[:, :, :3] = np.clip(nrm * 127.0 + 128.0, 0, 255).astype(np.uint8)
    # Bark tone = 0; needle sprays tone in 1..255
    packed[len(bark):, :, 3] = np.clip(np.round(sprays_tone[:, None] * 255.0), 1, 255).astype(np.uint8)

    data = np.empty(tri.shape[:2], dtype=[("pos", "<f4", 3), ("attrs", "u1", 4)])
    data["pos"] = tri
    data["attrs"] = packed
    mesh_out = ASSETS / "pine.mesh"
    data.tofile(mesh_out)

    r_max = float(np.sqrt(tri[..., 0] ** 2 + tri[..., 2] ** 2).max())
    print(
        f"Saved {mesh_out}: {len(bark)} bark tris, {len(sprays)} needle sprays (total {len(tri)} tris), "
        f"Y=[{tri[:, :, 1].min():.2f}, {tri[:, :, 1].max():.2f}] R_max={r_max:.2f}"
    )

    # 3. Extend assets/copse.png from 12 rows (1024x6144) to 14 rows (1024x7168), preserving rows 0..11 verbatim.
    copse_path = ASSETS / "copse.png"
    existing = np.array(Image.open(copse_path).convert("RGBA"))
    assert existing.shape[1] == 1024 and existing.shape[0] >= 6144, f"Unexpected copse.png shape: {existing.shape}"

    atlas = np.zeros((7168, 1024, 4), dtype=np.uint8)
    atlas[:6144] = existing[:6144]
    bake_pine_billboard_tiles(atlas, species_idx=6, bark=bark, sprays=sprays, tones=sprays_tone, rng=rng)
    Image.fromarray(atlas).save(copse_path, optimize=True)
    print(f"Updated {copse_path} -> {atlas.shape[1]}x{atlas.shape[0]} (rows 0..11 preserved verbatim)")

    # Save a quick diagnostic preview of rows 12..13 in logs/worktree-verify/ (untracked)
    preview_dir = ROOT / "logs" / "worktree-verify"
    preview_dir.mkdir(parents=True, exist_ok=True)
    Image.fromarray(atlas[6144:7168]).save(preview_dir / "pine_atlas_rows.png")


if __name__ == "__main__":
    main()
