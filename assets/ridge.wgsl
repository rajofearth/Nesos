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
    let crown = n(vec2(in.uv.x * 160.0, v * 12.0));
    let slope_tex = n(vec2(in.uv.x * 58.0 + 3.1, v * 22.0));
    let tree_band = smoothstep(0.25, 0.90, v) * (0.75 + 0.25 * crown);

    let ndl = max(dot(normalize(in.world_normal), sun_dir), 0.0);
    let sun_col = mix(vec3(0.18, 0.25, 0.40), vec3(1.08, 0.96, 0.80), day);
    let ambient = mix(vec3(0.016, 0.032, 0.068), vec3(0.24, 0.33, 0.44), day);
    let shadow = shade(in.world_position.xyz);

    var col = in.color.rgb * mix(0.68, 1.12, tree_band * 0.6 + slope_tex * 0.4);
    let face=normalize(in.world_normal);
    let grit=n(vec2(in.uv.x*420.0+v*4.0,v*35.0));
    let snow=smoothstep(64.0,86.0,in.world_position.y+14.0*grit+22.0*face.y);
    let rock=mix(vec3(0.12,0.135,0.16),vec3(0.38,0.35,0.32),grit);
    col=mix(col,mix(rock,vec3(0.83,0.88,0.95),snow),smoothstep(31.0,59.0,in.world_position.y));
    col *= ambient + sun_col * (0.28 + 0.52 * ndl) * shadow;
    col += vec3(1.0, 0.68, 0.38) * pow(sun_dot, 8.0) * smoothstep(0.75, 1.0, v) * (0.08 + 0.28 * dusk);

    let fog_day = vec3(0.40, 0.53, 0.66);
    let fog_night = vec3(0.006, 0.014, 0.036);
    var fog_col = mix(fog_night, fog_day, day);
    fog_col = mix(fog_col, fog_col * vec3(1.18, 0.92, 0.72) + vec3(0.05, 0.015, 0.0), dusk);
    fog_col += vec3(1.0, 0.76, 0.48) * pow(sun_dot, 10.0) * day * (0.08 + 0.26 * dusk);

    let ring_depth = clamp(in.color.a, 0.0, 1.0);
    let height_falloff = exp(-max(in.world_position.y - 4.0, 0.0) * 0.028);
    let dist_fog = 1.0 - exp(-dist * mix(0.0048, 0.0072, 1.0 - day) * (0.55 + 0.75 * height_falloff));
    let haze = clamp(max(dist_fog, ring_depth * 0.48), 0.0, 0.96);
    col = mix(col, fog_col, haze);

    let crest_fade = smoothstep(0.92, 1.0, v) * 0.035;
    col = mix(col, fog_col, crest_fade);
    return vec4(col, 1.0);
}
