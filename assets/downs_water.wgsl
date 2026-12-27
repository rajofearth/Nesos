// Opaque refracted bed and a single alpha-blended interface. Opaque
// underwater meshes share the bed's optical model and hardware depth.
#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
}
#import "downs_mountains.wgsl"::mountain_height

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> lighting: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> sky_state: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> focus: vec4<f32>;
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

// Apparent depth d' = d * tan(theta_water) / tan(theta_air).
// Iterate twice with the apparent position for close, oblique sightlines.
// When viewing from underwater (eye.y <= 0.0), uniformly scale submerged
// sightline distances by 0.78 along the view ray so the bed + submerged props
// stay strictly in front of the coarser terrain mesh at every grazing angle
// (zero Z-fighting stripes) with zero screen distortion and exact depth order.
fn apparent_position(p: vec3<f32>, eye: vec3<f32>, t: f32) -> vec3<f32> {
    if eye.y <= 0.0 {
        let sub_w = smoothstep(0.0, -0.08, p.y);
        if sub_w <= 0.001 { return p; }
        let to_eye = eye - p;
        return p + to_eye * (0.22 * sub_w);
    }
    if p.y >= 0.0 { return p; }
    let eta = 1.0 / 1.333;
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
    let caustic_col = vec3<f32>(0.82, 1.04, 0.96);

    if eye_pos.y <= 0.0 {
        // True underwater view: Beer-Lambert exponential absorption along full sightline
        // + vertical sun attenuation + rich teal-green aquatic volume scatter + caustics.
        let eye_dist = length(eye_pos - p);
        let dist_fade = exp(-eye_dist * 0.075);
        let sun_pen = exp(-vec3<f32>(0.34, 0.12, 0.09) * depth);
        let lit = rgb * (sun_pen + caustic_col * (caustic * 0.85 * sun * day * dist_fade));
        let transmit = exp(-vec3<f32>(0.42, 0.14, 0.10) * eye_dist);
        let scatter = mix(
            vec3<f32>(0.007, 0.020, 0.030),
            vec3<f32>(0.030, 0.135, 0.145) * (0.68 + 0.32 * sun),
            day,
        );
        return mix(scatter, lit, transmit);
    }

    // Above-water view looking down through the interface.
    let path = depth * inverseSqrt(1.0 - (1.0 - V.y * V.y) / (1.333 * 1.333));
    let transmit = exp(-vec3<f32>(0.58, 0.34, 0.38) * path);
    let haze = mix(vec3<f32>(0.008, 0.018, 0.030), vec3<f32>(0.032, 0.092, 0.090), day);
    let light = vec3<f32>(1.0) + caustic_col * (caustic * 0.68 * sun * day);
    return mix(haze, rgb * light, transmit);
}

#ifndef RIVER_SURFACE
@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let raw = v.position.xz;
    let uw = view.world_position.y <= 0.0;
    let span = select(125.0, 165.0, uw);
    let xz = focus.xz + raw * (13.0 + span * dot(raw, raw));
    let p = vec3<f32>(xz.x, terrain_height(xz), xz.y);
    out.world_position = vec4<f32>(p, 1.0);
    // When underwater, apply the full 0.78 sightline pull right up to the shoreline
    // so shallow submerged bank vertices never fight with the coarser terrain grid.
    let clip_p = select(
        apparent_position(p, view.world_position, focus.y),
        p + (view.world_position - p) * 0.22,
        uw && p.y < 0.0,
    );
    out.position = position_world_to_clip(clip_p);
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
    let day = lighting.w;
    // Short travelling wavelets refract the pebble detail more finely
    // than the shared geometric refraction of the bed and the fish.
    let wave = swell(p.xz * 1.72 - focus.y * vec2<f32>(0.63, 1.46));
    let refr_scale = select(0.006, 0.0, view.world_position.y <= 0.0);
    let uv = p.xz * 0.55 + wave.yz * min(1.0, -p.y) * refr_scale;
    let stones = textureSample(pebbles_tex, linear_sampler, uv).rgb;
    let shade = textureSampleLevel(woods, linear_sampler, fract(p.xz / 1024.0), 0.0).r;
    let sun = (1.0 - shade * 0.75) * (1.0 - 0.74 * weather_info.z);
    let diffuse = mix(vec3<f32>(0.055, 0.08, 0.14), vec3<f32>(0.32, 0.36, 0.39)
        + vec3<f32>(1.55, 1.37, 1.08) * sun * max(lighting.y, 0.0), day);
    let bed = stones * vec3<f32>(0.80, 0.77, 0.64) * diffuse;
    return vec4<f32>(underwater(bed, p, view.world_position, V, focus.y, day, sun), 1.0);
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
    for (var i = 0; i < 4; i++) {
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
    if rise < 0.28 && hit.a < 0.99 {
        let near = mountain_height(p + ray.xz * 2650.0) / 2650.0;
        let far = mountain_height(p + ray.xz * 4650.0) / 4650.0;
        let ridge = smoothstep(-0.012, 0.012, max(near, far) - rise);
        let haze = smoothstep(-0.015, 0.035, far - near);
        let rock = mix(vec3<f32>(0.12, 0.16, 0.18), vec3<f32>(0.27, 0.32, 0.39), haze);
        hit += vec4<f32>(mix(ambient, rock * (0.75 + 0.40 * lit), day), 1.0) * ((1.0 - hit.a) * ridge);
    }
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
    let world_xz = focus.xz + raw * (28.0 + 720.0 * r * r);
    let t = focus.y;
    let bed_y = terrain_height(world_xz);
    let near = (1.0 - smoothstep(18.0, 75.0, length(world_xz - view.world_position.xz)))
             * smoothstep(0.04, 0.24, -bed_y);
    let w = sin(world_xz.x * 0.55 + world_xz.y * 0.42 - t * 2.2) * 0.025 * near;
    let head = sample_current(world_xz).z;
    let world_pos = vec3<f32>(world_xz.x, w + head * 0.042, world_xz.y);
    out.world_position = vec4<f32>(world_pos, 1.0);
    out.position = position_world_to_clip(world_pos);
    // Pass bed_y via world_normal.x so fragment skips 7 snoise/px terrain_height() evaluation!
    out.world_normal = vec3<f32>(bed_y, 1.0, 0.0);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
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
        let chop = swell(turn * (adv_a * 5.8 + vec2<f32>(3.1, -4.7))) * wa
                 + swell(turn * (adv_b * 5.8 + vec2<f32>(3.1, -4.7))) * wb;
        let stat = swell(turn * (p * 1.45 + vec2<f32>(7.7, 2.1)) * 2.4);
        slope += (rip.yz * 0.056 + transpose(turn) * chop.yz * 0.036 + transpose(turn) * stat.yz * 0.024) * rip_fade;
        rip_h = rip.x * 0.50 + chop.x * 0.30 + stat.x * 0.20;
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
        let grain = swell(a * 34.0).x * wa + swell(b * 34.0).x * wb;
        let detail = 1.0 - smoothstep(0.006, 0.033, footprint);
        let bubbles = mix(clusters, grain, 0.46 * detail);
        let froth = smoothstep(0.42, 0.75, bubbles + 0.20 * (rip_h - 0.5));
        // Feather the flow-map margins separately from the small bubble detail.
        let rim = smoothstep(0.015, 0.91, collar);
        let wake = smoothstep(0.02, 0.94, lee) * smoothstep(0.24, 0.81, eddy.x);
        boulder_foam = (rim * (0.025 + 0.76 * froth) + wake * froth * 0.32) * rip_fade;
    }

    // 32x32 moving shallow-water PDE wake/ripple patch (wading, boulder current hits, fish rings)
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

    // Crisp analytic wading body-collar foam ring + trailing Kelvin V-wake around the wading traveler
    var wade_foam = 0.0;
    let wade_amt = wade_data[1].x;
    if wade_amt > 0.01 && dist < 48.0 {
        let wader_xz = wade_data[0].xy;
        let wader_vel = wade_data[0].zw;
        let w_speed = wade_data[1].z;
        let w_energy = wade_data[1].w;
        let rel = p - wader_xz;
        let r_body = length(rel);
        if r_body < 9.5 {
            let radial = rel / max(r_body, 0.001);
            let foam_n = swell(p * 6.8 - vec2<f32>(0.4, 0.9) * t).x;
            // Subtle body-collar foam ring & concentric ripples hugging the legs/hips
            let collar_band = exp(-pow((r_body - 0.38) / 0.19, 2.0));
            let ring_wave = sin(r_body * 14.5 - t * 6.2);
            let ring_env = exp(-r_body * 0.72) * smoothstep(0.14, 0.34, r_body);
            slope += radial * (ring_wave * ring_env * (0.12 + 0.14 * w_energy) * wade_amt);
            wade_foam = max(wade_foam, collar_band * smoothstep(0.24, 0.72, foam_n + 0.36 * w_energy) * (0.34 + 0.44 * w_energy) * wade_amt);

            // Trailing Kelvin V-wake behind moving traveler
            if w_speed > 0.12 || w_energy > 0.08 {
                let fwd = normalize(wader_vel + vec2<f32>(0.0001, 0.0));
                let side = vec2<f32>(-fwd.y, fwd.x);
                let behind = -dot(rel, fwd);
                let across = abs(dot(rel, side));
                if behind > -0.25 && behind < 8.5 {
                    let kelvin_tan = 0.354 + 0.06 * clamp(w_speed / 4.5, 0.0, 1.0);
                    let arm_x = 0.24 + max(behind, 0.0) * kelvin_tan;
                    let arm_dist = abs(across - arm_x);
                    let arm_w = 0.16 + max(behind, 0.0) * 0.075;
                    let behind_env = smoothstep(-0.25, 0.28, behind) * exp(-max(behind, 0.0) * 0.34);
                    let arm_env = exp(-pow(arm_dist / arm_w, 2.0)) * behind_env;
                    let arm_phase = (across - arm_x) * 11.5 - behind * 3.8 - t * 4.5;
                    let arm_dir = normalize(side * sign(dot(rel, side) + 0.0001) - fwd * kelvin_tan);
                    let move_strength = clamp(w_speed * 0.38 + w_energy * 0.55, 0.0, 1.25) * wade_amt;
                    slope += arm_dir * (cos(arm_phase) * arm_env * 0.28 * move_strength);
                    let v_froth = smoothstep(0.30, 0.76, foam_n + 0.24 * sin(arm_phase));
                    wade_foam = max(wade_foam, arm_env * v_froth * 0.52 * move_strength);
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
    let sun_dir = normalize(lighting.xyz);
    let day = clamp(lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, lighting.y)) * day;
    let cd = textureSampleLevel(clouds_tex, linear_sampler, p / 520.0 - sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.36 * day * smoothstep(0.84 - sky_state.z, 1.12 - sky_state.z, cd);
    let sun_col = mix(vec3<f32>(0.32, 0.44, 0.68), mix(vec3<f32>(1.65, 1.48, 1.24), vec3<f32>(2.10, 0.96, 0.42), dusk), day);

    // === UNDERWATER UNDERSIDE: Snell's Window + Wavy Total Internal Reflection (TIR) ===
    if !is_front {
        let N_down = -N;
        let cos_i = clamp(dot(V, N_down), 0.0, 1.0);
        // Critical angle for water (n=1.333) -> air (n=1.0): cos(48.6 deg) ~= 0.66122
        let cos_crit = 0.66122;
        let sin2_i = max(0.0, 1.0 - cos_i * cos_i);
        let sin2_t = (1.333 * 1.333) * sin2_i;

        // Inside Snell's window: refracted sky & sun overhead
        let cos_t = sqrt(max(1.0 - sin2_t, 0.0));
        let T = normalize(1.333 * (-V) + (1.333 * cos_i - cos_t) * N_down);
        let refr_sky = eval_sky(vec3<f32>(T.x, max(T.y, 0.01), T.z), sun_dir, day, dusk, overcast);
        let sun_align = max(dot(T, sun_dir), 0.0);
        let sun_disc = sun_col * (pow(sun_align, 180.0) * 1.4 + pow(sun_align, 18.0) * 0.22) * csh * (1.0 - 0.65 * overcast);
        let window_col = (refr_sky * 1.12 + sun_disc) * vec3<f32>(0.84, 0.98, 0.97);

        // Outside Snell's window: wavy dark-teal Total Internal Reflection of underwater depth
        let R_uw = reflect(-V, N_down);
        let tir_depth = smoothstep(-0.75, 0.0, R_uw.y);
        let caustic_tir = eval_caustics(p + slope * 1.8, t, 0.55);
        let tir_deep = mix(vec3<f32>(0.006, 0.018, 0.026), vec3<f32>(0.018, 0.095, 0.105), day);
        let tir_shallow = mix(vec3<f32>(0.012, 0.032, 0.044), vec3<f32>(0.055, 0.185, 0.180), day);
        let tir_col = mix(tir_deep, tir_shallow, tir_depth)
            + vec3<f32>(0.10, 0.26, 0.25) * (caustic_tir * 0.45 * day * csh)
            + vec3<f32>(0.12, 0.24, 0.26) * (clamp(length(slope) * 1.4, 0.0, 0.45) * day);

        // Smooth liquid transition across Snell's critical-angle ring + silvery rim sheen
        let in_window = smoothstep(cos_crit - 0.035, cos_crit + 0.045, cos_i);
        let f_uw = select(1.0, 0.04 + 0.96 * pow(1.0 - cos_t, 4.0), sin2_t < 1.0);
        let tir_weight = mix(1.0, f_uw, in_window);
        let crit_rim = exp(-pow((cos_i - cos_crit) / 0.055, 2.0)) * (0.28 + 0.52 * day);

        var uw_surf = mix(window_col, tir_col, tir_weight) + vec3<f32>(0.24, 0.42, 0.44) * crit_rim;

        // Beer-Lambert underwater absorption along sightline from eye to water ceiling
        let transmit = exp(-vec3<f32>(0.42, 0.14, 0.10) * dist);
        let uw_scatter = mix(vec3<f32>(0.007, 0.020, 0.030), vec3<f32>(0.030, 0.135, 0.145), day);
        uw_surf = mix(uw_scatter, uw_surf, transmit);

        // Transparent inside Snell's window center so real sky/trees/ducks show overhead;
        // fully opaque wavy TIR ceiling outside critical angle and at distance.
        let dist_fog_a = 1.0 - exp(-dist * 0.11);
        let base_a = mix(0.20, 1.0, tir_weight);
        let uw_alpha = clamp(mix(base_a, 1.0, dist_fog_a), 0.20, 1.0);
        return vec4<f32>(uw_surf, uw_alpha);
    }

    let R = reflect(-V, N);
    let ndv = clamp(dot(V, N), 0.0, 1.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - ndv, 5.0);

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
    let wake_glint = 1.0 + clamp(abs(patch_h) * 11.0 + boulder_wake * 0.35 + wade_foam * 1.1 + rain_ring_crest * 1.4, 0.0, 1.8);
    let glint_vis = mix(0.85, 1.0, day) * (1.0 - 0.65 * overcast) * (1.0 - land.a);
    let glint = sun_col * (pow(alignment, glint_sharp) * 1.15 + pow(alignment, 52.0) * 0.055) * wake_glint * csh * glint_vis;

    // Compose in premultiplied radiance. The hardware Blend pass takes
    // straight alpha, leaving the actual underwater depth buffer intact.
    let far_water = smoothstep(35.0, 95.0, dist);
    let reflection = mix(fresnel, 1.0, far_water);
    var opacity = reflection;
    var color = refl_col * reflection + glint;
    let splash = (rain_ring_crest * 0.095 + rain_crown * 0.29) * (0.28 + day * 0.72);
    let shore = (1.0 - smoothstep(0.0, 0.14, clean_depth)) * smoothstep(0.58, 0.83, rip_h);
    let patch_f = smoothstep(0.28, 0.82, patch_foam) * 0.44;
    let foam = clamp(max(max(max(shore * 0.18, boulder_foam), patch_f), wade_foam) + splash, 0.0, 0.92);
    let foam_col = mix(vec3<f32>(0.16, 0.23, 0.38), vec3<f32>(0.80, 0.86, 0.84), day) * csh;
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
    let fog_t = 1.0 - exp(-fog_d * mix(0.00125 + 0.00055 * overcast, 0.0024, 1.0 - day) * 1.12);
    color = mix(color, fog_col, clamp(fog_t, 0.0, 0.94));

    opacity = mix(opacity, 1.0, clamp(fog_t, 0.0, 0.94));
    return vec4<f32>(color / max(opacity, 0.001), opacity);
}
#endif
