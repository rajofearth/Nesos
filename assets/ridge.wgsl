#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::{view, globals}

@group(#{MATERIAL_BIND_GROUP}) @binding(106) var clouds: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var cloud_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var<uniform> sky_state: vec4<f32>;
fn shade(pos: vec3<f32>) -> f32 {
    let density = textureSampleLevel(clouds, cloud_sampler, pos.xz / 512.0 - sky_state.xy, 0.0).r;
    return 1.0 - 0.26 * sky_state.w * smoothstep(0.91 - sky_state.z, 1.19 - sky_state.z, density);
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> lighting: vec4<f32>;

fn h(p: vec2<f32>) -> f32 {
    let a = fract(p.xyx * vec3(0.1031, 0.103, 0.0973));
    let b = a + dot(a, a.yzx + 33.33);
    return fract((b.x + b.y) * b.z);
}

fn n(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(h(i), h(i + vec2(1.0, 0.0)), u.x),
        mix(h(i + vec2(0.0, 1.0)), h(i + 1.0), u.x),
        u.y,
    );
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let to_frag = in.world_position.xyz - view.world_position;
    let dist = length(to_frag);
    let dir = to_frag / max(dist, 0.001);
    let day = clamp(lighting.w, 0.0, 1.0);
    let sun_dir = normalize(lighting.xyz);
    let sun_dot = max(dot(dir, sun_dir), 0.0);
    let dusk = (1.0 - smoothstep(0.10, 0.52, lighting.y)) * day;

    let v = clamp(in.uv.y, 0.0, 1.0);
    let ndl = max(dot(normalize(in.world_normal), sun_dir), 0.0);
    let sun_col = mix(vec3(0.18, 0.25, 0.40), vec3(1.12, 1.00, 0.84), day);
    let ambient = mix(vec3(0.016, 0.032, 0.068), vec3(0.28, 0.38, 0.50), day);
    let shadow = shade(in.world_position.xyz);

    // Subtle rolling pasture and woodland patches in real world metres (no painted snow wall or fake cutout tree teeth).
    let q = vec2(in.uv.x * 1600.0, in.world_position.y);
    let patch_big = n(q * vec2(0.018, 0.055));
    let patch_mid = n(q * vec2(0.075, 0.14) + patch_big * 1.4);
    let detail = n(q * vec2(0.32, 0.42));
    let woodland = smoothstep(0.42, 0.68, patch_big * 0.65 + patch_mid * 0.35);
    let pasture_col = mix(vec3(0.125, 0.185, 0.078), vec3(0.165, 0.205, 0.095), patch_mid);
    let woods_col = mix(vec3(0.048, 0.092, 0.046), vec3(0.072, 0.122, 0.058), detail);
    var col = mix(pasture_col, woods_col, woodland);
    col *= 0.82 + 0.28 * detail;
    col *= ambient + sun_col * (0.30 + 0.55 * ndl) * shadow;
    col += vec3(1.0, 0.72, 0.42) * pow(sun_dot, 8.0) * smoothstep(0.75, 1.0, v) * (0.06 + 0.22 * dusk);

    // Match sky.wgsl horizon haze cleanly so distant hills dissolve into atmospheric blue.
    let fog_day = vec3(0.50, 0.64, 0.78);
    let fog_night = vec3(0.006, 0.014, 0.036);
    var fog_col = mix(fog_night, fog_day, day);
    fog_col = mix(fog_col, fog_col * vec3(1.18, 0.92, 0.72) + vec3(0.05, 0.015, 0.0), dusk);
    fog_col += vec3(1.0, 0.78, 0.50) * pow(sun_dot, 10.0) * day * (0.06 + 0.24 * dusk);

    let ring_depth = clamp(in.color.a, 0.0, 1.0);
    let height_falloff = exp(-max(in.world_position.y - 3.0, 0.0) * 0.032);
    let dist_fog = 1.0 - exp(-dist * mix(0.0018, 0.0042, 1.0 - day) * (0.60 + 0.65 * height_falloff));
    let haze = clamp(max(dist_fog, ring_depth * 0.56), 0.0, 0.94);
    col = mix(col, fog_col, haze * 0.90);

    let crest_fade = smoothstep(0.90, 1.0, v) * 0.08;
    col = mix(col, fog_col, crest_fade);
    return vec4(col, 1.0);
}
