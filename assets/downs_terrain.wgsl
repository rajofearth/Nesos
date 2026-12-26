// Mega-scale rolling downs terrain (EnglandRPG #2/#3 + KCD2 #1 photographic palette):
//   - Soft desaturated olive-sage meadow turf matching grass roots seamlessly (zero harsh dark dirt!)
//   - Directional grass-clump contact shadows cast onto the ground via shifted clump_tex lookup!
//   - Organic shoreline transition: dark rich moist bank silt & pebbles right by the river/puddles,
//     opening into chalk-streaked English/Bohemian rolling downs and subtle distant pasture patchwork!
//   - EnglandRPG-inspired anti-tiling far patch offset blend (kills plastic smooth distant hills!).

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
    let warp = vec2<f32>(
        snoise(p * 0.0028 + vec2<f32>(3.1, 7.4)),
        snoise(p * 0.0028 + vec2<f32>(19.7, 11.2)),
    ) * 62.0;
    let q = p + warp;
    var h = 21.0 * snoise(q * 0.0036)
          + 8.5 * snoise(q * 0.0082 + vec2<f32>(7.3, -5.1))
          + 2.4 * snoise(q * 0.0165 + vec2<f32>(-4.1, 9.2));
    h = h + 13.5;

    let rx = river_center(p.y);
    let rw = river_half_width(p.y);
    let dx = abs(p.x - rx);
    let valley = smoothstep(rw * 1.15, rw + 88.0, dx);
    let channel = smoothstep(rw * 0.58, rw * 1.22, dx);
    let bed_depth = -2.2 - 0.65 * (1.0 - smoothstep(0.0, rw * 0.65, dx));
    let floodplain = 1.05 + 0.45 * snoise(p * 0.016 + vec2<f32>(2.4, -3.1));
    let upland = mix(floodplain, max(h, 2.2), valley * valley);
    var y = mix(bed_depth, upland, channel);

    let bench = smoothstep(rw * 1.35, rw * 2.0, dx) * (1.0 - smoothstep(1.6, 5.8, y));
    let puddle_n = snoise(p * 0.042 + vec2<f32>(31.4, -14.8));
    let puddle_dip = smoothstep(0.24, 0.72, puddle_n) * bench;
    y -= puddle_dip * 0.72;
    return y;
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

fn eval_sky(dir: vec3<f32>, sun_dir: vec3<f32>, day: f32, dusk: f32) -> vec3<f32> {
    let az = atan2(dir.z, dir.x);
    let el = asin(clamp(dir.y, 0.0, 1.0));
    let v_half = clamp((511.5 - el * 325.94932) / 1024.0, 0.001, 0.499);
    let u_day = fract((az + 0.68) * 0.159154943 + 0.5949707);
    let u_dusk = fract((az + 0.864) * 0.159154943 + 0.6130371);
    let c_day = textureSampleLevel(sky_radiance, linear_sampler, vec2<f32>(u_day, v_half), 0.0).rgb;
    let c_dusk = textureSampleLevel(sky_radiance, linear_sampler, vec2<f32>(u_dusk, v_half + 0.5), 0.0).rgb;
    return mix(vec3<f32>(0.016, 0.034, 0.075), mix(c_day, c_dusk, dusk), day);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let raw = v.position.xz;
    let r = length(raw);
    let shaped = raw * (24.0 + 760.0 * r * r);
    let world_xz = focus.xz + shaped;
    let y = terrain_height(world_xz);
    let world_pos = vec3<f32>(world_xz.x, y, world_xz.y);
    out.world_position = vec4<f32>(world_pos, 1.0);
    out.position = position_world_to_clip(world_pos);
    out.world_normal = terrain_normal(world_xz, 0.65);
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

    let olive_turf = vec3<f32>(0.118, 0.168, 0.056);
    let warm_pasture = vec3<f32>(0.185, 0.212, 0.075);
    let golden_hay = vec3<f32>(0.265, 0.235, 0.102);
    var meadow_col = mix(olive_turf, warm_pasture, smoothstep(0.14, 0.78, turf_macro.g * 1.45 + 0.28 * macro_n));
    meadow_col = mix(meadow_col, golden_hay, dry_patch * 0.44);

    // Subtle distant farmland/pasture patchwork + scattered dark turf clumps + pale chalky scars on slopes (EnglandRPG #3 & KCD2 #1!)
    let far_t = smoothstep(65.0, 240.0, dist);
    let far_grain = textureSample(litter_tex, linear_sampler, rot_xz * 0.017).rgb;
    let field_cell = snoise(rot_xz * 0.0055 + vec2<f32>(2.1, -3.7));
    let strip_mow = 0.5 + 0.5 * sin(rot_xz.x * 0.032 + snoise(p.xz * 0.006) * 1.6);
    let far_field = mix(vec3<f32>(0.088, 0.122, 0.045), vec3<f32>(0.245, 0.215, 0.105), smoothstep(-0.25, 0.55, field_cell) * (0.65 + 0.35 * strip_mow));
    meadow_col = mix(meadow_col, far_field, far_t * 0.58);

    // Exposed chalky-limestone loam on steeper hill faces (exact EnglandRPG #3 chalk downs signature!)
    let chalk_scar = smoothstep(0.11, 0.27, slope + 0.06 * far_grain.r) * (0.45 + 0.55 * upland_t);
    let chalk_col = vec3<f32>(0.34, 0.31, 0.24) * (0.76 + 0.44 * far_grain.r);
    meadow_col = mix(meadow_col, chalk_col, chalk_scar * 0.62);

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

    // Organic shoreline transition (EnglandRPG #2 pond bank): damp dark silty earth & pebbles hugging the water!
    let bank_silt = mix(vec3<f32>(0.085, 0.082, 0.052), pebbles * vec3<f32>(0.58, 0.56, 0.50), smoothstep(0.35, -0.06, p.y));
    let bank_blend = 1.0 - smoothstep(-0.04, 0.52, p.y - 0.14 * turf_fine.r);
    let wet_river = 1.0 - smoothstep(0.0, 0.34, p.y);
    var albedo = mix(meadow_col, bank_silt, bank_blend);
    albedo = mix(albedo, albedo * vec3<f32>(0.72, 0.78, 0.66), bank_moist * 0.35);
    var roughness = mix(0.92, 0.42, bank_blend);

    // Rain puddles + damp soil rims in lower meadow basins (guarded to y < 3.5 m -> skips 2 snoise/px on 90% of hills!).
    var damp_rim = 0.0;
    var standing = 0.0;
    if p.y < 3.5 {
        let pt = puddle_table(p.xz);
        let p_depth = (pt.x - p.y) * pt.y;
        damp_rim = (1.0 - smoothstep(-0.02, 0.28, p.y - pt.x)) * pt.y;
        standing = smoothstep(0.01, 0.06, p_depth);
    }
    let wet_total = clamp(max(wet_river, damp_rim), 0.0, 1.0);
    albedo *= 1.0 - 0.38 * wet_total;
    roughness = min(roughness, mix(roughness, 0.12, wet_total));

    if standing > 0.01 {
        let t = focus.y;
        let rip = vec2<f32>(
            sin(p.x * 11.0 + p.z * 7.0 - t * 3.4 + wind_sample.x * 4.0),
            cos(p.z * 13.0 - p.x * 6.0 - t * 2.9 + wind_sample.y * 4.0),
        ) * (0.008 + 0.014 * gust_vis);
        let pn = normalize(vec3<f32>(rip.x, 1.0, rip.y));
        N = normalize(mix(N, pn, standing));
        roughness = mix(roughness, 0.03, standing);
    }

    // === DIRECTIONAL GRASS-CLUMP CONTACT SHADOWS ON THE GROUND ===
    let grass_zone = smoothstep(0.18, 0.45, p.y) * (1.0 - standing) * (1.0 - smoothstep(42.0, 95.0, dist));
    var tuft_shadow = 1.0;
    if grass_zone > 0.01 {
        let shadow_shift = sun_dir.xz / max(sun_dir.y, 0.28) * 0.42;
        let clump_sun = textureSample(clump_tex, linear_sampler, (p.xz + shadow_shift) / 14.0).a;
        tuft_shadow = 1.0 - 0.38 * clump_sun * grass_zone;
    }
    let micro_tuft_ao = 0.74 + 0.26 * (1.0 - clump_here.a * 0.65);

    let cd = textureSampleLevel(clouds_tex, linear_sampler, p.xz / 520.0 - sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.34 * day * smoothstep(0.84 - sky_state.z, 1.12 - sky_state.z, cd);
    let sun_col = mix(vec3<f32>(0.16, 0.22, 0.38), mix(vec3<f32>(1.65, 1.48, 1.24), vec3<f32>(2.10, 0.96, 0.42), dusk), day);
    let ndl = max(dot(N, sun_dir), 0.0);
    let woods_s = textureSampleLevel(woods, linear_sampler, fract(p.xz / 1024.0), 0.0);
    let ambient = mix(vec3<f32>(0.02, 0.03, 0.05), sky_irradiance(N, dusk), day)
                * mix(1.0, micro_tuft_ao, grass_zone)
                * mix(vec3<f32>(1.0), vec3<f32>(0.58, 0.68, 0.78), woods_s.b);

    var color = albedo * (ambient + sun_col * csh * (1.0 - 0.78 * woods_s.r) * tuft_shadow * ndl);

    if wet_total > 0.02 {
        let R = reflect(-V, N);
        let ndv = max(dot(N, V), 0.0);
        let fresnel = 0.02 + 0.98 * pow(1.0 - ndv, 5.0);
        let sky_refl = eval_sky(R, sun_dir, day, dusk);
        let H = normalize(sun_dir + V);
        let spec_pow = mix(32.0, 260.0, standing);
        let spec = pow(max(dot(N, H), 0.0), spec_pow) * (0.25 + 1.8 * standing) * csh;
        color = mix(color, sky_refl, fresnel * mix(0.28, 0.94, standing) * wet_total) + sun_col * spec * wet_total;
    }

    let fog_day = vec3<f32>(0.54, 0.61, 0.70);
    let fog_night = vec3<f32>(0.008, 0.018, 0.042);
    var fog_col = mix(fog_night, fog_day, day);
    fog_col = mix(fog_col, vec3<f32>(0.84, 0.59, 0.42), dusk * 0.88);
    let sun_dot = max(dot(-V, sun_dir), 0.0);
    fog_col += vec3<f32>(1.0, 0.82, 0.56) * pow(sun_dot, 8.0) * (0.06 + 0.32 * dusk) * day;

    let fog_d = max(dist - 78.0, 0.0);
    let h_fall = exp(-max(p.y - 4.0, 0.0) * 0.025);
    let fog_t = 1.0 - exp(-fog_d * mix(0.00125, 0.0030, 1.0 - day) * (0.55 + 0.65 * h_fall));
    color = mix(color, fog_col, clamp(fog_t, 0.0, 0.94));
    return vec4<f32>(color, 1.0);
}
