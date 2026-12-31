# Southern coast playtest

Run the ARM64 release build of downs from the project root. Press 6 for the beach or launch with --coast-aerial for a free-flight overview. F3 switches between flight and walking.

The southern shelf starts past Z 280. The river surface blends into the ocean from Z 282 to 322. Coastal rocks share the river stone collision path. The tree atlas now includes a pine, and the riverbank uses rounded cattail heads and curved leaves.

## Checks still needed

- Walk across the river mouth at different times of day and check for water seams.
- Test third-person flare occlusion while turning and wading. Check close cattails at night.
- Profile the river view with trees, grass and water passes isolated. High at 1280×720 settled around 47 fps in a short Vulkan capture on the Adreno X1-45.
- Check coastal collision against irregular granite silhouettes. The current approximation uses round footprints.

## Local surf and character variants

The southern shoreline runs a 128 by 128 shallow-water grid at 30 Hz. Cell spacing is 25 cm. The grid follows the camera in two-metre steps, keeping the overlapping wave and foam history. Rain, incoming waves and wading drive the solver. Granite footprints and dry cells block flow. The ocean shader reads the local height, gradient and foam over the existing offshore swells. The dry boundary is fixed. Breaking sheets, airborne droplets and moving sand are outside this model.

Both travelers wear their base outfits without capes or armor. Add --ranger --third to play the second rig. Both use the existing Rocketbox animation clips. Rebuild the hair meshes with Blender in the project root using -b -P tools/tailor_character.py for the traveler and -b -P tools/tailor_character.py -- --ranger for the ranger.

For repeatable captures, use --smoke --third --wade --stride to run into the surf, or --smoke --third --portrait to face the camera. Add --out followed by a PNG filename.
