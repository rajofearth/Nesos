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
    // Break the skyline into overlapping spruce tips with varied crown widths.
    let forest = in.color.a < 0.6;
    let s = in.uv.x * 710.0;
    let id = floor(s);
    let height = 0.10 + h(vec2(id, 2.0)) * 0.13;
    let needle = abs(fract(s)-0.5)*2.0;
    let canopy = height * (1.0 - needle*0.77) + 0.04*n(vec2(s*6.0,v*70.0));
    if forest && v>0.77+canopy {discard;}
    let ndl = max(dot(normalize(in.world_normal), sun_dir), 0.0);
    let sun_col = mix(vec3(0.18, 0.25, 0.40), vec3(1.08, 0.96, 0.80), day);
    let ambient = mix(vec3(0.016, 0.032, 0.068), vec3(0.24, 0.33, 0.44), day);
    let shadow = shade(in.world_position.xyz);

    // Sample metres above the valley rather than stretching texture rows to each peak.
    let q = vec2(in.uv.x * 1450.0, in.world_position.y);
    let warp = n(q*0.064);
    let fine = n(q*vec2(1.33,0.75)+warp*3.0);
    let grit = n(q*vec2(0.58,0.27)+fine*0.39);
    let stratum = n(vec2(q.x*0.13+q.y*0.04,q.y*0.095)+grit*0.29);
    var col = in.color.rgb;
    if forest {
        let stand = smoothstep(0.19,0.87,0.38*warp+0.32*fine+0.30*stratum);
        col = mix(vec3(0.014,0.038,0.032),vec3(0.092,0.155,0.072),stand);
        col *= (0.55+0.54*grit+0.37*fine);
    } else {
        let face = normalize(in.world_normal);
        let cut = abs(n(q*vec2(0.068,0.015)+stratum*0.35)-0.50);
        let snowline = q.y+face.y*29.0+fine*11.0+grit*17.0-40.0*cut;
        let ice = smoothstep(90.0,106.0,snowline);
        col = mix(vec3(0.085,0.091,0.103)*(0.44+grit+stratum),vec3(0.79,0.84,0.92),ice);
        col *= 0.42+0.51*stratum+0.37*fine;
    }
    col *= ambient + sun_col * (0.28 + 0.52 * ndl) * shadow;
    col += vec3(1.0, 0.68, 0.38) * pow(sun_dot, 8.0) * smoothstep(0.75, 1.0, v) * (0.08 + 0.28 * dusk);

    let fog_day = vec3(0.40, 0.53, 0.66);
    let fog_night = vec3(0.006, 0.014, 0.036);
    var fog_col = mix(fog_night, fog_day, day);
    fog_col = mix(fog_col, fog_col * vec3(1.18, 0.92, 0.72) + vec3(0.05, 0.015, 0.0), dusk);
    fog_col += vec3(1.0, 0.76, 0.48) * pow(sun_dot, 10.0) * day * (0.08 + 0.26 * dusk);

    let ring_depth = clamp(in.color.a, 0.0, 1.0);
    let height_falloff = exp(-max(in.world_position.y - 4.0, 0.0) * 0.028);
    let dist_fog = 1.0 - exp(-dist * mix(0.00165, 0.0042, 1.0 - day) * (0.55 + 0.75 * height_falloff));
    let haze = clamp(max(dist_fog, ring_depth * 0.48), 0.0, 0.96);
    col = mix(col, fog_col, haze * 0.93);

    let crest_fade = smoothstep(0.92, 1.0, v) * 0.035;
    col = mix(col, fog_col, crest_fade);
    return vec4(col, 1.0);
}
