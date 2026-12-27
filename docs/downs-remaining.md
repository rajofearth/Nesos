# Rolling Downs | work remaining

27 December 2026. The approved meadow and river are on main in PR #1. The wooded scene lives on feat/downs-trees-clouds. These notes track the separate downs executable. Features in the older nesos executable still need integration and testing here.

## 1. Forest and ground

- [x] Place six baked woodland tree species (3 oak variants, Silver Birch, Streamside Alder, Woodland Maple) with blended 4-azimuth distant views, bark micro-relief, waxy leaf specular, moonlit night scaling, wet rain bark sheen, canopy shade, and trunk collision.
- [x] Seat woodland trunks with instanced Poly Haven ferns, mossy boulders, bramble shrubs, and fallen deadfall logs synced to continuous day/night and rain sheen.
- [x] Add short ground-hugging under-grass carpet + clustered meadow flora (clover mats, plantain/dock rosettes, cow-parsley/daisies, buttercups, lilac cranesbill, orange hawkweed, speedwell, damp sedge) with integer-mixed cross-cell scattering (eliminating 10-cell farm rows), darkened root AO, soft tip backlighting, localized wind gusts/stiffness variation, and projected blade-width edge AA.
- [x] Break up far hills with domain-warped countryside pasture/arable closes, chalky headland tracks, exposed dry banks, and dark hedgerow bands.

## 2. Water, light and atmosphere

- [x] Render true transparent (`AlphaMode::Blend`) refractive river water over 3D submerged boulders, swaying weeds, and schooling fish with Snell apparent depth, Beer absorption, caustics, and cast riverbed fish shadows.
- [x] Add 320×320 obstacle flow-map deflection, upstream stagnation foam, downstream eddies, and 32×32 interactive shallow-water wave wakes.
- [x] Autonomous hands-free living cycles: continuous 240 s day/sunset/starry-moonlit-night arc, 94 s organic weather drift (`Clear -> Overcast -> Rain -> Mist -> Clear`), and breathing wind swells (with `[T]`/`[R]`/`[G]` optional manual skips).
- [x] Bake matched 2K Poly Haven HDRI skies (day + sunset) and first-order SH diffuse probes across all shaders, with starry moonlit night sky, wet glossy ground/bark sheen, and puddle-only standing-water raindrop ripples.
- [ ] Optional: investigate motion-vector prepass + TAA if higher-budget GPUs want temporal foliage AA beyond FXAA + projected blade widths (4× MSAA verified crash-free on Adreno at 41–46 FPS).

## 3. Performance and testing

- [x] Reuse overlapping terrain samples on movement (1,024 cells per 4 m step) and compact visible grass cells with cross-cell non-grid scatter (`VisibleCells`).
- [x] Add `NoIndirectDrawing` on `DownsCamera` for Adreno X1-45 Vulkan stability (`50–62 FPS` at 1280×800 High across all 7 views; `--traverse`: `16.1 ms` median / `19.5 ms` p95 across 644 frames; `60/60` release tests passing).
- [x] Profile `1920×1129` on Adreno Vulkan and add `High` / `Balanced` / `Performance` quality presets with auto internal render scaling (`52–70 FPS` at 1920×1129 Balanced), optional hands-free Scenic Walk (`--tour` / `[P]`), and quiet auto-fading HUD (`[H]`).

## 4. Life and gameplay

- [x] Add real-life diurnal & weather-driven creature lifecycle AI (`0.026 ms` CPU): canopy-roosting/foraging/soaring/river-skimming/startling birds, flower-seeking/feeding/sheltering butterflies, patrolling/hovering/intercepting/perching dragonflies, synchronized twilight/night courtship fireflies, and boulder-avoiding/fleeing river fish.
- [x] Add spatial nature soundscape (`brook.ogg`, `breeze.ogg`, `canopy.ogg`, `surf.ogg`) anchored to river/canopy/wind/rain with automatic `--smoke` mute and `[M]` toggle.
- [x] Terrestrial wildlife. Six red deer graze, drink at dawn and dusk, and bed under trees at night or in heavy rain. Three foxes patrol the margins, seven rabbits forage near cover, and five ducks paddle along the river. All four use the rigged SurvivalProps models with skinned animation and packed PBR textures. Run `downs --smoke --fauna` for the grove close-up or add `--night` for moonlight.
- [ ] Keep playable character on hold until a genuinely realistic licensed rig with layered cloth/hair is sourced.

## Character references

- [SamG-Coder's EnglandRPG fitting notes](https://github.com/SamG-Coder/EnglandRPG/blob/main/tools/people/README.md) describe the separate HumanGenProc export and groom. The prepared resident meshes are not bundled in EnglandRPG.
- [Frédéric Arsenault's Wandering Knight production breakdown](https://80.lv/articles/001agt-002mrs-004adk-a-real-time-knight-production) shows how the armor, fabric and wear were developed for real-time rendering.
- [Henning Kleist's medieval characters](https://www.henning-kleist.com/medievalcharacters) show articulated armor and cloth in several poses. These are visual references only.

See the [original Blueprint Bin plan](visual-rework-plan.md) for technique IDs and source implementations.
