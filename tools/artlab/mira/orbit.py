"""Capture the eight camera angles from the reference sheets at one scale."""
from pathlib import Path
from capture import ROOT, VIEWS, capture
from PIL import Image
import sys

def orbit(model, out, eyes, height, z):
    for view, span, center in [('face', .37, eyes-.02), ('body', height*1.08, height*.5)]:
        for i in range(8):
            name = f"{view}-{i}"
            VIEWS[name] = (f"--model {model} --portrait --distance 3 --yaw {45*i} "
                           f"--span {span} --height {center} --z {z if view=='face' else 0}")
            for attempt in range(3):
                try:
                    result = capture(name, out)
                    with Image.open(result) as image:
                        assert image.size == (1440,960)
                    break
                except (RuntimeError, AssertionError, OSError):
                    if attempt == 2:
                        raise

if __name__ == '__main__':
    orbit(sys.argv[1] if len(sys.argv)>1 else 'artlab/mira/mira.glb',
          ROOT/'target'/(sys.argv[2] if len(sys.argv)>2 else 'mira-orbit'),
          1.47, 1.60, -.06)
