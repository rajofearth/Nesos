// Evening Fireflies Shader (1 draw call, 64 GPU-instanced billboards, AlphaMode::Mask):
// - Vertex-culled to zero fragment cost at bright midday (params.x <= 0.001) or heavy rain.
// - Warm golden-green HDR bioluminescence (> 1.5) that softly catches Bloom without Transparent3d.

#import bevy_pbr::{
    forward_io::Vertex,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
}

struct FireflyUniforms {
    params: vec4<f32>,          // x = visibility, y = time, z = sun_elevation, w = rain_intensity
    pos_pulse: array<vec4<f32>, 64>,
    style: array<vec4<f32>, 64>, // x = base_radius, y = hue_tint, z = phase, w = emergence
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> u: FireflyUniforms;

struct FireflyOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) info: vec4<f32>, // x = pulse, y = hue_tint, z = dist, w = pulse slope
}

fn cull_vert() -> FireflyOut {
    var out: FireflyOut;
    out.clip_position = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    out.uv = vec2<f32>(0.0);
    out.info = vec4<f32>(0.0);
    return out;
}

@vertex
fn vertex(v: Vertex) -> FireflyOut {
    let vis = u.params.x;
    if vis <= 0.001 {
        return cull_vert();
    }

    let idx = clamp(u32(round(v.color.x)), 0u, 63u);
    let pp = u.pos_pulse[idx];
    let pulse = pp.w;
    if pulse <= 0.012 {
        return cull_vert();
    }

    let st = u.style[idx];
    let center = pp.xyz;
    let to_cam = view.world_position - center;
    let dist = length(to_cam);
    if dist < 0.35 || dist > 165.0 {
        return cull_vert();
    }

    let view_dir = to_cam / dist;
    var right = cross(vec3<f32>(0.0, 1.0, 0.0), view_dir);
    let rlen = length(right);
    if rlen < 0.001 {
        right = vec3<f32>(1.0, 0.0, 0.0);
    } else {
        right = right / rlen;
    }
    let up = cross(view_dir, right);

    // Compact glowing core with subtle distance compensation so valley fireflies stay crisp
    // and catch HDR Bloom cleanly without oversized billboards.
    let base_r = st.x;
    // Newly emerging adults have a small, dim lantern. The answer fades
    // smoothly down to a pinprick between flashes.
    let pulse_scale = (0.44 + 0.74 * sqrt(pulse)) * st.w;
    let dist_pad = clamp(dist * 0.00145, 0.0, 0.095);
    let radius = (base_r + dist_pad) * pulse_scale;

    let world_pos = center + (right * v.uv.x + up * v.uv.y) * radius;

    var out: FireflyOut;
    out.clip_position = position_world_to_clip(world_pos);
    out.uv = v.uv;
    out.info = vec4<f32>(pulse, st.y, dist, sin(st.z));
    return out;
}

@fragment
fn fragment(in: FireflyOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    if r2 > 1.0 {
        discard;
    }

    let pulse = in.info.x;
    let hue = in.info.y;
    let dist = in.info.z;

    // Saturated warm golden-green bioluminescence (near-zero blue so ACES Fitted keeps a rich
    // golden-chartreuse hue while high R/G HDR energy (> 2.0..10.0) blooms softly).
    let chartreuse_gold = vec3<f32>(1.05, 1.48, 0.035);
    let warm_amber = vec3<f32>(1.62, 0.94, 0.025);
    let body_col = mix(chartreuse_gold, warm_amber, hue);
    let hot_core = vec3<f32>(1.72, 1.48, 0.14);

    // Keep entire masked disc luminous so HDR Bloom builds the soft halo with zero dark edge
    let core_t = exp(-r2 * 3.8);
    let rim_glow = 0.68 + 0.32 * (1.0 - r2);
    let dist_fade = 1.0 - smoothstep(95.0, 160.0, dist);
    let afterglow = max(in.info.w, 0.0) * 0.42;
    let hdr_gain = (1.05 + 8.25 * pulse + afterglow) * dist_fade;

    let col = mix(body_col * rim_glow, hot_core, core_t * 0.52) * hdr_gain;
    return vec4<f32>(col, 1.0);
}
