// Mega-scale rolling downs terrain (EnglandRPG #2/#3 + KCD2 #1 photographic palette):
//   - Soft desaturated olive-sage meadow turf matching grass roots seamlessly (zero harsh dark dirt!)
//   - Directional grass-clump contact shadows cast onto the ground via shifted clump_tex lookup!
//   - Organic shoreline transition: dark rich moist bank silt & pebbles right by the river/puddles,
//     opening into chalk-streaked English/Bohemian rolling downs and subtle distant pasture patchwork!
//   - EnglandRPG-inspired anti-tiling far patch offset blend (kills plastic smooth distant hills!).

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

fn river_center(z: f32) -> f32 {
    return 44.0 * sin(z * 0.0068 + 0.35) + 19.0 * sin(z * 0.0155 - 0.8);
}

fn river_half_width(z: f32) -> f32 {
    return 14.0 + 4.2 * sin(z * 0.011 + 1.2);
}

fn terrain_height(p: vec2<f32>) -> f32 {
    return mountain_height(p);
}

fn square_to_disk(s: vec2<f32>) -> vec2<f32> {
    let s2 = s * s;
    return vec2<f32>(
        s.x * sqrt(max(1.0 - 0.5 * s2.y, 0.0)),
        s.y * sqrt(max(1.0 - 0.5 * s2.x, 0.0)),
    );
}

fn puddle_table(p: vec2<f32>) -> vec2<f32> {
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

struct FieldPatch {
    albedo: vec3<f32>,
    hedge: f32,
    edge_dir: vec2<f32>,
    hedge_shadow: f32,
}

// Organic domain-warped Voronoi countryside closes: muted pasture vs golden hay/arable strips,
// faint chalky headlands, and bumpy dark bushy hedgerows framing hillside fields.
fn eval_countryside_patchwork(xz: vec2<f32>, sun_xz: vec2<f32>, arable: f32) -> FieldPatch {
    let rot = vec2<f32>(xz.x * 0.85 - xz.y * 0.52, xz.x * 0.52 + xz.y * 0.85);
    let warp = vec2<f32>(
        snoise(xz * 0.0029 + vec2<f32>(4.7, -9.1)),
        snoise(xz * 0.0029 + vec2<f32>(-13.2, 6.4)),
    ) * 36.0;
    let wp = rot + warp;
    let gp = wp * vec2<f32>(0.0082, 0.0060);
    let cell = floor(gp);
    let frac_p = fract(gp);

    var d1 = 8.0;
    var d2 = 8.0;
    var v1 = vec2<f32>(0.0);
    var v2 = vec2<f32>(0.0);
    var id1 = vec2<f32>(0.0);
    var id2 = vec2<f32>(0.0);

    for (var j: i32 = -1; j <= 1; j = j + 1) {
        for (var i: i32 = -1; i <= 1; i = i + 1) {
            let nb = vec2<f32>(f32(i), f32(j));
            let c = cell + nb;
            let jitter = vec2<f32>(hash21(c + vec2<f32>(1.7, 9.2)), hash21(c + vec2<f32>(8.3, 2.8)));
            let diff = nb + (0.16 + 0.68 * jitter) - frac_p;
            let d = dot(diff, diff);
            if d < d1 {
                d2 = d1;
                v2 = v1;
                id2 = id1;
                d1 = d;
                v1 = diff;
                id1 = c;
            } else if d < d2 {
                d2 = d;
                v2 = diff;
                id2 = c;
            }
        }
    }

    let delta = v2 - v1;
    let delta_len = max(length(delta), 0.001);
    let edge_n = delta / delta_len;
    let edge_d = dot(0.5 * (v1 + v2), edge_n);
    // Rotate Voronoi edge normal back to world XZ for sun-aligned hedgerow lighting & cast shadow.
    let edge_world = normalize(vec2<f32>(edge_n.x * 0.85 + edge_n.y * 0.52, -edge_n.x * 0.52 + edge_n.y * 0.85));

    let cid = hash21(id1 + vec2<f32>(5.1, 13.7));
    let cid2 = hash21(id1 + vec2<f32>(19.4, 3.3));
    let e_pair = min(id1, id2) * 1.13 + max(id1, id2) * 2.41;
    let edge_id = hash21(e_pair + vec2<f32>(7.7, -4.3));

    // Per-parcel furrow orientation for subtle mowed hay / ploughed strip grain.
    let ang = cid2 * 3.14159;
    let strip_dir = vec2<f32>(cos(ang), sin(ang));
    let furrow = 0.5 + 0.5 * sin(dot(wp, strip_dir) * 0.36 + snoise(xz * 0.015) * 0.9);
    let tone_var = 0.90 + 0.20 * snoise(xz * 0.011 + vec2<f32>(-3.4, 6.2));

    var col: vec3<f32>;
    if cid < 0.30 {
        // Grazed deep green pasture
        col = mix(vec3<f32>(0.088, 0.138, 0.045), vec3<f32>(0.118, 0.164, 0.054), furrow * 0.55);
    } else if cid < 0.54 {
        // Warm upland meadow grass
        col = mix(vec3<f32>(0.145, 0.184, 0.064), vec3<f32>(0.184, 0.206, 0.075), furrow * 0.65);
    } else if cid < 0.78 {
        // Golden hay / ripening wheat strip
        col = mix(vec3<f32>(0.228, 0.198, 0.088), vec3<f32>(0.278, 0.232, 0.104), furrow * 0.82);
    } else if cid < 0.90 {
        // Harvested pale straw / dry stubble
        col = mix(vec3<f32>(0.252, 0.218, 0.114), vec3<f32>(0.296, 0.252, 0.132), furrow * 0.72);
    } else {
        // Fallow tilled loam & clover
        col = mix(vec3<f32>(0.135, 0.116, 0.074), vec3<f32>(0.168, 0.145, 0.088), furrow * 0.60);
    }
    col *= tone_var;

    // Faint chalky/dirt headland & farm track bordering selected parcels.
    let track_band = 1.0 - smoothstep(0.012, 0.052, abs(edge_d - 0.032));
    let track_gate = smoothstep(0.35, 0.46, edge_id) * (1.0 - smoothstep(0.84, 0.92, edge_id));
    let track_t = track_band * track_gate * arable * 0.58;
    col = mix(col, vec3<f32>(0.265, 0.238, 0.172) * tone_var, track_t);

    // Bumpy dark bushy hedgerow bands framing ~74% of field borders.
    let bush_coarse = snoise(xz * 0.072 + vec2<f32>(3.1, -5.7));
    let bush_fine = snoise(xz * 0.195 + vec2<f32>(-9.2, 4.4));
    let hedge_w = 0.028 + 0.013 * bush_coarse + 0.006 * bush_fine;
    let hedge_gate = (1.0 - smoothstep(0.72, 0.78, edge_id)) * smoothstep(-0.68, -0.26, bush_coarse);
    let hedge_t = (1.0 - smoothstep(hedge_w * 0.45, hedge_w * 1.15, edge_d)) * hedge_gate * arable;
    let hedge_col = mix(vec3<f32>(0.022, 0.042, 0.016), vec3<f32>(0.052, 0.082, 0.027), 0.5 + 0.5 * bush_fine);
    col = mix(col, hedge_col, hedge_t * 0.95);

    // Subtle cast shadow on the lee side of the hedgerow away from the sun.
    let lee = clamp(dot(edge_world, sun_xz), 0.0, 1.0);
    let shadow_strip = (1.0 - smoothstep(hedge_w * 0.65, hedge_w * 2.25, edge_d)) * (1.0 - hedge_t) * hedge_gate * arable;
    let hedge_shadow = 1.0 - 0.52 * shadow_strip * lee;

    var res: FieldPatch;
    res.albedo = col;
    res.hedge = hedge_t;
    res.edge_dir = edge_world;
    res.hedge_shadow = hedge_shadow;
    return res;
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

    var N = normalize(in.world_normal);

    // Scanned textures with rotated anti-tiling far sample (EnglandRPG `terrainFar` idea)
    let turf_fine = textureSample(turf_tex, linear_sampler, p.xz * 0.42).rgb;
    let rot_xz = vec2<f32>(p.x * 0.83 - p.z * 0.56, p.x * 0.56 + p.z * 0.83);
    let turf_macro = mix(
        textureSample(turf_tex, linear_sampler, p.xz * 0.042).rgb,
        textureSample(turf_tex, linear_sampler, rot_xz * 0.029 + vec2<f32>(0.37, 0.19)).rgb,
        0.5,
    );
    let pebbles = textureSample(pebbles_tex, linear_sampler, p.xz * 0.55).rgb;
    let soil_raw = textureSample(soil_tex, linear_sampler, p.xz * 0.46).rgb;
    let litter_raw = textureSample(litter_tex, linear_sampler, p.xz * 0.62).rgb;

    let wind_uv = (p.xz - focus.xz) / 256.0 + 0.5;
    let wind_sample = textureSampleLevel(wind_tex, linear_sampler, clamp(wind_uv, vec2<f32>(0.01), vec2<f32>(0.99)), 0.0);
    let gust_vis = wind_sample.z * (1.0 - smoothstep(105.0, 128.0, max(abs(p.x - focus.x), abs(p.z - focus.z))));

    // Ecological elevation & shoreline moisture (EnglandRPG #2 pond bank -> KCD2 meadow -> #3 chalky downs!)
    let bank_moist = 1.0 - smoothstep(0.08, 2.2, p.y);
    let upland_t = smoothstep(5.5, 22.0, p.y);
    let slope = 1.0 - clamp(N.y, 0.0, 1.0);

    // Muted photographic European meadow palette (matching KCD2 #1 & EnglandRPG #2/#3!)
    let macro_n = snoise(p.xz * 0.012 + vec2<f32>(4.2, -7.1));
    let big_field = snoise(p.xz * 0.0042 + vec2<f32>(-11.3, 6.8));
    let dry_patch = smoothstep(-0.24, 0.64, macro_n + 0.30 * upland_t + 0.24 * big_field);

    let olive_turf = vec3<f32>(0.100, 0.162, 0.063);
    let warm_pasture = vec3<f32>(0.161, 0.200, 0.082);
    let golden_hay = vec3<f32>(0.265, 0.235, 0.102);
    var meadow_col = mix(olive_turf, warm_pasture, smoothstep(0.14, 0.78, turf_macro.g * 1.45 + 0.28 * macro_n));
    meadow_col = mix(meadow_col, golden_hay, dry_patch * 0.44);

    // KCD2-style distant farmland/pasture patchwork + dark bushy hedgerow bands + exposed dry chalk banks
    let far_t = smoothstep(48.0, 145.0, dist);
    let far_grain = textureSample(litter_tex, linear_sampler, rot_xz * 0.017).rgb;
    var hedge_shadow = 1.0;
    if far_t > 0.01 {
        // Keep riverbanks, steep bluffs, and high alpine ridges natural; place patchwork closes on rolling upland slopes.
        let arable = smoothstep(2.2, 5.2, p.y)
            * (1.0 - smoothstep(105.0, 195.0, p.y))
            * (1.0 - smoothstep(0.14, 0.25, slope));
        let sun_xz = normalize(sun_dir.xz + vec2<f32>(0.0001));
        let fp = eval_countryside_patchwork(p.xz, sun_xz, arable);
        let patch_blend = far_t * (0.34 + 0.58 * arable);
        meadow_col = mix(meadow_col, fp.albedo, patch_blend);
        // Sculpt subtle 3D bush rounding along hedgerow edges so distant hedges catch light & shade.
        let bush_tilt = fp.hedge * far_t * 0.48;
        N = normalize(N + vec3<f32>(fp.edge_dir.x, 0.0, fp.edge_dir.y) * bush_tilt);
        hedge_shadow = mix(1.0, fp.hedge_shadow, far_t);
    }

    // Exposed dry chalky-limestone & earth banks on steeper hill faces (EnglandRPG #3 & KCD2 dry cuts!)
    let bank_strata = 0.5 + 0.5 * snoise(p.xz * 0.045 + vec2<f32>(p.y * 0.22, -p.y * 0.14));
    let chalk_scar = smoothstep(0.10, 0.25, slope + 0.055 * far_grain.r + 0.025 * bank_strata) * (0.48 + 0.52 * upland_t);
    let dry_earth = vec3<f32>(0.215, 0.185, 0.128);
    let chalk_col = mix(dry_earth, vec3<f32>(0.34, 0.31, 0.24), smoothstep(0.28, 0.78, bank_strata)) * (0.76 + 0.44 * far_grain.r);
    meadow_col = mix(meadow_col, chalk_col, chalk_scar * 0.68);

    // Highland moor -> granite rock strata -> alpine snow when walking/flying far up into the mountains (p.y > 42 m).
    if p.y > 42.0 {
        let high_t = smoothstep(42.0, 140.0, p.y);
        let m_det = snoise(p.xz * 0.0085 + vec2<f32>(p.y * 0.004, -p.y * 0.003));
        let m_strata = sin(p.y * 0.065 + m_det * 4.2) * 0.5 + 0.5;
        let r0 = 1.0 - abs(snoise(p.xz * 0.0042));
        let moor = mix(vec3<f32>(0.044, 0.082, 0.029), vec3<f32>(0.105, 0.088, 0.046), smoothstep(-0.3, 0.5, m_det));
        let rock = mix(vec3<f32>(0.068, 0.080, 0.104), vec3<f32>(0.215, 0.215, 0.225), m_strata) * (0.65 + 0.55 * r0);
        var alpine_col = mix(moor, rock, smoothstep(0.15, 0.37, slope + m_det * 0.14));
        let snow_alt = smoothstep(235.0, 420.0, p.y + m_det * 95.0 - slope * 155.0);
        alpine_col = mix(alpine_col, vec3<f32>(0.84, 0.87, 0.92), snow_alt * 0.90);
        meadow_col = mix(meadow_col, alpine_col, high_t * 0.92);
    }

    // Scattered darker scrub/clump speckles across distant hills (breaks up smooth green plastic completely!)
    let clump_here = textureSample(clump_tex, linear_sampler, p.xz / 14.0);
    let hill_speckle = smoothstep(0.62, 0.94, clump_here.a * (0.6 + 0.4 * turf_macro.r)) * far_t;
    meadow_col *= 1.0 - 0.28 * hill_speckle;

    let detail_mod = mix(0.80 + 0.42 * turf_fine.g, 0.76 + 0.48 * (turf_macro.g * 0.55 + far_grain.g * 0.45), smoothstep(22.0, 240.0, dist));
    meadow_col *= detail_mod;

    // Close-up ground beneath grass blades (<18 m): SOFT OLIVE-MOSS TURF + warm dry straw litter + pale earth flecks!
    // Matches grass root collars seamlessly (never harsh dark chocolate brown or flat neon green!).
    let near_ground = 1.0 - smoothstep(8.0, 20.0, dist);
    let warm_straw = litter_raw * vec3<f32>(0.92, 0.85, 0.58);
    let pale_loam = soil_raw * vec3<f32>(0.88, 0.82, 0.64);
    let soft_moss = turf_fine * vec3<f32>(0.72, 0.96, 0.42);
    let close_bed = mix(mix(pale_loam, warm_straw, smoothstep(0.24, 0.72, turf_fine.r)), soft_moss, smoothstep(0.14, 0.62, turf_fine.g) * 0.78);
    let micro_h = dot(close_bed, vec3<f32>(0.3, 0.5, 0.2));
    let dmx = dpdx(micro_h);
    let dmy = dpdy(micro_h);
    N = normalize(N + vec3<f32>(-dmx, 0.0, -dmy) * (8.0 * near_ground));
    meadow_col = mix(meadow_col, close_bed * 0.96, near_ground * 0.68);

    // Subtle sunlit wind-wave sheen across distant hills (`bevy-grass` `far.wesl` glancing sheen!)
    let glancing = 1.0 - clamp(V.y, 0.0, 1.0);
    meadow_col *= 1.0 + 0.26 * gust_vis * glancing * glancing * smoothstep(18.0, 65.0, dist);

    // Smooth multi-stage shoreline & riverbed transition (meadow -> mossy bank loam -> damp silt -> submerged river gravel)
    // with organic noise breakup so there are zero harsh elevation step bands.
    let shore_n = 0.16 * snoise(p.xz * 0.26 + vec2<f32>(4.1, -6.3)) + 0.09 * (turf_fine.r - 0.5);
    let y_shore = p.y - shore_n;
    let mossy_bank = soil_raw * vec3<f32>(0.42, 0.45, 0.28) * (0.82 + 0.34 * turf_fine.g);
    let damp_silt = mix(mossy_bank, vec3<f32>(0.105, 0.098, 0.068) * (0.78 + 0.42 * soil_raw.r), smoothstep(0.55, 0.05, y_shore));
    let shore_gravel = pebbles * vec3<f32>(0.64, 0.61, 0.52);
    let bed_gravel = pebbles * vec3<f32>(0.56, 0.54, 0.46);
    let silt_to_gravel = smoothstep(0.36, -0.14, y_shore);
    let bed_blend = smoothstep(0.04, -0.58, y_shore);
    let river_substrate = mix(mix(damp_silt, shore_gravel, silt_to_gravel), bed_gravel, bed_blend);
    let bank_blend = 1.0 - smoothstep(-0.08, 0.72, y_shore);
    let wet_river = 1.0 - smoothstep(-0.04, 0.44, p.y - shore_n * 0.60);
    var albedo = mix(meadow_col, river_substrate, bank_blend);
    albedo = mix(albedo, albedo * vec3<f32>(0.76, 0.82, 0.70), bank_moist * (1.0 - bank_blend) * 0.32);
    var roughness = mix(0.92, 0.38, bank_blend);

    let rain_wet = weather_info.x;
    let rain_i = weather_info.y;
    let overcast = weather_info.z;

    // Rain puddles + damp soil rims in lower meadow basins (guarded to y < 3.5 m -> skips 2 snoise/px on 90% of hills!).
    var damp_rim = 0.0;
    var standing = 0.0;
    var puddle_d = 0.0;
    if p.y < 3.5 {
        let pt = puddle_table(p.xz);
        puddle_d = (pt.x + 0.08 * rain_wet - p.y) * pt.y;
        damp_rim = (1.0 - smoothstep(-0.02, 0.28 + 0.16 * rain_wet, p.y - pt.x)) * pt.y;
        standing = smoothstep(0.006, 0.048, puddle_d);
        damp_rim = max(damp_rim, standing);
    }

    // Dynamic rain-soaked surface response: porous darkening + glossy water film + rain-fed micro-puddles!
    var micro_puddle = 0.0;
    var rain_gloss = 0.0;
    if rain_wet > 0.005 {
        let porous = clamp(bank_blend * 0.85 + chalk_scar * 0.90 + (1.0 - smoothstep(10.0, 38.0, dist)) * 0.35, 0.25, 1.0);
        // Water fills micro-pores, darkening albedo & slightly enriching moist soil/turf chroma.
        let wet_darken = mix(0.24, 0.44, porous) * rain_wet;
        albedo *= (1.0 - wet_darken) * mix(vec3<f32>(1.0), vec3<f32>(0.94, 0.98, 1.02), rain_wet * 0.35);

        // A thin film on low, flat mud can catch the sky, but does not
        // qualify as standing water for impact rings.
        let flat_mask = (1.0 - smoothstep(0.002, 0.012, slope))
            * (1.0 - smoothstep(28.0, 82.0, dist)) * damp_rim;
        if flat_mask > 0.01 {
            let mp_noise = 0.5 + 0.5 * snoise(p.xz * 0.18 + vec2<f32>(14.2, -8.7));
            micro_puddle = smoothstep(0.58 - 0.16 * rain_wet, 0.84 - 0.10 * rain_wet, mp_noise) * flat_mask * rain_wet;
        }
        let near_wet_sheen = 1.0 - smoothstep(42.0, 125.0, dist);
        rain_gloss = clamp(rain_wet * (0.42 * near_wet_sheen + 0.38 * bank_blend + 0.28 * chalk_scar) + micro_puddle * 0.55, 0.0, 1.0);
    }

    let wet_total = clamp(max(max(wet_river, damp_rim), rain_gloss), 0.0, 1.0);
    let standing_all = clamp(max(standing, micro_puddle * 0.85), 0.0, 1.0);
    albedo *= 1.0 - 0.38 * max(wet_river, damp_rim);
    roughness = min(roughness, mix(roughness, 0.12, max(wet_river, damp_rim)));
    roughness = mix(roughness, 0.40, rain_wet * 0.65);
    roughness = mix(roughness, 0.03, standing_all);

    var rain_ring_crest = 0.0;
    if standing_all > 0.01 {
        let t = focus.y;
        let rip = vec2<f32>(
            sin(p.x * 11.0 + p.z * 7.0 - t * 3.4 + wind_sample.x * 4.0),
            cos(p.z * 13.0 - p.x * 6.0 - t * 2.9 + wind_sample.y * 4.0),
        ) * (0.008 + 0.014 * gust_vis);
        let pn = normalize(vec3<f32>(rip.x, 1.0, rip.y));
        N = normalize(mix(N, pn, standing_all));
    }

    let pixel = length(fwidth(p.xz));
    if puddle_d > 0.006 && rain_i > 0.08 && dist < 23.0 && slope < 0.012 {
        let mask = smoothstep(0.006, 0.026, puddle_d) * (1.0 - smoothstep(0.003, 0.012, slope))
            * (1.0 - smoothstep(0.008, 0.038, pixel)) * smoothstep(0.08, 0.48, rain_i);
        let drop = puddle_drops(p.xz, focus.y, rain_i, pixel) * mask;
        N = normalize(N + vec3<f32>(drop.x, 0.0, drop.y) * 0.115);
        rain_ring_crest = drop.z;
    }

    // === DIRECTIONAL GRASS-CLUMP & TREE-TRUNK GROUND CONTACT SHADOWS ===
    let grass_zone = smoothstep(0.18, 0.48, p.y) * (1.0 - standing) * (1.0 - smoothstep(42.0, 98.0, dist));
    let sun_slope = sun_dir.xz / max(sun_dir.y, 0.28);
    var tuft_shadow = 1.0;
    if grass_zone > 0.01 {
        let clump_near = textureSample(clump_tex, linear_sampler, (p.xz + sun_slope * 0.28) / 14.0).a;
        let clump_far = textureSample(clump_tex, linear_sampler, (p.xz + sun_slope * 0.68) / 14.0).a;
        let clump_cast = max(clump_near, clump_far * 0.72);
        tuft_shadow = 1.0 - 0.56 * smoothstep(0.18, 0.85, clump_cast) * grass_zone;
    }
    let micro_crevice = 0.86 + 0.14 * smoothstep(0.15, 0.65, turf_fine.g);
    let micro_tuft_ao = mix(1.0, (0.58 + 0.42 * (1.0 - clump_here.a * 0.82)) * micro_crevice, grass_zone);

    // Crisp root-flare ambient pocket + directional trunk-base contact shadow from the woodland canopy map.
    let woods_local = textureSampleLevel(woods, linear_sampler, fract(p.xz / 1024.0), 0.0);
    let trunk_core = smoothstep(0.70, 0.97, woods_local.b) * smoothstep(0.18, 0.52, woods_local.g);
    let woods_shift = textureSampleLevel(woods, linear_sampler, fract((p.xz + sun_slope * 1.15) / 1024.0), 0.0);
    let trunk_cast = smoothstep(0.68, 0.96, woods_shift.b) * smoothstep(0.18, 0.52, woods_shift.g);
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

    var color = albedo * (ambient + sun_col * csh * shade.x * tuft_shadow * trunk_shadow * hedge_shadow * ndl);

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
        let film = mix(0.035 * rain_wet, 0.0, standing_all);
        let refl_weight = (film + fresnel * mix(0.26, 0.92, standing_all)) * wet_total;
        color = mix(color, sky_refl, refl_weight) + sun_col * spec * wet_total;
        if rain_ring_crest > 0.005 {
            color += (sky_refl * 0.42 + vec3<f32>(0.24, 0.28, 0.34) * (0.30 + 0.70 * day)) * rain_ring_crest;
        }
    }

    return vec4<f32>(valley_air(color, view.world_position, -V, dist, in.position.xy,
        lighting, sky_state.xyz, clouds_tex, linear_sampler, woods, true), 1.0);
}
