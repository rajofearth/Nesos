// Ultra-fast GPU-instanced multi-species AAA meadow foliage shader (Bevy 0.17 Opaque3d).
// Uses pre-baked 256x256 terrain_tex (height+normal+puddle) & tileable 128x128 Voronoi clump_tex
// -> ZERO terrain_height() or 9-tap Voronoi loops per vertex! (2-3x faster on Adreno X1-45!)
//
// Renders 6 distinct opaque botanical modes (zero alpha discard):
//   mode 0: Near Meadow Fescue & Sprawling Thatch Understory (5-blade multi-pitch tuft!)
//   mode 1: Mid Meadow Fescue Carpet (3-blade wider tuft fading smoothly to 118 m)
//   mode 2: Broadleaf Meadow Herb Rosettes (6 wide glossy ovate dock/plantain leaves near ground!)
//   mode 3: Tall Golden Oat / Brome Seed Panicles (curved culms + drooping amber spikelets!)
//   mode 4: Ecological-Drift Wildflower Clusters (poppy, oxeye daisy, buttercup, violet knapweed!)
//   mode 5: Riverside Tall Reeds, Sedges & Velvet Brown Cattails (hugging river & puddle shores!)

#import bevy_pbr::mesh_view_bindings::{view, globals}
#import bevy_pbr::view_transformations::position_world_to_clip

struct GrassUniforms {
    lighting: vec4<f32>,    // xyz = sun dir, w = day
    sky_state: vec4<f32>,   // xy = cloud drift, z = cover, w = wind_strength
    focus: vec4<f32>,       // xz = wind_tex center, y = time, w = unused
    field_focus: vec4<f32>, // xz = terrain_tex center, y = terrain_span (256.0), w = wind_span (256.0)
    ring: vec4<f32>,        // x = grid_side, y = spacing, z = min_radius, w = max_radius
    style: vec4<f32>,       // x = width_mul, y = height_mul, z = mode [0..5], w = fade_span
    contact: vec4<f32>,     // xy = player xz, zw = player vel xz
    trail: array<vec4<f32>, 4>,
};

@group(3) @binding(0) var<uniform> grass: GrassUniforms;
@group(3) @binding(1) var wind_tex: texture_2d<f32>;
@group(3) @binding(2) var clouds_tex: texture_2d<f32>;
@group(3) @binding(3) var linear_sampler: sampler;
@group(3) @binding(4) var terrain_tex: texture_2d<f32>;
@group(3) @binding(5) var clump_tex: texture_2d<f32>;

struct Vertex {
    @builtin(instance_index) instance_index: u32,
    // For ribbon modes (0,1,2,3,5): x = across [-1..1], y = t [0..1], z = blade_id + part_tag*16.0
    // For 3D floral/herb/cattail modes with pre-shaped local coords: encoded directly via position & normal!
    @location(0) position: vec3<f32>,
    @location(1) extra: vec4<f32>, // x = across/u, y = t_height, z = strand_id, w = part_id (0=stem/blade, 1=understory/sprawl, 2=seed/head/petal, 3=center/cattail)
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) col_root: vec3<f32>,
    @location(3) col_tip: vec3<f32>,
    @location(4) params: vec4<f32>, // x = t, y = gust, z = gloss_sss_pack, w = dist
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

    let half_g = i32(grid_side / 2u);
    let ix = i32(v.instance_index % grid_side) - half_g;
    let iz = i32(v.instance_index / grid_side) - half_g;

    let cam_xz = view.world_position.xz;
    let cam_fwd = -vec3<f32>(view.world_from_view[2].x, view.world_from_view[2].y, view.world_from_view[2].z);
    let fwd_xz = normalize(vec2<f32>(cam_fwd.x, cam_fwd.z) + vec2<f32>(1e-5, 0.0));

    // Forward-shifted world-locked grid for rings beyond the 13.5 m Close Carpet:
    // keeps 100% of world positions integer-locked (zero swimming) while halving wasted behind-camera vertices!
    let is_close = (mode < 0.5) && (min_r < 0.5);
    let grid_center = cam_xz + select(fwd_xz * (max_r * 0.42), vec2<f32>(0.0), is_close);
    let cam_cell = vec2<i32>(floor(grid_center / spacing));
    let cell = cam_cell + vec2<i32>(ix, iz);
    let cell_f = vec2<f32>(cell);

    let rand2 = hash22(cell_f + vec2<f32>(mode * 47.3, mode * 19.1));
    let rand3 = hash21(cell_f + vec2<f32>(91.7 + mode * 13.0, 23.4));
    var tuft_xz = (cell_f + 0.06 + rand2 * 0.88) * spacing;

    let rel = tuft_xz - cam_xz;
    let dist2 = dot(rel, rel);
    if dist2 > max_r * max_r || (min_r > 0.0 && dist2 < min_r * min_r) {
        return cull_vert();
    }
    let dist = sqrt(dist2);

    // Frustum pre-cull (relaxed when looking steeply downward so looking at your feet never clips edge blades!).
    let look_down = clamp(-cam_fwd.y, 0.0, 1.0);
    let safe_r = mix(4.2, 7.5, look_down);
    let min_dot = mix(0.18, -0.18, look_down);
    let dir_to_tuft = rel / max(dist, 0.001);
    if dist > safe_r && dot(dir_to_tuft, fwd_xz) < min_dot {
        return cull_vert();
    }

    // 1 single lookup into seamless Voronoi clump LUT (~2.8 m clump scale)!
    let clump = textureSampleLevel(clump_tex, linear_sampler, tuft_xz / 22.0, 0.0);
    let clump_hash = clump.r;
    let clump_pull = (clump.gb * 2.0 - 1.0);
    let clump_core = clump.a;
    // Gentle clump pull (0.10 m close, 0.18 m far) — organic tufts WITHOUT ripping bald trenches along cell borders!
    let pull_amt = select(0.18, 0.10, is_close);
    tuft_xz += clump_pull * (pull_amt * clump_core);

    // 1 single lookup into camera-centered 256x256 terrain height/normal/puddle field!
    let t_uv = (tuft_xz - grass.field_focus.xz) / grass.field_focus.y + 0.5;
    if t_uv.x < 0.01 || t_uv.x > 0.99 || t_uv.y < 0.01 || t_uv.y > 0.99 {
        return cull_vert();
    }
    let tf = textureSampleLevel(terrain_tex, linear_sampler, t_uv, 0.0);
    let ground_y = tf.r;
    let hill_n = normalize(vec3<f32>(tf.g, sqrt(max(1.0 - tf.g * tf.g - tf.b * tf.b, 0.04)), tf.b));
    let puddle_d = tf.a;

    // Ecological habitat culling per botanical family (zero uniform confetti!).
    let drift_lut = textureSampleLevel(clump_tex, linear_sampler, tuft_xz / 96.0 + vec2<f32>(0.27, 0.61), 0.0);
    let drift_species = drift_lut.r;
    let drift_core = drift_lut.a;

    var species_scale = 1.0;
    if mode < 1.5 {
        // Core meadow fescue & thatch: everywhere dry above waterline/puddles.
        if ground_y < 0.24 || puddle_d > 0.012 {
            return cull_vert();
        }
        // Keep 100% density across the ring's core! Only thin gently near outer fade edge (prevents mid-ring bald band!).
        let thin_start = max_r - grass.style.w * 1.15;
        let density_keep = mix(1.0, 0.55, smoothstep(thin_start, max_r, dist));
        if rand3 > density_keep {
            return cull_vert();
        }
    } else if mode < 2.5 {
        // Mode 2: Broadleaf Meadow Herb Rosettes (Dock / Plantain / Sorrel)
        // Thrives in damp fertile swales & mid-meadow patches.
        if ground_y < 0.34 || puddle_d > 0.01 {
            return cull_vert();
        }
        let herb_mask = drift_core * (1.0 - smoothstep(1.5, 11.0, ground_y) * 0.45);
        if herb_mask < 0.22 || rand3 > 0.52 {
            return cull_vert();
        }
        species_scale = smoothstep(0.22, 0.55, herb_mask);
    } else if mode < 3.5 {
        // Mode 3: Tall Golden Oat / Brome Seed Panicles
        // Sunny upland swells & dry golden patches waving above the green canopy.
        if ground_y < 0.52 || puddle_d > 0.01 {
            return cull_vert();
        }
        let oat_mask = clump_core * (0.45 + 0.55 * smoothstep(0.25, 0.78, drift_species));
        if oat_mask < 0.24 || rand3 > 0.58 {
            return cull_vert();
        }
        species_scale = smoothstep(0.24, 0.60, oat_mask);
    } else if mode < 4.5 {
        // Mode 4: Ecological-Drift Wildflower Clusters (Poppy, Oxeye Daisy, Buttercup, Knapweed)
        // Sweeping painterly drifts: dense inside drift core, 0 between drifts!
        if ground_y < 0.48 || puddle_d > 0.01 {
            return cull_vert();
        }
        let flower_mask = drift_core * smoothstep(0.18, 0.75, clump_hash);
        if flower_mask < 0.30 || rand3 > 0.62 {
            return cull_vert();
        }
        species_scale = smoothstep(0.30, 0.62, flower_mask);
    } else {
        // Mode 5: Riverside Tall Reeds, Sedges & Velvet Brown Cattails
        // Strictly anchored to the river banks (y in [-0.15..1.05]) and meadow puddle edges!
        let river_band = (1.0 - smoothstep(0.25, 1.12, ground_y)) * smoothstep(-0.22, 0.02, ground_y);
        let puddle_band = smoothstep(-0.08, 0.02, puddle_d) * (1.0 - smoothstep(0.03, 0.14, puddle_d));
        let rip_mask = max(river_band, puddle_band);
        if rip_mask < 0.15 || rand3 > (0.35 + 0.55 * rip_mask) {
            return cull_vert();
        }
        species_scale = smoothstep(0.15, 0.55, rip_mask);
    }

    let fade_span = grass.style.w;
    var scale_fade = (1.0 - smoothstep(max_r - fade_span, max_r, dist)) * species_scale;
    if min_r > 0.0 {
        let in_span = select(5.0, 6.0, mode > 0.5);
        scale_fade *= smoothstep(min_r, min_r + in_span, dist);
    }
    if scale_fade < 0.03 {
        return cull_vert();
    }

    // 1 single lookup into live 2D spatial wind field!
    let wind_uv = clamp((tuft_xz - grass.focus.xz) / grass.field_focus.w + 0.5, vec2<f32>(0.01), vec2<f32>(0.99));
    let wsample = textureSampleLevel(wind_tex, linear_sampler, wind_uv, 0.0);
    let wind_vec = wsample.xy * grass.sky_state.w;
    let gust = wsample.z;

    // Unpack mesh attributes
    let across = v.extra.x;
    let t = v.extra.y;
    let strand_id = v.extra.z;
    let part_id = v.extra.w; // 0=normal blade/stem, 1=low sprawling thatch/herb, 2=seed/flower petal, 3=cattail head/pollen center

    let strand_hash = hash22(cell_f + vec2<f32>(strand_id * 19.3 + 5.1, strand_id * 31.7 + 2.9));
    let time = grass.focus.y;

    // Player wake / footstep flattening.
    var wake = vec2<f32>(0.0);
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

    // Radial splay yaw & tuft offset (Ghost of Tsushima radial outward burst!)
    let radial_ang = atan2(-clump_pull.y, -clump_pull.x);
    let base_yaw = rand2.x * 6.2831853;
    let strand_ang = base_yaw + strand_id * 1.256637 + (strand_hash.x - 0.5) * 0.75;
    let yaw = mix(strand_ang, radial_ang, 0.35 * clump_core);
    let blade_dir = vec2<f32>(cos(yaw), sin(yaw));
    let blade_side = vec2<f32>(-blade_dir.y, blade_dir.x);

    var world_pos = vec3<f32>(0.0);
    var world_n = hill_n;
    var col_root = vec3<f32>(0.036, 0.075, 0.014);
    var col_tip = vec3<f32>(0.14, 0.26, 0.035);
    var gloss_sss = 0.0; // fractional encoding: gloss boost for broadleaf herbs / petal translucency

    let macro_dry = clamp(smoothstep(0.25, 0.82, clump_hash * 0.65 + (ground_y / 26.0) * 0.45), 0.0, 1.0);

    if mode < 1.5 {
        // === MODES 0 & 1: MULTI-STRATA MEADOW FESCUE + SPRAWLING THATCH UNDERSTORY ===
        let is_thatch = part_id > 0.5 && part_id < 1.5;
        let fan_rad = (0.04 + 0.14 * strand_hash.y) * mix(1.0, 2.2, smoothstep(14.0, 75.0, dist));
        let root_xz = tuft_xz + blade_dir * fan_rad;

        let clump_h = mix(0.68, 1.42, clump_hash);
        let bank_tall = 1.0 + 0.35 * (1.0 - smoothstep(0.24, 1.0, ground_y));
        var H = (0.34 + 0.34 * strand_hash.x) * clump_h * bank_tall * grass.style.y * scale_fade;
        // Fine slender lifelike grass blades close-up (6-11 mm wide, widening gradually with distance to prevent aliasing).
        var base_w = (0.0068 + 0.0046 * strand_hash.y) * grass.style.x * mix(1.0, 3.1, smoothstep(8.0, 78.0, dist));
        var lean_mul = 0.28 + 0.38 * strand_hash.x;

        if is_thatch {
            // Low sprawling fine understory blades leaning 58-76 deg outward over soil (kills look-down gaps!).
            H *= 0.62;
            base_w *= 1.95;
            lean_mul = 1.05 + 0.42 * strand_hash.y;
        }

        let stiffness = mix(0.70, 1.32, strand_hash.y);
        let flutter_phase = time * 4.5 + dot(root_xz, vec2<f32>(1.4, 2.0)) + strand_hash.x * 6.283;
        let flutter = (blade_side * sin(flutter_phase) + blade_dir * 0.4 * cos(flutter_phase * 1.31))
                    * (0.028 + 0.056 * gust) * (1.0 - smoothstep(26.0, 75.0, dist));
        let wind_disp = wind_vec * (H * (select(0.58, 0.25, is_thatch)) * stiffness) + flutter + wake * H * 0.95;
        let b = blade_dir * (H * lean_mul) + wind_disp;
        let L = length(b);
        let S = min(L, 0.94 * H);
        let f_bend = clamp(L / max(H, 0.01), 0.0, 1.0);
        let tip_y = sqrt(max(H * H - S * S, 0.0)) * (1.0 - 0.08 * f_bend);

        let P1 = vec3<f32>(0.38 * b.x, 0.50 * H, 0.38 * b.y);
        let P2 = vec3<f32>(b.x, tip_y, b.y);
        let spine = 2.0 * (1.0 - t) * t * P1 + (t * t) * P2;
        let tangent = normalize(2.0 * (1.0 - t) * P1 + 2.0 * t * (P2 - P1) + vec3<f32>(0.0, 1e-4, 0.0));

        let side3 = vec3<f32>(blade_side.x, 0.0, blade_side.y);
        let width_taper = 1.0 - 0.88 * t * t;
        let local_pos = spine + side3 * (across * base_w * width_taper);

        let raw_n = normalize(cross(side3, tangent) + vec3<f32>(0.0, 1e-4, 0.0));
        let up_n = select(-raw_n, raw_n, raw_n.y >= 0.0);
        let curved_n = normalize(up_n + side3 * (across * 0.36));
        world_n = normalize(mix(hill_n, curved_n, 0.34 * smoothstep(0.0, 0.65, t)));

        world_pos = vec3<f32>(root_xz.x, ground_y - 0.035, root_xz.y) + local_pos;
        // View-space glancing thickening (Ghost of Tsushima)
        let V_xz = normalize(cam_xz - root_xz + vec2<f32>(1e-5, 0.0));
        let grazing = 1.0 - abs(dot(V_xz, blade_dir));
        let cam_right = vec3<f32>(view.world_from_view[0].x, 0.0, view.world_from_view[0].z);
        world_pos += normalize(cam_right + vec3<f32>(1e-5, 0.0, 0.0)) * (across * grazing * grazing * base_w * 0.90 * (1.0 - t * 0.72));

        // Warm earthy straw-brown sheath at the very base -> lush natural olive/emerald -> sunlit golden-green tips!
        let earth_root = vec3<f32>(0.095, 0.088, 0.032);
        let green_root = mix(vec3<f32>(0.048, 0.098, 0.018), vec3<f32>(0.098, 0.120, 0.028), macro_dry);
        col_root = mix(earth_root, green_root, 0.62);
        col_tip = mix(vec3<f32>(0.125, 0.265, 0.032), vec3<f32>(0.345, 0.265, 0.062), macro_dry);
        if is_thatch {
            col_tip = mix(col_tip, vec3<f32>(0.140, 0.170, 0.040), 0.45);
        } else if strand_hash.y > 0.78 {
            col_tip = mix(col_tip, vec3<f32>(0.39, 0.28, 0.075), 0.72);
        }
        // Subtle longitudinal blade vein shading across width (kills flat solid triangle look up close!)
        let rib = 0.88 + 0.20 * (1.0 - abs(across));
        let svar = (0.82 + 0.36 * strand_hash.x) * rib;
        col_root *= svar;
        col_tip *= svar;

    } else if mode < 2.5 {
        // === MODE 2: BROADLEAF MEADOW HERB ROSETTES (Dock / Plantain / Sorrel) ===
        // 6 broad ovate leaves radiating nearly flat near the soil -> huge bald-ground killer!
        let H = (0.20 + 0.14 * strand_hash.x) * scale_fade * grass.style.y;
        let leaf_len = (0.22 + 0.14 * strand_hash.y) * scale_fade;
        let leaf_w = (0.055 + 0.030 * strand_hash.x) * scale_fade;

        let leaf_dir = vec2<f32>(cos(strand_ang), sin(strand_ang));
        let leaf_side = vec2<f32>(-leaf_dir.y, leaf_dir.x);
        let side3 = vec3<f32>(leaf_side.x, 0.0, leaf_side.y);

        // Ovate/lanceolate width profile: narrow petiole, broad mid-leaf, pointed tip.
        let ovate = sin(clamp(t, 0.0, 1.0) * 3.14159265);
        let profile = pow(max(ovate, 0.0), 0.68) * (1.0 - 0.15 * t);
        // Arch gently upward then droop down toward ground + subtle wind tremor.
        let flutter = sin(time * 3.2 + dot(tuft_xz, vec2<f32>(1.1, 1.5)) + strand_id) * 0.018 * (0.4 + gust);
        let sway = wind_vec * (0.08 * t * t) + wake * 0.12 * t;
        let reach = leaf_len * t + sway.x * leaf_dir.x + sway.y * leaf_dir.y;
        let arch_y = H * sin(t * 2.15) * (0.75 + 0.25 * strand_hash.y) + flutter * t;
        // Slight V-fold along midrib for crisp 3D leaf crease!
        let crease = abs(across) * leaf_w * 0.22;

        let local_pos = vec3<f32>(leaf_dir.x * reach, arch_y + crease, leaf_dir.y * reach)
                      + side3 * (across * leaf_w * profile);
        world_pos = vec3<f32>(tuft_xz.x, ground_y - 0.015, tuft_xz.y) + local_pos;
        world_n = normalize(hill_n + vec3<f32>(leaf_dir.x * 0.25, 0.55, leaf_dir.y * 0.25) + side3 * (across * 0.35));

        // Cool rich emerald-blue-green leaf with bright paler central midrib vein + glossy specular!
        let vein = smoothstep(0.24, 0.0, abs(across));
        let base_herb = mix(vec3<f32>(0.028, 0.095, 0.022), vec3<f32>(0.055, 0.145, 0.032), strand_hash.x);
        col_root = base_herb * 0.75;
        col_tip = mix(base_herb * 1.25, vec3<f32>(0.18, 0.28, 0.075), vein * 0.65);
        gloss_sss = 0.85; // signals glossy waxy herb specular in fragment!

    } else if mode < 3.5 {
        // === MODE 3: TALL GOLDEN OAT / BROME SEED PANICLES ===
        // Pre-shaped local 3D mesh (slender curved culm + 5 drooping diamond spikelets!)
        let H = (0.72 + 0.42 * rand2.y) * mix(0.8, 1.25, clump_hash) * scale_fade * grass.style.y;
        let wind_sway = wind_vec * (H * 0.72 * (0.85 + 0.3 * rand3)) + wake * H * 0.9;
        let flutter = vec2<f32>(
            sin(time * 4.8 + dot(tuft_xz, vec2<f32>(1.2, 1.7)) + rand2.x * 6.28),
            cos(time * 4.1 + dot(tuft_xz, vec2<f32>(1.6, 0.9)) + rand2.y * 6.28),
        ) * (0.04 + 0.065 * gust);

        let rot_c = cos(base_yaw);
        let rot_s = sin(base_yaw);
        var lp = v.position * H;
        let rx = lp.x * rot_c - lp.z * rot_s;
        let rz = lp.x * rot_s + lp.z * rot_c;
        let bend = t * t;
        let disp = (wind_sway + flutter + blade_dir * (H * 0.22)) * bend;
        // Arc-length height drop as tall oat stems bow gracefully in gusts.
        let drop = min(length(disp), H * 0.75) * 0.36 * bend;
        world_pos = vec3<f32>(tuft_xz.x + rx + disp.x, ground_y - 0.02 + lp.y - drop, tuft_xz.y + rz + disp.y);
        world_n = normalize(mix(hill_n, vec3<f32>(blade_dir.x * 0.4, 0.9, blade_dir.y * 0.4), 0.4));

        if part_id > 1.5 {
            // Luminous sunlit golden-amber drooping oat spikelets!
            col_root = vec3<f32>(0.34, 0.25, 0.075);
            col_tip = vec3<f32>(0.62, 0.44, 0.135) * (0.85 + 0.30 * rand2.x);
        } else {
            // Pale olive-straw culm stem
            col_root = vec3<f32>(0.055, 0.105, 0.018);
            col_tip = vec3<f32>(0.26, 0.22, 0.060);
        }

    } else if mode < 4.5 {
        // === MODE 4: ECOLOGICAL-DRIFT WILDFLOWER CLUSTERS ===
        // 3D star-petal blossom heads + stems; 1 dominant species per 18 m ecological drift!
        let H = (0.48 + 0.32 * rand2.y) * scale_fade * grass.style.y;
        let wind_sway = wind_vec * (H * 0.55) + wake * H * 0.85;
        let bob = vec2<f32>(
            sin(time * 5.2 + dot(tuft_xz, vec2<f32>(1.8, 1.3)) + rand2.x * 6.28),
            cos(time * 4.6 + dot(tuft_xz, vec2<f32>(1.1, 2.1))),
        ) * (0.025 + 0.04 * gust);

        let rot_c = cos(base_yaw);
        let rot_s = sin(base_yaw);
        let lp = v.position * H;
        let rx = lp.x * rot_c - lp.z * rot_s;
        let rz = lp.x * rot_s + lp.z * rot_c;
        let bend = t * t;
        let disp = (wind_sway + bob) * bend;
        let drop = min(length(disp), H * 0.65) * 0.30 * bend;
        world_pos = vec3<f32>(tuft_xz.x + rx + disp.x, ground_y - 0.02 + lp.y - drop, tuft_xz.y + rz + disp.y);
        world_n = normalize(mix(hill_n, vec3<f32>(0.0, 1.0, 0.0), 0.55));

        if part_id > 2.5 {
            // Pollen disc center (golden yellow on white daisies, dark velvety brown on orange poppies)
            let is_poppy = drift_species < 0.28;
            col_root = select(vec3<f32>(0.78, 0.56, 0.04), vec3<f32>(0.06, 0.03, 0.02), is_poppy);
            col_tip = col_root;
        } else if part_id > 1.5 {
            // 4 painterly European meadow flower species chosen by ecological drift zone:
            var petal = vec3<f32>(0.92, 0.90, 0.82); // White oxeye daisy / yarrow
            if drift_species < 0.28 {
                petal = vec3<f32>(0.90, 0.22, 0.03); // Field poppy / orange hawkweed
            } else if drift_species < 0.54 {
                petal = vec3<f32>(0.95, 0.68, 0.05); // Meadow buttercup
            } else if drift_species < 0.76 {
                petal = vec3<f32>(0.50, 0.22, 0.74); // Purple knapweed / wild clover
            }
            col_root = petal * 0.80;
            col_tip = petal * (0.95 + 0.18 * rand2.x);
            gloss_sss = 0.45; // crisp translucent petal backlight
        } else {
            col_root = vec3<f32>(0.035, 0.088, 0.016);
            col_tip = vec3<f32>(0.085, 0.165, 0.028);
        }

    } else {
        // === MODE 5: RIVERSIDE TALL REEDS, SEDGES & VELVET BROWN CATTAILS (Typha) ===
        let H = (1.15 + 0.68 * rand2.y) * scale_fade * grass.style.y;
        let wind_sway = wind_vec * (H * 0.34); // stiff reeds bend cubically mostly near top!
        let flutter = blade_side * sin(time * 3.8 + dot(tuft_xz, vec2<f32>(0.9, 1.3)) + rand2.x * 6.28) * (0.03 + 0.04 * gust);

        let rot_c = cos(base_yaw);
        let rot_s = sin(base_yaw);
        let lp = v.position * H;
        let rx = lp.x * rot_c - lp.z * rot_s;
        let rz = lp.x * rot_s + lp.z * rot_c;
        let bend = t * t * t; // stiff cubic bend for reeds & cattails
        let disp = (wind_sway + flutter) * bend;
        let drop = min(length(disp), H * 0.55) * 0.28 * bend;
        world_pos = vec3<f32>(tuft_xz.x + rx + disp.x, ground_y - 0.08 + lp.y - drop, tuft_xz.y + rz + disp.y);
        world_n = normalize(mix(hill_n, vec3<f32>(blade_dir.x * 0.35, 0.92, blade_dir.y * 0.35), 0.45));

        if part_id > 2.5 {
            // Velvet dark chocolate-umber cattail cigar head!
            col_root = vec3<f32>(0.11, 0.055, 0.025);
            col_tip = vec3<f32>(0.18, 0.095, 0.045);
        } else {
            // Cool glaucous blue-green sword reed blades with dry buff tips
            col_root = vec3<f32>(0.028, 0.068, 0.032);
            col_tip = mix(vec3<f32>(0.085, 0.165, 0.068), vec3<f32>(0.28, 0.24, 0.095), smoothstep(0.75, 1.0, t));
        }
    }

    var out: VertexOutput;
    out.clip_position = position_world_to_clip(world_pos);
    out.world_pos = world_pos;
    out.world_normal = world_n;
    out.col_root = col_root;
    out.col_tip = col_tip;
    out.params = vec4<f32>(t, gust, gloss_sss, dist);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_pos;
    let t = in.params.x;
    let gust = in.params.y;
    let gloss_sss = in.params.z;
    let dist = in.params.w;

    let to_eye = view.world_position - p;
    let V = normalize(to_eye);
    let N = normalize(in.world_normal);

    let sun_dir = normalize(grass.lighting.xyz);
    let day = clamp(grass.lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, grass.lighting.y)) * day;

    let cd = textureSampleLevel(clouds_tex, linear_sampler, p.xz / 520.0 - grass.sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.30 * day * smoothstep(0.84 - grass.sky_state.z, 1.12 - grass.sky_state.z, cd);

    // Natural root grounding AO (0.54 -> 1.0) so looking down & shaded sunset slopes stay lush, never charcoal black.
    let root_ao = mix(0.54, 1.0, smoothstep(0.0, 0.58, t));
    let albedo = mix(in.col_root, in.col_tip, smoothstep(0.05, 0.92, t));

    let raw_dot = dot(N, sun_dir);
    let ndl = clamp(raw_dot * 0.58 + 0.42, 0.22, 1.0);
    let sss_gain = mix(0.76, 1.08, clamp(gloss_sss, 0.0, 1.0));
    let sss = pow(clamp(dot(-V, normalize(sun_dir + N * 0.20)), 0.0, 1.0), 3.0) * (0.28 + 0.72 * t) * sss_gain;

    let H = normalize(sun_dir + V);
    let spec_exp = select(12.0, 28.0, gloss_sss > 0.7);
    let sheen_gain = select(0.16 + 0.52 * gust, 0.42, gloss_sss > 0.7);
    let sheen = pow(clamp(dot(N, H), 0.0, 1.0), spec_exp) * mix(t, 1.0, step(0.7, gloss_sss)) * sheen_gain;

    let sun_col = mix(vec3<f32>(0.16, 0.22, 0.38), mix(vec3<f32>(1.65, 1.46, 1.18), vec3<f32>(2.15, 0.96, 0.40), dusk), day);
    let hemi_sky = mix(vec3<f32>(0.02, 0.04, 0.08), mix(vec3<f32>(0.46, 0.60, 0.80), vec3<f32>(0.84, 0.58, 0.52), dusk), day);
    let hemi_gnd = mix(vec3<f32>(0.01, 0.015, 0.01), mix(vec3<f32>(0.16, 0.22, 0.06), vec3<f32>(0.30, 0.24, 0.09), dusk), day);
    let ambient = mix(hemi_gnd, hemi_sky, N.y * 0.5 + 0.5);

    let spec_tint = select(vec3<f32>(0.85, 0.92, 0.45), vec3<f32>(0.78, 0.88, 0.95), gloss_sss > 0.7);
    var color = albedo * root_ao * (ambient + sun_col * csh * (ndl + sss))
              + sun_col * csh * spec_tint * sheen * root_ao;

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
