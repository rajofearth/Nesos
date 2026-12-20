# Resource map

## Terrain and art preparation

- [Hesiod](https://hesiodengine.com/) and [source](https://github.com/ottolink-dev/Hesiod) for terrain masks, erosion, river networks, procedural placement and Blender interchange. Check node availability in the selected release.
- [Humanoit](https://github.com/azakhary/humanoit) for sculpting and GLB character experiments. Verify the export, skeleton and rights for each base asset.
- [meshoptimizer](https://github.com/zeux/meshoptimizer) for geometry simplification and gltfpack preprocessing.

## Rendering studies

- [Meadow](https://webgpu.toys/meadow/) for wind fields and interaction. WeedsJS and animaJS are leads from the creator for plant specimens, wildlife motion and population simulation. Confirm upstream projects and licenses before using any assets.
- [ProceduralGrass](https://github.com/AntonBertelsen/ProceduralGrass) for compute generation, instancing, frustum culling and LOD.
- [WateryJS](https://github.com/maxliebscher/WateryJS) for water shading and [Cloud Lab](https://github.com/luigi-rosso/cloud-lab-rive) for volumetric cloud sampling.
- [Mote](https://github.com/3merillon/mote) for density-field Gaussian splats. Compare distant scenery cost against impostors before adopting it.
- [Terrain3D](https://github.com/TokisanGames/Terrain3D) and [bevy_terrain](https://github.com/kurtkuehnert/bevy_terrain) for clipmaps and terrain LOD. Check engine version compatibility.
- [LightweightVK samples](https://github.com/corporateshark/lightweightvk_ai) as C++ Vulkan experiments. Review generated examples critically.

## Native runtime

- [Bevy](https://github.com/bevyengine/bevy) for ECS, animation, rendering and input. [wgpu](https://github.com/gfx-rs/wgpu) provides the native graphics backend. Browser experiments can inform native WGSL after adapting bindings and coordinate conventions.
- [Kira](https://github.com/tesselode/kira) for mixing and [AudioNimbus](https://github.com/MaxenceMaire/audionimbus) for Steam Audio experiments. Verify ARM64 native dependencies before committing.

The prototype uses procedural meshes and an original water shader. The surf placeholder is synthesized pink noise. Recreate with FFmpeg from the repository root using

~~~sh
ffmpeg -f lavfi -i "anoisesrc=color=pink:duration=24:seed=39" -af "highpass=f=110,lowpass=f=3000,tremolo=f=0.166667:d=0.8,volume=0.55" assets/surf.ogg
~~~

Record the source URL, revision, author, license, modifications and required attribution for each future import. These links are research references.
