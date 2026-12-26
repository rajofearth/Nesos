// GPU-instanced opaque AAA meadow grass shader (Bevy 0.17 Opaque3d custom pipeline).
// Multi-blade fanned tuft mesh instanced toroidally (~245k blades in 3 draw calls):
// - Two-scale Voronoi clumping + per-strand tuft fan (WeedsJS / Ghost of Tsushima)
// - Arc-length-preserving Quadratic Bezier bend + upward-blended rounded normals (zero black sticks!)
// - Live 2D spatial wind field texture (rolling gusts + curl eddies + damped springback)
// - Soft two-sided foliage wrap diffuse + sunlit backlit SSS + sweeping wind-wave grazing sheen!

#import bevy_pbr::mesh_view_bindings::{view, globals}
#import bevy_pbr::view_transformations::position_world_to_clip

struct GrassUniforms {
    lighting: vec4<f32>,    // xyz = sun dir, w = day
    sky_state: vec4<f32>,   // xy = cloud drift, z = cover, w = wind_strength
    focus: vec4<f32>,       // xz = wind center, y = time, w = gust_amp
    ring: vec4<f32>,        // x = grid_side, y = spacing, z = min_radius, w = max_radius
    style: vec4<f32>,       // x = width_mul, y = height_mul, z = mode (0=near,1=mid,2=plume), w = fade_span
    contact: vec4<f32>,     // xy = player xz, zw = player vel xz
    trail: array<vec4<f32>, 4>,
};

@group(3) @binding(0) var<uniform> grass: GrassUniforms;
@group(3) @binding(1) var wind_tex: texture_2d<f32>;
@group(3) @binding(2) var clouds_tex: texture_2d<f32>;
@group(3) @binding(3) var linear_sampler: sampler;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>, // x = across [-1..1], y = t [0..1], z = blade_id [0..3]
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) col_root: vec3<f32>,
    @location(3) col_tip: vec3<f32>,
    @location(4) params: vec4<f32>, // x = t, y = gust, z = plume_flag, w = dist
};

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(127.1, 311.7));
    let d = dot(q, q + 34.345);
    return fract(d * (q.x + q.y));
}

fn hash22(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(
        hash21(p),
        hash21(p + vec2<f32>(37.2, 17.9)),
    );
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

// Exact mirror of downs_terrain.wgsl & src/downs/mod.rs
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
    // Broad sweeping valley slopes rising gracefully from a grassy meadow floodplain into big hills.
    let valley = smoothstep(rw * 1.15, rw + 88.0, dx);
    let channel = smoothstep(rw * 0.58, rw * 1.22, dx);
    let bed_depth = -2.2 - 0.65 * (1.0 - smoothstep(0.0, rw * 0.65, dx));
    let floodplain = 1.05 + 0.45 * snoise(p * 0.016 + vec2<f32>(2.4, -3.1));
    let upland = mix(floodplain, max(h, 2.2), valley * valley);
    var y = mix(bed_depth, upland, channel);

    // Gentle shallow rain-puddle basins on lower meadow benches (distinct reflective pools!).
    let bench = smoothstep(rw * 1.35, rw * 2.0, dx) * (1.0 - smoothstep(1.6, 5.8, y));
    let puddle_n = snoise(p * 0.042 + vec2<f32>(31.4, -14.8));
    let puddle_dip = smoothstep(0.24, 0.72, puddle_n) * bench;
    y -= puddle_dip * 0.72;
    return y;
}

fn puddle_depth(p: vec2<f32>, y: f32) -> f32 {
    let rx = river_center(p.y);
    let rw = river_half_width(p.y);
    let dx = abs(p.x - rx);
    let bench = smoothstep(rw * 1.30, rw * 1.95, dx) * (1.0 - smoothstep(rw + 62.0, rw + 86.0, dx));
    let pn = snoise(p * 0.042 + vec2<f32>(31.4, -14.8));
    let basin = smoothstep(0.28, 0.68, pn) * bench;
    let level = 0.88 + 0.16 * snoise(p * 0.012 + vec2<f32>(5.0, 9.0));
    return (level - y) * basin;
}

fn terrain_normal_fast(p: vec2<f32>) -> vec3<f32> {
    let e = 0.9;
    let hl = terrain_height(p - vec2<f32>(e, 0.0));
    let hr = terrain_height(p + vec2<f32>(e, 0.0));
    let hd = terrain_height(p - vec2<f32>(0.0, e));
    let hu = terrain_height(p + vec2<f32>(0.0, e));
    return normalize(vec3<f32>(hl - hr, 2.0 * e, hd - hu));
}

fn voronoi_clump(p: vec2<f32>, scale: f32) -> vec4<f32> {
    let sp = p * scale;
    let i = floor(sp);
    let f = fract(sp);
    var best_d2 = 9.0;
    var best_cell = i;
    var best_vec = vec2<f32>(0.0);
    for (var oz: i32 = -1; oz <= 1; oz = oz + 1) {
        for (var ox: i32 = -1; ox <= 1; ox = ox + 1) {
            let n = vec2<f32>(f32(ox), f32(oz));
            let c = i + n;
            let o = hash22(c) * 0.82 + 0.09;
            let v = n + o - f;
            let d2 = dot(v, v);
            if d2 < best_d2 {
                best_d2 = d2;
                best_cell = c;
                best_vec = v;
            }
        }
    }
    return vec4<f32>(hash21(best_cell + vec2<f32>(13.7, 5.3)), best_vec.x, best_vec.y, sqrt(best_d2));
}

fn cull_vert() -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    out.world_pos = vec3<f32>(0.0);
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    out.col_root = vec3<f32>(0.0);
    out.col_tip = vec3<f32>(0.0);
    out.params = vec4<f32>(0.0);
    return out;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let grid_side = u32(grass.ring.x);
    let spacing = grass.ring.y;
    let min_r = grass.ring.z;
    let max_r = grass.ring.w;
    let mode = grass.style.z;
    let blade_id = v.position.z;

    let half_g = i32(grid_side / 2u);
    let ix = i32(v.instance_index % grid_side) - half_g;
    let iz = i32(v.instance_index / grid_side) - half_g;

    let cam_xz = view.world_position.xz;
    let cam_cell = vec2<i32>(floor(cam_xz / spacing));
    let cell = cam_cell + vec2<i32>(ix, iz);
    let cell_f = vec2<f32>(cell);

    let rand2 = hash22(cell_f + vec2<f32>(mode * 47.3, mode * 19.1));
    let rand3 = hash21(cell_f + vec2<f32>(91.7, 23.4));
    var tuft_xz = (cell_f + 0.08 + rand2 * 0.84) * spacing;

    let rel = tuft_xz - cam_xz;
    let dist2 = dot(rel, rel);
    if dist2 > max_r * max_r || (min_r > 0.0 && dist2 < min_r * min_r) {
        return cull_vert();
    }
    let dist = sqrt(dist2);

    // Quick view-cone frustum pre-cull (drops ~58% of offscreen tufts before rasterization).
    let cam_fwd = -vec3<f32>(view.world_from_view[2].x, view.world_from_view[2].y, view.world_from_view[2].z);
    let fwd_xz = normalize(vec2<f32>(cam_fwd.x, cam_fwd.z) + vec2<f32>(1e-5, 0.0));
    let dir_to_tuft = rel / max(dist, 0.001);
    if dist > 4.5 && dot(dir_to_tuft, fwd_xz) < 0.14 {
        return cull_vert();
    }

    // Voronoi clumping (~2.8 m clusters) pulls tufts naturally into organic waving meadows.
    let clump_broad = voronoi_clump(tuft_xz, 0.34);
    tuft_xz += clump_broad.yz * (0.26 * (1.0 - smoothstep(0.0, 0.9, clump_broad.w)));

    // Fan each strand slightly outward from the tuft root for lush overlapping volume!
    let strand_hash = hash22(cell_f + vec2<f32>(blade_id * 19.3 + 5.1, blade_id * 31.7 + 2.9));
    let fan_ang = blade_id * 1.570796 + rand2.x * 6.283185 + (strand_hash.x - 0.5) * 0.9;
    let fan_rad = (0.04 + 0.12 * strand_hash.y) * mix(1.0, 2.2, smoothstep(14.0, 75.0, dist));
    let world_xz = tuft_xz + vec2<f32>(cos(fan_ang), sin(fan_ang)) * fan_rad;

    let ground_y = terrain_height(world_xz);
    // Keep grass strictly out of river channel & standing meadow puddles.
    if ground_y < 0.28 || puddle_depth(world_xz, ground_y) > 0.015 {
        return cull_vert();
    }

    let fade_span = grass.style.w;
    var scale_fade = 1.0 - smoothstep(max_r - fade_span, max_r, dist);
    if min_r > 0.0 {
        scale_fade *= smoothstep(min_r, min_r + 6.0, dist);
    }
    let density_keep = mix(1.0, 0.36, smoothstep(max_r * 0.45, max_r * 0.95, dist));
    if rand3 > density_keep && mode < 1.5 {
        return cull_vert();
    }
    let is_plume = mode > 1.5;
    if is_plume && (clump_broad.x < 0.24 || rand3 > 0.55) {
        return cull_vert();
    }
    if scale_fade < 0.02 {
        return cull_vert();
    }

    // Sample live 2D spatial wind field (xy = horizontal velocity, z = gust pulse [0..1]).
    let wind_uv = clamp((world_xz - grass.focus.xz) / 256.0 + 0.5, vec2<f32>(0.01), vec2<f32>(0.99));
    let wsample = textureSampleLevel(wind_tex, linear_sampler, wind_uv, 0.0);
    let wind_vec = wsample.xy * grass.sky_state.w;
    let gust = wsample.z;

    let clump_h = mix(0.68, 1.38, clump_broad.x);
    let bank_reeds = 1.0 + 0.55 * (1.0 - smoothstep(0.28, 0.95, ground_y));
    let H = (0.34 + 0.30 * strand_hash.x) * clump_h * bank_reeds * grass.style.y * scale_fade;
    let base_w = (0.012 + 0.008 * strand_hash.y) * grass.style.x * mix(1.0, 2.55, smoothstep(10.0, 82.0, dist));

    let yaw = mix(fan_ang, clump_broad.x * 6.2831853, 0.38);
    let blade_dir = vec2<f32>(cos(yaw), sin(yaw));
    let blade_side = vec2<f32>(-blade_dir.y, blade_dir.x);

    // Player wake / footsteps.
    var wake = vec2<f32>(0.0);
    let to_p = world_xz - grass.contact.xy;
    let p_d2 = dot(to_p, to_p);
    if p_d2 < 1.15 {
        let p_d = sqrt(max(p_d2, 0.001));
        wake += (to_p / p_d) * (1.0 - smoothstep(0.10, 1.08, p_d)) * 0.85;
    }
    for (var ti: i32 = 0; ti < 4; ti = ti + 1) {
        let m = grass.trail[ti];
        if m.z > 0.01 {
            let td = world_xz - m.xy;
            let td2 = dot(td, td);
            if td2 < 0.81 {
                let len = sqrt(max(td2, 0.002));
                wake += (td / len) * (1.0 - smoothstep(0.08, 0.90, len)) * m.z * 0.72;
            }
        }
    }

    // Arc-length-preserving Quadratic Bezier bend + CryEngine detail flutter.
    let stiffness = mix(0.72, 1.34, strand_hash.y);
    let time = grass.focus.y;
    let flutter_phase = time * 4.5 + dot(world_xz, vec2<f32>(1.4, 2.0)) + strand_hash.x * 6.283;
    let flutter = (blade_side * sin(flutter_phase) + blade_dir * 0.4 * cos(flutter_phase * 1.31))
                * (0.030 + 0.058 * gust) * (1.0 - smoothstep(28.0, 80.0, dist));

    let static_lean = blade_dir * (H * (0.24 + 0.32 * strand_hash.x));
    let wind_disp = wind_vec * (H * 0.56 * stiffness) + flutter + wake * H * 0.95;
    let b = static_lean + wind_disp;
    let L = length(b);
    let S = min(L, 0.92 * H);
    let f_bend = clamp(L / max(H, 0.01), 0.0, 1.0);
    let tip_y = sqrt(max(H * H - S * S, 0.0)) * (1.0 - 0.08 * f_bend);

    let P1 = vec3<f32>(0.36 * b.x, 0.52 * H, 0.36 * b.y);
    let P2 = vec3<f32>(b.x, tip_y, b.y);

    let across = v.position.x;
    let t = v.position.y;
    let spine = 2.0 * (1.0 - t) * t * P1 + (t * t) * P2;
    let tangent = normalize(2.0 * (1.0 - t) * P1 + 2.0 * t * (P2 - P1) + vec3<f32>(0.0, 1e-4, 0.0));

    var width_taper = 1.0 - t * t;
    if is_plume {
        let is_flower = clump_broad.x > 0.74;
        width_taper = select(
            mix(0.28, 0.78, smoothstep(0.62, 0.86, t)) * (1.0 - 0.80 * smoothstep(0.87, 1.0, t)),
            mix(0.24, 1.75, smoothstep(0.78, 0.93, t)) * (1.0 - 0.55 * smoothstep(0.93, 1.0, t)),
            is_flower
        );
    }

    let side3 = vec3<f32>(blade_side.x, 0.0, blade_side.y);
    let local_pos = spine + side3 * (across * base_w * width_taper);

    // Upward-blended rounded blade normal (Ghost of Tsushima / SimonDev secret: blends hill normal
    // with curved blade normal so grass reads as lush luminous turf, NEVER black toothpicks!).
    let hill_n = terrain_normal_fast(world_xz);
    let raw_n = normalize(cross(side3, tangent) + vec3<f32>(0.0, 1e-4, 0.0));
    let up_n = select(-raw_n, raw_n, raw_n.y >= 0.0);
    let curved_n = normalize(up_n + side3 * (across * 0.32));
    let world_n = normalize(mix(hill_n, curved_n, 0.32 * smoothstep(0.0, 0.65, t)));

    var world_pos = vec3<f32>(world_xz.x, ground_y - 0.04, world_xz.y) + local_pos;

    // View-space edge-on thickening (zero aliasing / disappearing blades).
    let V_xz = normalize(cam_xz - world_xz + vec2<f32>(1e-5, 0.0));
    let grazing = 1.0 - abs(dot(V_xz, blade_dir));
    let cam_right = vec3<f32>(view.world_from_view[0].x, 0.0, view.world_from_view[0].z);
    let widen = grazing * grazing * base_w * 0.88 * (1.0 - t * 0.75);
    world_pos += normalize(cam_right + vec3<f32>(1e-5, 0.0, 0.0)) * (across * widen);

    // Rich European sunlit meadow palette matched seamlessly to downs_terrain.wgsl!
    let macro_n = snoise(world_xz * 0.013 + vec2<f32>(4.2, -7.1));
    let dry = clamp(smoothstep(-0.30, 0.62, macro_n + 0.22 * (ground_y / 24.0)) * 0.58 + (1.0 - clump_broad.x) * 0.42, 0.0, 1.0);
    var col_root = mix(vec3<f32>(0.045, 0.112, 0.018), vec3<f32>(0.092, 0.128, 0.024), dry);
    var col_tip = mix(vec3<f32>(0.135, 0.265, 0.036), vec3<f32>(0.325, 0.255, 0.062), dry);
    // Occasional sunlit golden dry-grass strand inside green clumps (KCD color depth).
    if !is_plume && strand_hash.y > 0.82 {
        col_tip = mix(col_tip, vec3<f32>(0.36, 0.27, 0.075), 0.75);
    }
    let strand_var = 0.84 + 0.34 * strand_hash.x;
    col_root *= strand_var;
    col_tip *= strand_var;

    var plume_flag = 0.0;
    if is_plume {
        plume_flag = 1.0;
        if clump_broad.x > 0.74 {
            let flower_col = select(vec3<f32>(0.90, 0.88, 0.78), vec3<f32>(0.92, 0.32, 0.04), strand_hash.y > 0.45);
            col_tip = mix(col_tip, flower_col, smoothstep(0.75, 0.92, t));
        } else {
            col_tip = mix(vec3<f32>(0.20, 0.22, 0.05), vec3<f32>(0.48, 0.34, 0.10), smoothstep(0.45, 0.92, t));
        }
    }

    var out: VertexOutput;
    out.clip_position = position_world_to_clip(world_pos);
    out.world_pos = world_pos;
    out.world_normal = world_n;
    out.col_root = col_root;
    out.col_tip = col_tip;
    out.params = vec4<f32>(t, gust, plume_flag, dist);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_pos;
    let t = in.params.x;
    let gust = in.params.y;
    let dist = in.params.w;

    let to_eye = view.world_position - p;
    let V = normalize(to_eye);
    let N = normalize(in.world_normal);

    let sun_dir = normalize(grass.lighting.xyz);
    let day = clamp(grass.lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, grass.lighting.y)) * day;

    // Shared moving cloud shadow over the rolling hills.
    let cd = textureSampleLevel(clouds_tex, linear_sampler, p.xz / 520.0 - grass.sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.48 * day * smoothstep(0.84 - grass.sky_state.z, 1.12 - grass.sky_state.z, cd);

    // Soft natural root occlusion (0.42 -> 1.0 so roots stay lush emerald-shadowed, never pitch black!).
    let root_ao = mix(0.42, 1.0, smoothstep(0.0, 0.68, t));
    let albedo = mix(in.col_root, in.col_tip, smoothstep(0.06, 0.92, t));

    // Two-sided soft foliage diffuse + vivid backlit subsurface scattering + rolling wind-wave sheen!
    let raw_dot = dot(N, sun_dir);
    let ndl = clamp(raw_dot * 0.62 + 0.38, 0.14, 1.0);
    let sss = pow(clamp(dot(-V, normalize(sun_dir + N * 0.20)), 0.0, 1.0), 3.0) * (0.30 + 0.70 * t) * 0.72;
    let H = normalize(sun_dir + V);
    let sheen = pow(clamp(dot(N, H), 0.0, 1.0), 12.0) * t * (0.16 + 0.52 * gust);

    let sun_col = mix(vec3<f32>(0.16, 0.22, 0.38), mix(vec3<f32>(1.65, 1.46, 1.18), vec3<f32>(2.15, 0.92, 0.36), dusk), day);
    let hemi_sky = mix(vec3<f32>(0.02, 0.04, 0.08), mix(vec3<f32>(0.42, 0.56, 0.76), vec3<f32>(0.55, 0.38, 0.42), dusk), day);
    let hemi_gnd = mix(vec3<f32>(0.01, 0.015, 0.01), vec3<f32>(0.14, 0.19, 0.06), day);
    let ambient = mix(hemi_gnd, hemi_sky, N.y * 0.5 + 0.5);

    var color = albedo * root_ao * (ambient + sun_col * csh * (ndl + sss))
              + sun_col * csh * vec3<f32>(0.85, 0.92, 0.45) * sheen * root_ao;

    // Exact atmospheric fog match to downs_terrain.wgsl & downs_sky.wgsl.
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
