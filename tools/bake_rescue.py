"""Convert Poly Haven 1K glTF downloads into grounded, metre-scale Bevy props."""
from pathlib import Path
import bpy, mathutils
for name,width in [('vintage_radio_transceiver',.71),('medical_box',.46),('metal_toolbox',.58),('wooden_military_crate',1.12)]:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(Path.cwd()/f'target/props/{name}/{name}.gltf'))
    objs=[o for o in bpy.context.scene.objects if o.type=='MESH']
    print(name,[(o.name,tuple(round(a,2) for a in o.dimensions)) for o in objs][:9])
    points=[o.matrix_world@mathutils.Vector(p) for o in objs for p in o.bound_box]
    lo,hi=[mathutils.Vector([fn(p[i] for p in points) for i in range(3)]) for fn in (min,max)]
    scale=width/max(hi.x-lo.x,hi.y-lo.y)
    center=(hi+lo)*.5
    center.z=lo.z
    for o in bpy.context.scene.objects:
        if not o.parent:
            o.location=(o.location-center)*scale
            o.scale*=scale
    print('size',name,(hi-lo)*scale)
    bpy.ops.export_scene.gltf(filepath=str(Path.cwd()/f'assets/{name}.glb'),export_image_format='AUTO',export_animations=False)
