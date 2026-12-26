// High-FPS zero-copy refracting river shader (smartcore-monsoon two-phase flow + Beer absorption
// + refracted pebbles + caustics + 32x32 interactive shallow-water wake/ripple patch + boulder foam).
// 100% Opaque pass (no Mirror RT, no view_transmission_texture GMEM split, no Transparent3d overhead -> 60+ FPS on Adreno X1-45!).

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
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var woods: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var<uniform> ripple_info: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var ripples_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var<uniform> boulders: array<vec4<f32>, 8>;
@group(#{MATERIAL_BIND_GROUP}) @binding(10) var<uniform> weather_info: vec4<f32>; // x=wetness, y=rain, z=overcast, w=twilight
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

// Fast 2x2 jittered cell raindrop splash rings on the river surface -> (slope_x, slope_z, ring_crest, splash_crown).
fn rain_splash_layer(xz: vec2<f32>, t: f32, scale: f32, speed: f32) -> vec4<f32> {
    let uv = xz * scale;
    let base = floor(uv - 0.5);
    var acc_grad = vec2<f32>(0.0);
    var acc_crest = 0.0;
    var acc_crown = 0.0;
    for (var j: i32 = 0; j <= 1; j = j + 1) {
        for (var i: i32 = 0; i <= 1; i = i + 1) {
            let cell = base + vec2<f32>(f32(i), f32(j));
            let h1 = hash21(cell + vec2<f32>(2.9, 13.7));
            let h3 = hash21(cell + vec2<f32>(17.3, 6.1));
            let cycle = t * (speed + 0.40 * h3) + h1 * 17.3;
            let drop_id = floor(cycle);
            let life = fract(cycle);
            let jx = hash21(cell + vec2<f32>(drop_id * 4.1, 7.3));
            let jz = hash21(cell + vec2<f32>(11.9, drop_id * 3.1));
            let center = cell + vec2<f32>(0.20 + 0.60 * jx, 0.20 + 0.60 * jz);
            let dvec = uv - center;
            let d = length(dvec);
            // Tiny bright splash crown right when the drop impacts (life < 0.20)
            if life < 0.20 && d < 0.095 {
                let crown_t = sin(life / 0.20 * 3.14159265);
                acc_crown += exp(-d * d * 420.0) * crown_t;
            }
            let r = life * 0.38;
            let delta = d - r;
            if abs(delta) < 0.12 {
                let env = sin(life * 3.14159265) * (1.0 - life) * exp(-delta * delta * 310.0);
                let wave = cos(delta * 44.0);
                let dir = dvec / max(d, 0.001);
                acc_grad += dir * (wave * env);
                acc_crest += max(sin(delta * 44.0), 0.0) * env;
            }
        }
    }
    return vec4<f32>(acc_grad, acc_crest, acc_crown);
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
    // Pass bed_y via world_normal.x so fragment skips 7 snoise/px terrain_height() evaluation!
    out.world_normal = vec3<f32>(bed_y, 1.0, 0.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz;
    let bed_y = in.world_normal.x;
    let clean_depth = max(-bed_y, 0.002);

    let eye = view.world_position - in.world_position.xyz;
    let dist = length(eye);
    let V = eye / max(dist, 0.001);
    let t = focus.y;
    let footprint = length(fwidth(p));

    // Two-phase downstream advection following the meandering river channel
    let slope_x = 44.0 * 0.0068 * cos(p.y * 0.0068 + 0.35) + 19.0 * 0.0155 * cos(p.y * 0.0155 - 0.8);
    let flow_dir = normalize(vec2<f32>(slope_x, 1.0));
    let flow_perp = vec2<f32>(-flow_dir.y, flow_dir.x);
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

    let big = swell(turn * adv_a * vec2<f32>(0.48, 0.72)) * wa
            + swell(turn * adv_b * vec2<f32>(0.48, 0.72)) * wb;
    var slope = (transpose(turn) * big.yz) * 0.072 * swell_fade;

    var rip_h = big.x;
    if rip_fade > 0.01 {
        let rip = swell(adv_a * vec2<f32>(2.9, 3.8)) * wa
                + swell(adv_b * vec2<f32>(2.9, 3.8)) * wb;
        let chop = swell(turn * (adv_a * 5.8 + vec2<f32>(3.1, -4.7))) * wa
                 + swell(turn * (adv_b * 5.8 + vec2<f32>(3.1, -4.7))) * wb;
        let stat = swell(turn * (p * 1.45 + vec2<f32>(7.7, 2.1)) * 2.4);
        slope += (rip.yz * 0.082 + transpose(turn) * chop.yz * 0.055 + transpose(turn) * stat.yz * 0.036) * rip_fade;
        rip_h = rip.x * 0.50 + chop.x * 0.30 + stat.x * 0.20;
    }

    // 32x32 moving shallow-water PDE wake/ripple patch (wading, boulder current hits, fish rings)
    var patch_h = 0.0;
    var patch_foam = 0.0;
    if ripple_info.w > 0.001 && dist < 66.0 {
        let ruv = (p - ripple_info.xy) * ripple_info.z;
        let edge = max(abs(ruv.x - 0.5), abs(ruv.y - 0.5));
        if edge < 0.48 {
            let fade = (1.0 - smoothstep(0.34, 0.48, edge)) * ripple_info.w;
            let rs = textureSampleLevel(
                ripples_tex,
                linear_sampler,
                clamp(ruv, vec2<f32>(0.016), vec2<f32>(0.984)),
                0.0,
            );
            slope += rs.xy * 0.65 * fade;
            patch_h = rs.z * fade;
            patch_foam = rs.w * fade;
        }
    }

    // Delicate whitewater foam collars & downstream riffle V-wakes around nearby river boulders
    var boulder_foam = 0.0;
    var boulder_wake = 0.0;
    if dist < 54.0 && clean_depth < 2.7 {
        let b_fade = 1.0 - smoothstep(38.0, 54.0, dist);
        for (var i = 0; i < 8; i = i + 1) {
            let b = boulders[i];
            if b.z <= 0.01 {
                break;
            }
            let dvec = p - b.xy;
            let max_r = b.z + 3.4;
            let d2 = dot(dvec, dvec);
            if d2 < max_r * max_r {
                let r_len = sqrt(max(d2, 0.0001));
                let rim = r_len - b.z;
                let along = dot(dvec, flow_dir);
                let across = abs(dot(dvec, flow_perp));
                let rad_dir = dvec / r_len;

                let up_bias = 0.78 + 0.42 * smoothstep(0.45, -0.55, along / max(b.z, 0.35));
                let ring_wave = sin(rim * 13.0 - t * 4.0 + rip_h * 3.4);
                let collar = (1.0 - smoothstep(-0.10, 0.58, rim)) * up_bias
                           * smoothstep(0.10, 0.68, rip_h + 0.30 * ring_wave) * b.w;

                let wake_len = clamp(along / (b.z * 2.5 + 1.4), 0.0, 1.0);
                let v_width = b.z * (0.78 + 0.58 * wake_len);
                let v_band = smoothstep(0.0, 0.22, along)
                           * (1.0 - smoothstep(b.z * 0.65, b.z * 2.8 + 1.5, along))
                           * (1.0 - smoothstep(v_width * 0.42, v_width * 1.15, across));
                let v_froth = v_band * smoothstep(0.24, 0.72, rip_h + 0.25 * sin(along * 6.0 - t * 5.0)) * b.w;

                boulder_foam = max(boulder_foam, max(collar * 0.96, v_froth * 0.76) * b_fade);
                boulder_wake += (1.0 - smoothstep(0.0, 1.7, abs(rim))) * b.w * b_fade;
                slope += rad_dir * (ring_wave * 0.105 * (1.0 - smoothstep(0.0, 1.2, abs(rim))) * b.w * b_fade);
            }
        }
    }

    let rain_i = weather_info.y;
    let overcast = weather_info.z;
    let twilight = weather_info.w;

    // Animated raindrop splash rings & micro-glints across the river surface when raining!
    var rain_ring_crest = 0.0;
    var rain_crown = 0.0;
    if rain_i > 0.08 && dist < 56.0 {
        let rain_fade = (1.0 - smoothstep(32.0, 56.0, dist)) * smoothstep(0.08, 0.32, rain_i);
        if rain_fade > 0.01 {
            let s1 = rain_splash_layer(p, t, 1.70, 1.25);
            let s2 = rain_splash_layer(p + vec2<f32>(4.3, -6.7), t + 0.37, 2.85, 1.62);
            slope += (s1.xy * 0.65 + s2.xy * 0.48) * (0.36 * rain_fade);
            rain_ring_crest = (s1.z * 0.68 + s2.z * 0.52) * rain_fade;
            rain_crown = (s1.w * 0.72 + s2.w * 0.58) * rain_fade;
        }
    }

    let N = normalize(vec3<f32>(slope.x, 1.0, slope.y));
    let R = reflect(-V, N);
    let ndv = clamp(dot(V, N), 0.0, 1.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - ndv, 5.0);

    let sun_dir = normalize(lighting.xyz);
    let day = clamp(lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, lighting.y)) * day;

    let cd = textureSampleLevel(clouds_tex, linear_sampler, p / 520.0 - sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.36 * day * smoothstep(0.84 - sky_state.z, 1.12 - sky_state.z, cd);
    let sun_col = mix(vec3<f32>(0.32, 0.44, 0.68), mix(vec3<f32>(1.65, 1.48, 1.24), vec3<f32>(2.10, 0.96, 0.42), dusk), day);

    // Refracted natural river-pebble streambed + sunlit caustics modulated by ripples & boulder wakes
    let refract_uv = p * 0.55 + slope * min(clean_depth, 1.2) * 0.85;
    let bed_pebbles = textureSample(pebbles_tex, linear_sampler, refract_uv).rgb * vec3<f32>(0.54, 0.52, 0.46);
    let caustic_wave = (
        pow(clamp(1.0 - abs(rip_h - 0.52) * 4.2, 0.0, 1.0), 3.0) * rip_fade
        + clamp(abs(patch_h) * 6.5 + boulder_wake * 0.22, 0.0, 0.85)
    ) * (1.0 - smoothstep(0.35, 1.95, clean_depth));
    let bed_amb = mix(vec3<f32>(0.045, 0.068, 0.115), vec3<f32>(0.18, 0.22, 0.20), day);
    let bed_lit = bed_pebbles * (bed_amb + sun_col * csh * (0.52 + 0.68 * caustic_wave));

    let path_len = clean_depth / max(ndv, 0.22);
    let transmittance = exp(-vec3<f32>(1.15, 0.72, 0.88) * path_len);
    let deep_water = mix(vec3<f32>(0.016, 0.028, 0.052), vec3<f32>(0.022, 0.036, 0.024), day) * csh;
    let under_col = mix(deep_water, bed_lit, transmittance);

    // Trace the reflected ray through the bank canopy height field
    let bank_occ = 0.52 + 0.48 * smoothstep(0.15, 1.35, clean_depth);
    var cover = 0.0;
    if dist < 100.0 && R.y < 0.72 {
        for (var i = 0; i < 15; i = i + 1) {
            let s = f32(i) * 2.9 + 1.0;
            let h = textureSampleLevel(woods, linear_sampler, fract((p + R.xz * s) / 1024.0), 0.0).g * 20.0;
            cover = max(cover, smoothstep(0.2, 2.6, h - max(0.0, R.y) * s) * smoothstep(0.18, 0.48, s * R.y / max(h, 0.1)));
        }
    }
    var refl_col = eval_sky(R, sun_dir, day, dusk, overcast) * mix(vec3<f32>(0.55, 0.60, 0.50), vec3<f32>(1.0), bank_occ);
    let canopy_refl = mix(vec3<f32>(0.014, 0.022, 0.036), vec3<f32>(0.052, 0.089, 0.056), day);
    refl_col = mix(refl_col, canopy_refl * csh, cover * 0.84 * (1.0 - smoothstep(64.0, 100.0, dist)));

    let alignment = max(dot(R, sun_dir), 0.0);
    let wake_glint = 1.0 + clamp(abs(patch_h) * 8.0 + boulder_wake * 0.35 + rain_ring_crest * 1.4, 0.0, 1.5);
    let glint_vis = mix(0.85, 1.0, day) * (1.0 - 0.65 * overcast);
    let glint = sun_col * (pow(alignment, mix(180.0, 420.0, day)) * 1.45 + pow(alignment, 32.0) * 0.14) * wake_glint * csh * glint_vis;

    var color = mix(under_col, refl_col, clamp(fresnel * 0.90, 0.0, 0.94)) + glint;

    // Delicate silver-white raindrop ring micro-glints & fresh splash crowns on the river surface
    if rain_ring_crest > 0.005 || rain_crown > 0.005 {
        let splash_tint = mix(vec3<f32>(0.24, 0.32, 0.48), vec3<f32>(0.76, 0.82, 0.88), day);
        let sky_glint = refl_col * 0.48 + splash_tint * 0.52;
        color += sky_glint * (rain_ring_crest * 0.52 + rain_crown * 0.85);
    }

    // Delicate white shoreline meniscus, live PDE wake crest foam, and boulder collar/V-wake foam
    let shore_foam = (1.0 - smoothstep(0.01, 0.20, clean_depth))
                   * smoothstep(0.32, 0.74, rip_h + 0.18 * bed_pebbles.r)
                   * (0.45 + 0.55 * rip_fade);
    let pde_foam = smoothstep(0.14, 0.72, patch_foam) * (0.60 + 0.40 * bed_pebbles.r);
    let foam_a = clamp(max(max(shore_foam * 0.50, boulder_foam * 0.86), pde_foam * 0.46), 0.0, 0.88);
    let foam_col = mix(vec3<f32>(0.26, 0.34, 0.48), vec3<f32>(0.84, 0.87, 0.86), day) * csh;
    color = mix(color, foam_col, foam_a);

    let fog_day = mix(vec3<f32>(0.54, 0.61, 0.70), vec3<f32>(0.46, 0.50, 0.55), overcast);
    var fog_night = mix(vec3<f32>(0.032, 0.052, 0.095), vec3<f32>(0.028, 0.042, 0.072), overcast);
    fog_night = mix(fog_night, vec3<f32>(0.16, 0.11, 0.19), twilight * 0.55);
    var fog_col = mix(fog_night, fog_day, day);
    fog_col = mix(fog_col, vec3<f32>(0.84, 0.59, 0.42), dusk * (0.88 - 0.22 * overcast));
    let sun_dot = max(dot(-V, sun_dir), 0.0);
    fog_col += vec3<f32>(1.0, 0.82, 0.56) * pow(sun_dot, 8.0) * (0.06 + 0.32 * dusk) * day * (1.0 - 0.72 * overcast);

    let fog_d = max(dist - 78.0, 0.0);
    let fog_t = 1.0 - exp(-fog_d * mix(0.00125 + 0.00055 * overcast, 0.0024, 1.0 - day) * 1.12);
    color = mix(color, fog_col, clamp(fog_t, 0.0, 0.94));

    return vec4<f32>(color, 1.0);
}
