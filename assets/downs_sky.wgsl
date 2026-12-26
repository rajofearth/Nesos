// Unified Poly Haven HDRI sky dome (kloofendal_48d_partly_cloudy day + kloppenheim_06 sunset)
// stored as a 2048x1024 RGB9E5 upper-hemisphere atlas baked by tools/bake_downs.py.
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> lighting: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> sky_state: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var clouds_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var linear_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(12) var sky_radiance: texture_2d<f32>;

const TAU: f32 = 6.283185307;
const INV_TAU: f32 = 0.159154943;

fn sample_hdri(dir: vec3<f32>, dusk: f32) -> vec3<f32> {
    let az = atan2(dir.z, dir.x);
    let el = asin(clamp(dir.y, 0.0, 1.0));
    let v_half = clamp((511.5 - el * 325.94932) / 1024.0, 0.001, 0.499);
    let u_day = fract((az + 0.68) * INV_TAU + 0.5949707);
    let u_dusk = fract((az + 0.864) * INV_TAU + 0.6130371);
    let c_day = textureSampleLevel(sky_radiance, linear_sampler, vec2<f32>(u_day, v_half), 0.0).rgb;
    let c_dusk = textureSampleLevel(sky_radiance, linear_sampler, vec2<f32>(u_dusk, v_half + 0.5), 0.0).rgb;
    return mix(c_day, c_dusk, dusk);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position);
    let day = clamp(lighting.w, 0.0, 1.0);
    let sun_dir = normalize(lighting.xyz);
    let sun = max(dot(d, sun_dir), 0.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, lighting.y)) * day;
    let overcast = smoothstep(0.56, 0.96, sky_state.z);

    var day_sky = sample_hdri(d, dusk);

    // Subtle crisp solar disc accent aligned with the baked Poly Haven sun direction (masked by overcast).
    let sun_tint = mix(vec3<f32>(1.0, 0.68, 0.34), vec3<f32>(1.0, 0.96, 0.86), smoothstep(0.08, 0.48, lighting.y));
    day_sky += sun_tint * (3.2 * smoothstep(0.99982, 0.99996, sun) * (1.0 - overcast * 0.96));

    // Dynamic brooding overcast/rain stratus layer (zero impact when sky_state.z <= 0.56).
    if overcast > 0.001 {
        let proj_y = max(d.y, 0.055);
        let dome_uv = d.xz / (proj_y + 0.22);
        let c1 = textureSampleLevel(clouds_tex, linear_sampler, dome_uv * 0.22 - sky_state.xy * 1.4, 0.0).r;
        let c2 = textureSampleLevel(clouds_tex, linear_sampler, dome_uv * 0.46 - sky_state.xy * 2.3 + vec2<f32>(0.31, 0.57), 0.0).r;
        let deck = clamp(c1 * 0.64 + c2 * 0.36, 0.0, 1.0);
        let zenith_t = smoothstep(0.0, 0.65, d.y);
        let stratus_day = mix(
            vec3<f32>(0.34, 0.38, 0.43),
            vec3<f32>(0.54, 0.59, 0.64),
            deck * 0.72 + (1.0 - zenith_t) * 0.28,
        );
        let stratus_dusk = mix(
            vec3<f32>(0.30, 0.24, 0.26),
            vec3<f32>(0.64, 0.46, 0.38),
            deck * 0.65 + pow(sun, 4.0) * 0.35,
        );
        var overcast_sky = mix(stratus_day, stratus_dusk, dusk * 0.82);
        overcast_sky += vec3<f32>(0.22, 0.23, 0.24) * pow(sun, 6.0) * (1.0 - 0.55 * overcast);
        day_sky = mix(day_sky, overcast_sky, overcast * 0.88);
    }

    let optical = exp(-pow(max(d.y, 0.0), 0.58) * 3.0);
    let night_sky = mix(vec3<f32>(0.008, 0.02, 0.055), vec3<f32>(0.016, 0.034, 0.075), optical);
    var col = mix(night_sky, day_sky, day);

    // Match the exact baked horizon radiance so distant mountains dissolve smoothly with zero band.
    let fog_day = mix(vec3<f32>(0.54, 0.61, 0.70), vec3<f32>(0.46, 0.50, 0.55), overcast);
    let fog_night = vec3<f32>(0.008, 0.018, 0.042);
    var fog_col = mix(fog_night, fog_day, day);
    fog_col = mix(fog_col, vec3<f32>(0.84, 0.59, 0.42), dusk * (0.88 - 0.22 * overcast));
    fog_col += vec3<f32>(1.0, 0.82, 0.56) * pow(sun, 8.0) * (0.06 + 0.32 * dusk) * day * (1.0 - 0.72 * overcast);
    let band = 1.0 - smoothstep(-0.02, 0.08 + 0.08 * overcast, d.y);
    col = mix(col, fog_col, band * (0.85 + 0.10 * overcast));
    return vec4<f32>(col, 1.0);
}
