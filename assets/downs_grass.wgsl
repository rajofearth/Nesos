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

// LightweightVK vegetation demo's broad traveling gust fronts (MIT; see
// docs/third-party/lightweightvk_ai-grass-attribution.md), adapted to the Downs hash.
// These slow, world-locked bands modulate local swells so neighboring patches do not
// all lean together when the 256 m sampled wind field wraps.
fn wind_value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (vec2<f32>(3.0) - 2.0 * f);
    let a = hash21(i) * 2.0 - 1.0;
    let b = hash21(i + vec2<f32>(1.0, 0.0)) * 2.0 - 1.0;
    let c = hash21(i + vec2<f32>(0.0, 1.0)) * 2.0 - 1.0;
    let d = hash21(i + vec2<f32>(1.0, 1.0)) * 2.0 - 1.0;
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn broad_gust_fronts(p: vec2<f32>, time: f32, wdir: vec2<f32>) -> f32 {
    let advected = p - wdir * (7.0 * time);
    let fronts = wind_value_noise(advected * 0.006 + vec2<f32>(3.0, 1.0))
        + 0.5 * wind_value_noise((p - wdir * (9.0 * time)) * 0.017 + vec2<f32>(1.0, 8.0));
    return clamp(1.2 * (0.6 + 0.8 * fronts), 0.12, 1.55);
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
    // Slow, velvety rolling wind swells (~22 m primary, ~11 m secondary) + gentle lateral eddy
    let wave1 = sin(along * 0.28 - time * 1.05 + sin(across * 0.18 + time * 0.36) * 1.15) * 0.5 + 0.5;
    let wave2 = sin(along * 0.56 - time * 1.62 - across * 0.32) * 0.5 + 0.5;
    let eddy = sin(across * 0.42 + along * 0.22 - time * 0.82) * cos(along * 0.34 - across * 0.28 + time * 0.58);
    let gust_scale = (0.46 + 0.56 * wave1 * wave1 + 0.22 * wave2) * (0.86 + 0.44 * gust);
    let cross_swirl = wperp * (eddy * (0.08 + 0.18 * wlen + 0.10 * gust));
    let fronts = broad_gust_fronts(p, time, wdir);
    return (wind_vec * gust_scale + cross_swirl) * fronts;
}

/// Dried-grass straw tint preserving luminance (ported from GEMI/bevy-grass `common.wesl`).
fn straw_of(color: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(color, vec3<f32>(0.3, 0.59, 0.11))) * vec3<f32>(1.28, 1.08, 0.56);
}

/// Unit tangent for a horizontal bend-angle vector `ang_xz` (radians), soft-clamped by `max_theta`
/// with C^infinity sinc behavior through zero (zero snaps when wind opposes natural droop).
fn arc_tangent(ang_xz: vec2<f32>, max_theta: f32) -> vec3<f32> {
    let raw = length(ang_xz);
    let theta = max_theta * tanh(min(raw / max_theta, 6.0));
    let scale = select(1.0 - (raw * raw) * 0.16666667, sin(theta) / raw, raw > 1e-4);
    return vec3<f32>(ang_xz.x * scale, cos(theta), ang_xz.y * scale);
}

/// Ghost of Tsushima inextensible Cubic Bezier blade curve:
///   B(t)  = (1-t)^3 P0 + 3(1-t)^2 t P1 + 3(1-t) t^2 P2 + t^3 P3
///   B'(t) = 3(1-t)^2 (P1-P0) + 6(1-t) t (P2-P1) + 3 t^2 (P3-P2)
/// Progressive unit-tangent control legs + Gravesen arc-length normalization preserve exact blade
/// length (<0.3% error) so bent blades arch smoothly downward with zero polygon kinks or shear.
/// Returns array(position, unit_tangent).
fn eval_blade_arc(
    height: f32,
    t: f32,
    root_tilt: vec2<f32>,
    droop_ang: vec2<f32>,
    wind_ang: vec2<f32>,
    wake_ang: vec2<f32>,
    max_theta: f32,
) -> array<vec3<f32>, 2> {
    let d0 = arc_tangent(root_tilt + wind_ang * 0.16 + wake_ang * 0.48, max_theta);
    let d1 = arc_tangent(root_tilt + droop_ang * 0.46 + wind_ang * 0.62 + wake_ang * 0.94, max_theta);
    let d2 = arc_tangent(root_tilt + droop_ang * 1.12 + wind_ang * 1.16 + wake_ang * 1.18, max_theta);

    let seg = height * 0.33333334;
    let p1_raw = d0 * seg;
    let p2_raw = p1_raw + d1 * seg;
    let p3_raw = p2_raw + d2 * seg;

    // Control polygon length = 3 * seg = height identically; Gravesen estimate = 0.5 * (chord + polygon).
    let chord = length(p3_raw);
    let arclen_scale = height / max(0.5 * (chord + height), 1e-5);
    let p1 = p1_raw * arclen_scale;
    let p2 = p2_raw * arclen_scale;
    let p3 = p3_raw * arclen_scale;

    let u = 1.0 - t;
    let u2 = u * u;
    let t2 = t * t;
    let pos = p1 * (3.0 * u2 * t) + p2 * (3.0 * u * t2) + p3 * (t2 * t);
    let deriv = p1 * (3.0 * u2) + (p2 - p1) * (6.0 * u * t) + (p3 - p2) * (3.0 * t2);
    let tangent = normalize(deriv + vec3<f32>(0.0, 1e-5, 0.0));
    return array<vec3<f32>, 2>(pos, tangent);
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
    // Avoid squaring wind amplitude in calm air while preserving strong storm/rain gusts.
    let wind_scale = 0.52 + 0.48 * grass.sky_state.w;
    let wind_vec = wsample.xy * wind_scale;
    let gust = wsample.z;

    let across = v.extra.x;
    let t = v.extra.y;
    let part_id = v.extra.w;
    // Cylinder vertices store height within each part in z. Use the same bend
    // and flutter seed throughout the stalk, head and tip to keep them joined.
    let strand_id = select(v.extra.z, 0.0, mode > 4.5 && part_id > 0.5);

    let strand_hash = hash22(seed + vec2<f32>(strand_id * 19.3 + 5.1, strand_id * 31.7 + 2.9));
    let strand_r3 = hash21(seed + vec2<f32>(strand_id * 53.1 + 11.4, strand_id * 7.3 + 41.2));
    let time = grass.focus.y;

    // Soft radial player/wildlife wake parting (smooth center roll-off + saturated recovery).
    var wake = vec2<f32>(0.0);
    if dist < 12.0 {
        let to_p = tuft_xz - grass.contact.xy;
        let p_d2 = dot(to_p, to_p);
        if p_d2 < 1.35 {
            let p_d = sqrt(max(p_d2, 1e-5));
            let radial = to_p / p_d;
            let vel_len = length(grass.contact.zw);
            let push_dir = select(
                radial,
                normalize(mix(grass.contact.zw / max(vel_len, 1e-4), radial, smoothstep(0.02, 0.22, p_d)) + vec2<f32>(1e-5, 0.0)),
                vel_len > 0.05,
            );
            let falloff = 1.0 - smoothstep(0.06, 1.16, p_d);
            wake += push_dir * (falloff * falloff * 1.45);
        }
        for (var ti: i32 = 0; ti < 4; ti = ti + 1) {
            let m = grass.trail[ti];
            if m.z > 0.01 {
                let td = tuft_xz - m.xy;
                let td2 = dot(td, td);
                if td2 < 0.96 {
                    let len = sqrt(max(td2, 1e-5));
                    let falloff = 1.0 - smoothstep(0.05, 0.98, len);
                    wake += (td / len) * (falloff * falloff * m.z * 1.05);
                }
            }
        }
        let w_mag = length(wake);
        if w_mag > 1e-4 {
            wake *= (1.65 * tanh(min(w_mag / 1.65, 5.0))) / w_mag;
        }
    }
    let wake_mag = length(wake);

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
    let sun_xz = normalize(grass.lighting.xz + vec2<f32>(1e-4, 0.0));
    let sun_reach = clamp(0.36 / max(grass.lighting.y, 0.25), 0.24, 1.05);
    let inv_ny = 1.0 / max(hill_n.y, 0.35);

    var world_pos = vec3<f32>(0.0);
    var world_n = hill_n;
    var base_col = vec3<f32>(0.12, 0.18, 0.05);
    var root_ao = 1.0;
    var sheen = 0.0;
    var translucency = 0.65;
    var tuft_shadow = 1.0;

    if mode < 1.5 {
        // === MODES 0 & 1: GHOST OF TSUSHIMA CUBIC BEZIER ROOT-CROWN ARCHED STRANDS ===
        let is_low = part_id > 0.5 && part_id < 1.5;
        let is_seed_strand = part_id > 1.5;

        // Tight botanical root crown (2.2-6 cm radius close-up) kept flush on hillsides
        let crown_r = (0.022 + 0.048 * strand_hash.y) * mix(1.0, 2.6, smoothstep(12.0, 80.0, dist));
        let root_off = blade_dir * crown_r;
        let root_xz = tuft_xz + root_off;
        let root_slope_dy = -(hill_n.x * root_off.x + hill_n.z * root_off.y) * inv_ny;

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

        // Fine natural meadow blades with graceful full-length taper (eliminates chunky foreground ribbons).
        let root_w = (0.0054 + 0.0026 * strand_hash.y) * grass.style.x * select(1.0, 1.28, is_low);
        let depth = dot(vec3<f32>(rel.x, ground_y - view.world_position.y, rel.y), cam_fwd);
        let metres_per_px = 2.0 * max(depth, 0.0) / (view.viewport.w * view.clip_from_view[1][1]);
        let base_width = max(root_w, 1.08 * metres_per_px);
        var width = base_width * (1.0 - pow(t, 1.18));

        // Delicate feathery seed-head tip expansion on emergent strands
        let in_head = is_seed_strand && t > 0.68 && (strand_r3 > 0.42);
        if in_head {
            let head_bulge = sin(clamp((t - 0.68) / 0.32, 0.0, 1.0) * 3.14159);
            width = max(width, base_width * (0.95 + 0.55 * head_bulge));
        }

        // Natural botanical blade twist + supple resting gravity arc proportional to height & flexibility
        let twist = (0.16 * TAU) * (strand_r3 * 2.0 - 1.0);
        let fold = select(0.28, 0.16, is_low);
        width *= (1.0 - 0.22 * fold);

        let h_weight = clamp(H / 0.50, 0.48, 1.42);
        let flex = mix(0.62, 1.28, strand_hash.y);
        let moist_weight = 0.88 + 0.28 * clamp(bank_moisture, 0.0, 1.0);
        let seed_weight = select(1.0, 1.08, is_seed_strand);
        let droop_rad = select(0.56, 0.84, is_low) * h_weight * flex * moist_weight * seed_weight;
        let root_tilt = blade_dir * (select(0.05, 0.18, is_low) + select(0.075, 0.13, is_low) * strand_hash.x);

        // Coherent slow wind waves + subtle individual stiffness phase offset
        let local_gust = local_wind_gust(root_xz, time + 0.18 * (strand_r3 - 0.5), wind_vec, gust);
        let stiffness = mix(0.56, 1.28, strand_hash.y * strand_hash.y) * mix(0.86, 1.14, strand_r3);
        let wind_ang = local_gust * (select(0.78, 0.40, is_low) * stiffness * h_weight);
        let wake_ang = wake * select(1.02, 0.82, is_low);
        let max_theta = mix(1.62, 1.38, smoothstep(0.15, 0.95, wake_mag));

        let arc = eval_blade_arc(H, t, root_tilt, blade_dir * droop_rad, wind_ang, wake_ang, max_theta);
        var spine = arc[0];
        let tangent = arc[1];

        // Ghost of Tsushima glancing-angle tilt + twist -> orthogonal ribbon frame
        let to_eye_xz = normalize(cam_xz - root_xz + vec2<f32>(1e-5, 0.0));
        let facing_eye = dot(blade_dir, to_eye_xz);
        let edge_on = 1.0 - abs(facing_eye);
        let face = normalize(mix(blade_dir, to_eye_xz * select(-1.0, 1.0, facing_eye >= 0.0), edge_on * edge_on * 0.54));
        let tc = cos(twist * t);
        let ts = sin(twist * t);
        let turned = vec2<f32>(face.x * tc + face.y * ts, face.y * tc - face.x * ts);
        let side0 = vec3<f32>(turned.y, 0.0, -turned.x);
        var side_perp = side0 - tangent * dot(side0, tangent);
        if dot(side_perp, side_perp) < 1e-4 {
            let alt = vec3<f32>(-turned.x, 0.0, -turned.y);
            side_perp = alt - tangent * dot(alt, tangent);
        }
        let side3 = normalize(side_perp + vec3<f32>(1e-5, 0.0, 0.0));
        // Geometric front-face normal matches triangle winding cross(side3, tangent) so fragment is_front flips accurately.
        let blade_n = normalize(cross(side3, tangent));

        // Foreshortening guard after twist without inflating foreground blades into flat cards.
        let projection = max(abs(dot(turned, to_eye_xz)), 0.42);
        width = max(width, min(0.63 / projection, 1.12) * metres_per_px);

        // Gentle unhurried tip breeze shimmer (scales down in calm air, active in gusts)
        let w_act = clamp(length(local_gust) * 0.85 + gust * 0.32, 0.12, 1.6);
        let flutter_amp = (0.004 + 0.015 * w_act) * (1.0 - smoothstep(18.0, 56.0, dist)) * t * t;
        let flutter_ph = time * 2.35 + dot(root_xz, vec2<f32>(0.9, 1.4)) + strand_hash.x * TAU;
        spine += side3 * (sin(flutter_ph) * flutter_amp);

        // Subtle V-cupped cross-section thickness on foreground blades + rounded Ghost of Tsushima normals
        let cup_depth = select(0.0, (1.0 - across * across) * width * 0.24, is_close);
        world_pos = vec3<f32>(root_xz.x, ground_y + root_slope_dy - 0.028, root_xz.y)
                  + spine + side3 * (across * width) - blade_n * cup_depth;

        let cup_round = mix(0.44, 0.30, fold);
        world_n = normalize(blade_n + side3 * (across * cup_round));

        // === LUSH HARMONIOUS SUNLIT MEADOW PALETTE (soft emerald-olive, no harsh straw contrast) ===
        let lush_root = vec3<f32>(0.044, 0.112, 0.036);
        let lush_tip  = vec3<f32>(0.175, 0.328, 0.092);
        let dry_root  = vec3<f32>(0.068, 0.118, 0.038);
        let dry_tip   = vec3<f32>(0.242, 0.295, 0.102);
        let bank_tip  = vec3<f32>(0.125, 0.278, 0.086);

        let r_col = mix(lush_root, dry_root, macro_dry);
        var t_col = mix(lush_tip, dry_tip, macro_dry);
        t_col = mix(t_col, bank_tip, clamp(bank_moisture * 0.65, 0.0, 0.65));

        let shade = mix(0.88, 1.12, clump_hash) * (0.94 + 0.12 * strand_hash.x);
        var col = mix(r_col, t_col, pow(t, 0.72)) * shade;

        // Subtle warm olive-hay patches without breaking visual smoothness
        let is_straw_clump = step(0.84, fract(clump_hash * 5.3));
        col = mix(col, straw_of(col), 0.16 * is_straw_clump);

        // Soft sun-warmed tips on upper blades (kept cohesive with the emerald canopy)
        let dry_tip_amt = 0.075 * smoothstep(0.58, 1.0, t) * (0.35 + 0.85 * strand_r3);
        col = mix(col, straw_of(col) * 0.98, min(dry_tip_amt, 0.28));

        // Rare natural dry straw blades (~1.5%)
        if strand_r3 > 0.985 {
            col = mix(col, straw_of(col) * 0.88, 0.65);
        }

        // Delicate warm russet-tawny seed tips on emergent strands
        if in_head {
            let head_col = mix(vec3<f32>(0.36, 0.28, 0.10), vec3<f32>(0.48, 0.36, 0.13), strand_hash.x) * shade;
            col = mix(col, head_col, smoothstep(0.66, 0.82, t) * 0.72);
        }

        col *= 0.92 + 0.14 * (1.0 - abs(across));
        col = mix(col, turf_match, 0.28 * (1.0 - smoothstep(0.0, 0.32, t)));

        // Inter-blade crown cavity AO + directional neighbor-tuft self-shadowing
        let sun_clump = textureSampleLevel(clump_tex, linear_sampler, (root_xz + sun_xz * sun_reach) / 14.0, 0.0).a;
        let self_lee = 0.5 - 0.5 * dot(blade_dir, sun_xz);
        let lower_mask = 1.0 - smoothstep(0.26, 0.88, t);
        tuft_shadow = clamp(
            1.0 - (0.40 * sun_clump + 0.22 * clump_core * self_lee + select(0.0, 0.16, is_low)) * lower_mask,
            0.30,
            1.0,
        );

        base_col = col;
        // Rich shadowed depth near soil while arched crests & sunlit tips pop crisply into light
        root_ao = mix(0.11, 1.0, pow(smoothstep(0.0, 0.78, t), 0.88)) * (1.0 - 0.18 * clump_core * lower_mask);
        sheen = 0.32 * smoothstep(0.36, 0.84, t) * (1.0 + 0.38 * gust);
        translucency = select(0.90, 0.50, in_head);

    } else if mode < 3.5 {
        // === MODE 3: KCD2 TALL TAWNY-AMBER OAT / BROME SEED PANICLES & REDDISH MEADOW SORREL ===
        let is_sorrel = drift_species > 0.74;
        let H = (0.74 + 0.42 * rand2.y) * select(1.0, 0.82, is_sorrel) * mix(0.82, 1.24, clump_hash) * scale_fade * grass.style.y;
        let local_gust = local_wind_gust(tuft_xz, time + 0.20 * (rand3 - 0.5), wind_vec, gust);
        let wind_ang = local_gust * (0.95 * (0.85 + 0.3 * rand3));
        let droop_ang = blade_dir * (0.48 + 0.24 * rand2.y);
        let arc = eval_blade_arc(H, t, blade_dir * 0.08, droop_ang, wind_ang, wake * 0.95, 1.65);

        let flutter = vec2<f32>(
            sin(time * 2.1 + dot(tuft_xz, vec2<f32>(0.9, 1.3)) + rand2.x * TAU),
            cos(time * 1.85 + dot(tuft_xz, vec2<f32>(1.2, 0.7)) + rand2.y * TAU),
        ) * ((0.008 + 0.018 * gust) * t * t);

        let rot_c = cos(base_yaw);
        let rot_s = sin(base_yaw);
        let lp = v.position * H;
        let rx = lp.x * rot_c - lp.z * rot_s;
        let rz = lp.x * rot_s + lp.z * rot_c;
        let local_dy = lp.y - H * t;
        world_pos = vec3<f32>(tuft_xz.x + rx + arc[0].x + flutter.x, ground_y - 0.025 + arc[0].y + local_dy, tuft_xz.y + rz + arc[0].z + flutter.y);
        world_n = normalize(mix(hill_n, vec3<f32>(arc[1].x * 0.45 + blade_dir.x * 0.25, max(arc[1].y, 0.35), arc[1].z * 0.45 + blade_dir.y * 0.25), 0.52));

        let sun_clump = textureSampleLevel(clump_tex, linear_sampler, (tuft_xz + sun_xz * sun_reach) / 14.0, 0.0).a;
        tuft_shadow = clamp(1.0 - 0.34 * sun_clump * (1.0 - smoothstep(0.24, 0.78, t)), 0.42, 1.0);

        if part_id > 1.5 {
            if is_sorrel {
                base_col = mix(vec3<f32>(0.34, 0.11, 0.055), vec3<f32>(0.50, 0.18, 0.085), smoothstep(0.65, 1.0, t)) * (0.88 + 0.24 * rand2.x);
            } else {
                base_col = mix(vec3<f32>(0.34, 0.24, 0.09), vec3<f32>(0.52, 0.35, 0.13), smoothstep(0.65, 1.0, t)) * (0.86 + 0.28 * rand2.x);
            }
        } else {
            base_col = mix(vec3<f32>(0.065, 0.095, 0.030), select(vec3<f32>(0.24, 0.20, 0.075), vec3<f32>(0.22, 0.11, 0.055), is_sorrel), t);
        }
        root_ao = mix(0.20, 1.0, smoothstep(0.0, 0.62, t));
        sheen = 0.24 * t;
        translucency = 0.66;

    } else {
        // === MODE 5: RIVERSIDE ARCHED REEDS & SCULPTED 3D VELVET BROWN CATTAILS ===
        let H = (1.08 + 0.62 * rand2.y) * scale_fade * grass.style.y;
        let has_cattail = hash21(seed + vec2<f32>(71.3, 19.7)) > 0.20;
        if !has_cattail && part_id > 1.5 {
            return cull_vert();
        }

        if part_id < 0.5 {
            // Sleek, multi-segment gracefully arched 3D companion reed blades fanning around stalk.
            let reed_ang = base_yaw + strand_id * (TAU * 0.25) + (strand_hash.x - 0.5) * 0.80;
            let reed_dir = vec2<f32>(cos(reed_ang), sin(reed_ang));
            let crown_r = 0.032 + 0.052 * strand_hash.y;
            let root_off = reed_dir * crown_r;
            let root_xz = tuft_xz + root_off;
            let root_slope_dy = -(hill_n.x * root_off.x + hill_n.z * root_off.y) * inv_ny;

            let blade_h = H * (0.64 + 0.34 * strand_hash.x);
            let root_w = (0.0072 + 0.0036 * strand_hash.y) * grass.style.x;
            let depth = dot(vec3<f32>(rel.x, ground_y - view.world_position.y, rel.y), cam_fwd);
            let metres_per_px = 2.0 * max(depth, 0.0) / (view.viewport.w * view.clip_from_view[1][1]);
            let base_width = max(root_w, 1.05 * metres_per_px);
            let width = base_width * (1.0 - pow(t, 1.32));

            let droop_rad = 0.34 + 0.52 * strand_hash.y;
            let root_tilt = reed_dir * (0.08 + 0.14 * strand_hash.x);
            let local_gust = local_wind_gust(root_xz, time + 0.16 * (strand_r3 - 0.5), wind_vec, gust);
            let arc = eval_blade_arc(
                blade_h,
                t,
                root_tilt,
                reed_dir * droop_rad,
                local_gust * 0.62,
                wake * 0.65,
                1.48,
            );
            var spine = arc[0];
            let tangent = arc[1];

            let to_eye_xz = normalize(cam_xz - root_xz + vec2<f32>(1e-5, 0.0));
            let facing_eye = dot(reed_dir, to_eye_xz);
            let edge_on = 1.0 - abs(facing_eye);
            let face = normalize(mix(
                reed_dir,
                to_eye_xz * select(-1.0, 1.0, facing_eye >= 0.0),
                edge_on * edge_on * 0.38,
            ));
            let twist = 0.24 * (strand_r3 * 2.0 - 1.0);
            let tc = cos(twist * t);
            let ts = sin(twist * t);
            let turned = vec2<f32>(face.x * tc + face.y * ts, face.y * tc - face.x * ts);
            let side0 = vec3<f32>(turned.y, 0.0, -turned.x);
            var side_perp = side0 - tangent * dot(side0, tangent);
            if dot(side_perp, side_perp) < 1e-4 {
                let alt = vec3<f32>(-turned.x, 0.0, -turned.y);
                side_perp = alt - tangent * dot(alt, tangent);
            }
            let side3 = normalize(side_perp + vec3<f32>(1e-5, 0.0, 0.0));
            let blade_n = normalize(cross(side3, tangent));

            let flutter_amp = (0.005 + 0.013 * gust) * (1.0 - smoothstep(24.0, 62.0, dist)) * t * t;
            let flutter_ph = time * 2.05 + dot(root_xz, vec2<f32>(0.8, 1.1)) + strand_hash.x * TAU;
            spine += side3 * (sin(flutter_ph) * flutter_amp);

            let cup_depth = (1.0 - across * across) * width * 0.26;
            world_pos = vec3<f32>(root_xz.x, ground_y + root_slope_dy - 0.08, root_xz.y)
                + spine + side3 * (across * width) - blade_n * cup_depth;
            world_n = normalize(blade_n + side3 * (across * 0.46));

            // Natural cool marsh-olive / glaucous Typha reed leaves (no loud yellow strips).
            let shade = mix(0.84, 1.14, strand_hash.x) * mix(0.88, 1.12, rand2.x);
            let root_col = vec3<f32>(0.022, 0.052, 0.024);
            let mid_col = vec3<f32>(0.058, 0.118, 0.048);
            var tip_col = vec3<f32>(0.098, 0.146, 0.056);
            if strand_r3 > 0.76 {
                tip_col = mix(tip_col, vec3<f32>(0.148, 0.128, 0.058), 0.55);
            }
            var col = mix(root_col, mix(mid_col, tip_col, smoothstep(0.35, 1.0, t)), pow(t, 0.78)) * shade;
            col *= 0.90 + 0.16 * (1.0 - abs(across));
            base_col = col;
            root_ao = mix(0.16, 1.0, smoothstep(0.0, 0.56, t));
            tuft_shadow = mix(0.58, 1.0, smoothstep(0.0, 0.52, t));
            sheen = 0.24 * smoothstep(0.28, 0.88, t);
            translucency = 0.56;
        } else {
            // Sculpted 3D cylindrical cattail stem (1.0), dry tip spike (2.0), and 6-sided velvet spike (3.0).
            let stalk_lean = 0.10 + 0.16 * rand2.x;
            let local_gust = local_wind_gust(tuft_xz, time + 0.14 * (rand3 - 0.5), wind_vec, gust);
            let arc = eval_blade_arc(
                H,
                t,
                blade_dir * 0.04,
                blade_dir * stalk_lean,
                local_gust * 0.42,
                wake * 0.40,
                1.15,
            );
            let tangent = arc[1];
            let rot_c = cos(base_yaw);
            let rot_s = sin(base_yaw);
            // Right-handed orthonormal cylinder frame (f_x, tangent, f_z) tracking the curved stalk.
            let ref_x = vec3<f32>(rot_c, 0.0, rot_s);
            let f_z = normalize(cross(ref_x, tangent) + vec3<f32>(0.0, 0.0, 1e-5));
            let f_x = normalize(cross(tangent, f_z));

            let rad_scale = clamp(H, 0.98, 1.56) * mix(0.90, 1.14, rand2.x);
            let radial_world = f_x * (v.position.x * rad_scale) + f_z * (v.position.z * rad_scale);
            let flutter = blade_side * (sin(time * 1.85 + dot(tuft_xz, vec2<f32>(0.7, 1.0)) + rand2.x * TAU) * (0.005 + 0.011 * gust) * t * t);
            let local_dy = (v.position.y - t) * H;
            world_pos = vec3<f32>(
                tuft_xz.x + arc[0].x + flutter.x,
                ground_y - 0.08 + arc[0].y + local_dy,
                tuft_xz.y + arc[0].z + flutter.y,
            ) + radial_world;

            // Smooth outward 3D radial + rounded cap normal encoded in local XZ and extra.x (ny).
            let rad_xz = normalize(v.position.xz + vec2<f32>(1e-6, 0.0));
            let ny = clamp(v.extra.x, -0.95, 0.95);
            let nr = sqrt(max(1.0 - ny * ny, 0.02));
            world_n = normalize(f_x * (rad_xz.x * nr) + f_z * (rad_xz.y * nr) + tangent * ny);

            if part_id > 2.5 {
                // Velvet brown cattail cylinder head: deep chocolate-espresso caps + rich russet velvet body.
                let head_v = clamp(v.extra.z, 0.0, 1.0);
                let cap_ao = smoothstep(0.0, 0.16, head_v) * (1.0 - smoothstep(0.84, 1.0, head_v) * 0.35);
                let velvet_dark = vec3<f32>(0.048, 0.023, 0.010);
                let velvet_rich = vec3<f32>(0.124, 0.058, 0.023);
                base_col = mix(velvet_dark, velvet_rich, 0.32 + 0.68 * cap_ao) * mix(0.84, 1.16, rand2.x);
                root_ao = mix(0.56, 1.0, cap_ao);
                tuft_shadow = 1.0;
                sheen = 0.85;
                translucency = 0.0;
            } else if part_id > 1.5 {
                // Slender dry tawny tip spike protruding cleanly above the cattail head.
                let spike_v = clamp(v.extra.z, 0.0, 1.0);
                base_col = mix(vec3<f32>(0.105, 0.082, 0.042), vec3<f32>(0.165, 0.132, 0.068), spike_v);
                root_ao = 0.90;
                tuft_shadow = 1.0;
                sheen = 0.16;
                translucency = 0.02;
            } else {
                // Thin 3D cylindrical marsh-olive cattail stem.
                base_col = mix(vec3<f32>(0.026, 0.060, 0.025), vec3<f32>(0.074, 0.118, 0.045), smoothstep(0.0, 0.75, t));
                root_ao = mix(0.20, 1.0, smoothstep(0.0, 0.50, t));
                tuft_shadow = mix(0.64, 1.0, smoothstep(0.0, 0.52, t));
                sheen = 0.22;
                translucency = 0.02;
            }
        }
    }

    var out: VertexOutput;
    out.clip_position = position_world_to_clip(world_pos);
    out.world_pos = world_pos;
    out.world_normal = world_n;
    out.base_col = base_col;
    out.look_a = vec4<f32>(root_ao, sheen, translucency, tuft_shadow);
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
    let tuft_shadow = in.look_a.w;
    let t = in.t_val;

    let V = normalize(view.world_position - p);
    let raw_n = normalize(in.world_normal);
    // Compute screen-space derivatives in uniform control flow before branching on solid 3D vs blade.
    let fw_t = fwidth(t);
    let dnx = dpdx(raw_n);
    let dny = dpdy(raw_n);
    let fw_edge = fwidth(in.edge);
    let is_solid_3d = translucency < 0.05;

    let sun_dir = normalize(grass.lighting.xyz);
    let day = clamp(grass.lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, grass.lighting.y)) * day;

    let cd = textureSampleLevel(clouds_tex, linear_sampler, cloud_plane(p, sun_dir) - grass.sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.42 * day * smoothstep(0.84 - grass.sky_state.z, 1.12 - grass.sky_state.z, cd);

    // Solid 3D cylindrical geometry (velvet cattail spike & stem) preserves true outward 3D radial normals
    // instead of flattening toward +Y or flipping shadow-side normals toward the sun.
    let face_n = raw_n * select(-1.0, 1.0, is_front);
    let up_blend = mix(0.56, 0.20, smoothstep(0.0, 0.58, t));
    let blade_N = normalize(mix(face_n, vec3<f32>(face_n.x * 0.35, 1.0, face_n.z * 0.35), up_blend));
    let N = select(blade_N, raw_n, is_solid_3d);

    let shade = canopy_shadow(woods, linear_sampler, p.xz, sun_dir, false);
    let sun_col = mix(vec3<f32>(0.16, 0.22, 0.38), mix(vec3<f32>(1.72, 1.54, 1.26), vec3<f32>(2.20, 1.00, 0.44), dusk), day);

    var color = vec3<f32>(0.0);
    if is_solid_3d {
        let raw_ndotl = dot(N, sun_dir);
        let ndotv = clamp(dot(N, V), 0.0, 1.0);
        let is_velvet = sheen > 0.5;
        let wrap = select(0.16, 0.28, is_velvet);
        let ndl_wrap = clamp((raw_ndotl + wrap) / (1.0 + wrap), 0.0, 1.0);
        // Distinct 3D cylindrical roll-off from sunlit ridge into deep shadowed far side.
        let ndl_cyl = ndl_wrap * (0.28 + 0.72 * ndl_wrap);

        // Sky hemisphere irradiance evaluated with true 3D radial normal so cylinder sides wrap smoothly.
        let day_ir = vec3<f32>(0.209424, 0.260891, 0.367083)
            + vec3<f32>(0.067170, 0.088842, 0.120590) * N.x
            + vec3<f32>(0.211683, 0.262582, 0.372720) * N.y
            + vec3<f32>(-0.059156, -0.080388, -0.113399) * N.z;
        let dusk_ir = vec3<f32>(0.309567, 0.311636, 0.320766)
            + vec3<f32>(0.064866, 0.052850, 0.036904) * N.x
            + vec3<f32>(0.255104, 0.272551, 0.301435) * N.y
            + vec3<f32>(-0.126480, -0.096465, -0.059008) * N.z;
        let ambient = mix(vec3<f32>(0.022, 0.032, 0.052), max(mix(day_ir, dusk_ir, dusk), vec3<f32>(0.02)), day)
            * grove_fill(shade);

        // Velvet cattail micro-fuzz grazing rim + subtle cylindrical curvature modulation at night
        // so the camera-aligned night torch wraps naturally around the rounded 3D cylinder.
        let velvet_rim = select(0.0, pow(1.0 - ndotv, 2.4) * (0.24 + 0.76 * clamp(raw_ndotl * 0.5 + 0.5, 0.0, 1.0)), is_velvet);
        let H = normalize(sun_dir + V);
        let stem_spec = select(pow(max(dot(N, H), 0.0), 14.0) * 0.10, 0.0, is_velvet);
        let direct_term = in.base_col * ndl_cyl
            + vec3<f32>(0.19, 0.11, 0.055) * velvet_rim * 0.65
            + vec3<f32>(0.80, 0.86, 0.72) * stem_spec;

        let cyl_amb = mix(0.55, 1.05, 0.5 + 0.5 * N.y) * mix(0.68, 1.05, ndotv);
        let night_cyl = mix(1.0, mix(0.32, 1.12, pow(ndotv, 0.90)), 0.82 * (1.0 - day));
        let amb_ao = mix(0.35, 1.0, root_ao) * mix(0.76, 1.0, tuft_shadow);
        color = (in.base_col * ambient * amb_ao * cyl_amb
            + sun_col * csh * shade.x * direct_term * root_ao * tuft_shadow) * night_cyl;
    } else {
        // Deep root shadow + crisp directional contrast + soft chlorophyll backlighting on thinner upper blade tips!
        let raw_sun = dot(N, sun_dir);
        let backlit = raw_sun < 0.0;
        let lit_n = select(N, -N, backlit);
        let ndl = clamp(dot(lit_n, sun_dir) * 0.84 + 0.16, 0.10, 1.0);
        // Fade narrow highlights as the last section falls below a pixel.
        let tip_coverage = 1.0 - 0.55 * smoothstep(0.045, 0.24, fw_t);
        let tip_thin = smoothstep(0.24, 1.0, t) * tip_coverage;
        let transmitted = select(vec3<f32>(1.0), vec3<f32>(1.08, 1.09, 0.76) * (0.32 + 0.68 * translucency * (0.45 + 0.55 * tip_thin)), backlit);
        // Soft all-angle tip rim/backlighting + strong sun-facing forward scatter through thin sunlit tips
        let back_align = clamp(dot(-V, normalize(sun_dir + lit_n * 0.18)), 0.0, 1.0);
        let view_sss = pow(back_align, 2.8) * translucency * (0.20 + 1.05 * tip_thin);
        let tip_glow = (0.14 + 0.34 * pow(back_align * 0.5 + 0.5, 2.0)) * tip_thin * tip_thin * translucency;

        // Tokuyoshi-Kaplanyan specular antialiasing (`normal_spread` from `bevy-grass/look.wesl`):
        let spread = min(0.5 * (dot(dnx, dnx) + dot(dny, dny)), 0.22);
        let rough_base = 0.74 - 0.26 * sheen;
        let alpha_sq = min(rough_base * rough_base + spread, 1.0);
        // The old exponent floor of four clamped away the entire roughness range.
        let spec_pow = clamp(2.0 / max(alpha_sq, 0.03) - 2.0, 1.0, 28.0);
        let H = normalize(sun_dir + V);
        let spec = pow(max(dot(lit_n, H), 0.0), spec_pow) * (0.055 + 0.22 * sheen) * (1.0 - 3.0 * spread) * select(1.0, 0.25, backlit);

        let day_ir = vec3<f32>(0.209424, 0.260891, 0.367083)
            + vec3<f32>(0.067170, 0.088842, 0.120590) * lit_n.x
            + vec3<f32>(0.211683, 0.262582, 0.372720) * lit_n.y
            + vec3<f32>(-0.059156, -0.080388, -0.113399) * lit_n.z;
        let dusk_ir = vec3<f32>(0.309567, 0.311636, 0.320766)
            + vec3<f32>(0.064866, 0.052850, 0.036904) * lit_n.x
            + vec3<f32>(0.255104, 0.272551, 0.301435) * lit_n.y
            + vec3<f32>(-0.126480, -0.096465, -0.059008) * lit_n.z;
        let ambient = mix(vec3<f32>(0.02, 0.03, 0.05), max(mix(day_ir, dusk_ir, dusk), vec3<f32>(0.02)), day)
            * grove_fill(shade);

        let direct_diffuse = in.base_col * (ndl * transmitted + vec3<f32>(1.14, 1.16, 0.68) * (view_sss * 0.88 + tip_glow * 0.84));
        let spec_tint = vec3<f32>(0.84, 0.91, 0.75);
        let amb_ao = mix(0.28, 1.0, smoothstep(0.0, 0.66, t)) * mix(0.72, 1.0, tuft_shadow);
        let direct_ao = root_ao * tuft_shadow;
        color = in.base_col * ambient * amb_ao + sun_col * csh * shade.x * (direct_diffuse + spec_tint * spec) * direct_ao;

        // Soft pixel-footprint edge feathering toward shaded neighbor foliage for silky anti-aliased grass.
        let footprint = max(fw_edge, vec2<f32>(0.0001));
        let coverage = smoothstep(vec2<f32>(0.0), footprint * 1.35, in.edge);
        let turf = vec3<f32>(0.088, 0.148, 0.054)
            * (ambient * amb_ao + sun_col * csh * shade.x * 0.56 * mix(0.45, 1.0, direct_ao));
        color = mix(color, turf, (1.0 - coverage.x * coverage.y) * 0.62);
    }
    return vec4<f32>(valley_air(color, view.world_position, -V, distance(p, view.world_position),
        in.clip_position.xy, grass.lighting, grass.sky_state.xyz, clouds_tex, linear_sampler, woods, true), 1.0);
}
