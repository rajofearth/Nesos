// Physically grounded optical sun lens glare & flare overlay (1 quad, 1 draw call, AlphaMode::Add).
// - Vertex-culled to zero fragment cost when occluded, behind camera, underwater, overcast, or at night.
// - Restraint-first 35mm cinema optics: warm solar corona, delicate 6-blade diffraction sunburst,
//   subtle horizontal anamorphic streak (stronger at golden hour), and 3 understated chromatic ghosts.

#import bevy_pbr::forward_io::Vertex

struct LensFlareUniforms {
    // xy = sun screen UV [0..1], z = effective intensity [0..1], w = viewport aspect (w/h)
    sun_screen: vec4<f32>,
    // xyz = linear HDR solar tint, w = dusk / golden-hour factor [0..1]
    tint_dusk: vec4<f32>,
    // x = elapsed time, y = on-screen core factor [0..1], z = sun elevation, w = reserved
    motion: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> u: LensFlareUniforms;

struct LensFlareOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vertex(v: Vertex) -> LensFlareOut {
    var out: LensFlareOut;
    if u.sun_screen.z <= 0.001 {
        // Clip outside NDC depth [0, 1] -> zero fragment work when occluded or at night.
        out.clip_position = vec4<f32>(0.0, 0.0, -1.0, 1.0);
        out.uv = vec2<f32>(0.0);
        return out;
    }
    out.clip_position = vec4<f32>(v.position.x, v.position.y, 0.5, 1.0);
    out.uv = v.position.xy * 0.5 + 0.5;
    return out;
}

// Soft circular bokeh ghost with delicate optical rim and subtle chromatic radial dispersion.
fn optical_ghost(
    uv: vec2<f32>,
    center: vec2<f32>,
    radius: f32,
    aspect: f32,
    tint: vec3<f32>,
    ring_weight: f32,
) -> vec3<f32> {
    let delta = vec2<f32>((uv.x - center.x) * aspect, uv.y - center.y);
    let r = length(delta) / max(radius, 0.005);
    if r > 2.4 {
        return vec3<f32>(0.0);
    }
    // Slight chromatic dispersion along radial lens axis (R slightly wider, B slightly tighter).
    let rr = r * 0.965;
    let rg = r;
    let rb = r * 1.038;

    let disc_r = exp(-rr * rr * 2.15) + ring_weight * exp(-pow((rr - 0.86) * 5.2, 2.0));
    let disc_g = exp(-rg * rg * 2.15) + ring_weight * exp(-pow((rg - 0.86) * 5.2, 2.0));
    let disc_b = exp(-rb * rb * 2.15) + ring_weight * exp(-pow((rb - 0.86) * 5.2, 2.0));
    return vec3<f32>(disc_r, disc_g, disc_b) * tint;
}

@fragment
fn fragment(in: LensFlareOut) -> @location(0) vec4<f32> {
    let intensity = u.sun_screen.z;
    if intensity <= 0.001 {
        discard;
    }

    let uv = in.uv;
    let sun_uv = u.sun_screen.xy;
    let aspect = max(u.sun_screen.w, 0.5);
    let sun_tint = u.tint_dusk.xyz;
    let dusk = clamp(u.tint_dusk.w, 0.0, 1.0);
    let t = u.motion.x;
    let core_vis = clamp(u.motion.y, 0.0, 1.0);
    let silhouette_vis = clamp(u.motion.w, 0.0, 1.0);

    // Aspect-corrected offset from projected sun position.
    let d = vec2<f32>((uv.x - sun_uv.x) * aspect, uv.y - sun_uv.y);
    let r = length(d);

    // 1. Soft warm solar corona glow + delicate optical veiling glare.
    //    When the sun grazes the 3P traveler's silhouette, the warm halo peeks gently around
    //    the rim while sharp diffraction spikes stay tucked until the solar disc clears.
    let core_glow = exp(-r * 24.0) * 0.44 * core_vis;
    let inner_halo = exp(-r * 6.8) * (0.14 + 0.09 * dusk);
    let wide_veil = exp(-r * 2.15) * (0.032 + 0.052 * dusk);
    let warm_veil_tint = mix(sun_tint, vec3<f32>(1.0, 0.64, 0.34), 0.32 + 0.38 * dusk);
    var flare = sun_tint * core_glow + warm_veil_tint * (inner_halo + wide_veil);

    // 2. Delicate 6-blade aperture diffraction sunburst spikes right around the solar disc.
    let spike_gate = smoothstep(0.08, 0.72, silhouette_vis);
    if r < 0.68 && spike_gate > 0.002 {
        let ang = atan2(d.y, d.x);
        let shimmer = 0.015 * sin(t * 0.45);
        let s6 = pow(abs(cos((ang + 0.24 + shimmer) * 3.0)), 28.0);
        let s12 = pow(abs(cos((ang + 0.24 - shimmer * 0.5) * 6.0)), 44.0) * 0.38;
        let radial = exp(-r * 9.2) * (1.0 - exp(-r * 48.0));
        let spike_tint = mix(sun_tint, vec3<f32>(1.0, 0.84, 0.66), clamp(r * 2.8, 0.0, 1.0));
        flare += spike_tint * (s6 + s12) * radial * (0.11 + 0.16 * dusk) * (0.35 + 0.65 * core_vis) * spike_gate;
    }

    // 3. Subtle horizontal anamorphic lens streak (restrained at midday, warm cinematic sweep at sunset).
    let anam_y = exp(-abs(d.y) * 62.0) * 0.68 + exp(-abs(d.y) * 18.0) * 0.32;
    let anam_x = exp(-abs(d.x) * mix(2.9, 1.65, dusk));
    let anam_wing = smoothstep(0.06, 0.55, abs(d.x));
    let anam_tint = mix(sun_tint, vec3<f32>(0.96, 0.72, 0.46), 0.25 + 0.40 * dusk)
        * mix(vec3<f32>(1.0), vec3<f32>(0.88, 0.94, 1.06), anam_wing * (1.0 - 0.55 * dusk));
    let anam_amp = mix(0.028, 0.165, dusk) * (0.30 + 0.70 * core_vis) * spike_gate;
    flare += anam_tint * (anam_y * anam_x * anam_amp);

    // 4. Three understated chromatic optical ghost halos along the sun-to-screen-center axis.
    let axis = vec2<f32>(0.5, 0.5) - sun_uv;
    let axis_len = length(axis);
    // Softly attenuate ghosts if the sun is dead-center (avoid stacking) or near viewport border.
    let axis_vis = smoothstep(0.04, 0.18, axis_len);
    let edge_vignette = 1.0 - smoothstep(0.52, 0.88, length(uv - vec2<f32>(0.5, 0.5)));
    let ghost_scale = axis_vis * edge_vignette * smoothstep(0.06, 0.55, silhouette_vis);

    if ghost_scale > 0.005 {
        // Ghost 1: warm gold optical element near the solar side of center.
        let g1_pos = sun_uv + axis * 0.66;
        let g1 = optical_ghost(uv, g1_pos, 0.052, aspect, vec3<f32>(1.0, 0.76, 0.38), 0.22);

        // Ghost 2: delicate soft teal element across screen center.
        let g2_pos = sun_uv + axis * 1.34;
        let g2 = optical_ghost(uv, g2_pos, 0.036, aspect, vec3<f32>(0.36, 0.80, 0.84), 0.35);

        // Ghost 3: airy rose-amber outer bokeh iris halo on the opposite side.
        let g3_pos = sun_uv + axis * 1.86;
        let g3 = optical_ghost(uv, g3_pos, 0.084, aspect, vec3<f32>(0.95, 0.52, 0.44), 0.55);

        let g_amp = mix(0.022, 0.044, dusk) * ghost_scale;
        flare += (g1 * 1.05 + g2 * 0.82 + g3 * 0.68) * g_amp;
    }

    let final_rgb = flare * intensity;
    // Bevy AlphaMode::Add shares BLEND_PREMULTIPLIED_ALPHA (dst = src.rgb + dst.rgb * (1 - src.a)),
    // so alpha MUST be 0.0 for true additive light!
    return vec4<f32>(final_rgb, 0.0);
}
