// Unified Poly Haven HDRI sky dome (kloofendal_48d_partly_cloudy day + kloppenheim_06 sunset)
// stored as a 2048x1024 RGB9E5 upper-hemisphere atlas baked by tools/bake_downs.py.
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> lighting: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> sky_state: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var clouds_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var linear_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> atmos: vec4<f32>; // x=day_phase, y=twilight, z=dawn_glow, w=wetness
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var<uniform> moon: vec4<f32>;  // xyz=moon_dir, w=moon_vis
@group(#{MATERIAL_BIND_GROUP}) @binding(12) var sky_radiance: texture_2d<f32>;

const TAU: f32 = 6.283185307;
const INV_TAU: f32 = 0.159154943;

fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(443.897, 441.423, 437.195));
    q += dot(q, q.yzx + 19.19);
    return fract((q.x + q.y) * q.z);
}

fn hash33(p: vec3<f32>) -> vec3<f32> {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yxx) * q.zyx);
}

fn star_layer(dir: vec3<f32>, scale: f32, phase: f32, threshold: f32) -> vec3<f32> {
    let p = dir * scale;
    let id = floor(p);
    let f = fract(p) - 0.5;
    let rnd = hash33(id);
    if rnd.x < threshold {
        return vec3<f32>(0.0);
    }
    let offset = (rnd - 0.5) * 0.62;
    let d2 = dot(f - offset, f - offset);
    let core = exp(-d2 * 135.0);
    let mag = pow((rnd.x - threshold) / (1.0 - threshold), 1.85);
    let twinkle = 0.78 + 0.22 * sin(phase * 140.0 + rnd.y * 62.83 + rnd.z * 31.41);
    let tint = mix(vec3<f32>(0.76, 0.86, 1.0), vec3<f32>(1.0, 0.92, 0.78), rnd.z);
    return tint * (core * (0.35 + 1.45 * mag) * twinkle);
}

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
    let day_phase = atmos.x;
    let twilight = atmos.y;
    let dawn_glow = atmos.z;
    let moon_vis = moon.w;

    var day_sky = sample_hdri(d, dusk);

    // Subtle crisp solar disc accent aligned with the baked Poly Haven sun direction (masked by overcast).
    let sun_tint = mix(vec3<f32>(1.0, 0.68, 0.34), vec3<f32>(1.0, 0.96, 0.86), smoothstep(0.08, 0.48, lighting.y));
    day_sky += sun_tint * (3.2 * smoothstep(0.99982, 0.99996, sun) * (1.0 - overcast * 0.96) * smoothstep(0.15, 0.55, day));

    // Soft pink dawn horizon bloom (zero impact during standard day/sunset!).
    if dawn_glow > 0.001 {
        let horizon_band = exp(-pow(max(d.y, 0.0), 0.72) * 5.2);
        let rose_band = mix(vec3<f32>(0.96, 0.56, 0.52), vec3<f32>(0.68, 0.52, 0.76), smoothstep(0.04, 0.35, d.y));
        day_sky = mix(day_sky, day_sky * 0.74 + rose_band * (0.48 + 0.38 * pow(sun, 4.0)), dawn_glow * (0.35 + 0.65 * horizon_band) * (1.0 - 0.65 * overcast));
    }

    // Dynamic brooding overcast/rain stratus layer (zero impact when sky_state.z <= 0.56).
    var night_cloud = 0.0;
    if overcast > 0.001 {
        let proj_y = max(d.y, 0.055);
        let dome_uv = d.xz / (proj_y + 0.22);
        let c1 = textureSampleLevel(clouds_tex, linear_sampler, dome_uv * 0.22 - sky_state.xy * 1.4, 0.0).r;
        let c2 = textureSampleLevel(clouds_tex, linear_sampler, dome_uv * 0.46 - sky_state.xy * 2.3 + vec2<f32>(0.31, 0.57), 0.0).r;
        let deck = clamp(c1 * 0.64 + c2 * 0.36, 0.0, 1.0);
        night_cloud = deck;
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

    let optical = exp(-pow(max(d.y, 0.0), 0.62) * 3.1);
    // Rich luminous moonlit night gradient (deep navy zenith -> slate-blue horizon, never crushed black).
    var night_sky = mix(vec3<f32>(0.011, 0.022, 0.058), vec3<f32>(0.044, 0.070, 0.130), optical);

    // Violet twilight glow around dusk/dawn transitions.
    if twilight > 0.001 {
        let tw_zenith = vec3<f32>(0.055, 0.045, 0.135);
        let tw_horizon = mix(vec3<f32>(0.36, 0.18, 0.30), vec3<f32>(0.56, 0.28, 0.30), pow(sun, 3.0));
        let tw_sky = mix(tw_zenith, tw_horizon, optical);
        night_sky = mix(night_sky, tw_sky, twilight * 0.72 * (1.0 - 0.55 * overcast));
    }

    // Moonlit cloud deck at night when overcast/raining.
    if overcast > 0.001 && day < 0.95 {
        let moon_d_cl = max(dot(d, normalize(moon.xyz)), 0.0);
        let night_stratus = mix(vec3<f32>(0.022, 0.032, 0.056), vec3<f32>(0.068, 0.088, 0.128), night_cloud)
            + vec3<f32>(0.055, 0.075, 0.115) * pow(moon_d_cl, 8.0) * moon_vis;
        night_sky = mix(night_sky, night_stratus, overcast * 0.84);
    }

    var col = mix(night_sky, day_sky, day);

    // Subtle crisp stars + soft moon disc/halo when night/twilight deepens (zero cost during bright day).
    let night_amt = 1.0 - day;
    if (night_amt > 0.04 || moon_vis > 0.01) && d.y > -0.02 {
        let m_dir = normalize(moon.xyz);
        let m_dot = max(dot(d, m_dir), 0.0);
        let cloud_mask = 1.0 - overcast * 0.82;

        // 2-layer crisp starfield above the horizon haze, gently suppressed right beside the moon.
        let star_vis = smoothstep(0.18, 0.82, night_amt) * smoothstep(0.03, 0.22, d.y) * cloud_mask;
        if star_vis > 0.005 {
            let moon_glare = 1.0 - smoothstep(0.988, 0.9985, m_dot) * moon_vis;
            let s_hi = star_layer(d, 165.0, day_phase, 0.930);
            let s_lo = star_layer(d + vec3<f32>(0.17, 0.31, -0.23), 310.0, day_phase * 1.3, 0.958) * 0.60;
            col += (s_hi + s_lo) * (1.45 * star_vis * moon_glare);
        }

        // Soft luminous moon disc with subtle lunar maria + layered silver-blue atmospheric halo.
        if moon_vis > 0.01 {
            let halo_wide = pow(m_dot, 22.0) * vec3<f32>(0.058, 0.090, 0.165);
            let halo_mid = pow(m_dot, 130.0) * vec3<f32>(0.22, 0.29, 0.43);
            let halo_tight = pow(m_dot, 780.0) * vec3<f32>(0.48, 0.56, 0.72);
            col += (halo_wide + halo_mid + halo_tight) * moon_vis * (0.35 + 0.65 * cloud_mask) * smoothstep(-0.02, 0.06, d.y);

            let disc = smoothstep(0.99942, 0.99968, m_dot);
            if disc > 0.001 {
                let ref_up = vec3<f32>(0.0, 1.0, 0.0);
                let m_right = normalize(cross(ref_up, m_dir));
                let m_up = cross(m_dir, m_right);
                let local = vec2<f32>(dot(d - m_dir, m_right), dot(d - m_dir, m_up)) * 34.0;
                let maria = 0.5 + 0.5 * sin(local.x * 3.1 + sin(local.y * 2.7)) * cos(local.y * 2.4 - local.x * 1.6);
                let limb = smoothstep(0.99942, 0.99988, m_dot);
                let moon_surf = mix(vec3<f32>(0.92, 0.96, 1.04), vec3<f32>(1.48, 1.54, 1.68), 0.32 + 0.68 * maria)
                    * (0.82 + 0.18 * limb);
                col = mix(col, moon_surf, disc * moon_vis * (0.28 + 0.72 * cloud_mask));
            }
        }
    }

    // Match the exact baked horizon radiance so distant mountains dissolve smoothly with zero band.
    let fog_day = mix(vec3<f32>(0.54, 0.61, 0.70), vec3<f32>(0.46, 0.50, 0.55), overcast);
    var fog_night = mix(vec3<f32>(0.032, 0.052, 0.095), vec3<f32>(0.028, 0.042, 0.072), overcast);
    fog_night = mix(fog_night, vec3<f32>(0.16, 0.11, 0.19), twilight * 0.55);
    var fog_col = mix(fog_night, fog_day, day);
    fog_col = mix(fog_col, vec3<f32>(0.84, 0.59, 0.42), dusk * (0.88 - 0.22 * overcast));
    fog_col = mix(fog_col, vec3<f32>(0.88, 0.58, 0.54), dawn_glow * 0.42 * (1.0 - 0.5 * overcast));
    fog_col += vec3<f32>(1.0, 0.82, 0.56) * pow(sun, 8.0) * (0.06 + 0.32 * dusk) * day * (1.0 - 0.72 * overcast);
    let band = 1.0 - smoothstep(-0.02, 0.08 + 0.08 * overcast, d.y);
    col = mix(col, fog_col, band * (0.85 + 0.10 * overcast));
    return vec4<f32>(col, 1.0);
}
