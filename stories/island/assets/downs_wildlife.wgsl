// Ambient Sky & Meadow Wildlife Shader (1 MaterialPlugin, 3 batched draw calls total):
//   kind == 0: Soaring & wheeling birds (articulated 2-joint flapping/gliding wing cycles)
//   kind == 1: Meadow butterflies (double-wing V-clap flutter + natural English downs species)
//   kind == 2: River dragonflies (rapid twin-pair shimmer flutter + iridescent body)

#import bevy_pbr::{
    forward_io::Vertex,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
}

struct WildlifeUniforms {
    lighting: vec4<f32>,
    sky_state: vec4<f32>,
    anim: vec4<f32>, // x = time, y = kind (0=bird, 1=butterfly, 2=dragonfly), z = rain, w = overcast
    pos_scale: array<vec4<f32>, 48>,
    fwd_bank: array<vec4<f32>, 48>,
    wing_style: array<vec4<f32>, 48>, // x = phase, y = flap_amp, z = tint_seed, w = rest / fold blend
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> u: WildlifeUniforms;

struct WildOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) wing_info: vec4<f32>, // x = span_t, y = chord_t, z = part_id, w = tint_seed
    @location(3) wing_pair: f32,
}

fn cull_vert() -> WildOut {
    var out: WildOut;
    out.clip_position = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    out.world_pos = vec3<f32>(0.0);
    out.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    out.wing_info = vec4<f32>(0.0);
    out.wing_pair = 0.0;
    return out;
}

@vertex
fn vertex(v: Vertex) -> WildOut {
    let idx = clamp(u32(round(v.uv.x)), 0u, 47u);
    let ps = u.pos_scale[idx];
    if ps.w <= 0.001 {
        return cull_vert();
    }

    let fb = u.fwd_bank[idx];
    let ws = u.wing_style[idx];
    let kind = u.anim.y;

    let span = v.uv.y;       // 0 at spine -> 1 at wingtip
    let wsign = v.color.x;   // -1 left, +1 right, 0 body/tail
    let chord = v.color.y;   // 0 leading edge -> 1 trailing edge
    let part_id = v.color.z; // part tag
    let wing_pair = v.color.w;

    var lp = v.position;
    var ln = v.normal;

    let phase = ws.x;
    let amp = ws.y;
    let rest = ws.w;
    // CPU integrates phase using vertical acceleration, ascent and energy.
    // A banked glide locks both wrists with a little less dihedral.
    let glide = (1.0 - amp) * (1.0 - 0.35 * abs(fb.w));

    if kind < 0.5 {
        // === SOARING & WHEELING BIRD: 2-JOINT ARTICULATED FLAP + THERMAL DIHEDRAL GLIDE ===
        if abs(wsign) > 0.2 {
            let inner = clamp(span / 0.48, 0.0, 1.0);
            let outer = clamp((span - 0.44) / 0.56, 0.0, 1.0);

            let stroke_inner = sin(phase) * 0.18 * amp;
            let stroke_outer = sin(phase - 0.62) * 0.24 * amp;

            // Soaring dihedral arch: slight upward lift at wrist, delicately curved primary tips
            let glide_arch = (inner * 0.095 - outer * outer * 0.055) * glide;
            let dy = inner * stroke_inner + outer * outer * stroke_outer + glide_arch;

            // Slight span foreshortening preserves true wing length during large strokes
            let bend_sq = dy * dy;
            lp.x *= sqrt(max(0.28, 1.0 - bend_sq / max(lp.x * lp.x, 0.005)));
            lp.y += dy;

            // Aerodynamic wing pitch twist on downstroke vs upstroke
            let twist = cos(phase - 0.35) * 0.055 * amp * span;
            lp.y += (chord - 0.5) * twist;
            lp.z -= abs(stroke_outer) * 0.06 * outer;

            // Fold the primaries back along the tail at the perch.
            lp = mix(lp, vec3<f32>(wsign * (0.047 + 0.026 * sin(span * 3.14)),
                0.027 - chord * 0.055, 0.11 - span * 0.42 - 0.065 * chord), rest);
            let slope = clamp((stroke_inner * 1.2 + stroke_outer * 1.4) * wsign, -0.85, 0.85);
            ln = normalize(ln + vec3<f32>(-slope, 0.0, 0.0));
        } else {
            // Subtle body counter-bobbing during active flapping
            lp.y -= sin(phase) * 0.028 * amp;
        }
    } else if kind < 1.5 {
        // === MEADOW BUTTERFLY: DOUBLE-WING V-CLAP FLUTTER ===
        if abs(wsign) > 0.2 {
            let lag = wing_pair * 0.24;
            let stroke = sin(phase - lag) + 0.18 * sin((phase - lag) * 2.0);
            let bask = 0.78 + 0.53 * sin(phase - lag);
            let angle = (0.16 + 1.08 * stroke) * amp + bask * rest;
            let ca = cos(angle);
            let sa = sin(angle);
            let rx = abs(lp.x);
            let ry = lp.y;
            lp.x = wsign * (rx * ca - ry * sa);
            lp.y = rx * sa + ry * ca;
            ln = normalize(vec3<f32>(-wsign * sa, ca, ln.z * 0.3));
        } else {
            lp.y -= sin(phase) * 0.025 * amp;
        }
    } else {
        // === RIVER DRAGONFLY: RAPID TWIN-PAIR SHIMMER FLUTTER ===
        if abs(wsign) > 0.2 {
            let lag = wing_pair * 1.38; // forewing and hindwing beat out of phase
            let angle = sin(phase + lag) * 0.46 * amp + 0.11 * rest;
            let ca = cos(angle);
            let sa = sin(angle);
            let rx = abs(lp.x);
            let ry = lp.y;
            lp.x = wsign * (rx * ca - ry * sa);
            lp.y = rx * sa + ry * ca;
            ln = normalize(vec3<f32>(-wsign * sa, ca, 0.1));
        }
    }

    // Orthonormal flight frame with banking into turns
    let fwd = normalize(fb.xyz);
    let world_up = vec3<f32>(0.0, 1.0, 0.0);
    var right0 = cross(world_up, fwd);
    let rlen = length(right0);
    if rlen < 0.001 {
        right0 = vec3<f32>(1.0, 0.0, 0.0);
    } else {
        right0 = right0 / rlen;
    }
    let up0 = cross(fwd, right0);

    let bank = fb.w;
    let cb = cos(bank);
    let sb = sin(bank);
    let right = right0 * cb + up0 * sb;
    let up = up0 * cb - right0 * sb;

    let world_pos = ps.xyz + (right * lp.x + up * lp.y + fwd * lp.z) * ps.w;
    let world_n = normalize(right * ln.x + up * ln.y + fwd * ln.z);

    var out: WildOut;
    out.clip_position = position_world_to_clip(world_pos);
    out.world_pos = world_pos;
    out.world_normal = world_n;
    out.wing_info = vec4<f32>(span, chord, part_id, ws.z);
    out.wing_pair = wing_pair;
    return out;
}

@fragment
fn fragment(in: WildOut, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let kind = u.anim.y;
    let span = in.wing_info.x;
    let chord = in.wing_info.y;
    let part_id = in.wing_info.z;
    let tint = in.wing_info.w;

    let sun_dir = normalize(u.lighting.xyz);
    let day = clamp(u.lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, u.lighting.y)) * day;
    let to_eye = view.world_position - in.world_pos;
    let dist = length(to_eye);
    let V = to_eye / max(dist, 0.001);

    var N = normalize(in.world_normal);
    if !is_front {
        N = -N;
    }

    let sun_col = mix(vec3<f32>(1.65, 1.48, 1.24), vec3<f32>(2.10, 0.96, 0.42), dusk) * day;
    let overcast_dim = 1.0 - 0.55 * u.anim.w;
    let sky_amb = mix(vec3<f32>(0.34, 0.42, 0.54), vec3<f32>(0.42, 0.45, 0.50), u.anim.w) * day;
    let ndl = max(dot(N, sun_dir), 0.0);
    let back_lit = pow(max(dot(-V, sun_dir), 0.0), 3.0);

    var col = vec3<f32>(0.1);

    if kind < 0.5 {
        // === SOARING BIRD PLUMAGE ===
        // Natural red-kite / buzzard / rook tones: dark umber/charcoal mantle, slightly lighter barred underside
        let warm_raptor = vec3<f32>(0.11, 0.075, 0.052);
        let slate_rook = vec3<f32>(0.055, 0.062, 0.075);
        let pale_gull = vec3<f32>(0.34, 0.36, 0.39);
        var albedo = mix(warm_raptor, slate_rook, smoothstep(0.2, 0.7, tint));
        if tint > 0.78 {
            albedo = mix(albedo, pale_gull, 0.65);
        }
        // Darker swept primary wingtips & lighter underwing coverts
        let tip_dark = smoothstep(0.62, 0.96, span);
        albedo *= 1.0 - 0.42 * tip_dark;
        if !is_front && part_id > 0.5 {
            albedo = mix(albedo, albedo * 1.45 + vec3<f32>(0.04, 0.035, 0.025), 0.55);
        }

        // Subtle sunlit translucent feather edge when gliding high against bright sky
        let feather_trans = vec3<f32>(0.32, 0.22, 0.14) * back_lit * span * 0.45 * overcast_dim * day;
        col = albedo * (sky_amb * 0.75 + sun_col * overcast_dim * (0.25 + 0.85 * ndl)) + feather_trans;
    } else if kind < 1.5 {
        // === MEADOW BUTTERFLY WING PATTERNS ===
        var albedo = vec3<f32>(0.06, 0.05, 0.04); // dark thorax
        if part_id > 0.5 {
            var wing_base = vec3<f32>(0.90, 0.88, 0.76); // Meadow White
            var border = vec3<f32>(0.12, 0.11, 0.10);
            if tint < 0.26 {
                // Chalkhill Blue (iconic English downs butterfly!)
                wing_base = vec3<f32>(0.38, 0.66, 0.88);
                border = vec3<f32>(0.18, 0.20, 0.22);
            } else if tint < 0.52 {
                // Brimstone Yellow
                wing_base = vec3<f32>(0.88, 0.84, 0.22);
                border = vec3<f32>(0.52, 0.56, 0.14);
            } else if tint < 0.78 {
                // Small Tortoiseshell / Peacock Amber
                wing_base = vec3<f32>(0.82, 0.36, 0.09);
                border = vec3<f32>(0.10, 0.07, 0.05);
            }
            let edge_dark = smoothstep(0.76, 0.98, span) * (0.55 + 0.45 * chord);
            let vein = 0.90 + 0.10 * sin(chord * 18.0 + span * 6.0);
            albedo = mix(wing_base * vein, border, edge_dark * 0.72);
        }
        // Thin sunlit translucent butterfly wings glow softly from both sides!
        let diffuse = 0.38 + 0.62 * abs(dot(N, sun_dir));
        let glow = albedo * (0.35 + 0.45 * back_lit) * overcast_dim;
        col = albedo * (sky_amb * 0.85 + sun_col * overcast_dim * diffuse * 0.85) + glow * day * 0.35;
    } else {
        // === RIVER DRAGONFLY IRIDESCENCE & GOSSAMER WINGS ===
        if part_id < 0.5 {
            let emerald = vec3<f32>(0.04, 0.44, 0.38);
            let cobalt = vec3<f32>(0.06, 0.28, 0.66);
            let irid = mix(emerald, cobalt, smoothstep(0.25, 0.75, tint));
            let fres = pow(1.0 - abs(dot(N, V)), 2.4);
            let spec = pow(max(dot(reflect(-sun_dir, N), V), 0.0), 36.0) * overcast_dim;
            col = irid * (sky_amb * 0.8 + sun_col * overcast_dim * (0.3 + 0.8 * ndl))
                + vec3<f32>(0.35, 0.78, 0.88) * fres * 0.35 * day
                + sun_col * spec * 0.65;
        } else {
            // Shimmering sunlit gossamer wings
            let glint = pow(max(abs(dot(N, normalize(sun_dir + V))), 0.0), 14.0);
            let wing_col = vec3<f32>(0.68, 0.78, 0.82);
            col = wing_col * (sky_amb * 0.9 + sun_col * overcast_dim * (0.4 + 0.9 * glint));
        }
    }

    // Match scene aerial perspective so distant soaring birds dissolve smoothly into horizon haze
    let fog_day = mix(vec3<f32>(0.54, 0.61, 0.70), vec3<f32>(0.48, 0.52, 0.57), u.anim.w);
    var fog_col = mix(vec3<f32>(0.01, 0.02, 0.04), fog_day, day);
    fog_col = mix(fog_col, vec3<f32>(0.84, 0.59, 0.42), dusk * 0.82);
    let fog_d = max(dist - 78.0, 0.0);
    let fog_t = 1.0 - exp(-fog_d * mix(0.00125, 0.0022, u.anim.w));
    col = mix(col, fog_col, clamp(fog_t, 0.0, 0.82));

    return vec4<f32>(col, 1.0);
}
