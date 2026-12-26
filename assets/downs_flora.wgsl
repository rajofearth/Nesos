// Ultra-lean GPU-instanced meadow under-grass carpet & botanical flora shader.
// Designed specifically for Adreno X1-45 mobile tile-based GPU:
//   - `vs_undergrass`: only 2 vertex texture fetches (terrain + woods), analytical breeze wave,
//     wide ground-hugging splayed blades filling bare soil gaps underneath tall fescue.
//   - `vs_flora`: CPU-pre-culled ecological flora (clover mats, compact rosettes, wildflower drifts,
//     ground-hugging meadow blooms, damp-ground broad sedge & reddish sorrel), only 3 VS fetches.
//   - `fragment`: matches downs_grass.wgsl SH diffuse irradiance probe, sun/sunset lighting,
//     cloud shadows, canopy shade, and backlit translucency without dead fog or heavy GGX AA.

#import bevy_pbr::mesh_view_bindings::{view, globals}
#import bevy_pbr::view_transformations::position_world_to_clip

struct GrassUniforms {
    lighting: vec4<f32>,    // xyz = sun dir, w = day
    sky_state: vec4<f32>,   // xy = cloud drift, z = cover, w = wind_strength
    focus: vec4<f32>,       // xz = wind_tex center, y = time, w = unused
    field_focus: vec4<f32>, // xz = terrain_tex center, y = terrain_span (256.0), w = wind_span (256.0)
    ring: vec4<f32>,        // x = grid_side, y = spacing, z = min_radius, w = max_radius
    style: vec4<f32>,       // x = width_mul, y = height_mul, z = mode, w = fade_span
    contact: vec4<f32>,     // xy = player xz, zw = player vel xz
    trail: array<vec4<f32>, 4>,
};

@group(3) @binding(0) var<uniform> grass: GrassUniforms;
@group(3) @binding(1) var wind_tex: texture_2d<f32>;
@group(3) @binding(2) var clouds_tex: texture_2d<f32>;
@group(3) @binding(3) var linear_sampler: sampler;
@group(3) @binding(4) var terrain_tex: texture_2d<f32>;
@group(3) @binding(5) var clump_tex: texture_2d<f32>;
@group(3) @binding(6) var woods: texture_2d<f32>;

struct Vertex {
    @location(2) cell: vec2<f32>,
    @location(0) position: vec3<f32>,
    @location(1) extra: vec4<f32>, // x = across [-1..1], y = t [0..1], z = strand_id, w = part_id
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) base_col: vec3<f32>,
    @location(3) look_a: vec4<f32>, // x = root_ao, y = sheen, z = translucency, w = dist
    @location(4) t_val: f32,
};

const TAU: f32 = 6.283185307;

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

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn straw_of(color: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(color, vec3<f32>(0.3, 0.59, 0.11))) * vec3<f32>(1.24, 1.05, 0.56);
}

/// Shared organic meadow micro-patch field (matches downs_grass.wgsl):
///   x = exposed-soil / worn-track openness [0..1]
///   y = natural height patch factor [0.44..1.72]
fn meadow_patches(p: vec2<f32>) -> vec2<f32> {
    let warp = vec2<f32>(vnoise(p * 0.09 + vec2<f32>(4.1, 9.2)), vnoise(p * 0.09 + vec2<f32>(17.3, 2.7))) - 0.5;
    let q = p + warp * 5.2;
    let broad = vnoise(q * 0.11 + vec2<f32>(1.7, -3.4));
    let detail = vnoise(q * 0.31 + vec2<f32>(-8.2, 5.1));
    let turf_mix = broad * 0.64 + detail * 0.36;
    let bare = smoothstep(0.75, 0.90, turf_mix);
    let tussock = vnoise(p * 0.23 + vec2<f32>(21.4, -14.8));
    let h_raw = broad * 0.52 + tussock * 0.48;
    let h_mul = mix(0.44, 1.68, smoothstep(0.16, 0.86, h_raw)) + smoothstep(0.74, 0.94, detail) * 0.24;
    return vec2<f32>(bare, h_mul);
}

fn local_wind_gust(p: vec2<f32>, time: f32, wind_vec: vec2<f32>, gust: f32) -> vec2<f32> {
    let wlen = length(wind_vec);
    let wdir = select(vec2<f32>(0.78, -0.62), wind_vec / max(wlen, 1e-4), wlen > 1e-4);
    let wperp = vec2<f32>(-wdir.y, wdir.x);
    let along = dot(p, wdir);
    let across = dot(p, wperp);
    let wave1 = sin(along * 0.42 - time * 2.35 + sin(across * 0.28 + time * 0.75) * 1.4) * 0.5 + 0.5;
    let wave2 = sin(along * 0.95 - time * 3.80 - across * 0.55) * 0.5 + 0.5;
    let eddy = sin(across * 0.68 + along * 0.31 - time * 1.95) * cos(along * 0.52 - across * 0.44 + time * 1.35);
    let gust_scale = (0.38 + 0.92 * wave1 * wave1 + 0.45 * wave2) * (0.82 + 0.55 * gust);
    let cross_swirl = wperp * (eddy * (0.24 + 0.38 * wlen + 0.25 * gust));
    return wind_vec * gust_scale + cross_swirl;
}

fn cull_vert() -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    out.world_pos = vec3<f32>(0.0);
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    out.base_col = vec3<f32>(0.0);
    out.look_a = vec4<f32>(0.0);
    out.t_val = 0.0;
    return out;
}

fn compute_wake(tuft_xz: vec2<f32>, dist: f32) -> vec2<f32> {
    var wake = vec2<f32>(0.0);
    if dist < 10.0 {
        let to_p = tuft_xz - grass.contact.xy;
        let p_d2 = dot(to_p, to_p);
        if p_d2 < 1.15 {
            let p_d = sqrt(max(p_d2, 0.001));
            wake += (to_p / p_d) * (1.0 - smoothstep(0.10, 1.08, p_d)) * 0.85;
        }
        for (var ti: i32 = 0; ti < 4; ti = ti + 1) {
            let m = grass.trail[ti];
            if m.z > 0.01 {
                let td = tuft_xz - m.xy;
                let td2 = dot(td, td);
                if td2 < 0.81 {
                    let len = sqrt(max(td2, 0.002));
                    wake += (td / len) * (1.0 - smoothstep(0.08, 0.90, len)) * m.z * 0.72;
                }
            }
        }
    }
    return wake;
}

// ============================================================================
// ENTRY 1: ULTRA-FAST SHORT DENSE GROUND-HUGGING UNDER-GRASS CARPET (Mode 6)
// Only 2 VS texture fetches (terrain_tex + woods) -> blazing fast on Adreno!
// ============================================================================
@vertex
fn vs_undergrass(v: Vertex) -> VertexOutput {
    let spacing = grass.ring.y;
    let max_r = grass.ring.w;

    let cam_xz = view.world_position.xz;
    let cam_fwd = -vec3<f32>(view.world_from_view[2].x, view.world_from_view[2].y, view.world_from_view[2].z);

    let cell_f = v.cell;
    let rand2 = hash22(cell_f + vec2<f32>(283.8, 114.6));
    let rand3 = hash21(cell_f + vec2<f32>(169.7, 23.4));
    let tuft_xz = (cell_f + 0.06 + rand2 * 0.88) * spacing;

    let rel = tuft_xz - cam_xz;
    let dist2 = dot(rel, rel);
    if dist2 > max_r * max_r {
        return cull_vert();
    }
    let dist = sqrt(dist2);

    let t_uv = (tuft_xz - grass.field_focus.xz) / grass.field_focus.y + 0.5;
    if t_uv.x < 0.01 || t_uv.x > 0.99 || t_uv.y < 0.01 || t_uv.y > 0.99 {
        return cull_vert();
    }
    let tf = textureSampleLevel(terrain_tex, linear_sampler, t_uv, 0.0);
    let ground_y = tf.r;
    let puddle_d = tf.a;
    if ground_y < 0.16 || puddle_d > 0.012 {
        return cull_vert();
    }
    let hill_n = normalize(vec3<f32>(tf.g, sqrt(max(1.0 - tf.g * tf.g - tf.b * tf.b, 0.04)), tf.b));
    let upland_t = smoothstep(5.5, 21.0, ground_y);
    let steep_slope = smoothstep(0.18, 0.38, 1.0 - hill_n.y);
    let bank_moisture = (1.0 - smoothstep(0.15, 2.6, ground_y)) + smoothstep(-0.25, 0.02, puddle_d) * 0.7;
    let patches = meadow_patches(tuft_xz);
    let dry_bare = patches.x * (1.0 - clamp(bank_moisture * 0.85, 0.0, 0.85));
    if rand3 > mix(0.97, 0.82, upland_t * 0.7) * (1.0 - steep_slope * 0.38) * (1.0 - dry_bare * 0.82) {
        return cull_vert();
    }

    let tree_cover = textureSampleLevel(woods, linear_sampler, fract(tuft_xz / 1024.0), 0.0).b;
    let scale_fade = (1.0 - 0.30 * tree_cover) * (1.0 - dry_bare * 0.48);
    let wake = compute_wake(tuft_xz, dist);

    let across = v.extra.x;
    let t = v.extra.y;
    let strand_id = v.extra.z;
    let is_sprawl = v.extra.w > 0.5;

    let strand_hash = hash22(cell_f + vec2<f32>(strand_id * 19.3 + 5.1, strand_id * 31.7 + 2.9));
    let strand_r3 = hash21(cell_f + vec2<f32>(strand_id * 53.1 + 11.4, strand_id * 7.3 + 41.2));

    let ang = rand2.x * TAU + strand_id * 1.2566 + (strand_hash.x - 0.5) * 0.55;
    let bdir = vec2<f32>(cos(ang), sin(ang));
    let root_off = bdir * (0.020 + 0.088 * strand_hash.y);
    let root_xz = tuft_xz + root_off;
    let inv_ny = 1.0 / max(hill_n.y, 0.35);

    let look_down = clamp(-cam_fwd.y, 0.0, 1.0);
    let macro_n = vnoise(tuft_xz * 0.24);
    let H = select(0.145 + 0.078 * strand_hash.x, 0.085 + 0.056 * strand_hash.x, is_sprawl)
          * mix(0.70, 1.28, clamp((patches.y - 0.44) / 1.25, 0.0, 1.0)) * (1.0 + 0.20 * clamp(bank_moisture, 0.0, 1.0)) * scale_fade * grass.style.y;

    // Fine-to-plush base taper (4.2-5.8 cm base on sprawling turf shoots, 2.8-4.0 cm on upright shoots -> natural blades, zero gaps!)
    let base_w = select(0.014 + 0.0055 * strand_hash.y, 0.021 + 0.008 * strand_hash.y, is_sprawl)
               * (1.0 + 0.20 * look_down) * grass.style.x;
    let width = base_w * (1.0 - t * 0.96);

    let to_eye_xz = normalize(cam_xz - root_xz + vec2<f32>(1e-5, 0.0));
    let facing = dot(bdir, to_eye_xz);
    let face = normalize(mix(bdir, to_eye_xz * select(-1.0, 1.0, facing >= 0.0), (1.0 - abs(facing)) * 0.38));
    let side3 = vec3<f32>(face.y, 0.0, -face.x);

    // Localized travelling gusts + per-blade stiffness variation (saves 1 VS texture fetch!)
    let time = grass.focus.y;
    let base_breeze = vec2<f32>(0.78, -0.62) * (grass.sky_state.w * 0.55);
    let breeze = local_wind_gust(root_xz, time, base_breeze, grass.sky_state.w * 0.4);
    let stiff = mix(0.35, 1.55, strand_hash.y * strand_hash.y);
    let splay = select(0.38 + 0.34 * strand_hash.y, 0.88 + 0.46 * strand_hash.y, is_sprawl);
    let flutter = sin(time * 4.8 + dot(root_xz, vec2<f32>(1.7, 2.3)) + strand_hash.x * TAU) * 0.010;
    let sway_xz = (bdir * (H * splay) + breeze * (H * select(0.32, 0.15, is_sprawl) * stiff) + wake * (H * 0.95)) * t;
    let total_off = root_off + sway_xz;
    let slope_dy = -(hill_n.x * total_off.x + hill_n.z * total_off.y) * inv_ny;
    let y_off = H * t * select(0.95, 0.70, is_sprawl) - min(length(sway_xz), H * 0.85) * 0.18 * t;

    let world_pos = vec3<f32>(tuft_xz.x + total_off.x, ground_y - 0.022 + slope_dy + y_off, tuft_xz.y + total_off.y)
                  + side3 * (across * width + flutter * t);
    let world_n = normalize(mix(hill_n, normalize(vec3<f32>(bdir.x * 0.28, 0.92, bdir.y * 0.28) + side3 * (across * 0.35)), 0.38));

    let macro_dry = clamp(smoothstep(0.22, 0.84, macro_n * 0.58 + upland_t * 0.36), 0.0, 1.0);
    let turf_match = mix(
        mix(vec3<f32>(0.095, 0.125, 0.048), vec3<f32>(0.155, 0.165, 0.068), macro_dry),
        vec3<f32>(0.058, 0.082, 0.036),
        clamp(bank_moisture * 0.65, 0.0, 0.7),
    );
    let r_col = mix(vec3<f32>(0.042, 0.088, 0.022), vec3<f32>(0.068, 0.094, 0.030), macro_dry * 0.80);
    var t_col = mix(vec3<f32>(0.172, 0.274, 0.062), vec3<f32>(0.242, 0.240, 0.076), macro_dry * 0.80);
    t_col = mix(t_col, vec3<f32>(0.115, 0.220, 0.052), clamp(bank_moisture * 0.55, 0.0, 0.55));

    let shade = mix(0.84, 1.14, macro_n) * (0.90 + 0.20 * strand_hash.x);
    var col = mix(r_col, t_col, pow(t, 0.72)) * shade;
    if strand_r3 > 0.93 {
        col = straw_of(col) * 0.86;
    }
    col *= 0.94 + 0.12 * (1.0 - abs(across));
    col = mix(col, turf_match, 0.32 * (1.0 - smoothstep(0.0, 0.38, t)));

    var out: VertexOutput;
    out.clip_position = position_world_to_clip(world_pos);
    out.world_pos = world_pos;
    out.world_normal = world_n;
    out.base_col = col;
    out.look_a = vec4<f32>(mix(0.18, 1.0, smoothstep(0.0, 0.68, t)), 0.12 * t, 0.68, dist);
    out.t_val = t;
    return out;
}

// ============================================================================
// ENTRY 2: CPU-PRE-CULLED ECOLOGICAL FLORA (Clover/Rosettes=2, Wildflowers=4, Blooms=7, Sedge=8)
// ============================================================================
@vertex
fn vs_flora(v: Vertex) -> VertexOutput {
    let spacing = grass.ring.y;
    let max_r = grass.ring.w;
    let mode = grass.style.z;
    let fade_span = grass.style.w;

    let cam_xz = view.world_position.xz;
    let cell_f = v.cell;
    let rand2 = hash22(cell_f + vec2<f32>(mode * 47.3, mode * 19.1));
    let rand3 = hash21(cell_f + vec2<f32>(mode * 83.7 + 13.1, mode * 29.3 + 5.7));
    var tuft_xz = (cell_f + 0.06 + rand2 * 0.88) * spacing;

    // Organic botanical flower colonies (mode 4 & 7): pull tightly toward Voronoi cluster centers
    // and cull outside colony cores so flowers grow in natural bouquets instead of grid intervals!
    var colony_core = 1.0;
    if mode > 3.0 && mode < 7.5 {
        let col_warp = vec2<f32>(vnoise(tuft_xz * 0.08 + vec2<f32>(3.1, 7.9)), vnoise(tuft_xz * 0.08 + vec2<f32>(-6.4, 2.2))) - 0.5;
        let cp = tuft_xz + col_warp * 4.5;
        let col_macro = vnoise(cp * 0.13 + vec2<f32>(12.7, -5.3));
        let col_pocket = vnoise(cp * 0.42 + vec2<f32>(-9.1, 14.6));
        let col_density = col_macro * 0.58 + col_pocket * 0.42;
        if col_density < 0.52 || rand3 > smoothstep(0.50, 0.78, col_density) {
            return cull_vert();
        }
        colony_core = smoothstep(0.50, 0.82, col_density);
        // Pull flowers inward toward local Voronoi bouquet centers to break up grid spacing
        let clump = textureSampleLevel(clump_tex, linear_sampler, tuft_xz / 10.5, 0.0);
        let pull = (clump.gb * 2.0 - 1.0) * (spacing * 0.72 * clump.a);
        tuft_xz += pull;
    }

    let rel = tuft_xz - cam_xz;
    let dist2 = dot(rel, rel);
    if dist2 > max_r * max_r {
        return cull_vert();
    }
    let dist = sqrt(dist2);

    let t_uv = (tuft_xz - grass.field_focus.xz) / grass.field_focus.y + 0.5;
    if t_uv.x < 0.01 || t_uv.x > 0.99 || t_uv.y < 0.01 || t_uv.y > 0.99 {
        return cull_vert();
    }
    let tf = textureSampleLevel(terrain_tex, linear_sampler, t_uv, 0.0);
    let ground_y = tf.r;
    let puddle_d = tf.a;
    if ground_y < 0.16 || puddle_d > select(0.008, 0.024, mode > 7.5) {
        return cull_vert();
    }
    let hill_n = normalize(vec3<f32>(tf.g, sqrt(max(1.0 - tf.g * tf.g - tf.b * tf.b, 0.04)), tf.b));
    let inv_ny = 1.0 / max(hill_n.y, 0.35);

    let bank_moisture = (1.0 - smoothstep(0.15, 2.6, ground_y)) + smoothstep(-0.25, 0.02, puddle_d) * 0.7;
    let upland_t = smoothstep(5.5, 21.0, ground_y);

    // Damp-ground sedge (mode 8) is gated to moist lower slopes, swales & puddle margins
    if mode > 7.5 {
        let damp_zone = (1.0 - smoothstep(0.4, 5.0, ground_y)) * 0.80 + smoothstep(-0.55, 0.02, puddle_d) * 1.15;
        if damp_zone < 0.25 {
            return cull_vert();
        }
    }

    let out_prob = 1.0 - smoothstep(max_r - fade_span, max_r, dist);
    var scale_fade = mix(0.78, 1.0, out_prob) * (1.0 - upland_t * 0.24);
    if mode > 3.0 && mode < 7.5 {
        let tree_cover = textureSampleLevel(woods, linear_sampler, fract(tuft_xz / 1024.0), 0.0).b;
        scale_fade *= 1.0 - 0.65 * tree_cover;
    }
    if scale_fade < 0.05 {
        return cull_vert();
    }

    let wind_uv = clamp((tuft_xz - grass.focus.xz) / grass.field_focus.w + 0.5, vec2<f32>(0.01), vec2<f32>(0.99));
    let wsample = textureSampleLevel(wind_tex, linear_sampler, wind_uv, 0.0);
    let wind_vec = local_wind_gust(tuft_xz, grass.focus.y, wsample.xy * grass.sky_state.w, wsample.z);
    let gust = wsample.z;
    let wake = compute_wake(tuft_xz, dist);

    // Fast analytical ecological species patch (0 texture fetches, uniform [0..1] spread across ~6 m patches!)
    let drift_species = smoothstep(0.22, 0.78, vnoise(tuft_xz * 0.14 + vec2<f32>(11.4, -7.8)));
    let macro_n = vnoise(tuft_xz * 0.24);

    let across = v.extra.x;
    let t = v.extra.y;
    let strand_id = v.extra.z;
    let part_id = v.extra.w;
    let strand_hash = hash22(cell_f + vec2<f32>(strand_id * 19.3 + 5.1, strand_id * 31.7 + 2.9));
    let time = grass.focus.y;
    let base_yaw = rand2.x * TAU;

    let macro_dry = clamp(smoothstep(0.22, 0.84, macro_n * 0.58 + upland_t * 0.36), 0.0, 1.0);
    let turf_match = mix(
        mix(vec3<f32>(0.095, 0.125, 0.048), vec3<f32>(0.155, 0.165, 0.068), macro_dry),
        vec3<f32>(0.058, 0.082, 0.036),
        clamp(bank_moisture * 0.65, 0.0, 0.7),
    );

    var world_pos = vec3<f32>(0.0);
    var world_n = hill_n;
    var base_col = vec3<f32>(0.06, 0.14, 0.03);
    var root_ao = 1.0;
    var sheen = 0.08;
    var translucency = 0.52;

    if mode < 3.0 {
        // === MODE 2: CLUSTERED CLOVER MATS & COMPACT BROADLEAF GROUND ROSETTES ===
        let is_clover = drift_species < 0.55;
        let is_inner = part_id > 0.5;

        if is_clover {
            let local_i = select(strand_id, strand_id - 3.0, is_inner);
            let stem_ang = base_yaw + select(0.2, 3.35, is_inner);
            let stem_off = vec2<f32>(cos(stem_ang), sin(stem_ang)) * (0.040 + 0.040 * rand2.y) * scale_fade;
            let leaf_ang = base_yaw + select(0.0, 0.9, is_inner) + local_i * 2.094395 + (strand_hash.x - 0.5) * 0.26;
            let ldir = vec2<f32>(cos(leaf_ang), sin(leaf_ang));
            let side3 = vec3<f32>(-ldir.y, 0.0, ldir.x);

            let petiole_h = (0.042 + 0.042 * select(rand2.x, rand2.y, is_inner)) * scale_fade;
            let leaf_len = (0.048 + 0.024 * strand_hash.y) * scale_fade;
            let leaf_w = (0.026 + 0.011 * strand_hash.x) * scale_fade;
            let obovate = 0.22 + 0.78 * pow(sin(clamp(t, 0.0, 1.0) * 2.55), 0.55);
            let sway = wind_vec * (0.032 * (0.3 + 0.7 * t)) + wake * 0.06;
            let reach = leaf_len * t;
            let arch_y = petiole_h + leaf_len * 0.14 * sin(t * 2.4) - leaf_len * 0.08 * t * t;
            let cup = abs(across) * leaf_w * 0.14;

            let total_off = stem_off + sway + ldir * reach;
            let slope_dy = -(hill_n.x * total_off.x + hill_n.z * total_off.y) * inv_ny;
            world_pos = vec3<f32>(tuft_xz.x + total_off.x, ground_y - 0.010 + slope_dy + arch_y + cup, tuft_xz.y + total_off.y)
                      + side3 * (across * leaf_w * obovate);
            world_n = normalize(mix(hill_n, vec3<f32>(ldir.x * 0.20, 0.94, ldir.y * 0.20), 0.45));

            let chevron = smoothstep(0.11, 0.02, abs((t - 0.50) + abs(across) * 0.14)) * (1.0 - smoothstep(0.65, 0.95, abs(across)));
            let c_green = mix(vec3<f32>(0.038, 0.112, 0.024), vec3<f32>(0.066, 0.152, 0.034), strand_hash.x);
            base_col = mix(c_green * 0.85, c_green * 1.12, t);
            base_col = mix(base_col, vec3<f32>(0.15, 0.22, 0.085), chevron * 0.36);
            base_col = mix(base_col, turf_match, 0.24 * (1.0 - smoothstep(0.0, 0.30, t)));
            root_ao = mix(0.50, 1.0, smoothstep(0.0, 0.50, t));
            sheen = 0.06;
            translucency = 0.48;
        } else {
            let H = (select(0.068, 0.105, is_inner) + 0.036 * strand_hash.x) * scale_fade * grass.style.y;
            let leaf_len = (select(0.115, 0.082, is_inner) + 0.040 * strand_hash.y) * scale_fade;
            let leaf_w = (select(0.032, 0.024, is_inner) + 0.012 * strand_hash.x) * scale_fade;

            let rang = base_yaw + strand_id * 1.2566 + (strand_hash.x - 0.5) * 0.32;
            let ldir = vec2<f32>(cos(rang), sin(rang));
            let side3 = vec3<f32>(-ldir.y, 0.0, ldir.x);

            let ovate = 0.18 + 0.82 * pow(max(sin(clamp(t, 0.0, 1.0) * 2.65), 0.0), 0.55);
            let sway = wind_vec * (0.035 * t * t) + wake * 0.07 * t;
            let reach = leaf_len * t + dot(sway, ldir);
            let arch_y = H * sin(t * 2.05) * (0.72 + 0.28 * strand_hash.y);
            let crease = abs(across) * leaf_w * 0.20;

            let off_xz = ldir * reach;
            let slope_dy = -(hill_n.x * off_xz.x + hill_n.z * off_xz.y) * inv_ny;
            world_pos = vec3<f32>(tuft_xz.x + off_xz.x, ground_y - 0.012 + slope_dy + arch_y + crease, tuft_xz.y + off_xz.y)
                      + side3 * (across * leaf_w * ovate);
            world_n = normalize(mix(hill_n, vec3<f32>(ldir.x * 0.25, 0.86, ldir.y * 0.25), 0.48));

            let vein = smoothstep(0.24, 0.0, abs(across));
            let base_herb = mix(vec3<f32>(0.036, 0.098, 0.022), vec3<f32>(0.068, 0.142, 0.032), strand_hash.x);
            base_col = mix(base_herb * 0.82, mix(base_herb * 1.12, vec3<f32>(0.135, 0.195, 0.055), vein * 0.36), t);
            base_col = mix(base_col, turf_match, 0.28 * (1.0 - smoothstep(0.0, 0.32, t)));
            root_ao = mix(0.42, 1.0, smoothstep(0.0, 0.52, t));
            sheen = 0.06;
            translucency = 0.42;
        }

    } else if mode < 5.0 {
        // === MODE 4: CLUSTERED MEADOW WILDFLOWERS ===
        let is_daisy = drift_species < 0.30;
        let is_buttercup = drift_species >= 0.30 && drift_species < 0.56;
        let is_lilac = drift_species >= 0.56 && drift_species < 0.76;
        let is_umbel = drift_species >= 0.86;

        let base_h = select(select(0.42, 0.37, is_buttercup), 0.53, is_umbel);
        let H = (base_h + 0.24 * rand2.y) * mix(0.68, 1.18, colony_core) * scale_fade * grass.style.y;
        let wind_sway = wind_vec * (H * mix(0.32, 0.64, rand2.x)) + wake * H * 0.85;
        let bob = vec2<f32>(
            sin(time * 4.8 + dot(tuft_xz, vec2<f32>(1.8, 1.3)) + rand2.x * TAU),
            cos(time * 4.2 + dot(tuft_xz, vec2<f32>(1.1, 2.1))),
        ) * (0.020 + 0.032 * gust);

        let rot_c = cos(base_yaw);
        let rot_s = sin(base_yaw);
        var lp = v.position * H;
        if is_umbel {
            lp.x *= 1.26;
            lp.z *= 1.26;
        }
        let rx = lp.x * rot_c - lp.z * rot_s;
        let rz = lp.x * rot_s + lp.z * rot_c;
        let slope_dy = -(hill_n.x * rx + hill_n.z * rz) * inv_ny;
        let bend = t * t;
        let disp = (wind_sway + bob) * bend;
        let drop = min(length(disp), H * 0.60) * 0.26 * bend;
        world_pos = vec3<f32>(tuft_xz.x + rx + disp.x, ground_y - 0.022 + slope_dy + lp.y - drop, tuft_xz.y + rz + disp.y);
        world_n = normalize(mix(hill_n, vec3<f32>(0.0, 1.0, 0.0), 0.58));

        if part_id > 2.5 {
            if is_daisy {
                base_col = vec3<f32>(0.82, 0.58, 0.05);
            } else if is_buttercup {
                base_col = vec3<f32>(0.54, 0.46, 0.05);
            } else if is_lilac {
                base_col = vec3<f32>(0.28, 0.14, 0.36);
            } else if is_umbel {
                base_col = vec3<f32>(0.68, 0.72, 0.48);
            } else {
                base_col = vec3<f32>(0.16, 0.07, 0.03);
            }
        } else if part_id > 1.5 {
            var petal = vec3<f32>(0.88, 0.87, 0.80);
            if is_buttercup {
                petal = mix(vec3<f32>(0.88, 0.64, 0.07), vec3<f32>(0.94, 0.72, 0.10), rand2.x);
            } else if is_lilac {
                petal = mix(vec3<f32>(0.42, 0.30, 0.66), vec3<f32>(0.56, 0.40, 0.74), rand2.x);
            } else if is_umbel {
                petal = vec3<f32>(0.84, 0.85, 0.76);
            } else if !is_daisy {
                petal = mix(vec3<f32>(0.76, 0.24, 0.07), vec3<f32>(0.68, 0.18, 0.12), rand2.x);
            }
            base_col = petal * (0.88 + 0.20 * rand2.x);
        } else if part_id > 0.5 {
            base_col = mix(vec3<f32>(0.042, 0.095, 0.022), vec3<f32>(0.088, 0.155, 0.038), smoothstep(0.0, 0.22, t));
        } else {
            base_col = mix(vec3<f32>(0.042, 0.085, 0.022), vec3<f32>(0.090, 0.145, 0.038), t);
        }
        root_ao = mix(0.18, 1.0, smoothstep(0.0, 0.56, t));
        sheen = select(0.12, 0.22, is_buttercup && part_id > 1.5);
        translucency = select(0.54, 0.68, part_id > 1.5);

    } else if mode < 7.5 {
        // === MODE 7: LOW GROUND-HUGGING MEADOW BLOOMS ===
        let H = (0.11 + 0.09 * rand2.y) * mix(0.72, 1.15, colony_core) * scale_fade * grass.style.y;
        let wind_sway = wind_vec * (H * 0.28) + wake * H * 0.85;
        let bob = vec2<f32>(
            sin(time * 5.2 + dot(tuft_xz, vec2<f32>(2.1, 1.5)) + rand2.x * TAU),
            cos(time * 4.6 + dot(tuft_xz, vec2<f32>(1.4, 2.3))),
        ) * (0.008 + 0.014 * gust);

        let rot_c = cos(base_yaw);
        let rot_s = sin(base_yaw);
        let lp = v.position * H;
        let rx = lp.x * rot_c - lp.z * rot_s;
        let rz = lp.x * rot_s + lp.z * rot_c;
        let slope_dy = -(hill_n.x * rx + hill_n.z * rz) * inv_ny;
        let bend = t * t;
        let disp = (wind_sway + bob) * bend;
        let drop = min(length(disp), H * 0.50) * 0.25 * bend;
        world_pos = vec3<f32>(tuft_xz.x + rx + disp.x, ground_y - 0.014 + slope_dy + lp.y - drop, tuft_xz.y + rz + disp.y);
        world_n = normalize(mix(hill_n, vec3<f32>(0.0, 1.0, 0.0), 0.62));

        let is_lawn_daisy = drift_species < 0.36;
        let is_low_buttercup = drift_species >= 0.36 && drift_species < 0.64;
        let is_clover_bloom = drift_species >= 0.64 && drift_species < 0.84;

        if part_id > 2.5 {
            if is_lawn_daisy {
                base_col = vec3<f32>(0.85, 0.62, 0.06);
            } else if is_low_buttercup {
                base_col = vec3<f32>(0.60, 0.48, 0.06);
            } else if is_clover_bloom {
                base_col = vec3<f32>(0.84, 0.72, 0.76);
            } else {
                base_col = vec3<f32>(0.90, 0.90, 0.86);
            }
        } else if part_id > 1.5 {
            var petal = vec3<f32>(0.90, 0.89, 0.84);
            if is_low_buttercup {
                petal = vec3<f32>(0.92, 0.68, 0.08);
            } else if is_clover_bloom {
                petal = mix(vec3<f32>(0.86, 0.82, 0.78), vec3<f32>(0.78, 0.42, 0.54), step(0.5, rand2.x));
            } else if !is_lawn_daisy {
                petal = vec3<f32>(0.34, 0.52, 0.84);
            }
            base_col = petal * (0.90 + 0.16 * rand2.x);
        } else {
            base_col = mix(vec3<f32>(0.044, 0.105, 0.026), vec3<f32>(0.088, 0.155, 0.038), t);
        }
        root_ao = mix(0.24, 1.0, smoothstep(0.0, 0.48, t));
        sheen = 0.12;
        translucency = select(0.50, 0.65, part_id > 1.5);

    } else {
        // === MODE 8: DAMP-GROUND BROAD SEDGE BLADES & REDDISH MEADOW SORREL TUFTS ===
        let is_plume = part_id > 1.5;
        let ang = base_yaw + strand_id * 1.2566 + (strand_hash.x - 0.5) * 0.5;
        let bdir = vec2<f32>(cos(ang), sin(ang));
        let side3 = vec3<f32>(-bdir.y, 0.0, bdir.x);
        let root_off = bdir * (0.022 + 0.048 * strand_hash.y);

        var H = (0.34 + 0.25 * strand_hash.x) * (1.0 + 0.28 * clamp(bank_moisture, 0.0, 1.0)) * scale_fade * grass.style.y;
        if is_plume {
            H *= 1.26;
        }
        let base_w = select(0.017 + 0.007 * strand_hash.y, 0.010 + 0.004 * strand_hash.y, is_plume) * grass.style.x;
        var width = base_w * (1.0 - t * 0.94);
        let in_sorrel_head = is_plume && t > 0.55;
        if in_sorrel_head {
            let bulge = sin(clamp((t - 0.55) / 0.45, 0.0, 1.0) * 3.14159);
            width = max(width, base_w * (1.0 + 1.35 * bulge));
        }

        let splay = select(0.60 + 0.24 * strand_hash.y, 0.24 + 0.12 * strand_hash.y, is_plume);
        let flutter = sin(time * 4.0 + dot(tuft_xz, vec2<f32>(1.2, 1.7)) + strand_id) * (0.012 + 0.025 * gust);
        let sway_xz = (bdir * (H * splay) + wind_vec * (H * select(0.32, 0.46, is_plume)) + wake * (H * 0.85)) * (t * t);
        let total_off = root_off + sway_xz;
        let slope_dy = -(hill_n.x * total_off.x + hill_n.z * total_off.y) * inv_ny;
        let y_off = H * t - min(length(sway_xz), H * 0.72) * 0.30 * t;

        world_pos = vec3<f32>(tuft_xz.x + total_off.x, ground_y - 0.026 + slope_dy + y_off, tuft_xz.y + total_off.y)
                  + side3 * (across * width + flutter * t * t);
        world_n = normalize(mix(hill_n, normalize(vec3<f32>(bdir.x * 0.35, 0.90, bdir.y * 0.35) + side3 * (across * 0.38)), 0.50));

        var col = mix(vec3<f32>(0.030, 0.075, 0.028), vec3<f32>(0.112, 0.238, 0.072), pow(t, 0.75)) * (0.88 + 0.24 * strand_hash.x);
        if in_sorrel_head {
            let sorrel_col = mix(vec3<f32>(0.36, 0.11, 0.055), vec3<f32>(0.54, 0.19, 0.085), strand_hash.x);
            col = mix(col, sorrel_col, smoothstep(0.52, 0.72, t));
        }
        col = mix(col, turf_match, 0.24 * (1.0 - smoothstep(0.0, 0.30, t)));
        base_col = col;
        root_ao = mix(0.36, 1.0, smoothstep(0.0, 0.55, t));
        sheen = 0.20 * t;
        translucency = select(0.56, 0.42, in_sorrel_head);
    }

    var out: VertexOutput;
    out.clip_position = position_world_to_clip(world_pos);
    out.world_pos = world_pos;
    out.world_normal = world_n;
    out.base_col = base_col;
    out.look_a = vec4<f32>(root_ao, sheen, translucency, dist);
    out.t_val = t;
    return out;
}

// ============================================================================
// LEAN FRAGMENT SHADER (matches downs_grass.wgsl SH probe, sun/sunset, shadows)
// All flora layers lie within <38 m (<78 m fog start), skipping dead fog math!
// ============================================================================
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let p = in.world_pos;
    let root_ao = in.look_a.x;
    let sheen = in.look_a.y;
    let translucency = in.look_a.z;
    let t = in.t_val;

    let V = normalize(view.world_position - p);
    let raw_n = normalize(in.world_normal);
    let N = raw_n * select(-1.0, 1.0, is_front);

    let sun_dir = normalize(grass.lighting.xyz);
    let day = clamp(grass.lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, grass.lighting.y)) * day;

    let cd = textureSampleLevel(clouds_tex, linear_sampler, p.xz / 520.0 - grass.sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.34 * day * smoothstep(0.84 - grass.sky_state.z, 1.12 - grass.sky_state.z, cd);

    let raw_sun = dot(N, sun_dir);
    let backlit = raw_sun < 0.0;
    let lit_n = select(N, -N, backlit);
    let ndl = clamp(dot(lit_n, sun_dir) * 0.84 + 0.16, 0.10, 1.0);
    let tip_thin = smoothstep(0.24, 1.0, t);
    let transmitted = select(vec3<f32>(1.0), vec3<f32>(1.05, 1.24, 0.52) * (0.32 + 0.68 * translucency * (0.45 + 0.55 * tip_thin)), backlit);
    let sss_d = clamp(dot(-V, normalize(sun_dir + lit_n * 0.18)), 0.0, 1.0);
    let sss_q = sss_d * sss_d;
    let view_sss = sss_q * sss_d * translucency * (0.20 + 1.05 * tip_thin);
    let tip_glow = (0.14 + 0.34 * pow(sss_d * 0.5 + 0.5, 2.0)) * tip_thin * tip_thin * translucency;

    let H = normalize(sun_dir + V);
    let ndh = max(dot(lit_n, H), 0.0);
    let ndh2 = ndh * ndh;
    let spec = ndh2 * ndh2 * ndh2 * (0.08 + 0.20 * sheen) * select(1.0, 0.25, backlit);

    let sun_col = mix(vec3<f32>(0.16, 0.22, 0.38), mix(vec3<f32>(1.72, 1.54, 1.26), vec3<f32>(2.20, 1.00, 0.44), dusk), day);
    let day_ir = vec3<f32>(0.209424, 0.260891, 0.367083)
        + vec3<f32>(0.067170, 0.088842, 0.120590) * lit_n.x
        + vec3<f32>(0.211683, 0.262582, 0.372720) * lit_n.y
        + vec3<f32>(-0.059156, -0.080388, -0.113399) * lit_n.z;
    let dusk_ir = vec3<f32>(0.309567, 0.311636, 0.320766)
        + vec3<f32>(0.064866, 0.052850, 0.036904) * lit_n.x
        + vec3<f32>(0.255104, 0.272551, 0.301435) * lit_n.y
        + vec3<f32>(-0.126480, -0.096465, -0.059008) * lit_n.z;
    let woods_s = textureSampleLevel(woods, linear_sampler, fract(p.xz / 1024.0), 0.0);
    let ambient = mix(vec3<f32>(0.02, 0.03, 0.05), max(mix(day_ir, dusk_ir, dusk), vec3<f32>(0.02)), day)
                * mix(vec3<f32>(1.0), vec3<f32>(0.62, 0.72, 0.82), woods_s.b);

    let direct_diffuse = in.base_col * (ndl * transmitted + vec3<f32>(1.14, 1.24, 0.52) * (view_sss * 0.92 + tip_glow));
    let spec_tint = vec3<f32>(0.88, 0.92, 0.64);
    let root_amb = mix(0.64, 1.0, smoothstep(0.0, 0.60, t));
    let color = (in.base_col * ambient * root_amb + sun_col * csh * (1.0 - 0.78 * woods_s.r) * (direct_diffuse + spec_tint * spec)) * root_ao;

    return vec4<f32>(color, 1.0);
}
