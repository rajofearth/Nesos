// Mega-scale smooth rolling hills + crisp river bank + reflective rain puddles terrain shader.
// Exact same analytic heightfield as src/downs/mod.rs & downs_grass.wgsl.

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

fn cloud_shadow(xz: vec2<f32>, day: f32) -> f32 {
    let d = textureSampleLevel(clouds_tex, linear_sampler, xz / 520.0 - sky_state.xy, 0.0).r;
    return 1.0 - 0.48 * day * smoothstep(0.84 - sky_state.z, 1.12 - sky_state.z, d);
}

fn eval_sky(dir: vec3<f32>, sun_dir: vec3<f32>, day: f32, dusk: f32) -> vec3<f32> {
    let up = max(dir.y, 0.0);
    let optical = exp(-pow(up, 0.58) * 3.0);
    let zenith = mix(vec3<f32>(0.008, 0.02, 0.055), vec3<f32>(0.10, 0.33, 0.78), day);
    let horizon = mix(vec3<f32>(0.016, 0.034, 0.075), vec3<f32>(0.54, 0.70, 0.86), day);
    var col = mix(zenith, horizon, optical);
    col = mix(col, vec3<f32>(0.88, 0.46, 0.22), dusk * pow(1.0 - up, 2.0) * 0.80);
    let dome_y = up + 0.14;
    let cp = (view.world_position.xz + dir.xz * (155.0 / dome_y)) / 520.0 - sky_state.xy;
    let c0 = textureSampleLevel(clouds_tex, linear_sampler, cp * 0.85, 0.0).r;
    let c1 = textureSampleLevel(clouds_tex, linear_sampler, cp * 2.4 + vec2<f32>(0.13, -0.09), 0.0).r;
    let mask = smoothstep(0.95 - sky_state.z * 0.9, 1.07 - sky_state.z * 0.9, c0 + 0.28 * (c1 - 0.5))
             * smoothstep(0.02, 0.16, up);
    let clit = mix(vec3<f32>(0.04, 0.06, 0.11), mix(vec3<f32>(1.20, 1.18, 1.14), vec3<f32>(1.30, 0.76, 0.40), dusk), day);
    return mix(col, clit, mask * 0.88);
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

    let eps = clamp(dist * 0.005, 0.16, 2.0);
    var N = terrain_normal(p.xz, eps);

    let turf_fine = textureSample(turf_tex, linear_sampler, p.xz * 0.28).rgb;
    let turf_macro = textureSample(turf_tex, linear_sampler, p.xz * 0.045).rgb;
    let pebbles = textureSample(pebbles_tex, linear_sampler, p.xz * 0.55).rgb;
    let wind_uv = (p.xz - focus.xz) / 256.0 + 0.5;
    let wind_sample = textureSampleLevel(wind_tex, linear_sampler, clamp(wind_uv, vec2<f32>(0.01), vec2<f32>(0.99)), 0.0);
    let gust_vis = wind_sample.z * (1.0 - smoothstep(105.0, 128.0, max(abs(p.x - focus.x), abs(p.z - focus.z))));

    // Rolling sunlit European grassland matched seamlessly to downs_grass.wgsl + rich macro field/pasture variation!
    let macro_n = snoise(p.xz * 0.013 + vec2<f32>(4.2, -7.1));
    let big_field = snoise(p.xz * 0.0045 + vec2<f32>(-11.3, 6.8));
    let pasture_band = 0.5 + 0.5 * sin(p.x * 0.021 + p.z * 0.034 + snoise(p.xz * 0.007) * 2.4);
    let dry_patch = smoothstep(-0.26, 0.60, macro_n + 0.26 * (p.y / 24.0) + 0.22 * big_field);
    let lush_green = vec3<f32>(0.048, 0.138, 0.018);
    let warm_meadow = vec3<f32>(0.145, 0.205, 0.034);
    let dry_crest = vec3<f32>(0.245, 0.205, 0.048);
    var meadow_col = mix(lush_green, warm_meadow, smoothstep(0.12, 0.78, turf_macro.g * 1.5 + 0.30 * macro_n));
    meadow_col = mix(meadow_col, dry_crest, clamp(dry_patch * 0.48 + smoothstep(0.62, 0.92, pasture_band) * 0.36, 0.0, 0.78));
    let detail_mod = mix(0.64 + 0.72 * turf_fine.g, 0.70 + 0.62 * turf_macro.g, smoothstep(30.0, 210.0, dist));
    meadow_col *= detail_mod;
    // Rolling wind-wave brightness swells visible all the way across the far hills!
    meadow_col *= 1.0 + 0.25 * gust_vis * smoothstep(22.0, 72.0, dist);

    // Crisp river pebble shoreline ONLY along the immediate water margin (y <= 0.36).
    let bank_blend = 1.0 - smoothstep(-0.04, 0.38, p.y - 0.10 * turf_fine.r);
    let wet_river = 1.0 - smoothstep(0.0, 0.26, p.y);
    var albedo = mix(meadow_col, pebbles * vec3<f32>(0.76, 0.74, 0.70), bank_blend);
    var roughness = mix(0.88, 0.48, bank_blend);

    // Rain puddles + damp soil rims in lower meadow basins (zero extra draw calls!).
    let pt = puddle_table(p.xz);
    let p_depth = (pt.x - p.y) * pt.y;
    let damp_rim = (1.0 - smoothstep(-0.02, 0.28, p.y - pt.x)) * pt.y;
    let standing = smoothstep(0.01, 0.06, p_depth);
    let wet_total = clamp(max(wet_river, damp_rim), 0.0, 1.0);
    albedo *= 1.0 - 0.38 * wet_total;
    roughness = min(roughness, mix(roughness, 0.14, wet_total));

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

    let csh = cloud_shadow(p.xz, day);
    let sun_col = mix(vec3<f32>(0.16, 0.22, 0.38), mix(vec3<f32>(1.65, 1.46, 1.18), vec3<f32>(2.15, 0.92, 0.36), dusk), day);
    let ndl = max(dot(N, sun_dir), 0.0);
    let hemi_sky = mix(vec3<f32>(0.02, 0.04, 0.08), mix(vec3<f32>(0.42, 0.56, 0.76), vec3<f32>(0.55, 0.38, 0.42), dusk), day);
    let hemi_gnd = mix(vec3<f32>(0.01, 0.015, 0.01), vec3<f32>(0.14, 0.19, 0.06), day);
    let ambient = mix(hemi_gnd, hemi_sky, N.y * 0.5 + 0.5);

    var color = albedo * (ambient + sun_col * csh * ndl);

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

    let fog_day = vec3<f32>(0.52, 0.68, 0.85);
    let fog_night = vec3<f32>(0.008, 0.018, 0.042);
    var fog_col = mix(fog_night, fog_day, day);
    fog_col = mix(fog_col, vec3<f32>(0.88, 0.52, 0.30), dusk * 0.78);
    let sun_dot = max(dot(-V, sun_dir), 0.0);
    fog_col += vec3<f32>(1.0, 0.78, 0.46) * pow(sun_dot, 8.0) * (0.08 + 0.38 * dusk) * day;

    let fog_d = max(dist - 72.0, 0.0);
    let h_fall = exp(-max(p.y - 4.0, 0.0) * 0.026);
    let fog_t = 1.0 - exp(-fog_d * mix(0.00135, 0.0032, 1.0 - day) * (0.55 + 0.65 * h_fall));
    color = mix(color, fog_col, clamp(fog_t, 0.0, 0.95));
    return vec4<f32>(color, 1.0);
}
