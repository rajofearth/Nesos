# Rolling Downs | work remaining

27 December 2026. The approved meadow and river are on main in PR #1. The wooded scene lives on feat/downs-trees-clouds. These notes track the separate downs executable. Features in the older nesos executable still need integration and testing here.

## 1. Forest and ground

- [x] Place groups of broadleaf trees on dry ground. Three oak growth variants (upright, leaning, spreading) plus Silver Birch (`WoodlandBirch.fbx` baked with papery lenticel bark and airy crowns), blended 4-azimuth distant projections, projected canopy shade and grove/floor cameras.
- [x] Block walking through trunks and allow sliding on glancing contact.
- [x] Seat woodland trunks with instanced Poly Haven ferns, mossy boulders, bramble shrubs and fallen deadfall logs shaded by canopy cover.
- [x] Add a dedicated short ground-hugging under-grass carpet and clustered meadow flora (clover mats, plantain/dock rosettes, cow-parsley/daisies, buttercups, lilac cranesbill, orange hawkweed, speedwell, damp sedge) covering bare gaps without thickening tall grass.
- [x] Break up the smooth far hills with domain-warped countryside pasture/arable closes, chalky headland tracks, exposed dry banks and dark hedgerow bands.
- [ ] Add additional conifer/alder species and verify 16–21 m tree LOD transitions at full sprint.

## 2. Water, light and atmosphere

- [x] Trace the river reflection through tree heights and reflect the baked 2K Poly Haven sky.
- [x] Bake matched 2K Poly Haven HDRI skies (day + sunset) and first-order SH diffuse irradiance probes across sky, terrain, water, grass, flora, trees, undergrowth, river life and mountains, with ACES, FXAA and subtle natural bloom.
- [x] Add living river features: 32×32 shallow-water wake/ripple simulation, mossy wet boulders with collar/V-wake foam, emergent reeds/cattails, floating lily pads, submerged weeds, and 36 boids-schooling river fish with bank/boulder avoidance and player fleeing.
- [x] Add dynamic weather (`[R]`: Clear / Overcast / Rain, `--rain` / `--overcast`) with GPU-wrapped slanted rain streaks, drifting river-valley mist, and overcast sky/mood transitions.
- [ ] Add continuous time-of-day cycling, wet glossy ground/bark roughness transitions, and secondary splash droplets.
- [ ] Verify moving foliage in a velocity prepass before enabling optional temporal AA and motion blur.

## 3. Performance and testing

- [x] Reuse the overlapping terrain samples on movement. A 4 m step along one axis now computes 1,024 cells. Test diagonal steps, negative coordinates and teleports against full regeneration.
- [x] Compact visible grass cells before draw submission (`VisibleCells`), split `downs_flora.wgsl`, and bound steep downward views.
- [x] Add `NoIndirectDrawing` on `DownsCamera` for Adreno X1-45 Vulkan stability and speed (`60–81 FPS` across all 6 views; `--traverse`: `14.2 ms` median / `17.1 ms` p95 / `17.9 ms` max across 732 frames at 1280 × 800).
- [ ] Profile 1920 × 1129 and tune quality presets for higher resolutions.

## 4. Life and gameplay

- [x] Add ambient wildlife: 3 flocks of sculpted soaring/wheeling birds (24 total), 32 meadow butterflies (auto-tucking in rain, scattering on approach), 16 river dragonflies, and 36 schooling river fish.
- [ ] Add terrestrial wildlife (rabbits/deer with cover, feeding, fleeing and path recovery) once realistic licensed assets are sourced.
- [ ] Bring back the playable character, third-person camera, two-bone flashlight aim, equipment, interactions, spatial audio and settings after the landscape is stable. Preserve the existing forest build during integration.
- [ ] Keep character design on hold. Review real artist work and licensed models in daylight at gameplay distance before fitting a new rig. Evaluate hair, layered clothing, joints and cloth collision in motion.

## Character references

- [SamG-Coder's EnglandRPG fitting notes](https://github.com/SamG-Coder/EnglandRPG/blob/main/tools/people/README.md) describe the separate HumanGenProc export and groom. The prepared resident meshes are not bundled in EnglandRPG.
- [Frédéric Arsenault's Wandering Knight production breakdown](https://80.lv/articles/001agt-002mrs-004adk-a-real-time-knight-production) shows how the armor, fabric and wear were developed for real-time rendering.
- [Henning Kleist's medieval characters](https://www.henning-kleist.com/medievalcharacters) show articulated armor and cloth in several poses. These are visual references only.

See the [original Blueprint Bin plan](visual-rework-plan.md) for technique IDs and source implementations.
