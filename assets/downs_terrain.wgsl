// Wild untamed island terrain + southern golden-sand & rocky-boulder coastline:
//   - Zero artificial farmland squares, zero hedgerow fences, zero polka-dot Voronoi grid!
//   - Organic wild island biomes driven by elevation, slope, river moisture, and domain-warped FBM:
//     silky emerald-olive central grassland matching meadow grass, richer damp moss/sedge near
//     the river, weathered granite rock/scree on steep slopes & foothills, alpine snow peaks,
//     and golden coastal beach sand + glossy dark wet-sand swash + western granite tide pools south of z > 285 m.

#import "downs_sky.wgsl"::{cloud_plane, valley_air, canopy_shadow, grove_fill}
#import "downs_mountains.wgsl"::mountain_height
#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_functions,
    mesh_view_bindings::{view, globals},
    view_transformations::position_world_to_clip,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> lighting: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> sky_state: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> focus: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var clouds_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var linear_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var pebbles_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var turf_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var wind_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var soil_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var litter_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(10) var clump_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(11) var woods: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(12) var sky_radiance: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(13) var<uniform> weather_info: vec4<f32>; // x=wetness, y=rain, z=overcast, w=twilight

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(127.1, 311.7));
    let d = dot(q, q + 34.345);
    return fract(d * (q.x + q.y));
}

fn snoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y) * 2.0 - 1.0;
}

fn fbm3(p: vec2<f32>) -> f32 {
    let r1 = mat2x2<f32>(vec2<f32>(0.80, -0.60), vec2<f32>(0.60, 0.80));
    let p1 = r1 * p * 2.03 + vec2<f32>(7.3, -4.1);
    let p2 = r1 * p1 * 2.07 + vec2<f32>(-5.8, 11.4);
    return 0.56 * snoise(p) + 0.29 * snoise(p1) + 0.15 * snoise(p2);
}

fn river_center(z: f32) -> f32 {
    return 44.0 * sin(z * 0.0068 + 0.35) + 19.0 * sin(z * 0.0155 - 0.8);
}

fn river_half_width(z: f32) -> f32 {
    return 14.0 + 4.2 * sin(z * 0.011 + 1.2);
}

// Exact WGSL mirror of `coastal_shore_z` in `src/downs/mod.rs`.
fn coastal_shore_z(x: f32) -> f32 {
    let bay_dx = (x - 15.0) / 145.0;
    let cove_arc = 358.0 + 36.0 * smoothstep(0.0, 1.35, bay_dx * bay_dx);
    let wobble = 9.0 * sin(x * 0.017 + 0.6) + 4.5 * sin(x * 0.041 - 1.3);
    return cove_arc + wobble;
}

// Exact WGSL mirror of `apply_coastal_shelf` in `src/downs/mod.rs`.
// Strictly identity for z <= 290.0 so inland terrain (z <= 280 m) is 100.0% untouched.
fn apply_coastal_shelf(p: vec2<f32>, base_h: f32) -> f32 {
    if p.y <= 290.0 {
        return base_h;
    }
    let shore_z = coastal_shore_z(p.x);
    let dz = p.y - shore_z;

    let blend_in = smoothstep(290.0, shore_z - 34.0, p.y);

    let back_d = max(-dz, 0.0);
    let sea_d = max(dz, 0.0);
    let beach_up = back_d * 0.052 + 0.00045 * back_d * back_d;
    let near_bed = max(-sea_d * 0.048 - 0.00018 * sea_d * sea_d, -12.0);
    let seabed = mix(near_bed, -12.0, smoothstep(75.0, 280.0, sea_d));
    var coast_y = select(seabed, beach_up, dz < 0.0);

    let bar_n = snoise(p * 0.028 + vec2<f32>(6.3, -4.1));
    let bar_mask = smoothstep(-32.0, -4.0, dz) * (1.0 - smoothstep(45.0, 140.0, dz));
    coast_y += bar_n * 0.22 * bar_mask;

    let rx = river_center(p.y);
    let mouth_t = smoothstep(292.0, shore_z - 6.0, p.y);
    let estuary_w = river_half_width(p.y) + 46.0 * mouth_t * mouth_t;
    let mouth_dx = abs(p.x - rx);
    let mouth_channel = (1.0 - smoothstep(estuary_w * 0.45, estuary_w * 1.15, mouth_dx))
        * (1.0 - smoothstep(-2.0, 26.0, dz));
    let mouth_bed = mix(
        -1.65 - 0.45 * (1.0 - smoothstep(0.0, estuary_w * 0.5, mouth_dx)),
        -0.45,
        smoothstep(-18.0, 6.0, dz),
    );
    coast_y = mix(coast_y, min(coast_y, mouth_bed), mouth_channel * 0.85);

    let west_rock = smoothstep(-32.0, -82.0, p.x) * (1.0 - smoothstep(-165.0, -230.0, p.x));
    let shelf_band = smoothstep(-24.0, -6.0, dz) * (1.0 - smoothstep(10.0, 28.0, dz));
    if west_rock > 0.001 && shelf_band > 0.001 {
        let pool_n = snoise(p * 0.13 + vec2<f32>(11.4, -7.8));
        let pool_dip = smoothstep(0.18, 0.72, pool_n);
        let rock_shelf = (0.38 - 0.56 * pool_dip) + 0.18 * snoise(p * 0.055 + vec2<f32>(-3.2, 5.1));
        coast_y = mix(coast_y, rock_shelf, west_rock * shelf_band * 0.72);
    }
    let west_bluff = west_rock * smoothstep(-8.0, -48.0, dz);
    coast_y += west_bluff * 4.2;

    return mix(base_h, coast_y, blend_in);
}

fn terrain_height(p: vec2<f32>) -> f32 {
    return apply_coastal_shelf(p, mountain_height(p));
}

fn square_to_disk(s: vec2<f32>) -> vec2<f32> {
    let s2 = s * s;
    return vec2<f32>(
        s.x * sqrt(max(1.0 - 0.5 * s2.y, 0.0)),
        s.y * sqrt(max(1.0 - 0.5 * s2.x, 0.0)),
    );
}

fn puddle_table(p: vec2<f32>) -> vec2<f32> {
    if p.y > 285.0 {
        return vec2<f32>(0.0, 0.0);
    }
    let rx = river_center(p.y);
    let rw = river_half_width(p.y);
    let dx = abs(p.x - rx);
    let bench = smoothstep(rw * 1.30, rw * 1.95, dx) * (1.0 - smoothstep(rw + 62.0, rw + 86.0, dx));
    let pn = snoise(p * 0.042 + vec2<f32>(31.4, -14.8));
    let basin = smoothstep(0.28, 0.68, pn) * bench;
    let level = 0.88 + 0.16 * snoise(p * 0.012 + vec2<f32>(5.0, 9.0));
    return vec2<f32>(level, basin);
}

fn terrain_normal(p: vec2<f32>, eps: f32) -> vec3<f32> {
    let hl = terrain_height(p - vec2<f32>(eps, 0.0));
    let hr = terrain_height(p + vec2<f32>(eps, 0.0));
    let hd = terrain_height(p - vec2<f32>(0.0, eps));
    let hu = terrain_height(p + vec2<f32>(0.0, eps));
    return normalize(vec3<f32>(hl - hr, 2.0 * eps, hd - hu));
}

fn sky_irradiance(n: vec3<f32>, dusk: f32) -> vec3<f32> {
    let day_ir = vec3<f32>(0.209424, 0.260891, 0.367083)
        + vec3<f32>(0.067170, 0.088842, 0.120590) * n.x
        + vec3<f32>(0.211683, 0.262582, 0.372720) * n.y
        + vec3<f32>(-0.059156, -0.080388, -0.113399) * n.z;
    let dusk_ir = vec3<f32>(0.309567, 0.311636, 0.320766)
        + vec3<f32>(0.064866, 0.052850, 0.036904) * n.x
        + vec3<f32>(0.255104, 0.272551, 0.301435) * n.y
        + vec3<f32>(-0.126480, -0.096465, -0.059008) * n.z;
    return max(mix(day_ir, dusk_ir, dusk), vec3<f32>(0.02));
}

fn eval_sky(dir: vec3<f32>, sun_dir: vec3<f32>, day: f32, dusk: f32, overcast: f32) -> vec3<f32> {
    let az = atan2(dir.z, dir.x);
    let el = asin(clamp(dir.y, 0.0, 1.0));
    let v_half = clamp((511.5 - el * 325.94932) / 1024.0, 0.001, 0.499);
    let u_day = fract((az + 0.68) * 0.159154943 + 0.5949707);
    let u_dusk = fract((az + 0.864) * 0.159154943 + 0.6130371);
    let c_day = textureSampleLevel(sky_radiance, linear_sampler, vec2<f32>(u_day, v_half), 0.0).rgb;
    let c_dusk = textureSampleLevel(sky_radiance, linear_sampler, vec2<f32>(u_dusk, v_half + 0.5), 0.0).rgb;
    var day_col = mix(c_day, c_dusk, dusk);
    if overcast > 0.001 {
        let ov = mix(vec3<f32>(0.42, 0.46, 0.51), vec3<f32>(0.50, 0.42, 0.39), dusk * 0.75);
        day_col = mix(day_col, ov, overcast * 0.82);
    }
    let moon_glow = pow(max(dot(dir, sun_dir), 0.0), 42.0) * vec3<f32>(0.36, 0.46, 0.68);
    let night_col = mix(vec3<f32>(0.018, 0.032, 0.070), vec3<f32>(0.044, 0.068, 0.125), exp(-max(dir.y, 0.0) * 3.0))
        + moon_glow * (1.0 - 0.65 * overcast);
    return mix(night_col, day_col, day);
}

// A brief impact and one soft capillary crest. Each impact gets a new
// center, lifetime and radius. Its whole support fits the 2x2 neighborhood.
fn puddle_drops(xz: vec2<f32>, t: f32, rain: f32, pixel: f32) -> vec3<f32> {
    let uv = mat2x2<f32>(vec2<f32>(0.8, 0.6), vec2<f32>(-0.6, 0.8)) * xz * 2.35;
    let base = floor(uv - 0.5);
    var gradient = vec2<f32>(0.0);
    var light = 0.0;
    for (var j = 0; j < 2; j++) {
        for (var i = 0; i < 2; i++) {
            let cell = base + vec2<f32>(f32(i), f32(j));
            let cycle = t * (1.32 + 0.76 * hash21(cell + 7.2)) + hash21(cell + 2.3);
            let event = cell + floor(cycle) * vec2<f32>(3.71, 6.29);
            let strength = hash21(event + 16.2);
            if strength > rain { continue; }
            let jitter = vec2<f32>(hash21(event + 8.7), hash21(event + 4.5));
            let offset = uv - (cell + 0.11 + 0.78 * jitter);
            let d = length(offset);
            let age = fract(cycle);
            let size = hash21(event + 1.7);
            let r = mix(0.19, 0.42, size) * age * (1.35 - 0.35 * age);
            let width = 0.015 + age * 0.023 + min(pixel, 0.025) * 1.2;
            let x = (d - r) / width;
            let decay = (1.0 - age) * (1.0 - age) * smoothstep(0.0, 0.14, age);
            let crest = exp(-x * x) * decay * (0.42 + 0.58 * size);
            let core = exp(-d * d * 1250.0) * (1.0 - smoothstep(0.015, 0.16, age));
            gradient += (offset / max(d, 0.001)) * (2.0 * x * crest - core);
            light += 0.14 * crest + 0.37 * core;
        }
    }
    let dir = vec2<f32>(dot(gradient, vec2<f32>(0.8, 0.6)), dot(gradient, vec2<f32>(-0.6, 0.8)));
    return vec3<f32>(dir, light);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let disk = square_to_disk(v.position.xz);
    let r = length(disk);
    let shaped = disk * (24.0 + 736.0 * r * r);
    let radius_m = length(shaped);
    let world_xz = focus.xz + shaped;
    let base_y = terrain_height(world_xz);
    // Watertight circular handoff into Highland Mountains across 700..760 m.
    let outer_skirt = smoothstep(700.0, 760.0, radius_m) * 14.0;
    let world_pos = vec3<f32>(world_xz.x, base_y - outer_skirt, world_xz.y);
    out.world_position = vec4<f32>(world_pos, 1.0);
    out.position = position_world_to_clip(world_pos);
    let norm_eps = max(0.65, radius_m * 0.006);
    out.world_normal = terrain_normal(world_xz, norm_eps);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let to_eye = view.world_position - p;
    let dist = length(to_eye);
    let V = to_eye / max(dist, 0.001);

    let sun_dir = normalize(lighting.xyz);
    let day = clamp(lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, lighting.y)) * day;
    let t = focus.y;

    var N = normalize(in.world_normal);

    // Scanned textures with rotated anti-tiling macro blending (zero visible grid repeat)
    let turf_fine = textureSample(turf_tex, linear_sampler, p.xz * 0.42).rgb;
    let rot_xz = vec2<f32>(p.x * 0.83 - p.z * 0.56, p.x * 0.56 + p.z * 0.83);
    let rot2_xz = vec2<f32>(p.x * 0.52 + p.z * 0.85, -p.x * 0.85 + p.z * 0.52);
    let turf_macro = mix(
        textureSample(turf_tex, linear_sampler, p.xz * 0.038).rgb,
        textureSample(turf_tex, linear_sampler, rot_xz * 0.025 + vec2<f32>(0.37, 0.19)).rgb,
        0.5,
    );
    let far_grain = mix(
        textureSample(litter_tex, linear_sampler, rot_xz * 0.015).rgb,
        textureSample(turf_tex, linear_sampler, rot2_xz * 0.011 + vec2<f32>(0.61, 0.23)).rgb,
        0.55,
    );
    let pebbles = textureSample(pebbles_tex, linear_sampler, p.xz * 0.55).rgb;
    let soil_raw = textureSample(soil_tex, linear_sampler, p.xz * 0.46).rgb;
    let litter_raw = textureSample(litter_tex, linear_sampler, p.xz * 0.62).rgb;

    let wind_uv = (p.xz - focus.xz) / 256.0 + 0.5;
    let wind_sample = textureSampleLevel(wind_tex, linear_sampler, clamp(wind_uv, vec2<f32>(0.01), vec2<f32>(0.99)), 0.0);
    let gust_vis = wind_sample.z * (1.0 - smoothstep(105.0, 128.0, max(abs(p.x - focus.x), abs(p.z - focus.z))));

    // === WILD UNTAMED ISLAND BIOMES (ZERO FARMLAND SQUARES, ZERO POLKA-DOT GRID!) ===
    let rx = river_center(p.z);
    let rw = river_half_width(p.z);
    let river_dx = abs(p.x - rx);
    let river_moist = (1.0 - smoothstep(rw * 0.9, rw + 48.0, river_dx)) * (1.0 - smoothstep(285.0, 345.0, p.z));
    let bank_moist = 1.0 - smoothstep(0.08, 2.4, p.y);
    let upland_t = smoothstep(6.0, 26.0, p.y);
    let slope = 1.0 - clamp(N.y, 0.0, 1.0);

    // Domain-warped organic multi-scale FBM (replaces artificial Voronoi closes & polka-dot clump speckles)
    let biome_warp = vec2<f32>(
        snoise(p.xz * 0.0032 + vec2<f32>(4.7, -9.1)),
        snoise(p.xz * 0.0032 + vec2<f32>(-13.2, 6.4)),
    ) * 44.0;
    let wp = p.xz + biome_warp;
    let macro_fbm = fbm3(wp * 0.0048 + vec2<f32>(2.1, -5.4));
    let mid_fbm = fbm3(wp * 0.017 + vec2<f32>(-8.3, 3.7));
    let fine_fbm = snoise(p.xz * 0.068 + vec2<f32>(11.2, -7.6));

    // Silky wild emerald-olive grassland harmonizing seamlessly with our 6-segment meadow grass
    let emerald_valley = vec3<f32>(0.084, 0.154, 0.052);
    let olive_meadow = vec3<f32>(0.128, 0.178, 0.062);
    let sunlit_sedge = vec3<f32>(0.184, 0.194, 0.076);
    let river_moss = vec3<f32>(0.056, 0.124, 0.044);
    let wild_scrub = vec3<f32>(0.048, 0.092, 0.034);

    let turf_mix = smoothstep(0.18, 0.82, turf_macro.g * 1.35 + 0.34 * macro_fbm + 0.18 * mid_fbm);
    var meadow_col = mix(emerald_valley, olive_meadow, turf_mix);

    // Warm sunlit dry-grass / sedge swells on breezy ridge crests & sun-exposed hills
    let dry_sweep = smoothstep(-0.08, 0.68, macro_fbm * 0.72 + 0.38 * upland_t + 0.22 * mid_fbm);
    meadow_col = mix(meadow_col, sunlit_sedge, dry_sweep * 0.36);

    // Richer damp emerald moss & wetland sedge along the meandering river valley
    let damp_zone = clamp(river_moist * 0.78 + bank_moist * 0.55, 0.0, 1.0);
    meadow_col = mix(meadow_col, river_moss, damp_zone * 0.52);

    // Organic wild hillside bracken/scrub sweeps matching `downs_mountains.wgsl` foothills seamlessly
    let scrub_sweep = smoothstep(0.14, 0.62, fbm3(wp * 0.0072 + vec2<f32>(14.6, 8.2)) + 0.25 * upland_t - 0.25 * river_moist);
    meadow_col = mix(meadow_col, wild_scrub, scrub_sweep * smoothstep(26.0, 120.0, dist) * 0.42);

    // Weathered granite rock & scree on steep slopes and foothills (matches `downs_mountains.wgsl` granite)
    let rock_strata = 0.5 + 0.5 * snoise(p.xz * 0.036 + vec2<f32>(p.y * 0.18, -p.y * 0.12));
    let rock_mask = smoothstep(0.12, 0.28, slope + 0.045 * mid_fbm + 0.025 * (far_grain.r - 0.5))
        * (0.42 + 0.58 * smoothstep(4.0, 24.0, p.y));
    let granite_dark = vec3<f32>(0.095, 0.100, 0.108);
    let granite_light = vec3<f32>(0.225, 0.222, 0.214);
    let granite_col = mix(granite_dark, granite_light, smoothstep(0.24, 0.78, rock_strata))
        * (0.78 + 0.38 * far_grain.r);
    meadow_col = mix(meadow_col, granite_col, rock_mask * 0.78);

    // Highland moor -> granite rock strata -> alpine snow when exploring far up into the mountains (p.y > 42 m).
    if p.y > 42.0 {
        let high_t = smoothstep(42.0, 140.0, p.y);
        let m_det = snoise(p.xz * 0.0085 + vec2<f32>(p.y * 0.004, -p.y * 0.003));
        let m_strata = sin(p.y * 0.065 + m_det * 4.2) * 0.5 + 0.5;
        let r0 = 1.0 - abs(snoise(p.xz * 0.0042));
        let moor = mix(vec3<f32>(0.048, 0.092, 0.032), vec3<f32>(0.104, 0.112, 0.046), smoothstep(-0.3, 0.5, m_det));
        let rock = mix(vec3<f32>(0.072, 0.082, 0.102), vec3<f32>(0.225, 0.224, 0.230), m_strata) * (0.68 + 0.50 * r0);
        var alpine_col = mix(moor, rock, smoothstep(0.15, 0.36, slope + m_det * 0.14));
        let snow_alt = smoothstep(235.0, 420.0, p.y + m_det * 95.0 - slope * 155.0);
        alpine_col = mix(alpine_col, vec3<f32>(0.84, 0.87, 0.92), snow_alt * 0.90);
        meadow_col = mix(meadow_col, alpine_col, high_t * 0.92);
    }

    // Organic multi-scale foliage/soil modulation across hills (NO periodic Voronoi clump dots!)
    let organic_var = 0.88 + 0.16 * mid_fbm + 0.08 * fine_fbm;
    let detail_mod = mix(
        0.84 + 0.34 * turf_fine.g,
        0.84 + 0.32 * (turf_macro.g * 0.55 + far_grain.g * 0.45),
        smoothstep(22.0, 220.0, dist),
    );
    meadow_col *= detail_mod * organic_var;

    // Close-up ground beneath grass blades (<18 m): soft emerald-olive moss turf + warm straw litter.
    let near_ground = 1.0 - smoothstep(8.0, 20.0, dist);
    let warm_straw = litter_raw * vec3<f32>(0.90, 0.84, 0.56);
    let pale_loam = soil_raw * vec3<f32>(0.84, 0.80, 0.60);
    let soft_moss = turf_fine * vec3<f32>(0.68, 0.96, 0.40);
    let close_bed = mix(
        mix(pale_loam, warm_straw, smoothstep(0.24, 0.72, turf_fine.r)),
        soft_moss,
        smoothstep(0.14, 0.62, turf_fine.g) * 0.80,
    );
    let micro_h = dot(close_bed, vec3<f32>(0.3, 0.5, 0.2));
    let dmx = dpdx(micro_h);
    let dmy = dpdy(micro_h);
    N = normalize(N + vec3<f32>(-dmx, 0.0, -dmy) * (6.5 * near_ground));
    meadow_col = mix(meadow_col, close_bed * 0.96, near_ground * 0.65);

    // Subtle sunlit wind-wave sheen across rolling wild grassland hills
    let glancing = 1.0 - clamp(V.y, 0.0, 1.0);
    meadow_col *= 1.0 + 0.24 * gust_vis * glancing * glancing * smoothstep(18.0, 65.0, dist);

    // Smooth multi-stage inland riverbank & riverbed transition (suppressed on the southern sandy beach)
    let coast_zone = smoothstep(285.0, 326.0, p.z);
    let shore_n = 0.16 * snoise(p.xz * 0.26 + vec2<f32>(4.1, -6.3)) + 0.09 * (turf_fine.r - 0.5);
    let y_shore = p.y - shore_n;
    let mossy_bank = soil_raw * vec3<f32>(0.42, 0.45, 0.28) * (0.82 + 0.34 * turf_fine.g);
    let damp_silt = mix(mossy_bank, vec3<f32>(0.105, 0.098, 0.068) * (0.78 + 0.42 * soil_raw.r), smoothstep(0.55, 0.05, y_shore));
    let shore_gravel = pebbles * vec3<f32>(0.64, 0.61, 0.52);
    let bed_gravel = pebbles * vec3<f32>(0.56, 0.54, 0.46);
    let silt_to_gravel = smoothstep(0.36, -0.14, y_shore);
    let bed_blend = smoothstep(0.04, -0.58, y_shore);
    let river_substrate = mix(mix(damp_silt, shore_gravel, silt_to_gravel), bed_gravel, bed_blend);
    let bank_blend = (1.0 - smoothstep(-0.08, 0.72, y_shore)) * (1.0 - coast_zone * 0.92);
    let wet_river = (1.0 - smoothstep(-0.04, 0.44, p.y - shore_n * 0.60)) * (1.0 - coast_zone);

    var albedo = mix(meadow_col, river_substrate, bank_blend);
    albedo = mix(albedo, albedo * vec3<f32>(0.76, 0.82, 0.70), bank_moist * (1.0 - bank_blend) * (1.0 - coast_zone) * 0.32);
    var roughness = mix(0.92, 0.38, bank_blend);

    // === SOUTHERN ISLAND COASTLINE: GOLDEN BEACH SAND, WET-SAND SWASH & WESTERN ROCKY TIDE POOLS ===
    var coast_sand_mask = 0.0;
    var wet_sand_swash = 0.0;
    var tide_pool_water = 0.0;
    var swash_foam = 0.0;

    if coast_zone > 0.005 {
        let shore_z = coastal_shore_z(p.x);
        let dz_coast = p.z - shore_z;

        // Organic beach dune transition: lush coastal grass -> dry warm golden-tan sand
        let sand_edge_n = 0.48 * snoise(p.xz * 0.075 + vec2<f32>(3.2, -5.8))
            + 0.18 * snoise(p.xz * 0.28 + vec2<f32>(-9.1, 4.4));
        let beach_grass_to_sand = 1.0 - smoothstep(1.35, 3.35, p.y + sand_edge_n);
        coast_sand_mask = clamp(coast_zone * max(beach_grass_to_sand, smoothstep(-28.0, -6.0, dz_coast)), 0.0, 1.0);

        // Multi-scale golden beach sand with subtle wind ripples & fine mineral speckle
        let grain_fine = textureSample(soil_tex, linear_sampler, p.xz * 0.85).rgb;
        let grain_rot = textureSample(soil_tex, linear_sampler, rot_xz * 0.18 + vec2<f32>(0.21, 0.47)).rgb;
        let grain_lum = clamp(dot(mix(grain_fine, grain_rot, 0.45), vec3<f32>(0.333)), 0.15, 0.95);
        let sand_ripple = sin(dz_coast * 4.4 + snoise(p.xz * 0.24) * 2.8) * 0.5 + 0.5;
        let dry_sand_base = mix(vec3<f32>(0.42, 0.34, 0.21), vec3<f32>(0.54, 0.45, 0.29), grain_lum);
        let dry_sand = dry_sand_base * (0.93 + 0.12 * sand_ripple);

        // Seabed submerged golden-cream sand with gentle wave-carved ripples
        let bed_ripple = sin(dz_coast * 2.8 + snoise(p.xz * 0.16) * 2.2) * 0.5 + 0.5;
        let submerged_sand = mix(vec3<f32>(0.28, 0.25, 0.17), vec3<f32>(0.44, 0.39, 0.26), bed_ripple * 0.65 + grain_lum * 0.35);
        var beach_col = mix(dry_sand, submerged_sand, smoothstep(0.05, -1.6, p.y));

        // Western rocky granite headland & intertidal tide-pool slab (x < -32 m)
        let west_rock = smoothstep(-26.0, -76.0, p.x) * (1.0 - smoothstep(-175.0, -245.0, p.x)) * coast_zone;
        let rocky_ledge = clamp(
            west_rock * (smoothstep(0.05, 0.17, slope + 0.05 * mid_fbm) + 0.72 * smoothstep(-20.0, -4.0, dz_coast) * (1.0 - smoothstep(14.0, 32.0, dz_coast))),
            0.0,
            1.0,
        );
        if rocky_ledge > 0.01 {
            let rock_pat = mix(pebbles, soil_raw, 0.45);
            let rock_tone = mix(vec3<f32>(0.13, 0.135, 0.140), vec3<f32>(0.26, 0.25, 0.23), smoothstep(0.2, 0.8, rock_pat.r + 0.25 * rock_strata));
            // Subtle intertidal seaweed/moss tint in damp crevices near waterline
            let algae_t = smoothstep(-0.22, 0.05, p.y) * (1.0 - smoothstep(0.18, 0.58, p.y)) * smoothstep(0.1, 0.6, fine_fbm);
            let coastal_rock = mix(rock_tone, vec3<f32>(0.08, 0.12, 0.06), algae_t * 0.48);
            beach_col = mix(beach_col, coastal_rock, rocky_ledge * 0.88);
        }

        // Animated swash surge synchronized with shoreward surf train in `downs_ocean.wgsl`
        let swash_phase = t * 1.15 - p.x * 0.022 + snoise(p.xz * 0.024) * 2.1;
        let swash_surge = 0.5 + 0.5 * sin(swash_phase);
        let swash_top = 0.76 + 0.19 * swash_surge + 0.09 * snoise(p.xz * 0.18);

        // Glossy dark wet-sand swash band (y = -0.15 .. +0.95 m) that darkens & reflects sky/sun!
        let in_swash_y = smoothstep(-0.35, -0.08, p.y) * (1.0 - smoothstep(swash_top - 0.22, swash_top + 0.08, p.y));
        wet_sand_swash = clamp(coast_sand_mask * in_swash_y, 0.0, 1.0);

        // Darken porous wet sand realistically into rich wet umber-gold (and darken wet coastal granite)
        let wet_darken_amt = mix(0.52, 0.46, rocky_ledge);
        beach_col *= mix(1.0, 1.0 - wet_darken_amt, wet_sand_swash);

        // Delicate lacy receding swash foam film along the thin water sheet edge
        let sheet_h = 0.06 + 0.34 * swash_surge + 0.06 * snoise(p.xz * 0.22);
        let sheet_edge = exp(-pow((p.y - sheet_h) / 0.11, 2.0)) * smoothstep(-0.04, 0.04, p.y);
        let lace_n1 = 0.5 + 0.5 * snoise(p.xz * 1.85 + vec2<f32>(0.0, t * 0.42));
        let lace_n2 = 0.5 + 0.5 * snoise(p.xz * 5.2 - vec2<f32>(t * 0.25, t * 0.65));
        let lace_web = smoothstep(0.38, 0.76, lace_n1 * 0.62 + lace_n2 * 0.38);
        swash_foam = clamp(sheet_edge * lace_web * coast_sand_mask * (0.45 + 0.55 * swash_surge), 0.0, 0.72);

        // Shallow recessed tide-pool water shimmer on the western rocky shelf (p.y < 0.03 m inside rock hollows)
        if west_rock > 0.08 && p.y < 0.06 && p.y > -0.35 && dz_coast < 16.0 && dz_coast > -20.0 {
            let pool_fill = smoothstep(0.05, -0.02, p.y) * rocky_ledge;
            tide_pool_water = clamp(pool_fill, 0.0, 1.0);
            beach_col = mix(beach_col, vec3<f32>(0.05, 0.18, 0.19), tide_pool_water * 0.55);
        }

        // Subtle wind-ripple normal detail on dry beach sand up close
        let sand_near = (1.0 - smoothstep(10.0, 42.0, dist)) * coast_sand_mask * (1.0 - wet_sand_swash * 0.75);
        if sand_near > 0.01 {
            let r_grad = cos(dz_coast * 4.4 + snoise(p.xz * 0.24) * 2.8);
            N = normalize(N + vec3<f32>(0.0, 0.0, r_grad * 0.055 * sand_near));
        }

        albedo = mix(albedo, beach_col, coast_sand_mask);
        roughness = mix(roughness, mix(0.84, 0.065, wet_sand_swash), coast_sand_mask);
    }

    let rain_wet = weather_info.x;
    let rain_i = weather_info.y;
    let overcast = weather_info.z;

    // Rain puddles + damp soil rims in lower inland meadow basins (guarded to y < 3.5 m & z <= 285 m).
    var damp_rim = 0.0;
    var standing = 0.0;
    var puddle_d = 0.0;
    if p.y < 3.5 && p.z <= 285.0 {
        let pt = puddle_table(p.xz);
        puddle_d = (pt.x + 0.08 * rain_wet - p.y) * pt.y;
        damp_rim = (1.0 - smoothstep(-0.02, 0.28 + 0.16 * rain_wet, p.y - pt.x)) * pt.y;
        standing = smoothstep(0.006, 0.048, puddle_d);
        damp_rim = max(damp_rim, standing);
    }

    // Dynamic rain-soaked surface response
    var micro_puddle = 0.0;
    var rain_gloss = 0.0;
    if rain_wet > 0.005 {
        let porous = clamp(bank_blend * 0.85 + rock_mask * 0.85 + coast_sand_mask * 0.70 + (1.0 - smoothstep(10.0, 38.0, dist)) * 0.35, 0.25, 1.0);
        let wet_darken = mix(0.22, 0.40, porous) * rain_wet * (1.0 - wet_sand_swash * 0.7);
        albedo *= (1.0 - wet_darken) * mix(vec3<f32>(1.0), vec3<f32>(0.94, 0.98, 1.02), rain_wet * 0.35);

        let flat_mask = (1.0 - smoothstep(0.002, 0.012, slope))
            * (1.0 - smoothstep(28.0, 82.0, dist)) * damp_rim;
        if flat_mask > 0.01 {
            let mp_noise = 0.5 + 0.5 * snoise(p.xz * 0.18 + vec2<f32>(14.2, -8.7));
            micro_puddle = smoothstep(0.58 - 0.16 * rain_wet, 0.84 - 0.10 * rain_wet, mp_noise) * flat_mask * rain_wet;
        }
        let near_wet_sheen = 1.0 - smoothstep(42.0, 125.0, dist);
        rain_gloss = clamp(rain_wet * (0.42 * near_wet_sheen + 0.38 * bank_blend + 0.28 * rock_mask) + micro_puddle * 0.55, 0.0, 1.0);
    }

    let wet_total = clamp(max(max(max(wet_river, damp_rim), rain_gloss), max(wet_sand_swash, tide_pool_water)), 0.0, 1.0);
    let standing_all = clamp(max(max(standing, micro_puddle * 0.85), max(wet_sand_swash * 0.78, tide_pool_water)), 0.0, 1.0);
    albedo *= 1.0 - 0.38 * max(wet_river, damp_rim);
    roughness = min(roughness, mix(roughness, 0.12, max(wet_river, damp_rim)));
    roughness = mix(roughness, 0.40, rain_wet * 0.65 * (1.0 - wet_sand_swash));
    roughness = mix(roughness, 0.035, standing_all);

    var rain_ring_crest = 0.0;
    if standing_all > 0.01 {
        let rip_amp = mix(0.008 + 0.014 * gust_vis, 0.004, wet_sand_swash);
        let rip = vec2<f32>(
            sin(p.x * 11.0 + p.z * 7.0 - t * 3.4 + wind_sample.x * 4.0),
            cos(p.z * 13.0 - p.x * 6.0 - t * 2.9 + wind_sample.y * 4.0),
        ) * rip_amp;
        let pn = normalize(vec3<f32>(rip.x, 1.0, rip.y));
        N = normalize(mix(N, pn, max(standing, tide_pool_water) + wet_sand_swash * 0.22));
    }

    let pixel = length(fwidth(p.xz));
    if puddle_d > 0.006 && rain_i > 0.08 && dist < 23.0 && slope < 0.012 {
        let mask = smoothstep(0.006, 0.026, puddle_d) * (1.0 - smoothstep(0.003, 0.012, slope))
            * (1.0 - smoothstep(0.008, 0.038, pixel)) * smoothstep(0.08, 0.48, rain_i);
        let drop = puddle_drops(p.xz, focus.y, rain_i, pixel) * mask;
        N = normalize(N + vec3<f32>(drop.x, 0.0, drop.y) * 0.115);
        rain_ring_crest = drop.z;
    }

    // === CLOSE-RANGE GRASS-CLUMP & TREE-TRUNK GROUND CONTACT SHADOWS ===
    // Strictly restricted to dense near-field grass (< 22 m) & off coastal sand so bare hills
    // NEVER show repeating circular Voronoi clump polka-dots (fixes BUG-04 completely!).
    let grass_zone = smoothstep(0.24, 0.56, p.y)
        * (1.0 - standing)
        * (1.0 - coast_sand_mask)
        * (1.0 - smoothstep(10.0, 22.0, dist));
    let sun_slope = sun_dir.xz / max(sun_dir.y, 0.28);
    var tuft_shadow = 1.0;
    var micro_tuft_ao = 1.0;
    if grass_zone > 0.01 {
        let clump_here = textureSample(clump_tex, linear_sampler, p.xz / 14.0).a;
        let clump_near = textureSample(clump_tex, linear_sampler, (p.xz + sun_slope * 0.28) / 14.0).a;
        let clump_far = textureSample(clump_tex, linear_sampler, (p.xz + sun_slope * 0.68) / 14.0).a;
        let clump_cast = max(clump_near, clump_far * 0.65);
        tuft_shadow = 1.0 - 0.34 * smoothstep(0.26, 0.88, clump_cast) * grass_zone;
        let micro_crevice = 0.88 + 0.12 * smoothstep(0.15, 0.65, turf_fine.g);
        micro_tuft_ao = mix(1.0, (0.76 + 0.24 * (1.0 - clump_here * 0.52)) * micro_crevice, grass_zone);
    }

    // Crisp root-flare ambient pocket + directional trunk-base contact shadow from the woodland canopy map.
    let woods_local = textureSampleLevel(woods, linear_sampler, fract(p.xz / 1024.0), 0.0);
    let trunk_core = smoothstep(0.70, 0.97, woods_local.b) * smoothstep(0.18, 0.52, woods_local.g) * (1.0 - coast_sand_mask);
    let woods_shift = textureSampleLevel(woods, linear_sampler, fract((p.xz + sun_slope * 1.15) / 1024.0), 0.0);
    let trunk_cast = smoothstep(0.68, 0.96, woods_shift.b) * smoothstep(0.18, 0.52, woods_shift.g) * (1.0 - coast_sand_mask);
    let trunk_ao = 1.0 - 0.42 * trunk_core;
    let trunk_shadow = 1.0 - 0.58 * trunk_cast;

    let cd = textureSampleLevel(clouds_tex, linear_sampler, cloud_plane(p, sun_dir) - sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.42 * day * smoothstep(0.84 - sky_state.z, 1.12 - sky_state.z, cd);
    let sun_col = mix(vec3<f32>(0.30, 0.40, 0.60), mix(vec3<f32>(1.65, 1.48, 1.24), vec3<f32>(2.10, 0.96, 0.42), dusk), day);
    let ndl = max(dot(N, sun_dir), 0.0);
    let shade = canopy_shadow(woods, linear_sampler, p.xz, sun_dir, true);
    let night_amb = vec3<f32>(0.058, 0.084, 0.140) * (0.65 + 0.35 * max(N.y, 0.0));
    let ambient = mix(night_amb, sky_irradiance(N, dusk), day)
                * micro_tuft_ao
                * trunk_ao
                * grove_fill(shade);

    var color = albedo * (ambient + sun_col * csh * shade.x * tuft_shadow * trunk_shadow * ndl);

    if wet_total > 0.02 {
        let R = reflect(-V, N);
        let ndv = max(dot(N, V), 0.0);
        let fresnel = 0.02 + 0.98 * pow(1.0 - ndv, 5.0);
        let sky_refl = eval_sky(R, sun_dir, day, dusk, overcast);
        let H = normalize(sun_dir + V);
        let gloss = clamp(1.0 - roughness, 0.0, 1.0);
        let spec_pow = mix(28.0, 260.0, max(standing_all, gloss * 0.55));
        let spec_mul = (0.28 + 1.65 * standing_all + 0.32 * rain_wet) * (1.0 - 0.55 * overcast);
        let spec = pow(max(dot(N, H), 0.0), spec_pow) * spec_mul * csh * shade.x;
        let film = mix(0.035 * rain_wet + 0.055 * wet_sand_swash, 0.0, standing);
        let refl_weight = (film + fresnel * mix(0.28, 0.92, standing_all)) * wet_total;
        color = mix(color, sky_refl, clamp(refl_weight, 0.0, 0.94)) + sun_col * spec * wet_total;
        if rain_ring_crest > 0.005 {
            color += (sky_refl * 0.42 + vec3<f32>(0.24, 0.28, 0.34) * (0.30 + 0.70 * day)) * rain_ring_crest;
        }
    }

    // Composite lacy swash foam sheet on top of glossy wet sand
    if swash_foam > 0.005 {
        let foam_lit = mix(vec3<f32>(0.18, 0.25, 0.38), vec3<f32>(0.88, 0.92, 0.93), day)
            * (0.55 + 0.45 * csh * (0.4 + 0.6 * ndl));
        color = mix(color, foam_lit, swash_foam);
    }

    return vec4<f32>(valley_air(color, view.world_position, -V, dist, in.position.xy,
        lighting, sky_state.xyz, clouds_tex, linear_sampler, woods, true), 1.0);
}
