// KCD2 + EnglandRPG + GEMI/bevy-grass (MIT) hybrid GPU-instanced meadow foliage shader.
// Key upgrades ported directly from bevy-grass (`blade.wesl`, `common.wesl`, `look.wesl`, `grass.wesl`):
//   1. Arclength-preserving drooping Bezier spine (`blade_curve`) with per-blade `twist`, `droop`, and `fold`
//   2. Tight botanical root crowns (6 hair-thin curved strands erupting from one base!) + ecological elevation/shore gradient
//   3. Built-in KCD2 tawny seed-plume tip expansion (`in_head`) + natural `straw_of` dry clumps & dead blades
//   4. Root-to-ground color blending (`ground_tint`), strong root AO (0.76), true two-sided backlit translucency,
//      and Tokuyoshi-Kaplanyan `normal_spread` specular AA (zero harsh sub-pixel sparkle!).

#import "downs_sky.wgsl"::{cloud_plane, valley_air, canopy_shadow, grove_fill}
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
@group(3) @binding(6) var woods: texture_2d<f32>;

struct Vertex {
    @location(2) root_xz: vec2<f32>,
    @location(0) position: vec3<f32>,
    @location(1) extra: vec4<f32>, // x = across [-1..1], y = t [0..1], z = strand_id, w = part_id
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) @interpolate(perspective, centroid) world_normal: vec3<f32>,
    @location(2) @interpolate(perspective, centroid) base_col: vec3<f32>,
    @location(3) @interpolate(perspective, centroid) look_a: vec4<f32>, // x = root_ao, y = sheen, z = translucency, w = dist
    @location(4) @interpolate(perspective, centroid) t_val: f32,
    @location(5) edge: vec2<f32>,
};

const TAU: f32 = 6.283185307;

fn hash21(p: vec2<f32>) -> f32 {
    // Mix both axes before folding so adjacent plants have independent traits.
    var q = fract(p.xyx * vec3<f32>(0.1031, 0.11369, 0.13787));
    q += dot(q, q.yzx + 19.19);
    return fract((q.x + q.y) * q.z);
}

fn hash22(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(
        hash21(p),
        hash21(p + vec2<f32>(37.2, 17.9)),
    );
}

// Broad grazed hollows, finer tussocks and a few narrow worn pockets.
// Both layers shorten here, but the low shoots keep the ground covered.
fn meadow_patches(p: vec2<f32>) -> vec2<f32> {
    // Reuse the seamless four-octave noise tile in stationary world space.
    // Rotating the second octave keeps its lobes off the broad field's axes.
    let broad = textureSampleLevel(clouds_tex, linear_sampler, p / 57.0, 0.0).r;
    let q = vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8);
    let detail = textureSampleLevel(clouds_tex, linear_sampler, q / 13.7, 0.0).r;
    let wear = smoothstep(0.64, 0.78, broad * 0.32 + detail * 0.68);
    let growth = broad * 0.58 + detail * 0.42;
    return vec2<f32>(wear, mix(0.68, 1.52, smoothstep(0.29, 0.68, growth)));
}

fn local_wind_gust(p: vec2<f32>, time: f32, wind_vec: vec2<f32>, gust: f32) -> vec2<f32> {
    let wlen = length(wind_vec);
    let wdir = select(vec2<f32>(0.78, -0.62), wind_vec / max(wlen, 1e-4), wlen > 1e-4);
    let wperp = vec2<f32>(-wdir.y, wdir.x);
    let along = dot(p, wdir);
    let across = dot(p, wperp);
    // Two travelling gust fronts + lateral turbulent eddy patch (~4.5 m and ~11 m wavelengths)
    let wave1 = sin(along * 0.42 - time * 2.35 + sin(across * 0.28 + time * 0.75) * 1.4) * 0.5 + 0.5;
    let wave2 = sin(along * 0.95 - time * 3.80 - across * 0.55) * 0.5 + 0.5;
    let eddy = sin(across * 0.68 + along * 0.31 - time * 1.95) * cos(along * 0.52 - across * 0.44 + time * 1.35);
    let gust_scale = (0.38 + 0.92 * wave1 * wave1 + 0.45 * wave2) * (0.82 + 0.55 * gust);
    let cross_swirl = wperp * (eddy * (0.24 + 0.38 * wlen + 0.25 * gust));
    return wind_vec * gust_scale + cross_swirl;
}

/// Dried-grass straw tint preserving luminance (ported from GEMI/bevy-grass `common.wesl`).
fn straw_of(color: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(color, vec3<f32>(0.3, 0.59, 0.11))) * vec3<f32>(1.28, 1.08, 0.56);
}

/// Arclength-preserving drooping Bezier spine (ported directly from GEMI/bevy-grass `common.wesl`).
/// Rises cleanly then arches gracefully over under gravity (`droop`), keeping exact blade length.
fn blade_curve(height: f32, offset_fraction: vec2<f32>, droop_wanted: f32) -> array<vec3<f32>, 3> {
    let wanted = offset_fraction * height;
    let droop = select(0.0, droop_wanted, dot(wanted, wanted) > 1e-12);
    let horizontal = min(length(wanted) + droop * 0.72 * height, height * 0.95);
    let offset = select(vec2<f32>(0.0), normalize(wanted) * horizontal, horizontal > 1e-6 && dot(wanted, wanted) > 1e-12);
    let p0 = vec3<f32>(0.0);
    var p2 = vec3<f32>(
        offset.x,
        sqrt(max(height * height - horizontal * horizontal, 0.0)) * (1.0 - 0.68 * droop),
        offset.y,
    );
    let ratio = horizontal / max(height, 1e-6);
    var p1 = vec3<f32>(0.0, height * max(1.0 - ratio, 0.08 * max(ratio, 1.0)), 0.0);
    p1.y += (height * 0.90 - p1.y) * min(droop * 2.0, 1.0);
    for (var i: i32 = 0; i < 2; i = i + 1) {
        let chord = distance(p2, p0);
        let polygon = distance(p1, p0) + distance(p2, p1);
        let scale = height / max((2.0 * chord + polygon) / 3.0, 1e-6);
        p1 = p0 + (p1 - p0) * scale;
        p2 = p1 + (p2 - p1) * scale;
    }
    return array<vec3<f32>, 3>(p0, p1, p2);
}

// Test a whole wind-bent plant against the four side planes. CPU cell
// culling is deliberately wider, especially when looking up or down.
fn outside_meadow_view(xz: vec2<f32>, y: f32, radius: f32) -> bool {
    let centre = vec3<f32>(xz.x, y, xz.y) - view.world_position;
    let axis = vec2<f32>(dot(centre, view.world_from_view[0].xyz),
                         dot(centre, view.world_from_view[1].xyz));
    let depth = -dot(centre, view.world_from_view[2].xyz);
    let scale = vec2<f32>(view.clip_from_view[0][0], view.clip_from_view[1][1]);
    return any(abs(axis * scale) > depth + radius * sqrt(1.0 + scale * scale));
}

fn cull_vert() -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    out.world_pos = vec3<f32>(0.0);
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    out.base_col = vec3<f32>(0.0);
    out.look_a = vec4<f32>(0.0);
    out.t_val = 0.0;
    out.edge = vec2<f32>(1.0);
    return out;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    let min_r = grass.ring.z;
    let max_r = grass.ring.w;
    let mode = grass.style.z;

    let cam_xz = view.world_position.xz;
    let cam_fwd = -vec3<f32>(view.world_from_view[2].x, view.world_from_view[2].y, view.world_from_view[2].z);
    let fwd_xz = normalize(vec2<f32>(cam_fwd.x, cam_fwd.z) + vec2<f32>(1e-5, 0.0));

    let is_close = (mode < 0.5) && (min_r < 0.5);
    let seed = v.root_xz;

    let rand2 = hash22(seed + vec2<f32>(mode * 47.3, mode * 19.1));
    let rand3 = hash21(seed + vec2<f32>(91.7 + mode * 13.0, 23.4));
    var tuft_xz = v.root_xz;

    let rel = tuft_xz - cam_xz;
    let dist2 = dot(rel, rel);
    if dist2 > max_r * max_r || (min_r > 0.0 && dist2 < min_r * min_r) {
        return cull_vert();
    }
    let dist = sqrt(dist2);

    let look_down = clamp(-cam_fwd.y, 0.0, 1.0);
    let safe_r = mix(4.2, 8.0, look_down);
    // Reject full tufts outside a conservative horizontal view cone before field fetches.
    let cos_half = inverseSqrt(1.0 + 1.0 / pow(view.clip_from_view[0][0],2.0));
    let min_dot = mix(cos_half-0.13, -0.25, smoothstep(0.1,0.78,abs(cam_fwd.y)));
    let dir_to_tuft = rel / max(dist, 0.001);
    if dist > safe_r && dot(dir_to_tuft, fwd_xz) < min_dot - 1.2 / dist {
        return cull_vert();
    }

    // Dual-scale seamless Voronoi clump LUT: fine botanical tuft crowns (~1.8 m) + broad meadow patches (~24 m).
    let clump = textureSampleLevel(clump_tex, linear_sampler, tuft_xz / 14.0, 0.0);
    let clump_hash = clump.r;
    let clump_pull = (clump.gb * 2.0 - 1.0);
    let clump_core = clump.a;
    // Organic tufted clustering (EnglandRPG / bevy-grass ELEPHANT_GRASS style) without artificial bare trenches!
    let pull_amt = select(0.22, 0.14, is_close);
    tuft_xz += clump_pull * (pull_amt * clump_core);

    let t_uv = (tuft_xz - grass.field_focus.xz) / grass.field_focus.y + 0.5;
    if t_uv.x < 0.01 || t_uv.x > 0.99 || t_uv.y < 0.01 || t_uv.y > 0.99 {
        return cull_vert();
    }
    let tf = textureSampleLevel(terrain_tex, linear_sampler, t_uv, 0.0);
    let ground_y = tf.r;
    // Fescue is length-constrained. Leave unrestricted reeds and oats alone.
    if mode < 1.5 && outside_meadow_view(tuft_xz, ground_y, 3.2) {
        return cull_vert();
    }
    let hill_n = normalize(vec3<f32>(tf.g, sqrt(max(1.0 - tf.g * tf.g - tf.b * tf.b, 0.04)), tf.b));
    let puddle_d = tf.a;

    // Ecological biome gradient (EnglandRPG pond bank -> KCD2 wildflower meadow -> grazed upland chalk downs!)
    let bank_moisture = (1.0 - smoothstep(0.15, 2.6, ground_y)) + smoothstep(-0.25, 0.02, puddle_d) * 0.7;
    let upland_t = smoothstep(5.5, 21.0, ground_y);
    let steep_slope = smoothstep(0.18, 0.38, 1.0 - hill_n.y);

    // Sample macro ecological drift LUT ONLY for oat/sorrel plumes (skips ~85% of tall fescue vertex fetches!).
    var drift_species = 0.5;
    if mode >= 2.5 && mode < 3.5 {
        let drift_lut = textureSampleLevel(clump_tex, linear_sampler, tuft_xz / 38.0 + vec2<f32>(0.27, 0.61), 0.0);
        drift_species = drift_lut.r;
    }

    let patches = meadow_patches(tuft_xz);
    let bare_soil = patches.x;
    let patch_height = patches.y;

    var species_scale = 1.0;
    if mode < 1.5 {
        if ground_y < 0.18 || puddle_d > 0.014 {
            return cull_vert();
        }
        // Subtle natural upland grazing thinning + irregular worn exposed-soil pockets (kept out of lush wet banks)
        let dry_bare = bare_soil * (1.0 - clamp(bank_moisture * 0.85, 0.0, 0.85));
        let hill_keep = mix(1.0, 0.90, upland_t * (1.0 - clump_core * 0.5)) * (1.0 - steep_slope * 0.45) * (1.0 - dry_bare * 0.48);
        if rand3 > hill_keep {
            return cull_vert();
        }
        species_scale *= 1.0 - dry_bare * 0.32;
    } else if mode < 3.5 {
        // Mode 3: KCD2 Tall Tawny-Amber Seed Plumes & Reddish Meadow Sorrel
        if ground_y < 0.42 || puddle_d > 0.01 || bare_soil > 0.35 {
            return cull_vert();
        }
        let oat_mask = clump_core * (0.50 + 0.50 * smoothstep(0.18, 0.76, drift_species)) * smoothstep(0.65, 1.28, patch_height);
        if oat_mask < 0.18 || rand3 > 0.68 {
            return cull_vert();
        }
        species_scale = smoothstep(0.18, 0.52, oat_mask);
    } else {
        // Mode 5: Lush Pond/Riverbank Tall Sedge, Reeds & Velvet Cattails (EnglandRPG #2 shoreline!)
        let river_band = (1.0 - smoothstep(0.18, 1.35, ground_y)) * smoothstep(-0.22, 0.00, ground_y);
        let puddle_band = smoothstep(-0.10, 0.02, puddle_d) * (1.0 - smoothstep(0.03, 0.14, puddle_d));
        let rip_mask = max(river_band, puddle_band);
        if rip_mask < 0.12 || rand3 > (0.42 + 0.52 * rip_mask) {
            return cull_vert();
        }
        species_scale = smoothstep(0.12, 0.52, rip_mask);
    }

    // CPU compaction already dithered both sides of the fescue overlaps.
    var scale_fade = species_scale;
    if mode > 0.5 {
        scale_fade *= 1.0 - smoothstep(max_r - grass.style.w, max_r, dist);
    }

    if scale_fade < 0.03 {
        return cull_vert();
    }

    // Shorter fescue and oats leave room for ferns beneath the canopy.
    if mode < 1.5 || (mode > 2.5 && mode < 3.5) {
        let tree_cover = textureSampleLevel(woods, linear_sampler, fract(tuft_xz / 1024.), 0.).b;
        scale_fade *= 1.0 - 0.65 * tree_cover;
    }

    let wind_uv = clamp((tuft_xz - grass.focus.xz) / grass.field_focus.w + 0.5, vec2<f32>(0.01), vec2<f32>(0.99));
    let wsample = textureSampleLevel(wind_tex, linear_sampler, wind_uv, 0.0);
    let wind_vec = wsample.xy * grass.sky_state.w;
    let gust = wsample.z;

    let across = v.extra.x;
    let t = v.extra.y;
    let strand_id = v.extra.z;
    let part_id = v.extra.w;

    let strand_hash = hash22(seed + vec2<f32>(strand_id * 19.3 + 5.1, strand_id * 31.7 + 2.9));
    let strand_r3 = hash21(seed + vec2<f32>(strand_id * 53.1 + 11.4, strand_id * 7.3 + 41.2));
    let time = grass.focus.y;

    // Player wake / footstep parting (guarded to <12 m so 85% of vertices skip 5 distance checks!).
    var wake = vec2<f32>(0.0);
    if dist < 12.0 {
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

    // Approximate underlying muted olive-tan turf color for seamless CryEngine/bevy-grass root-to-ground tinting!
    let macro_dry = clamp(smoothstep(0.22, 0.84, clump_hash * 0.58 + upland_t * 0.36), 0.0, 1.0);
    let turf_match = mix(
        mix(vec3<f32>(0.095, 0.125, 0.048), vec3<f32>(0.155, 0.165, 0.068), macro_dry),
        vec3<f32>(0.058, 0.082, 0.036),
        clamp(bank_moisture * 0.65, 0.0, 0.7),
    );

    let base_yaw = rand2.x * TAU;
    let strand_ang = base_yaw + strand_id * 1.0471975 + (strand_hash.x - 0.5) * 0.65;
    let blade_dir = vec2<f32>(cos(strand_ang), sin(strand_ang));
    let blade_side = vec2<f32>(-blade_dir.y, blade_dir.x);

    var world_pos = vec3<f32>(0.0);
    var world_n = hill_n;
    var base_col = vec3<f32>(0.12, 0.18, 0.05);
    var root_ao = 1.0;
    var sheen = 0.0;
    var translucency = 0.65;

    if mode < 1.5 {
        // === MODES 0 & 1: TIGHT ROOT-CROWN KCD2 / ELEPHANT-GRASS ARCHED STRANDS ===
        let is_low = part_id > 0.5 && part_id < 1.5;
        let is_seed_strand = part_id > 1.5;

        // Tight botanical root crown (2.5-6 cm radius close-up -> real clumps like EnglandRPG #2 & bevy-grass #5!)
        let crown_r = (0.022 + 0.048 * strand_hash.y) * mix(1.0, 2.6, smoothstep(12.0, 80.0, dist));
        let root_xz = tuft_xz + blade_dir * crown_r;

        // Ecological height: short grazed pockets (0.68x) <-> lush tall tussock clumps (1.52x) + wet-bank sedge
        let clump_h = mix(0.76, 1.28, clump_hash) * patch_height;
        let bank_tall = 1.0 + 0.46 * clamp(bank_moisture, 0.0, 1.0);
        let hill_trim = mix(1.0, 0.72, upland_t);
        var H = (0.36 + 0.34 * strand_hash.x) * clump_h * bank_tall * hill_trim * grass.style.y * scale_fade;
        if is_low {
            H *= 0.54;
        } else if is_seed_strand {
            H *= 1.22;
        }

        // Convert the coverage floor from pixels to metres at this plant's
        // view depth. Horizontal distance alone collapses it looking down.
        let root_w = (0.0072 + 0.0036 * strand_hash.y) * grass.style.x * select(1.0, 1.35, is_low);
        let depth = dot(vec3<f32>(rel.x, ground_y - view.world_position.y, rel.y), cam_fwd);
        let metres_per_px = 2.0 * max(depth, 0.0) / (view.viewport.w * view.clip_from_view[1][1]);
        let base_width = max(root_w, 1.20 * metres_per_px);
        var width = base_width * (1.0 - pow(t, 1.45));

        // Built-in KCD2 feathery tawny seed-head tip expansion on emergent strands (`bevy-grass` `in_head` trick!)
        let in_head = is_seed_strand && t > 0.65 && (strand_r3 > 0.30);
        if in_head {
            let head_bulge = sin(clamp((t - 0.65) / 0.35, 0.0, 1.0) * 3.14159);
            width = max(width, base_width * (1.0 + 1.35 * head_bulge));
        }

        // Graceful botanical twist, gentle KCD2/bevy-grass droop (0.20-0.36, NOT flat horizontal sticks!) & V-fold!
        let twist = (0.16 * TAU) * (strand_r3 * 2.0 - 1.0);
        let droop = select(0.24, 0.42, is_low) * (0.45 + 0.55 * strand_hash.x) * (0.85 + 0.45 * clamp(bank_moisture, 0.0, 1.0));
        let fold = select(0.32, 0.16, is_low);
        width *= (1.0 - 0.28 * fold);

        // Edge-on gentle camera turn (keeps slender strands solid from every viewing angle).
        let to_eye_xz = normalize(cam_xz - root_xz + vec2<f32>(1e-5, 0.0));
        var face = blade_dir;
        let facing_eye = dot(face, to_eye_xz);
        let edge_on = 1.0 - abs(facing_eye);
        face = normalize(mix(face, to_eye_xz * select(-1.0, 1.0, facing_eye >= 0.0), edge_on * 0.52));
        let tc = cos(twist * t);
        let ts = sin(twist * t);
        let turned = vec2<f32>(face.x * tc + face.y * ts, face.y * tc - face.x * ts);
        let side3 = vec3<f32>(turned.y, 0.0, -turned.x);
        // Correct foreshortening after twist. Leave the last triangle pointed
        // and cap compensation so edge-on blades never inflate into sheets.
        let projection = max(abs(dot(turned, to_eye_xz)), 0.42);
        width = max(width, min(0.63 / projection, 1.12) * metres_per_px);

        // Arclength-preserving drooping curve (`blade_curve`) + localized travelling gusts + wide stiffness variation!
        // Neighbouring blades share a front but flex at different times.
        let local_gust = local_wind_gust(root_xz, time + 0.27 * (strand_r3 - 0.5), wind_vec, gust);
        let stiffness = mix(0.28, 1.65, strand_hash.y * strand_hash.y) * mix(0.75, 1.25, strand_r3);
        let base_lean = select(0.12, 0.38, is_low) + 0.24 * strand_hash.x;
        let wind_frac = local_gust * (select(0.44, 0.20, is_low) * stiffness) + wake * 0.85;
        let curve = blade_curve(H, blade_dir * base_lean + wind_frac, droop);
        let u = 1.0 - t;
        var spine = curve[0] * (u * u) + curve[1] * (2.0 * u * t) + curve[2] * (t * t);
        let tangent = normalize((curve[1] - curve[0]) * (2.0 * u) + (curve[2] - curve[1]) * (2.0 * t) + vec3<f32>(0.0, 1e-4, 0.0));

        // Fast tip flutter on near strands
        let flutter_amp = (0.020 + 0.044 * gust) * (1.0 - smoothstep(20.0, 62.0, dist)) * t * t;
        let flutter_ph = time * 4.6 + dot(root_xz, vec2<f32>(1.3, 1.9)) + strand_hash.x * TAU;
        spine += side3 * (sin(flutter_ph) * flutter_amp);

        world_pos = vec3<f32>(root_xz.x, ground_y - 0.028, root_xz.y) + spine + side3 * (across * width);

        // V-folded rounded blade normal blended with hill normal so sunlit fields catch light cleanly.
        let raw_n = normalize(cross(side3, tangent) + vec3<f32>(0.0, 1e-4, 0.0));
        let cup = 0.577 * (1.0 - 1.5 * fold);
        let curved_n = normalize(raw_n + side3 * (across * cup));
        world_n = normalize(mix(hill_n, curved_n, 0.55 * smoothstep(0.0, 0.55, t)));

        // === FRESH SUNLIT KCD2 / BEVY-GRASS (`wildflower_meadow.grass.ron`) NATURAL PALETTE ===
        let lush_root = vec3<f32>(0.046, 0.109, 0.035);
        let lush_tip  = vec3<f32>(0.186, 0.316, 0.099);
        let dry_root  = vec3<f32>(0.088, 0.115, 0.036);
        let dry_tip   = vec3<f32>(0.296, 0.290, 0.119);
        let bank_tip  = vec3<f32>(0.131, 0.269, 0.089);

        let r_col = mix(lush_root, dry_root, macro_dry);
        var t_col = mix(lush_tip, dry_tip, macro_dry);
        t_col = mix(t_col, bank_tip, clamp(bank_moisture * 0.65, 0.0, 0.65));

        let shade = mix(0.84, 1.14, clump_hash) * (0.92 + 0.16 * strand_hash.x);
        var col = mix(r_col, t_col, pow(t, 0.70)) * shade;

        // 18% of clumps drift warmly toward dry hay/straw (KCD2 sunlit meadow warmth)
        let is_straw_clump = step(0.82, fract(clump_hash * 5.3));
        col = mix(col, straw_of(col), 0.34 * is_straw_clump);

        // Gentle sun-bleached tips on upper blades
        let dry_tip_amt = 0.16 * smoothstep(0.52, 1.0, t) * (0.35 + 1.05 * strand_r3);
        col = mix(col, straw_of(col) * 1.05, min(dry_tip_amt, 0.72));

        // 4% fully dry straw blades scattered through the turf
        if strand_r3 > 0.96 {
            col = straw_of(col) * 0.92;
        }

        // KCD2 warm russet-tawny seed plumes at the top of emergent strands!
        if in_head {
            let head_col = mix(vec3<f32>(0.50, 0.31, 0.09), vec3<f32>(0.64, 0.40, 0.13), strand_hash.x) * shade;
            col = mix(col, head_col, smoothstep(0.62, 0.76, t));
        }

        col *= 0.92 + 0.14 * (1.0 - abs(across));
        col = mix(col, turf_match, 0.28 * (1.0 - smoothstep(0.0, 0.32, t)));

        base_col = col;
        // Deep grounded root AO (0.14 -> 1.0) so roots tuck into rich dark turf shadow while upper blades pop into light!
        root_ao = mix(0.14, 1.0, pow(smoothstep(0.0, 0.74, t), 0.86));
        sheen = 0.28 * smoothstep(0.40, 0.84, t) * (1.0 + 0.50 * gust);
        translucency = select(0.84, 0.48, in_head);

    } else if mode < 3.5 {
        // === MODE 3: KCD2 TALL TAWNY-AMBER OAT / BROME SEED PANICLES & REDDISH MEADOW SORREL ===
        let is_sorrel = drift_species > 0.74;
        let H = (0.74 + 0.42 * rand2.y) * select(1.0, 0.82, is_sorrel) * mix(0.82, 1.24, clump_hash) * scale_fade * grass.style.y;
        let wind_sway = wind_vec * (H * 0.68 * (0.85 + 0.3 * rand3)) + wake * H * 0.9;
        let flutter = vec2<f32>(
            sin(time * 4.5 + dot(tuft_xz, vec2<f32>(1.2, 1.7)) + rand2.x * TAU),
            cos(time * 3.9 + dot(tuft_xz, vec2<f32>(1.6, 0.9)) + rand2.y * TAU),
        ) * (0.035 + 0.055 * gust);

        let rot_c = cos(base_yaw);
        let rot_s = sin(base_yaw);
        let lp = v.position * H;
        let rx = lp.x * rot_c - lp.z * rot_s;
        let rz = lp.x * rot_s + lp.z * rot_c;
        let bend = t * t;
        let disp = (wind_sway + flutter + blade_dir * (H * 0.22)) * bend;
        let drop = min(length(disp), H * 0.72) * 0.34 * bend;
        world_pos = vec3<f32>(tuft_xz.x + rx + disp.x, ground_y - 0.025 + lp.y - drop, tuft_xz.y + rz + disp.y);
        world_n = normalize(mix(hill_n, vec3<f32>(blade_dir.x * 0.4, 0.9, blade_dir.y * 0.4), 0.45));

        if part_id > 1.5 {
            if is_sorrel {
                base_col = mix(vec3<f32>(0.34, 0.11, 0.055), vec3<f32>(0.50, 0.18, 0.085), smoothstep(0.65, 1.0, t)) * (0.88 + 0.24 * rand2.x);
            } else {
                base_col = mix(vec3<f32>(0.34, 0.24, 0.09), vec3<f32>(0.52, 0.35, 0.13), smoothstep(0.65, 1.0, t)) * (0.86 + 0.28 * rand2.x);
            }
        } else {
            base_col = mix(vec3<f32>(0.065, 0.095, 0.030), select(vec3<f32>(0.24, 0.20, 0.075), vec3<f32>(0.22, 0.11, 0.055), is_sorrel), t);
        }
        root_ao = mix(0.28, 1.0, smoothstep(0.0, 0.55, t));
        sheen = 0.24 * t;
        translucency = 0.62;

    } else {
        // === MODE 5: RIVERSIDE TALL SEDGE, REEDS & VELVET BROWN CATTAILS (EnglandRPG #2 pond bank!) ===
        let H = (1.10 + 0.65 * rand2.y) * scale_fade * grass.style.y;
        let wind_sway = wind_vec * (H * 0.32);
        let flutter = blade_side * sin(time * 3.6 + dot(tuft_xz, vec2<f32>(0.9, 1.3)) + rand2.x * TAU) * (0.026 + 0.036 * gust);

        let rot_c = cos(base_yaw);
        let rot_s = sin(base_yaw);
        let lp = v.position * H;
        let rx = lp.x * rot_c - lp.z * rot_s;
        let rz = lp.x * rot_s + lp.z * rot_c;
        let bend = t * t * t;
        let disp = (wind_sway + flutter) * bend;
        let drop = min(length(disp), H * 0.52) * 0.26 * bend;
        world_pos = vec3<f32>(tuft_xz.x + rx + disp.x, ground_y - 0.08 + lp.y - drop, tuft_xz.y + rz + disp.y);
        world_n = normalize(mix(hill_n, vec3<f32>(blade_dir.x * 0.35, 0.92, blade_dir.y * 0.35), 0.45));

        if part_id > 2.5 {
            base_col = mix(vec3<f32>(0.10, 0.052, 0.024), vec3<f32>(0.17, 0.092, 0.044), t);
        } else {
            base_col = mix(vec3<f32>(0.032, 0.062, 0.028), mix(vec3<f32>(0.092, 0.148, 0.058), vec3<f32>(0.24, 0.20, 0.088), smoothstep(0.75, 1.0, t)), t);
        }
        root_ao = mix(0.24, 1.0, smoothstep(0.0, 0.55, t));
        sheen = 0.25 * t;
        translucency = 0.55;
    }

    var out: VertexOutput;
    out.clip_position = position_world_to_clip(world_pos);
    out.world_pos = world_pos;
    out.world_normal = world_n;
    out.base_col = base_col;
    out.look_a = vec4<f32>(root_ao, sheen, translucency, dist);
    out.t_val = t;
    // Distances to the two ribbon sides. They meet at the tip vertex.
    out.edge = select(vec2<f32>(1.0), vec2<f32>(1.0 + across, 1.0 - across)
        * (1.0 - t), mode < 1.5);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let p = in.world_pos;
    let root_ao = in.look_a.x;
    let sheen = in.look_a.y;
    let translucency = in.look_a.z;
    let t = in.t_val;

    let V = normalize(view.world_position - p);
    let raw_n = normalize(in.world_normal);
    // True two-sided blade normal (ported from GEMI/bevy-grass `grass.wesl`)
    let N = raw_n * select(-1.0, 1.0, is_front);

    let sun_dir = normalize(grass.lighting.xyz);
    let day = clamp(grass.lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, grass.lighting.y)) * day;

    let cd = textureSampleLevel(clouds_tex, linear_sampler, cloud_plane(p, sun_dir) - grass.sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.42 * day * smoothstep(0.84 - grass.sky_state.z, 1.12 - grass.sky_state.z, cd);

    // Deep root shadow + crisp directional contrast + soft chlorophyll backlighting on thinner upper blade tips!
    let raw_sun = dot(N, sun_dir);
    let backlit = raw_sun < 0.0;
    let lit_n = select(N, -N, backlit);
    let ndl = clamp(dot(lit_n, sun_dir) * 0.84 + 0.16, 0.10, 1.0);
    // Fade narrow highlights as the last section falls below a pixel.
    let tip_coverage = 1.0 - 0.55 * smoothstep(0.045, 0.24, fwidth(t));
    let tip_thin = smoothstep(0.24, 1.0, t) * tip_coverage;
    let transmitted = select(vec3<f32>(1.0), vec3<f32>(1.08, 1.09, 0.76) * (0.32 + 0.68 * translucency * (0.45 + 0.55 * tip_thin)), backlit);
    // Soft all-angle tip rim/backlighting + strong sun-facing forward scatter through thin sunlit tips
    let back_align = clamp(dot(-V, normalize(sun_dir + lit_n * 0.18)), 0.0, 1.0);
    let view_sss = pow(back_align, 2.8) * translucency * (0.20 + 1.05 * tip_thin);
    let tip_glow = (0.14 + 0.34 * pow(back_align * 0.5 + 0.5, 2.0)) * tip_thin * tip_thin * translucency;

    // Tokuyoshi-Kaplanyan specular antialiasing (`normal_spread` from `bevy-grass/look.wesl`):
    let dnx = dpdx(raw_n);
    let dny = dpdy(raw_n);
    let spread = min(0.5 * (dot(dnx, dnx) + dot(dny, dny)), 0.22);
    let rough_base = 0.74 - 0.26 * sheen;
    let alpha_sq = min(rough_base * rough_base + spread, 1.0);
    // The old exponent floor of four clamped away the entire roughness range.
    let spec_pow = clamp(2.0 / max(alpha_sq, 0.03) - 2.0, 1.0, 28.0);
    let H = normalize(sun_dir + V);
    let spec = pow(max(dot(lit_n, H), 0.0), spec_pow) * (0.055 + 0.22 * sheen) * (1.0 - 3.0 * spread) * select(1.0, 0.25, backlit);

    let sun_col = mix(vec3<f32>(0.16, 0.22, 0.38), mix(vec3<f32>(1.72, 1.54, 1.26), vec3<f32>(2.20, 1.00, 0.44), dusk), day);
    let day_ir = vec3<f32>(0.209424, 0.260891, 0.367083)
        + vec3<f32>(0.067170, 0.088842, 0.120590) * lit_n.x
        + vec3<f32>(0.211683, 0.262582, 0.372720) * lit_n.y
        + vec3<f32>(-0.059156, -0.080388, -0.113399) * lit_n.z;
    let dusk_ir = vec3<f32>(0.309567, 0.311636, 0.320766)
        + vec3<f32>(0.064866, 0.052850, 0.036904) * lit_n.x
        + vec3<f32>(0.255104, 0.272551, 0.301435) * lit_n.y
        + vec3<f32>(-0.126480, -0.096465, -0.059008) * lit_n.z;
    let shade = canopy_shadow(woods, linear_sampler, p.xz, sun_dir, false);
    let ambient = mix(vec3<f32>(0.02, 0.03, 0.05), max(mix(day_ir, dusk_ir, dusk), vec3<f32>(0.02)), day)
                * grove_fill(shade);

    let direct_diffuse = in.base_col * (ndl * transmitted + vec3<f32>(1.21, 1.10, 0.70) * (view_sss * 0.92 + tip_glow));
    let spec_tint = vec3<f32>(0.84, 0.91, 0.75);
    let root_amb = mix(0.64, 1.0, smoothstep(0.0, 0.60, t));
    var color = (in.base_col * ambient * root_amb + sun_col * csh * shade.x * (direct_diffuse + spec_tint * spec)) * root_ao;

    // Thin edges flicker between the sunlit blade and its darker neighbours.
    // Estimate the fraction of each pixel inside the ribbon, then filter
    // that contrast toward shaded foliage under the same sky and canopy.
    let footprint = max(fwidth(in.edge), vec2<f32>(0.0001));
    let coverage = smoothstep(vec2<f32>(0.0), footprint * 0.85, in.edge);
    let turf = vec3<f32>(0.088, 0.140, 0.055)
        * (ambient + sun_col * csh * shade.x * 0.55);
    color = mix(color, turf, (1.0 - coverage.x * coverage.y) * 0.54);
    return vec4<f32>(valley_air(color, view.world_position, -V, distance(p, view.world_position),
        in.clip_position.xy, grass.lighting, grass.sky_state.xyz, clouds_tex, linear_sampler, woods, true), 1.0);
}
