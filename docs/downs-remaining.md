# Rolling Downs | work remaining

27 December 2026. The approved meadow and river are on main in PR #1. The wooded scene lives on feat/downs-trees-clouds. These notes track the separate downs executable. Features in the older nesos executable still need integration and testing here.

## 1. Forest and ground

- [x] Place groups of broadleaf trees on dry ground. Three growth variants (upright, leaning, spreading), blended 4-azimuth distant projections, projected canopy shade and grove/floor cameras.
- [x] Block walking through trunks and allow sliding on glancing contact.
- [x] Seat woodland trunks with instanced Poly Haven ferns, mossy boulders, bramble shrubs and fallen deadfall logs shaded by canopy cover.
- [ ] Add additional distinct tree species (e.g. birch, alder, pine) and check the 16–21 m switch at full sprint.
- [ ] Break up the smooth far hills with hedges, exposed banks and irregular fields. Check silhouettes from the ridge at sunset.

## 2. Water, light and atmosphere

- [x] Trace the river reflection through tree heights and reflect the baked 2K Poly Haven sky.
- [x] Bake matched 2K Poly Haven HDRI skies (day + sunset) and first-order SH diffuse irradiance probes across sky, terrain, water, grass, trees, undergrowth and mountains, with ACES, FXAA and subtle natural bloom.
- [ ] Check foliage in reflections at oblique angles. Bring the moving shallow-water patch, refracted gravel, boulder clusters, aquatic plants and fish across from the river study where available. Add wakes, foam and secondary ripples from splashes.
- [ ] Add dynamic weather, rain, wet ground surfaces and continuous day/night cycle.
- [ ] Verify moving foliage in a velocity prepass before enabling optional temporal AA and motion blur.

## 3. Performance and testing

- [x] Reuse the overlapping terrain samples on movement. A 4 m step along one axis now computes 1,024 cells. Test diagonal steps, negative coordinates and teleports against full regeneration.
- [x] Compact visible grass cells before draw submission (`VisibleCells`) and bound steep downward views.
- [x] Record frame times while crossing 4 m field boundaries and 56 m woodland boundaries (`--traverse`: median 18.7 ms, p95 25.6 ms, max 40.8 ms at 1280 × 800 on Adreno X1-45).
- [ ] Profile 1920 × 1129, add GPU occlusion culling for dense groves, and tune quality presets for locked 60+ FPS on Adreno.

## 4. Life and gameplay

- [ ] Add limited animal populations with cover, feeding, avoidance and recovery from blocked paths. Test the rock and bank cases first.
- [ ] Bring back the playable character, third-person camera, two-bone flashlight aim, equipment, interactions, spatial audio and settings after the landscape is stable. Preserve the existing forest build during integration.
- [ ] Keep character design on hold. Review real artist work and licensed models in daylight at gameplay distance before fitting a new rig. Evaluate hair, layered clothing, joints and cloth collision in motion.

## Character references

- [SamG-Coder's EnglandRPG fitting notes](https://github.com/SamG-Coder/EnglandRPG/blob/main/tools/people/README.md) describe the separate HumanGenProc export and groom. The prepared resident meshes are not bundled in EnglandRPG.
- [Frédéric Arsenault's Wandering Knight production breakdown](https://80.lv/articles/001agt-002mrs-004adk-a-real-time-knight-production) shows how the armor, fabric and wear were developed for real-time rendering.
- [Henning Kleist's medieval characters](https://www.henning-kleist.com/medievalcharacters) show articulated armor and cloth in several poses. These are visual references only.

See the [original Blueprint Bin plan](visual-rework-plan.md) for technique IDs and source implementations.
