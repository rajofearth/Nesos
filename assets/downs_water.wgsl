// Opaque refracted bed and a single alpha-blended interface. Opaque
// underwater meshes share the bed's optical model and hardware depth.
#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
}
#import "downs_mountains.wgsl"::mountain_height

struct WaterView {
    lighting: vec4<f32>,
    sky_state: vec4<f32>,
    focus: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> water_view: WaterView;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var clouds_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var linear_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var pebbles_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var woods: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var<uniform> ripple_info: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var ripples_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var<uniform> wade_data: array<vec4<f32>, 8>;
#ifdef RIVER_SURFACE
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var current_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<uniform> current_center: vec2<f32>;
#endif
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

// C2-continuous quintic value noise and exact analytic gradient from one 4-tap lookup.
// Eliminates grid-boundary normal creases that cause faceted reflections on shallow water.
fn swell(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f - 1.0) * (f - 1.0);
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
    if p.y > 290.0 { return mountain_height(p); }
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
#ifdef WEB_PERF
    var day_col = c_day;
    if dusk > 0.02 {
        let c_dusk = textureSampleLevel(sky_radiance, linear_sampler, vec2<f32>(u_dusk, v_half + 0.5), 0.0).rgb;
        day_col = mix(c_day, c_dusk, dusk);
    }
#else
    let c_dusk = textureSampleLevel(sky_radiance, linear_sampler, vec2<f32>(u_dusk, v_half + 0.5), 0.0).rgb;
    var day_col = mix(c_day, c_dusk, dusk);
#endif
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

// Dual-layer animated Voronoi cellular caustics (bright ridges along cell borders).
fn caustic_voronoi(uv: vec2<f32>, t: f32) -> f32 {
    let cell = floor(uv);
    let frac_p = fract(uv);
    var d1 = 8.0;
    var d2 = 8.0;
    for (var j: i32 = -1; j <= 1; j = j + 1) {
        for (var i: i32 = -1; i <= 1; i = i + 1) {
            let nb = vec2<f32>(f32(i), f32(j));
            let c = cell + nb;
            let h1 = hash21(c + vec2<f32>(1.7, 9.2));
            let h2 = hash21(c + vec2<f32>(8.3, 2.8));
            let pt = nb + 0.5 + 0.36 * vec2<f32>(sin(t * 1.15 + h1 * 6.283), cos(t * 1.05 + h2 * 6.283)) - frac_p;
            let d = dot(pt, pt);
            if d < d1 {
                d2 = d1;
                d1 = d;
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    let edge = sqrt(d2) - sqrt(d1);
    return exp(-edge * 6.5);
}

fn eval_caustics(xz: vec2<f32>, t: f32, depth: f32) -> f32 {
    let uv1 = xz * 0.78 - vec2<f32>(0.16, 0.42) * t;
    let uv2 = mat2x2<f32>(vec2<f32>(0.8, 0.6), vec2<f32>(-0.6, 0.8)) * (xz * 1.18) + vec2<f32>(0.24, -0.34) * t;
    let c1 = caustic_voronoi(uv1, t);
    let c2 = caustic_voronoi(uv2, t * 1.27 + 2.1);
    let shimmer = c1 * 0.58 + c2 * 0.42 + c1 * c2 * 0.55;
    let depth_env = smoothstep(0.02, 0.28, depth) * exp(-depth * 0.24);
    return shimmer * depth_env;
}

// Jerlov water-type diffusion extinction (clear -> turbid river water).
fn jerlov_mu(turbidity: f32) -> vec3<f32> {
    return mix(vec3<f32>(0.4289, 0.1538, 0.2130), vec3<f32>(0.4704, 0.2000, 0.3519), clamp(turbidity, 0.0, 1.0));
}

// Exact dielectric Fresnel F(max(c, 1e-4), eta) with eta = n_i / n_t.
// Branchless Snell's window + Total Internal Reflection (F = 1.0 past 48.27 deg for eta = 1.34).
fn dielectric_fresnel(cos_i_in: f32, eta: f32) -> f32 {
    let c = max(cos_i_in, 1e-4);
    let sin2_t = eta * eta * max(1.0 - c * c, 0.0);
    if sin2_t >= 1.0 {
        return 1.0;
    }
    let cos_t = sqrt(max(1.0 - sin2_t, 0.0));
    let rs = (eta * c - cos_t) / max(eta * c + cos_t, 1e-5);
    let rp = (eta * cos_t - c) / max(eta * cos_t + c, 1e-5);
    return clamp(0.5 * (rs * rs + rp * rp), 0.0, 1.0);
}

// Apparent depth d' = d * tan(theta_water) / tan(theta_air).
// Iterate twice with the apparent position for close, oblique sightlines.
// When viewing from underwater (eye.y <= 0.0), apply a uniform 0.78x sightline
// pull toward the eye so the bed & submerged props stay strictly in front of
// coarser terrain triangles (zero bed Z-fighting at any angle) with zero distortion.
fn apparent_position(p: vec3<f32>, eye: vec3<f32>, t: f32) -> vec3<f32> {
    if eye.y <= 0.0 {
        let sub_w = smoothstep(0.16, -0.04, p.y);
        if sub_w <= 0.001 { return p; }
        return mix(p, eye + (p - eye) * 0.78, sub_w);
    }
    if p.y >= 0.0 { return p; }
    let eta = 1.0 / 1.34;
    let lateral = eye.xz - p.xz;
    let r2 = dot(lateral, lateral);
    var h = eye.y - p.y * eta;
    for (var i = 0; i < 2; i++) {
        let ratio = eta * h * inverseSqrt(h * h + (1.0 - eta * eta) * r2);
        h = eye.y - p.y * ratio;
    }
    let hit = p.xz + lateral * (1.0 - eye.y / h);
    let bend = vec2<f32>(sin(dot(hit, vec2<f32>(3.1, 2.4)) - t * 2.5),
                         cos(dot(hit, vec2<f32>(-2.1, 3.6)) - t * 2.1));
    let q = p.xz + bend * (0.016 * min(-p.y, 1.6));
    return vec3<f32>(q.x, eye.y - h, q.y);
}

fn underwater(rgb: vec3<f32>, p: vec3<f32>, eye_pos: vec3<f32>, V: vec3<f32>, t: f32, day: f32, sun: f32) -> vec3<f32> {
    let depth = max(-p.y, 0.0);
    let caustic = eval_caustics(p.xz, t, depth);
    let caustic_col = vec3<f32>(0.84, 1.05, 0.96);
    let turbidity = clamp(0.18 + (1.0 - smoothstep(0.22, 1.65, depth)) * 0.36, 0.0, 1.0);
    let mu = jerlov_mu(turbidity);

    // Smooth ~0.33 m waterline transition around y = 0 so straddling the surface never snaps.
    let eye_sub = saturate(3.0 * (-eye_pos.y) + 0.5);

    // Above-water view looking down through the interface.
    let path = depth * inverseSqrt(max(1.0 - (1.0 - V.y * V.y) / (1.34 * 1.34), 0.05));
    let transmit_above = exp(-mu * path);
    let haze_above = mix(vec3<f32>(0.008, 0.018, 0.026), vec3<f32>(0.026, 0.096, 0.092), day);
    let light_above = vec3<f32>(1.0) + caustic_col * (caustic * 0.72 * sun * day);
    let col_above = mix(haze_above, rgb * light_above, transmit_above);

    if eye_sub <= 0.001 {
        return col_above;
    }

    // Underwater view: Jerlov Beer-Lambert exponential absorption along full sightline
    // + vertical sun attenuation + deep river scatter + crisp caustics.
    let eye_dist = length(eye_pos - p);
    let dist_fade = exp(-eye_dist * 0.068);
    let sun_pen = exp(-mu * depth * 0.85);
    let lit_uw = rgb * (sun_pen + caustic_col * (caustic * 0.94 * sun * day * dist_fade));
    let transmit_uw = exp(-mu * eye_dist);
    let scatter_uw = mix(
        vec3<f32>(0.006, 0.018, 0.026),
        vec3<f32>(0.024, 0.124, 0.120) * (0.68 + 0.32 * sun),
        day,
    );
    let col_uw = mix(scatter_uw, lit_uw, transmit_uw);
    return mix(col_above, col_uw, eye_sub);
}

#ifndef RIVER_SURFACE
@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let raw = v.position.xz;
    let span = select(125.0, 165.0, view.world_position.y <= 0.0);
    let xz = water_view.focus.xz + raw * (13.0 + span * dot(raw, raw));
    let p = vec3<f32>(xz.x, terrain_height(xz), xz.y);
    out.world_position = vec4<f32>(p, 1.0);
    out.position = position_world_to_clip(apparent_position(p, view.world_position, water_view.focus.y));
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let clip_y = select(-0.012, -0.003, view.world_position.y <= 0.0);
    if p.y > clip_y { discard; }
    let eye = view.world_position - p;
    let V = normalize(eye);
    let day = water_view.lighting.w;
    // Short travelling wavelets refract the pebble detail more finely
    // than the shared geometric refraction of the bed and the fish.
    let wave = swell(p.xz * 1.72 - water_view.focus.y * vec2<f32>(0.63, 1.46));
    let refr_scale = select(0.006, 0.0, view.world_position.y <= 0.0);
    let uv = p.xz * 0.55 + wave.yz * min(1.0, -p.y) * refr_scale;
    let stones = textureSample(pebbles_tex, linear_sampler, uv).rgb;
    let shade = textureSampleLevel(woods, linear_sampler, fract(p.xz / 1024.0), 0.0).r;
    let sun = (1.0 - shade * 0.75) * (1.0 - 0.74 * weather_info.z);
    let diffuse = mix(vec3<f32>(0.055, 0.08, 0.14), vec3<f32>(0.32, 0.36, 0.39)
        + vec3<f32>(1.55, 1.37, 1.08) * sun * max(water_view.lighting.y, 0.0), day);
    let bed = stones * vec3<f32>(0.80, 0.77, 0.64) * diffuse;
    return vec4<f32>(underwater(bed, p, view.world_position, V, water_view.focus.y, day, sun), 1.0);
}
#else
// Front-to-back coverage along a reflected ray. The first samples follow the
// bank as the river bends. The two longest steps use the mountain mesh's field.
fn reflected_land(p: vec2<f32>, ray: vec3<f32>, bend: f32, day: f32, sun: vec3<f32>) -> vec4<f32> {
    let across = ray.x - bend * ray.z;
    let width = river_half_width(p.y) - sign(across) * (p.x - river_center(p.y));
    let bank = clamp(width / max(abs(across), 0.1), 0.0, 64.0);
    let steps = vec4<f32>(3.0, 9.0, 18.0, 116.0) + bank;
    let rise = max(ray.y, 0.0);
    let lit = clamp(0.45 + 0.65 * sun.y - 0.32 * dot(ray.xz, sun.xz), 0.0, 1.0);
    let ambient = vec3<f32>(0.014, 0.024, 0.041);
    var hit = vec4<f32>(0.0);
#ifdef WEB_PERF
    for (var i = 0; i < 2; i++) {
#else
    for (var i = 0; i < 4; i++) {
#endif
        let s = steps[i];
        let y = rise * s;
        if y > 62.0 || hit.a > 0.99 { break; }
        let pos = p + ray.xz * s;
        let trees = textureSampleLevel(woods, linear_sampler, fract(pos / 1024.0), 0.0).rgb;
        let ground = terrain_height(pos);
        let crown = trees.g * 20.0;
        let feather = 0.42 + s * 0.021;
        let land = smoothstep(-feather, feather, ground - y);
        let leaves = smoothstep(-feather, feather, ground + crown - y)
            * smoothstep(0.04, 0.48, trees.b) * smoothstep(0.0, 0.32, (y - ground) / max(crown, 0.1));
        let light = lit * (1.0 - trees.r * 0.84);
        let grass = mix(vec3<f32>(0.049, 0.073, 0.035), vec3<f32>(0.20, 0.235, 0.091), light);
        let canopy = mix(vec3<f32>(0.017, 0.038, 0.024), vec3<f32>(0.104, 0.157, 0.059), light);
        let haze = 0.36 * smoothstep(24.0, 185.0, s);
        let col = mix(ambient, mix(mix(grass, canopy, leaves), vec3<f32>(0.39, 0.49, 0.58), haze), day);
        hit += vec4<f32>(col, 1.0) * ((1.0 - hit.a) * max(land, leaves));
    }
#ifndef WEB_PERF
    if rise < 0.28 && hit.a < 0.99 {
        let near = mountain_height(p + ray.xz * 2650.0) / 2650.0;
        let far = mountain_height(p + ray.xz * 4650.0) / 4650.0;
        let ridge = smoothstep(-0.012, 0.012, max(near, far) - rise);
        let haze = smoothstep(-0.015, 0.035, far - near);
        let rock = mix(vec3<f32>(0.12, 0.16, 0.18), vec3<f32>(0.27, 0.32, 0.39), haze);
        hit += vec4<f32>(mix(ambient, rock * (0.75 + 0.40 * lit), day), 1.0) * ((1.0 - hit.a) * ridge);
    }
#endif
    return hit;
}

fn sample_current(p: vec2<f32>) -> vec4<f32> {
    let uv = (p - current_center) / 64.0;
    let fade = 1.0 - smoothstep(0.355, 0.49, max(abs(uv.x), abs(uv.y)));
    return textureSampleLevel(current_map, linear_sampler, clamp(uv + 0.5, vec2<f32>(0.0016), vec2<f32>(0.9984)), 0.0) * fade;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let raw = v.position.xz; // [-1, 1]
    let r = length(raw);
    let cam_alt = max(view.world_position.y, 0.0);
    let high_alt = smoothstep(25.0, 120.0, cam_alt);
    // Smoothly expand radial span at high altitude (up to +650 m) so the valley river
    // remains a continuous reflective ribbon even when viewing from y = 130 m.
    let lin_span = mix(28.0, 96.0, high_alt);
    let quad_span = mix(720.0, 1370.0, high_alt);
    let world_xz = water_view.focus.xz + raw * (lin_span + quad_span * r * r);
    let t = water_view.focus.y;
    let bed_y = terrain_height(world_xz);
    let dist_xz = length(world_xz - view.world_position.xz);
    let near = (1.0 - smoothstep(18.0, 75.0, dist_xz))
             * smoothstep(0.04, 0.24, -bed_y);
    let w = sin(world_xz.x * 0.55 + world_xz.y * 0.42 - t * 2.2) * 0.025 * near;
    let head = sample_current(world_xz).z;
    // Tiny altitude-proportional y lift strictly along the distant river corridor so coarse
    // bank-bridging terrain triangles never slice the river into disconnected diamonds.
    let rx = river_center(world_xz.y);
    let rw = river_half_width(world_xz.y);
    let dx_river = abs(world_xz.x - rx);
    let corridor = 1.0 - smoothstep(rw + 6.0, rw + 42.0, dx_river);
    let far_d = smoothstep(85.0, 360.0, dist_xz);
    let alt_lift = high_alt * far_d * corridor * clamp((cam_alt - 25.0) * 0.014, 0.0, 1.55);
    let world_pos = vec3<f32>(world_xz.x, w + head * 0.042 + alt_lift, world_xz.y);
    out.world_position = vec4<f32>(world_pos, 1.0);
    out.position = position_world_to_clip(world_pos);
    // Pass bed_y via world_normal.x so fragment skips 7 snoise/px terrain_height() evaluation!
    out.world_normal = vec3<f32>(bed_y, 1.0, 0.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz;
    if p.y >= 322.0 { discard; }
    let bed_y = in.world_normal.x;
    let clean_depth = max(-bed_y, 0.002);

    let eye = view.world_position - in.world_position.xyz;
    let dist = length(eye);
    let V = eye / max(dist, 0.001);
    let t = water_view.focus.y;
    let footprint = length(fwidth(p));

    // At high altitude, clip distant altitude-lifted corridor fragments cleanly to the exact
    // meandering river banks so the ribbon stays crisp without spilling onto the floodplain.
    let high_alt = smoothstep(25.0, 120.0, max(view.world_position.y, 0.0));
    var bank_mask = 1.0;
    if high_alt > 0.01 && dist > 95.0 {
        let exact_dx = abs(p.x - river_center(p.y));
        let exact_rw = river_half_width(p.y);
        let far_blend = high_alt * smoothstep(95.0, 220.0, dist);
        let inside = 1.0 - smoothstep(exact_rw * 0.88, exact_rw * 0.99, exact_dx);
        bank_mask = mix(1.0, inside, far_blend);
        if bank_mask < 0.004 {
            discard;
        }
    }

    // Two-phase downstream advection following the meandering river channel
    let slope_x = 44.0 * 0.0068 * cos(p.y * 0.0068 + 0.35) + 19.0 * 0.0155 * cos(p.y * 0.0155 - 0.8);
    let flow_dir = normalize(vec2<f32>(slope_x, 1.0));
    let flow_perp = vec2<f32>(-flow_dir.y, flow_dir.x);
    // A world-locked doublet field diverts both phase samples. Alternating
    // lateral eddies advect the texture as well as the foam in the lee.
    let field = sample_current(p);
    let collar = field.z;
    let lee = field.w;
    let q = vec2<f32>(dot(p, flow_perp), dot(p, flow_dir));
    let phase = q.y * 3.7 - t * 4.1 + 1.6 * sin(q.x * 2.2 + t * 1.3);
    let swirl = flow_perp * sin(phase) - flow_dir * (0.48 + 0.34 * cos(phase) * sin(q.x * 3.3));
    let current = flow_dir + field.xy + lee * swirl * 0.54;
    let clock = t / 1.65 + 0.54 * snoise(p * 0.058);
    let pa = fract(clock);
    let pb = fract(clock + 0.5);
    let wa = 1.0 - abs(2.0 * pa - 1.0);
    let wb = 1.0 - wa;
    let adv_a = p - current * (1.85 * (pa - 0.5));
    let adv_b = p - current * (1.85 * (pb - 0.5)) + vec2<f32>(1.9, 3.3);
    let turn = mat2x2<f32>(vec2<f32>(0.8, 0.6), vec2<f32>(-0.6, 0.8));

    let swell_fade = 1.0 - smoothstep(0.18, 0.95, footprint);
    let rip_fade = (1.0 - smoothstep(0.032, 0.22, footprint)) * smoothstep(0.02, 0.14, abs(V.y));

    let big = swell(turn * adv_a * vec2<f32>(0.48, 0.72)) * wa
            + swell(turn * adv_b * vec2<f32>(0.48, 0.72)) * wb;
    var slope = (transpose(turn) * big.yz) * 0.052 * swell_fade;

    var rip_h = big.x;
    if rip_fade > 0.01 {
        let rip = swell(adv_a * vec2<f32>(2.9, 3.8)) * wa
                + swell(adv_b * vec2<f32>(2.9, 3.8)) * wb;
#ifdef WEB_PERF
        slope += rip.yz * 0.071 * rip_fade;
        rip_h = rip.x;
#else
        let chop = swell(turn * (adv_a * 5.8 + vec2<f32>(3.1, -4.7))) * wa
                 + swell(turn * (adv_b * 5.8 + vec2<f32>(3.1, -4.7))) * wb;
        let stat = swell(turn * (p * 1.45 + vec2<f32>(7.7, 2.1)) * 2.4);
        slope += (rip.yz * 0.056 + transpose(turn) * chop.yz * 0.036 + transpose(turn) * stat.yz * 0.024) * rip_fade;
        rip_h = rip.x * 0.50 + chop.x * 0.30 + stat.x * 0.20;
#endif
    }

    let boulder_wake = max(collar, lee);
    let turbulence = smoothstep(1.12, 1.86, length(current));
    slope *= 0.68 + 0.44 * turbulence + boulder_wake * 0.52;
    slope += (flow_perp * cos(phase) * lee * 0.072 - flow_dir * collar * 0.085) * rip_fade;
    var boulder_foam = 0.0;
    if boulder_wake > 0.01 && rip_fade > 0.01 {
        // Rotate the noise gradient into a curl. Shorter advection near the
        // rocks keeps steep velocity changes from pulling bubbles into lines.
        // A uniform translation avoids accumulating shear along river bends.
        let eddy = swell(turn * (p - vec2<f32>(0.21, 0.43) * t) * 2.7);
        let curl = transpose(turn) * vec2<f32>(-eddy.z, eddy.y);
        let warped = p + curl * (0.061 + 0.043 * lee) + flow_perp * (0.045 * sin(phase));
        let drift = mix(flow_dir, current, 0.38) * 0.92;
        let a = warped - drift * (pa - 0.5);
        let b = warped - drift * (pb - 0.5) + vec2<f32>(1.9, 3.3);
        let clusters = swell(turn * a * 9.5).x * wa + swell(transpose(turn) * b * 9.5).x * wb;
#ifdef WEB_PERF
        let bubbles = clusters;
#else
        let grain = swell(a * 34.0).x * wa + swell(b * 34.0).x * wb;
        let detail = 1.0 - smoothstep(0.006, 0.033, footprint);
        let bubbles = mix(clusters, grain, 0.48 * detail);
#endif
        // Tight, delicate broken white-water lace around rocks (zero flat matte-gray apron!)
        let froth = smoothstep(0.50, 0.80, bubbles + 0.16 * (rip_h - 0.5));
        let rim = smoothstep(0.08, 0.92, collar);
        let wake = smoothstep(0.08, 0.94, lee) * smoothstep(0.32, 0.82, eddy.x);
        boulder_foam = (rim * froth * 0.58 + wake * froth * 0.22) * rip_fade;
    }

    // 32x32 moving shallow-water PDE wake/ripple patch (normal perturbation + crisp glints;
    // never a blurry 4m milky sheet or solid rock apron).
    var patch_h = 0.0;
    var patch_foam = 0.0;
    if ripple_info.w > 0.001 && dist < 66.0 {
        let ruv = (p - ripple_info.xy) * ripple_info.z + 0.5 / 32.0;
        let edge = max(abs(ruv.x - 0.5), abs(ruv.y - 0.5));
        if edge < 0.48 {
            let fade = (1.0 - smoothstep(0.34, 0.48, edge)) * ripple_info.w;
            let rs = textureSampleLevel(
                ripples_tex,
                linear_sampler,
                clamp(ruv, vec2<f32>(0.016), vec2<f32>(0.984)),
                0.0,
            );
            slope += rs.xy * 1.15 * fade;
            patch_h = rs.z * fade;
            patch_foam = rs.w * fade;
        }
    }

    // Physically believable wading wakes: crisp concentric ankle/shin ripple rings + directional
    // V-wake normal ripples & specular glints + delicate cellular translucent froth strictly
    // within 0.15..0.55 m around legs/ankles (zero opaque white cloud!).
    var wade_foam = 0.0;
    var wade_glint = 0.0;
    let wade_amt = wade_data[1].x;
    if wade_amt > 0.01 && dist < 48.0 {
        let wader_xz = wade_data[0].xy;
        let wader_vel = wade_data[0].zw;
        let w_speed = wade_data[1].z;
        let w_energy = wade_data[1].w;
        let rel = p - wader_xz;
        let r_body = length(rel);
        if r_body < 7.5 {
            let radial = rel / max(r_body, 0.001);
            // Crisp outward-traveling concentric ankle/shin ripple rings perturbing the water normal
            let ring_env = exp(-r_body * 1.05) * smoothstep(0.14, 0.28, r_body);
            let ring1 = sin(r_body * 19.0 - t * 7.4);
            let ring2 = sin(r_body * 32.0 - t * 10.6 + 1.2) * 0.42;
            let ring_slope = (ring1 + ring2) * ring_env * (0.14 + 0.14 * w_energy) * wade_amt;
            slope += radial * ring_slope;
            wade_glint = max(wade_glint, abs(ring1) * ring_env * (0.45 + 0.55 * w_energy) * wade_amt);

            // Delicate cellular translucent froth strictly within 0.15..0.55 m around legs/ankles
            if r_body >= 0.14 && r_body <= 0.56 {
                let ankle_band = smoothstep(0.15, 0.24, r_body) * (1.0 - smoothstep(0.36, 0.55, r_body));
                let cell_a = swell(p * 15.0 - vec2<f32>(0.45, 1.1) * t).x;
                let cell_b = swell(turn * p * 34.0 + vec2<f32>(0.75, -0.65) * t).x;
                let lace = smoothstep(0.56, 0.84, cell_a * 0.56 + cell_b * 0.44);
                let energy_w = clamp(0.28 + 0.46 * w_energy, 0.0, 0.85);
                wade_foam = max(wade_foam, ankle_band * lace * 0.36 * energy_w * wade_amt);
            }

            // Crisp directional Kelvin V-wake wavelets + wispy specular ridges behind moving traveler
            if w_speed > 0.12 || w_energy > 0.08 {
                let fwd = normalize(wader_vel + vec2<f32>(0.0001, 0.0));
                let side = vec2<f32>(-fwd.y, fwd.x);
                let behind = -dot(rel, fwd);
                let across = abs(dot(rel, side));
                if behind > -0.15 && behind < 6.5 {
                    let kelvin_tan = 0.354 + 0.06 * clamp(w_speed / 4.5, 0.0, 1.0);
                    let arm_x = 0.20 + max(behind, 0.0) * kelvin_tan;
                    let arm_dist = abs(across - arm_x);
                    let arm_w = 0.12 + max(behind, 0.0) * 0.06;
                    let behind_env = smoothstep(-0.15, 0.26, behind) * exp(-max(behind, 0.0) * 0.48);
                    let arm_env = exp(-pow(arm_dist / arm_w, 2.0)) * behind_env;
                    let arm_phase = (across - arm_x) * 14.5 - behind * 4.4 - t * 5.2;
                    let arm_dir = normalize(side * sign(dot(rel, side) + 0.0001) - fwd * kelvin_tan);
                    let move_strength = clamp(w_speed * 0.34 + w_energy * 0.45, 0.0, 1.10) * wade_amt;
                    slope += arm_dir * (cos(arm_phase) * arm_env * 0.26 * move_strength);
                    wade_glint = max(wade_glint, abs(sin(arm_phase)) * arm_env * 0.75 * move_strength);
                    // Only delicate broken cellular flecks right along the inner V-wake crest
                    if behind < 2.2 {
                        let v_cell = swell(p * 18.0 - vec2<f32>(0.4, 0.9) * t).x;
                        let v_fine = swell(turn * p * 36.0 + vec2<f32>(0.6, -0.5) * t).x;
                        let v_lace = smoothstep(0.60, 0.86, v_cell * 0.55 + v_fine * 0.45 + 0.12 * sin(arm_phase));
                        let v_near = 1.0 - smoothstep(0.7, 2.2, behind);
                        wade_foam = max(wade_foam, arm_env * v_lace * v_near * 0.18 * move_strength);
                    }
                }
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

    // Soft-saturate extreme wave slopes to prevent grazing-angle normal flips / faceted shards
    let slope_len = length(slope);
    if slope_len > 0.001 {
        slope *= 1.0 / (1.0 + slope_len * 0.42);
    }

    let N = normalize(vec3<f32>(slope.x, 1.0, slope.y));
    let sun_dir = normalize(water_view.lighting.xyz);
    let day = clamp(water_view.lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, water_view.lighting.y)) * day;
#ifdef WEB_PERF
    let csh = 1.0;
#else
    let cd = textureSampleLevel(clouds_tex, linear_sampler, p / 520.0 - water_view.sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.36 * day * smoothstep(0.84 - water_view.sky_state.z, 1.12 - water_view.sky_state.z, cd);
#endif
    let sun_col = mix(vec3<f32>(0.32, 0.44, 0.68), mix(vec3<f32>(1.65, 1.48, 1.24), vec3<f32>(2.10, 0.96, 0.42), dusk), day);

    // === BlueprintBin Jerlov Optics: Smooth ~0.33 m waterline transition around wave height W ===
    // Eliminates harsh binary front_facing cut-planes & opaque teal slabs when straddling y = 0.
    let W = in.world_position.y;
    let camera_y = view.world_position.y;
    let submerged = saturate(3.0 * (W - camera_y) + 0.5);
    let under = saturate(-8.0 * dot(N, V)) * submerged;

    // --- Above-water reflection, deep river body tint & cellular foam ---
    let R = reflect(-V, N);
    let ndv = max(dot(V, N), 1e-4);
    let fresnel = dielectric_fresnel(ndv, 1.0 / 1.34);

    let bank_occ = 0.52 + 0.48 * smoothstep(0.15, 1.35, clean_depth);
    var land = vec4<f32>(0.0);
    // A rough surface filters high-frequency distortion of distant silhouettes.
    // Keep the full wave normal for the small, bright sun and moon highlights.
    let ray = normalize(mix(vec3<f32>(-V.x, V.y, -V.z), R, 0.52));
    if ray.y < 0.38 && dist < 340.0 {
        land = reflected_land(p, ray, slope_x, day, sun_dir)
            * (1.0 - smoothstep(0.24, 0.38, ray.y)) * (1.0 - smoothstep(230.0, 340.0, dist));
    }
    let sky = eval_sky(R, sun_dir, day, dusk, overcast) * mix(vec3<f32>(0.55, 0.60, 0.50), vec3<f32>(1.0), bank_occ);
    let refl_col = sky * (1.0 - land.a) + land.rgb * csh;

    let alignment = max(dot(R, sun_dir), 0.0);
    let glint_sharp = mix(mix(280.0, 520.0, day), 140.0, clamp(footprint * 4.0, 0.0, 1.0));
    let wake_glint = 1.0 + clamp(abs(patch_h) * 10.0 + boulder_wake * 0.35 + wade_glint * 1.65 + rain_ring_crest * 1.4, 0.0, 1.9);
    let glint_vis = mix(0.85, 1.0, day) * (1.0 - 0.65 * overcast) * (1.0 - land.a);
    let glint = sun_col * (pow(alignment, glint_sharp) * 1.15 + pow(alignment, 52.0) * 0.055) * wake_glint * csh * glint_vis;

    // Compose in premultiplied radiance. Beyond 35..95 m, blend deep river body color by
    // (1 - fresnel) so high-altitude downward views read as a reflective teal-blue ribbon
    // rather than flat white sky polygons.
    let far_water = smoothstep(35.0, 95.0, dist);
    let deep_river_col = mix(
        vec3<f32>(0.010, 0.022, 0.034),
        vec3<f32>(0.040, 0.112, 0.118) * (0.64 + 0.36 * csh),
        day,
    );
    let body_weight = far_water * (1.0 - fresnel);
    var opacity = clamp(fresnel + body_weight, 0.0, 1.0);
    var color = refl_col * fresnel + deep_river_col * body_weight + glint;
    let splash = (rain_ring_crest * 0.095 + rain_crown * 0.29) * (0.28 + day * 0.72);
    let shore = (1.0 - smoothstep(0.0, 0.12, clean_depth)) * smoothstep(0.62, 0.86, rip_h);
    // Keep PDE foam strictly high-frequency cellular flecks (never a smooth milky sheet)
#ifdef WEB_PERF
    let pde_cell = 0.9;
#else
    let pde_cell = swell(p * 22.0 - vec2<f32>(0.3, 0.8) * t).x;
#endif
    let patch_f = smoothstep(0.45, 0.90, patch_foam) * smoothstep(0.58, 0.86, pde_cell) * 0.14;
    let foam = clamp(max(max(max(shore * 0.16, boulder_foam), patch_f), wade_foam) + splash, 0.0, 0.86);
    let foam_col = mix(vec3<f32>(0.18, 0.25, 0.40), vec3<f32>(0.88, 0.92, 0.91), day) * csh;
    color = mix(color, foam_col, foam);
    opacity = mix(opacity, 1.0, foam);

    let fog_day = mix(vec3<f32>(0.54, 0.61, 0.70), vec3<f32>(0.46, 0.50, 0.55), overcast);
    var fog_night = mix(vec3<f32>(0.032, 0.052, 0.095), vec3<f32>(0.028, 0.042, 0.072), overcast);
    fog_night = mix(fog_night, vec3<f32>(0.16, 0.11, 0.19), twilight * 0.55);
    var fog_col = mix(fog_night, fog_day, day);
    fog_col = mix(fog_col, vec3<f32>(0.84, 0.59, 0.42), dusk * (0.88 - 0.22 * overcast));
    let sun_dot = max(dot(-V, sun_dir), 0.0);
    fog_col += vec3<f32>(1.0, 0.82, 0.56) * pow(sun_dot, 8.0) * (0.06 + 0.32 * dusk) * day * (1.0 - 0.72 * overcast);

    let fog_d = max(dist - 78.0, 0.0);
    let fog_t = clamp(1.0 - exp(-fog_d * mix(0.00125 + 0.00055 * overcast, 0.0024, 1.0 - day) * 1.12), 0.0, 0.94);
    let above_alpha = mix(opacity, 1.0, fog_t) * bank_mask;
    let above_rgb = mix(color / max(opacity, 0.001), fog_col, fog_t);

    // --- Underwater underside: exact dielectric Fresnel F(max(c, 1e-4), 1.34) for branchless
    // Snell's window + TIR past 48.27 deg + Jerlov extinction ---
    var final_rgb = above_rgb;
    var final_alpha = above_alpha;
    if under > 0.001 {
        let Nb = -N;
        let c = max(dot(V, Nb), 1e-4);
        let F_under = dielectric_fresnel(c, 1.34);
        let T = normalize(refract(-V, Nb, 1.34) + vec3<f32>(0.0, 1e-5, 0.0));

        // Inside Snell's window: refracted sky & sun overhead
        let refr_sky = eval_sky(vec3<f32>(T.x, max(T.y, 0.01), T.z), sun_dir, day, dusk, overcast);
        let sun_align = max(dot(T, sun_dir), 0.0);
        let sun_disc = sun_col * (pow(sun_align, 180.0) * 1.4 + pow(sun_align, 18.0) * 0.22) * csh * (1.0 - 0.65 * overcast);
        let window_col = (refr_sky * 1.08 + sun_disc) * vec3<f32>(0.84, 0.98, 0.97);

        // Outside Snell's window: dark Jerlov-tinted wavy TIR of underwater volume & caustics
        let R_uw = reflect(-V, Nb);
        let tir_depth = smoothstep(-0.75, 0.0, R_uw.y);
        let caustic_tir = eval_caustics(p + slope * 1.8, t, 0.55);
        let tir_deep = mix(vec3<f32>(0.005, 0.016, 0.024), vec3<f32>(0.016, 0.088, 0.094), day);
        let tir_shallow = mix(vec3<f32>(0.010, 0.028, 0.038), vec3<f32>(0.044, 0.158, 0.154), day);
        let tir_col = mix(tir_deep, tir_shallow, tir_depth)
            + vec3<f32>(0.09, 0.24, 0.23) * (caustic_tir * 0.44 * day * csh)
            + vec3<f32>(0.10, 0.20, 0.22) * (clamp(length(slope) * 1.35, 0.0, 0.42) * day);

        // Subtle silvery sheen right along the 48.27 deg critical angle ring (cos(48.27 deg) ~= 0.6656)
        let crit_rim = exp(-pow((c - 0.6656) / 0.050, 2.0)) * (0.20 + 0.42 * day);
        var uw_surf = mix(window_col, tir_col, F_under) + vec3<f32>(0.22, 0.38, 0.40) * crit_rim;

        // Jerlov extinction along sightline from eye to underside of water surface
        let surf_turb = clamp(0.20 + weather_info.x * 0.40 + weather_info.y * 0.35, 0.0, 1.0);
        let mu = jerlov_mu(surf_turb);
        let transmit = exp(-mu * dist);
        let uw_scatter = mix(vec3<f32>(0.006, 0.018, 0.026), vec3<f32>(0.024, 0.124, 0.120), day);
        uw_surf = mix(uw_scatter, uw_surf, transmit);

        // Transparent inside Snell's window center so real sky/trees/character show overhead;
        // smoothly opaque wavy TIR ceiling outside critical angle and with distance.
        let dist_fog_a = 1.0 - exp(-dist * 0.11);
        let base_a = mix(0.18, 0.94, F_under);
        let below_alpha = clamp(mix(base_a, 1.0, dist_fog_a), 0.18, 1.0);

        final_rgb = mix(above_rgb, uw_surf, under);
        final_alpha = mix(above_alpha, below_alpha, under);
    }

    // Feather grazing edge-on meniscus when the camera straddles the ~0.33 m waterline band
    // so there is zero hard opaque teal slab slicing horizontally across the screen.
    let straddle = 4.0 * submerged * (1.0 - submerged);
    if straddle > 0.001 {
        let meniscus_feather = mix(1.0, smoothstep(0.015, 0.14, abs(V.y)) * 0.70 + 0.30, straddle);
        final_alpha *= meniscus_feather;
    }

    return vec4<f32>(final_rgb, final_alpha * (1.0 - smoothstep(282.0, 322.0, p.y)));
}
#endif
