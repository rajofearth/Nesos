# Southern coast playtest

Run the ARM64 release build of downs from the project root. Press 6 for the beach or launch with --coast-aerial for a free-flight overview. F3 switches between flight and walking.

The southern shelf starts past Z 280. The river surface blends into the ocean from Z 282 to 322. Coastal rocks share the river stone collision path. The tree atlas now includes a pine, and the riverbank uses rounded cattail heads and curved leaves.

## Checks still needed

- Walk across the river mouth at different times of day and check for water seams.
- Test third-person flare occlusion while turning and wading. Check close cattails at night.
- Profile the river view with trees, grass and water passes isolated. High at 1280×720 settled around 47 fps in a short Vulkan capture on the Adreno X1-45.
- Check coastal collision against irregular granite silhouettes. The current approximation uses round footprints.
