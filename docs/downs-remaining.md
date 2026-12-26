# Rolling Downs | work remaining

27 December 2026. The approved meadow and river are on main in PR #1. The wooded scene lives on feat/downs-trees-clouds. These notes track the separate downs executable. Features in the older nesos executable still need integration and testing here.

## 1. Forest and ground

- [x] Place groups of broadleaf trees on dry ground. Use a shared close mesh, four distant projections, projected canopy shade and a grove camera.
- [x] Block walking through trunks and allow sliding on glancing contact.
- [ ] Add distinct mature and young tree species. Blend adjacent viewing angles so the branches stay put when the camera orbits. Check the 16–21 m switch on a slow walk and at full sprint.
- [ ] Replace the abrupt grass-to-trunk contact with patches of fern, bramble, exposed roots, rocks and fallen leaves. Vary the undergrowth with moisture and shade. Keep the open fields and river sightlines.
- [ ] Break up the smooth far hills with hedges, exposed banks and irregular fields. Check silhouettes from the ridge at sunset.

## 2. Water, light and atmosphere

- [x] Trace the river reflection through tree heights and integrate a shallow cloud layer. Both are approximations.
- [ ] Check foliage in reflections at oblique angles. Bring the moving shallow-water patch, refracted gravel, boulder clusters, aquatic plants and fish across from the river study where available. Add wakes, foam and secondary ripples from splashes.
- [ ] Match sky coverage, shade, reflected clouds and wind across all surfaces. Add weather, valley haze and wet ground. Inspect cloud banding, sky seams and the pale strip below the mountains.
- [ ] Match HDR environment lighting, physically based roughness and normals, foliage transmission and contact shadows across shaders. Verify moving foliage in a velocity prepass before enabling optional temporal AA, motion blur and bloom. Downs currently uses ACES and FXAA.

## 3. Performance and testing

- [x] Reuse the overlapping terrain samples on movement. A 4 m step along one axis now computes 1,024 cells. Test diagonal steps, negative coordinates and teleports against full regeneration.
- [ ] Record frame times while crossing 4 m field boundaries, 56 m forest boundaries and the shoreline. Measure median and slowest 5% of frames separately. The current smoke tests sample stationary views and do not measure traversal stutter.
- [ ] Reduce time spent drawing hidden grass and updating GPU textures. Keep the close grass density and compare the same cameras with and without trees. Profile 1280 × 800 and 1920 × 1129 before setting quality presets.

## 4. Life and gameplay

- [ ] Add limited animal populations with cover, feeding, avoidance and recovery from blocked paths. Test the rock and bank cases first.
- [ ] Bring back the playable character, third-person camera, two-bone flashlight aim, equipment, interactions, spatial audio and settings after the landscape is stable. Preserve the existing forest build during integration.
- [ ] Keep character design on hold. Review real artist work and licensed models in daylight at gameplay distance before fitting a new rig. Evaluate hair, layered clothing, joints and cloth collision in motion.

## Character references

- [SamG-Coder's EnglandRPG fitting notes](https://github.com/SamG-Coder/EnglandRPG/blob/main/tools/people/README.md) describe the separate HumanGenProc export and groom. The prepared resident meshes are not bundled in EnglandRPG.
- [Frédéric Arsenault's Wandering Knight production breakdown](https://80.lv/articles/001agt-002mrs-004adk-a-real-time-knight-production) shows how the armor, fabric and wear were developed for real-time rendering.
- [Henning Kleist's medieval characters](https://www.henning-kleist.com/medievalcharacters) show articulated armor and cloth in several poses. These are visual references only.

See the [original Blueprint Bin plan](visual-rework-plan.md) for technique IDs and source implementations.
