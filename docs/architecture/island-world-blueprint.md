# Nēsos Island World Architecture Blueprint (`v0.8+`)

Researched from verified BlueprintBin game-engine implementations (`rornic/ochre` Apache-2.0, `redblobgames/mapgen4` Apache-2.0, `TokisanGames/Terrain3D` MIT, `owenyuwono/poseidon` MIT) to evolve Rolling Downs from a single scenic valley into a cohesive, living Madagascar-scale natural island.

## Core Design Principles

1. **Zero artificial farmland**: wild rolling central grassland plains, dense foothills forests, exposed weathered granite mountains, mountain-to-ocean river networks, and sandy/rocky coastlines.
2. **One unified walkable/flyable island heightfield**: mountains are real physical terrain you can walk and fly onto — never a fake backdrop ring.
3. **Causally coupled systems**:
   - **Tectonics + Erosion + Hydrology** (`rornic/ochre` Rust pipeline): seeded 512×512 or 1024×1024 coarse island map baked once at startup (or cached to `assets/island.map`):
     - Island landmass superellipse dropping smoothly into deep ocean shelf on all sides.
     - Mountain granite spine + implicit stream-power valley carving (6 passes) + hydraulic droplet erosion + thermal rock slumping.
     - Priority-flood drainage routing (`ocean` -> `lakes` -> `rivers`): every river starts at high mountain headwater catchments, widens proportionally to drained watershed area (`width = max(2, 1.5 * (area / 400000)^0.9)`), deepens downstream, carves its own valley, and empties naturally into an ocean bay/estuary.
   - **Orographic Wind, Temperature & Moisture Climate** (`redblobgames/mapgen4` windward sweep):
     - Prevailing ocean wind blows across the island, picking up moisture over the sea.
     - Elevation drives temperature lapse rate (`T(y) = T_sea - 6.5°C/km`) and lowers humidity saturation on windward mountain slopes -> heavy orographic rainfall on mountain catchments (feeding dense conifer/broadleaf forests & river headwaters) and a drier leeward rainshadow across the central wild grassland plains.
     - Local wind field (`src/downs/wind.rs`) deflects around ridges, funnels down carved valleys, and strengthens with coastal exposure and altitude.
   - **Climate-Driven Biomes, Vegetation & Wildlife**:
     - **Coastal sand & rocky tide pools** (`y < 2 m`, sea-connected): dry/wet sand swash, coastal boulders, Jerlov turquoise breaking surf (`owenyuwono/poseidon`), seabirds.
     - **Central wild grassland plains** (low elevation, moderate moisture): silky 6-segment fescue meadow, clover/wildflower colonies, grazing deer, foxes, rabbits, meadow butterflies.
     - **Riverbanks & wetlands** (high soil moisture near river channels): streamside alder, 3D velvet cattails & reeds, ducks, schooling river fish, dragonflies, fireflies.
     - **Dense foothills broadleaf & mixed forest** (windward slopes & mid elevations): gnarled oaks, silver birch, woodland maple with flared mossy roots, ferns, fallen logs, sheltering wildlife.
     - **Highland conifer belt & granite alpine peaks** (cooler high elevations, steeper slopes): Highland Spruce/Fir conifers tapering off at the treeline into weathered granite crags, scree, and mountain thermals for soaring raptors.
   - **Seamless Multi-Scale Terrain LOD** (`TokisanGames/Terrain3D` camera-snapped nested clipmap rings):
     - Replace the separate `downs_terrain` + `downs_mountains` meshes with nested camera-snapped clipmap rings (7 LOD levels, `M = 48` quads, smooth odd-vertex morphing in the vertex shader) sampling the unified island heightfield texture + analytical fine detail.
     - Eliminates faceted polygons at high altitude (`y = 130 m+`), steep-slope clipping seams, and any mismatch between valley and mountains.

## Execution Roadmap

- **Now (`v0.7.0` — 4 Astra agents running in parallel)**:
  - Photorealistic trees (flared mossy roots, normal-mapped bark, volumetric foliage, 26–34 m 3D trees, 7th Highland Spruce/Fir conifer species).
  - Wild island ground (farmland closes & hedgerows removed from both `downs_terrain.wgsl` and `downs_mountains.wgsl`; granite mountain cliffs preserved; polka-dot bug killed).
  - Southern island coastline, wet-sand rocky cove, tide pools, and Jerlov breaking turquoise surf waves.
  - All 10 playtest bugs (`docs/issues/playtest-v0.6-bugs.md`) fixed (wading white blob, black shadow dot, boulder collision, underwater rain/waterline, Free-Fly hill clip, sun glare behind character head, 3D cattails).
- **Next (`v0.8.0` — Real Island Simulation)**:
  - Implement `src/downs/island_map.rs` (Rust `ochre`-style tectonic + erosion + priority-flood river hydrology + `mapgen4` windward rainfall/temperature grid baked deterministically once at startup into a GPU `Rgba16Float` island atlas).
  - Upgrade terrain rendering to `Terrain3D`-style camera-snapped nested clipmap rings covering the whole island seamlessly from beach to alpine granite peaks.
  - Drive `woods.rs`, `grass.rs`, `wind.rs`, `weather.rs`, and `fauna.rs` directly from the island climate + hydrology layers (elevation temperature, windward moisture, river catchments, coastal exposure).
