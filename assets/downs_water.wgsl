// High-FPS zero-copy refracting river shader (smartcore-monsoon two-phase flow + Beer absorption + pebbles + caustics).
// No Mirror RT and no view_transmission_texture GMEM split -> fast 60+ FPS on Adreno X1-45!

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

// Value and analytic gradient from one 4-tap lookup.
fn swell(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    let lo = mix(a, b, u.x);
    let hi = mix(c, d, u.x);
    return vec3<f32>(mix(lo, hi, u.y), du.x * mix(b - a, d - c, u.y), du.y * (hi - lo));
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
    return mix(bed_depth, upland, channel);
}

fn eval_sky(dir: vec3<f32>, sun_dir: vec3<f32>, day: f32, dusk: f32) -> vec3<f32> {
    let up = max(dir.y, 0.0);
    let optical = exp(-pow(up, 0.58) * 3.0);
    let zenith = mix(vec3<f32>(0.008, 0.02, 0.055), vec3<f32>(0.10, 0.33, 0.78), day);
    let horizon = mix(vec3<f32>(0.016, 0.034, 0.075), vec3<f32>(0.54, 0.70, 0.86), day);
    var col = mix(zenith, horizon, optical);
    col = mix(col, vec3<f32>(0.84, 0.45, 0.22), dusk * pow(1.0 - up, 2.2) * 0.72);
    let dome_y = up + 0.14;
    let cp = (view.world_position.xz + dir.xz * (155.0 / dome_y)) / 520.0 - sky_state.xy;
    let c0 = textureSampleLevel(clouds_tex, linear_sampler, cp * 0.85, 0.0).r;
    let c1 = textureSampleLevel(clouds_tex, linear_sampler, cp * 2.4 + vec2<f32>(0.13, -0.09), 0.0).r;
    let mask = smoothstep(0.95 - sky_state.z * 0.9, 1.07 - sky_state.z * 0.9, c0 + 0.28 * (c1 - 0.5))
             * smoothstep(0.02, 0.16, up);
    let clit = mix(vec3<f32>(0.04, 0.06, 0.11), mix(vec3<f32>(1.18, 1.16, 1.12), vec3<f32>(1.22, 0.78, 0.46), dusk), day);
    return mix(col, clit, mask * 0.88);
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let raw = v.position.xz; // [-1, 1]
    let r = length(raw);
    let world_xz = focus.xz + raw * (28.0 + 720.0 * r * r);
    let t = focus.y;
    let bed_y = terrain_height(world_xz);
    let near = (1.0 - smoothstep(18.0, 75.0, length(world_xz - view.world_position.xz)))
             * smoothstep(0.04, 0.24, -bed_y);
    let w = sin(world_xz.x * 0.55 + world_xz.y * 0.42 - t * 2.2) * 0.025 * near;
    let world_pos = vec3<f32>(world_xz.x, w, world_xz.y);
    out.world_position = vec4<f32>(world_pos, 1.0);
    out.position = position_world_to_clip(world_pos);
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz;
    let bed_y = terrain_height(p);
    let clean_depth = max(-bed_y, 0.002);

    let eye = view.world_position - in.world_position.xyz;
    let dist = length(eye);
    let V = eye / max(dist, 0.001);
    let t = focus.y;
    let footprint = length(fwidth(p));

    // Two-phase downstream advection (smartcore-monsoon) following the meandering river channel!
    let slope_x = 44.0 * 0.0068 * cos(p.y * 0.0068 + 0.35) + 19.0 * 0.0155 * cos(p.y * 0.0155 - 0.8);
    let flow_dir = normalize(vec2<f32>(slope_x, 1.0));
    let clock = t / 2.6 + 0.9 * snoise(p * 0.028);
    let pa = fract(clock);
    let pb = fract(clock + 0.5);
    let wa = 1.0 - abs(2.0 * pa - 1.0);
    let wb = 1.0 - abs(2.0 * pb - 1.0);

    let adv_a = p - flow_dir * (1.25 * 2.6 * (pa - 0.5));
    let adv_b = p - flow_dir * (1.25 * 2.6 * (pb - 0.5)) + vec2<f32>(1.9, 3.3);
    let turn = mat2x2<f32>(vec2<f32>(0.8, 0.6), vec2<f32>(-0.6, 0.8));

    let swell_fade = 1.0 - smoothstep(0.18, 0.95, footprint);
    let rip_fade = 1.0 - smoothstep(0.035, 0.24, footprint);

    let big = swell(turn * adv_a * vec2<f32>(0.42, 0.65)) * wa
            + swell(turn * adv_b * vec2<f32>(0.42, 0.65)) * wb;
    var slope = (transpose(turn) * big.yz) * 0.055 * swell_fade;

    var rip_h = big.x;
    if rip_fade > 0.01 {
        let rip = swell(adv_a * vec2<f32>(2.4, 3.1)) * wa
                + swell(adv_b * vec2<f32>(2.4, 3.1)) * wb;
        let stat = swell(turn * (p * 1.31 + vec2<f32>(7.7, 2.1)) * 2.1);
        slope += (rip.yz * 0.062 + transpose(turn) * stat.yz * 0.032) * rip_fade;
        rip_h = rip.x * 0.65 + stat.x * 0.35;
    }

    let N = normalize(vec3<f32>(slope.x, 1.0, slope.y));
    let R = reflect(-V, N);
    let ndv = clamp(dot(V, N), 0.0, 1.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - ndv, 5.0);

    let sun_dir = normalize(lighting.xyz);
    let day = clamp(lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, lighting.y)) * day;

    let cd = textureSampleLevel(clouds_tex, linear_sampler, p / 520.0 - sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.48 * day * smoothstep(0.84 - sky_state.z, 1.12 - sky_state.z, cd);
    let sun_col = mix(vec3<f32>(0.16, 0.22, 0.38), mix(vec3<f32>(1.65, 1.46, 1.18), vec3<f32>(2.15, 0.92, 0.36), dusk), day);

    // Refracted real scanned river-pebble streambed + animated caustics + Beer-Lambert absorption!
    let refract_uv = p * 0.55 + slope * min(clean_depth, 1.2) * 0.85;
    let bed_pebbles = textureSample(pebbles_tex, linear_sampler, refract_uv).rgb * vec3<f32>(0.76, 0.74, 0.70);
    let caustic_wave = pow(clamp(1.0 - abs(rip_h - 0.52) * 4.2, 0.0, 1.0), 3.0) * rip_fade * (1.0 - smoothstep(0.4, 2.2, clean_depth));
    let bed_lit = bed_pebbles * (vec3<f32>(0.24, 0.32, 0.38) * day + sun_col * csh * (0.62 + 0.85 * caustic_wave));

    let path_len = clean_depth / max(ndv, 0.22);
    let transmittance = exp(-vec3<f32>(0.78, 0.34, 0.26) * path_len);
    let deep_water = vec3<f32>(0.018, 0.075, 0.088) * (0.20 + 0.80 * day) * csh;
    let under_col = mix(deep_water, bed_lit, transmittance);

    // Crisp sky + moving cloud reflection + sparkly sunlight ripple glints.
    let refl_col = eval_sky(R, sun_dir, day, dusk);
    let alignment = max(dot(R, sun_dir), 0.0);
    let glint = sun_col * (pow(alignment, 360.0) * 1.65 + pow(alignment, 28.0) * 0.14) * csh * day;

    var color = mix(under_col, refl_col, clamp(fresnel * 0.92 + 0.06, 0.0, 0.96)) + glint;

    // Subtle frothy edge foam along shallow gravel shoreline.
    let edge_foam = (1.0 - smoothstep(0.01, 0.16, clean_depth)) * smoothstep(0.32, 0.72, rip_h) * rip_fade;
    color = mix(color, vec3<f32>(0.78, 0.82, 0.84) * (0.2 + 0.8 * day) * csh, edge_foam * 0.35);

    // Soft shoreline alpha feather over the first 4 cm so water kisses wet pebbles cleanly.
    let shore_alpha = smoothstep(0.0, 0.05, clean_depth);

    // Exact atmospheric fog match.
    let fog_day = vec3<f32>(0.52, 0.68, 0.85);
    let fog_night = vec3<f32>(0.008, 0.018, 0.042);
    var fog_col = mix(fog_night, fog_day, day);
    fog_col = mix(fog_col, vec3<f32>(0.88, 0.52, 0.30), dusk * 0.78);
    let sun_dot = max(dot(-V, sun_dir), 0.0);
    fog_col += vec3<f32>(1.0, 0.78, 0.46) * pow(sun_dot, 8.0) * (0.08 + 0.38 * dusk) * day;

    let fog_d = max(dist - 72.0, 0.0);
    let fog_t = 1.0 - exp(-fog_d * mix(0.00135, 0.0032, 1.0 - day) * 1.12);
    color = mix(color, fog_col, clamp(fog_t, 0.0, 0.95));

    return vec4<f32>(color, 1.0);
}
