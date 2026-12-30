"""Compare Mira face concept cells with rendered views using image measurements.

Run: python tools/artlab/mira/fit_report.py <render directory>
Measurements are normalized to each subject's detected foreground box. Color
based hair/eye estimates are approximate and should be treated as edit cues.
"""
from pathlib import Path
import sys

import numpy as np
from PIL import Image
from scipy import ndimage

ROOT = Path(__file__).resolve().parents[3]
REFERENCE = ROOT / "assets/artlab/mira/mira-face-eight.png"


def foreground(rgb):
    """Mask pixels unlike the median corner background, then retain main blob."""
    h, w = rgb.shape[:2]
    corners = np.array([rgb[2:18, 2:18].reshape(-1, 3).mean(0),
                        rgb[2:18, -18:-2].reshape(-1, 3).mean(0),
                        rgb[-18:-2, 2:18].reshape(-1, 3).mean(0),
                        rgb[-18:-2, -18:-2].reshape(-1, 3).mean(0)])
    bg = np.median(corners, axis=0)
    delta = np.sqrt(((rgb.astype(float) - bg) ** 2).sum(axis=2))
    mask = delta > 27
    # Remove isolated render noise, but retain fine hair strands.
    mask = ndimage.binary_closing(mask, iterations=2)
    labels, count = ndimage.label(mask)
    if not count:
        raise ValueError("could not isolate foreground")
    sizes = np.bincount(labels.ravel())
    sizes[0] = 0
    largest = int(sizes.argmax())
    # Prefer the largest component intersecting the image center, as shoulders
    # and hair are connected in these views.
    cy, cx = h // 2, w // 2
    center_label = labels[cy, cx]
    if center_label and sizes[center_label] >= sizes[largest] * .35:
        largest = int(center_label)
    return labels == largest


def measure(image):
    rgb = np.asarray(image.convert("RGB"))
    mask = foreground(rgb)
    ys, xs = np.where(mask)
    x0, x1, y0, y1 = xs.min(), xs.max() + 1, ys.min(), ys.max() + 1
    # Normalize to the detected subject box; compare profile widths at fixed
    # fractions of its height, which works across different render resolutions.
    crop = rgb[y0:y1, x0:x1]
    m = mask[y0:y1, x0:x1]
    hh, ww = m.shape
    row_widths = []
    for frac in (.12, .22, .32, .42, .52):
        row = int(frac * (hh - 1))
        cols = np.where(m[max(0, row-2):min(hh, row+3)].any(axis=0))[0]
        row_widths.append((cols.max() - cols.min() + 1) / ww if len(cols) else 0)
    # Dark warm pixels within the upper 55% approximate hair. Restrict to the
    # connected foreground so background color cannot affect the estimate.
    upper = int(hh * .58)
    top = crop[:upper].astype(float)
    topmask = m[:upper]
    hair = topmask & (top.mean(axis=2) < 105) & (top[:, :, 0] >= top[:, :, 2] * .82)
    hair_area = hair.sum() / max(1, topmask.sum())
    # Eye landmark proxy: dark pixels in central face band, after excluding
    # silhouette margins (profile views still yield a visible eye in the band).
    band0, band1 = int(hh * .25), int(hh * .58)
    face = crop[band0:band1].astype(float)
    fm = m[band0:band1]
    xx = np.arange(ww)[None, :]
    interior = (xx > ww * .22) & (xx < ww * .78)
    dark = fm & interior & (face.mean(axis=2) < 92)
    counts = dark.sum(axis=1)
    eye_y = ((band0 + int(counts.argmax())) / hh) if counts.max(initial=0) else None
    return {"width": (x1-x0)/rgb.shape[1], "height": (y1-y0)/rgb.shape[0],
            "profile": row_widths, "hair": hair_area, "eye": eye_y}


def concept_cell(sheet, index):
    w, h = sheet.size
    col, row = index % 4, index // 4
    return sheet.crop((col*w//4, row*h//2, (col+1)*w//4, (row+1)*h//2))


def main(folder):
    sheet = Image.open(REFERENCE)
    print("Mira face fit report (normalized foreground measurements)")
    print("View | bbox dWidth/dHeight | silhouette widths at 12/22/32/42/52% | hair area d | eye level d")
    for i in range(8):
        path = folder / f"face-{i}.png"
        if not path.exists():
            print(f"{i:>4} | missing: {path}")
            continue
        ref = measure(concept_cell(sheet, i))
        got = measure(Image.open(path))
        pd = np.array(got["profile"]) - np.array(ref["profile"])
        wd, hd = got["width"]-ref["width"], got["height"]-ref["height"]
        haird = got["hair"]-ref["hair"]
        eyed = None if ref["eye"] is None or got["eye"] is None else got["eye"]-ref["eye"]
        cues = []
        if abs(pd[2]) > .07: cues.append("head/face too wide" if pd[2] > 0 else "head/face too narrow")
        if pd[0] > .07: cues.append("top silhouette too broad")
        if pd[4] > .08: cues.append("lower hair/neck silhouette too broad")
        if abs(haird) > .06: cues.append("hair mass too dark/dense" if haird > 0 else "hair mass too light/sparse")
        if eyed is not None and abs(eyed) > .035: cues.append("eye landmark low" if eyed > 0 else "eye landmark high")
        print(f"{i:>4} | {wd:+.3f}/{hd:+.3f} | " + ",".join(f"{x:+.3f}" for x in pd) +
              f" | {haird:+.3f} | {('n/a' if eyed is None else f'{eyed:+.3f}')} | " + ("; ".join(cues) or "close by these measures"))
    print("\nLimits: masks use corner-background color distance; shoulders can join the head box. Hair is a dark warm-color area estimate. Eye level is a dark-pixel row proxy, unreliable in back views and affected by shading. Compare alongside the contact sheet.")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: python tools/artlab/mira/fit_report.py <render directory>")
    main(Path(sys.argv[1]))
