"""Pack Poly Haven's CC0 ship_pinnace for the default Bevy PNG loader."""
import json
import shutil
from pathlib import Path
from PIL import Image

src = Path("target/pinnace")
out = Path("assets/pinnace")
(out / "textures").mkdir(exist_ok=True, parents=True)
doc = json.loads((src / "vessel.gltf").read_text())
# Turn the bow toward the landing so the sails clear the masts in profile.
import math
for node in doc["nodes"]:
    node["translation"] = [0, -0.85, 0]
    node["rotation"] = [0, math.sin(0.46), 0, math.cos(0.46)]
for blob in doc["buffers"]:
    shutil.copyfile(src / blob["uri"], out / blob["uri"])
for image in doc["images"]:
    path = Path(image["uri"])
    with Image.open(src / path) as im:
        im.save(out / path.with_suffix(".png"))
    image.update(uri=path.with_suffix(".png").as_posix(), mimeType="image/png")
for material in doc["materials"]:
    if "sails" in material["name"]:
        material["doubleSided"] = True
(out / "vessel.gltf").write_text(json.dumps(doc, indent=2))
