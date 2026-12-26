// Sunlit European daylight / golden-hour sky with curved-dome cumulus clouds.
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::{view, globals}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> lighting: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> sky_state: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var clouds_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var linear_sampler: sampler;

fn mie_phase(cos_theta: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * 3.14159265 * pow(max(1.0 + g2 - 2.0 * g * cos_theta, 0.001), 1.5));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position);
    let day = clamp(lighting.w, 0.0, 1.0);
    let sun_dir = normalize(lighting.xyz);
    let cos_sun = dot(d, sun_dir);
    let sun = max(cos_sun, 0.0);
    let up = max(d.y, 0.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, lighting.y)) * day;

    let optical = exp(-pow(up, 0.58) * 3.0);
    let zenith = vec3<f32>(0.10, 0.33, 0.78);
    let horizon = vec3<f32>(0.54, 0.70, 0.86);
    let sunset = vec3<f32>(0.84, 0.45, 0.22);

    var day_sky = mix(zenith, horizon, optical);
    day_sky = mix(day_sky, mix(day_sky, sunset, 0.72), dusk * pow(1.0 - up, 2.2));
    let sun_tint = mix(vec3<f32>(1.0, 0.62, 0.30), vec3<f32>(1.0, 0.94, 0.80), smoothstep(0.08, 0.48, lighting.y));
    day_sky += sun_tint * (mie_phase(cos_sun, 0.78) * 0.14 * (0.65 + 0.85 * dusk) + 0.35 * pow(sun, 220.0) + 8.0 * smoothstep(0.99985, 0.99996, sun));

    // Curved-dome cumulus clouds (puffy vertical volume near horizon, never flat streaks).
    let dome_y = up + 0.14;
    let cp = (view.world_position.xz + d.xz * (155.0 / dome_y)) / 520.0 - sky_state.xy;
    let cover = sky_state.z * 0.90;
    let c0 = textureSampleLevel(clouds_tex, linear_sampler, cp * 0.85, 0.0).r;
    let c1 = textureSampleLevel(clouds_tex, linear_sampler, cp * 2.4 + vec2<f32>(0.13, -0.09), 0.0).r;
    let c2 = textureSampleLevel(clouds_tex, linear_sampler, cp * 6.0 + c1 * 0.06, 0.0).r;
    let density = c0 + 0.30 * (c1 - 0.5) + 0.14 * (c2 - 0.5);
    let cloud_mask = smoothstep(1.0 - cover - 0.03, 1.0 - cover + 0.08, density) * smoothstep(0.02, 0.15, up);

    let sun_step = sun_dir.xz * 0.015;
    let lit_near = textureSampleLevel(clouds_tex, linear_sampler, cp * 0.85 + sun_step, 0.0).r;
    let lit_far = textureSampleLevel(clouds_tex, linear_sampler, cp * 0.85 + sun_step * 2.4, 0.0).r;
    let occl = (lit_near * 0.6 + lit_far * 0.4) - density;
    let self_shade = clamp(0.68 - occl * 3.0 + 0.25 * c2, 0.22, 1.0);
    let silver = pow(sun, 5.0) * (1.0 - cloud_mask * 0.4) * 0.35;
    let c_base = mix(vec3<f32>(0.52, 0.61, 0.74), vec3<f32>(0.56, 0.42, 0.42), dusk * 0.65);
    let c_lit = mix(vec3<f32>(1.24, 1.22, 1.18), vec3<f32>(1.28, 0.80, 0.48), dusk * 0.82);
    let cloud_col = mix(c_base, c_lit, self_shade * 0.80 + 0.20 * smoothstep(0.04, 0.45, up)) + sun_tint * silver;
    day_sky = mix(day_sky, cloud_col, cloud_mask * 0.94);

    let night_sky = mix(vec3<f32>(0.008, 0.02, 0.055), vec3<f32>(0.016, 0.034, 0.075), optical);
    var col = mix(night_sky, day_sky, day);

    let fog_day = vec3<f32>(0.52, 0.68, 0.85);
    let fog_night = vec3<f32>(0.008, 0.018, 0.042);
    var fog_col = mix(fog_night, fog_day, day);
    fog_col = mix(fog_col, vec3<f32>(0.88, 0.52, 0.30), dusk * 0.78);
    fog_col += vec3<f32>(1.0, 0.78, 0.46) * pow(sun, 8.0) * (0.08 + 0.38 * dusk) * day;
    let band = 1.0 - smoothstep(-0.02, 0.13, d.y);
    col = mix(col, fog_col, band * 0.88);
    return vec4<f32>(col, 1.0);
}
