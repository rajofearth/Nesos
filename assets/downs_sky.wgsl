// Unified Poly Haven HDRI sky dome (kloofendal_48d_partly_cloudy day + kloppenheim_06 sunset)
// stored as a 2048x1024 RGB9E5 upper-hemisphere atlas baked by tools/bake_downs.py.
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

// Shared with the opaque materials. Grass has a custom pipeline without
// MATERIAL_BIND_GROUP, so keep the dome's bindings out of that variant.
fn shadow_slope(light: vec3<f32>) -> vec2<f32> {
    return light.xz / max(light.y, 0.24);
}

// The red channel is already projected for two fixed sun angles. Trace back
// from the receiver into unprojected crown cover (B) and height / 20 m (G).
fn canopy_shadow(map: texture_2d<f32>, smp: sampler, xz: vec2<f32>,
                 light: vec3<f32>, penumbra: bool) -> vec2<f32> {
    let local = textureSampleLevel(map, smp, fract(xz / 1024.0), 0.0);
    let slope = shadow_slope(light);
    // Probe a typical lower bough, then refine the intercept for tall trees.
#ifdef WEB_PERF
    let contact = 0.68 * local.b * local.b;
    return vec2<f32>(1.0 - 0.90 * contact, local.b);
#else
    let probe = textureSampleLevel(map, smp, fract((xz + slope * 6.6) / 1024.0), 0.0);
    let contact = 0.68 * local.b * local.b;
    // The metre-wide bilinear footprint already softens thin foliage.
    if !penumbra {
        return vec2<f32>(1.0 - 0.90 * max(probe.b, contact), local.b);
    }
    let height = mix(7.4, clamp(probe.g * 14.0, 4.6, 10.5), smoothstep(0.16, 0.45, probe.g));
    let offset = -slope * height;
    let uv = (xz - offset) / 1024.0;
    let radius = (0.32 + 0.048 * length(offset)) / 1024.0;
    let a = vec2<f32>(0.89, 0.46) * radius;
    let b = vec2<f32>(-0.46, 0.89) * radius;
    let cover = 0.25 * (textureSampleLevel(map, smp, fract(uv + a), 0.0).b
                      + textureSampleLevel(map, smp, fract(uv - a), 0.0).b
                      + textureSampleLevel(map, smp, fract(uv + b), 0.0).b
                      + textureSampleLevel(map, smp, fract(uv - b), 0.0).b);
    let occlusion = max(max(cover, 0.78 * probe.b), contact);
    return vec2<f32>(1.0 - 0.90 * occlusion, local.b);
#endif
}

fn grove_fill(shadow: vec2<f32>) -> vec3<f32> {
    let cool = mix(vec3<f32>(0.76, 0.91, 1.08), vec3<f32>(1.0), shadow.x);
    let core_ao = 1.0 - 0.16 * shadow.y * shadow.y;
    return cool * mix(vec3<f32>(1.0), vec3<f32>(0.50, 0.60, 0.72), shadow.y) * core_ao;
}

// Project the cloud field onto a plane perpendicular to the light. This
// stretches low-sun shadows along the ground without smearing across them.
fn cloud_plane(p: vec3<f32>, light: vec3<f32>) -> vec2<f32> {
    return (p.xz - light.xz * (p.y + dot(p.xz, light.xz) / (1.0 + light.y))) / 188.0;
}

// Six stratified single-scattering samples through the lower atmosphere.
// A cloud coordinate is constant along a light ray. Projecting every sample
// onto the same plane makes gaps in the cloud field cast shafts in 3D.
fn valley_air(rgb: vec3<f32>, eye: vec3<f32>, ray: vec3<f32>, distance_m: f32,
              pixel: vec2<f32>, light: vec4<f32>, weather: vec3<f32>,
              deck: texture_2d<f32>, smp: sampler, crowns: texture_2d<f32>,
              has_crowns: bool) -> vec3<f32> {
    if distance_m <= 12.0 { return rgb; }
    let day = saturate(light.w);
    let dusk = (1.0 - smoothstep(0.08, 0.36, light.y)) * day;
    let overcast = smoothstep(0.56, 0.92, weather.z);
    let slope = shadow_slope(light.xyz);
    let reach = min(distance_m, 240.0);
#ifdef WEB_PERF
    let step_m = reach / 3.0;
#else
    let step_m = reach / 6.0;
#endif
    let jitter = fract(52.9829189 * fract(dot(pixel, vec2<f32>(0.06711056, 0.00583715))));
    let deck_start = cloud_plane(eye, light.xyz) - weather.xy;
    let deck_ray = cloud_plane(ray, light.xyz);
    let valley = 0.00090 + 0.00032 * dusk + 0.0034 * overcast + 0.00055 * (1.0 - day);
    let air = 0.00036 + 0.00045 * overcast;
    var optical = 0.0;
    var lit_depth = 0.0;
#ifdef WEB_PERF
    for (var j = 0; j < 3; j++) {
        let t = (f32(j) + 0.36 + 0.28 * jitter) * step_m;
        let y = eye.y + ray.y * t;
        let density = air + valley * exp(-max(y - 3.0, 0.0) * 0.088);
        optical += density;
        lit_depth += density * 0.78;
    }
#else
    for (var j = 0; j < 6; j++) {
        let t = (f32(j) + 0.36 + 0.28 * jitter) * step_m;
        let y = eye.y + ray.y * t;
        let density = air + valley * exp(-max(y - 3.0, 0.0) * 0.088);
        let cloud = textureSampleLevel(deck, smp, fract(deck_start + deck_ray * t), 0.0).r;
        var sunlit = 1.0 - smoothstep(0.895 - weather.z, 0.991 - weather.z, cloud);
        if has_crowns && t < 140.0 && y < eye.y + 11.0 {
            // Ground near the camera is roughly eye.y - 1.8 m. Fade the
            // approximation above the treetops and beyond the local grove.
            let point = eye.xz + ray.xz * t + slope * max(6.6 - ray.y * t, 0.0);
            let crown = textureSampleLevel(crowns, smp, fract(point / 1024.0), 0.0).gb;
            let shade = smoothstep(ray.y * t + 0.8, ray.y * t + 3.8, crown.x * 20.0);
            sunlit *= 1.0 - crown.y * shade * (1.0 - smoothstep(100.0, 140.0, t));
        }
        optical += density;
        lit_depth += density * sunlit;
    }
#endif
    // Above the local layer, integrate thin mountain air separately so the
    // six samples never jump kilometres apart on the skyline.
    let far_m = max(distance_m - reach, 0.0);
    let far_y = eye.y + ray.y * (reach + 0.5 * far_m);
    let far_air = 0.00014 + (air + 0.00012) * exp(-max(far_y - 4.0, 0.0) * 0.016);
    let fade = smoothstep(12.0, 30.0, distance_m);
    let extinction = 1.0 - exp(-(optical * step_m + far_m * far_air) * fade);
    let night = vec3<f32>(0.032, 0.052, 0.099);
    let clear = mix(vec3<f32>(0.42, 0.555, 0.72), vec3<f32>(0.77, 0.437, 0.236), dusk);
    let ambient = mix(night, mix(clear, vec3<f32>(0.46, 0.51, 0.57), overcast), day);

    // Henyey-Greenstein phase, g = 0.65, normalised over 4 pi.
    let mu = dot(ray, light.xyz);
    let q = max(1.4225 - 1.30 * mu, 0.1225);
    let phase = 0.045955 * inverseSqrt(q) / q;
    let beam = mix(vec3<f32>(0.033, 0.051, 0.095),
                   mix(vec3<f32>(1.0, 0.87, 0.66), vec3<f32>(1.42, 0.73, 0.26), dusk), day);
    let scattering = (1.0 - exp(-lit_depth * step_m * fade)) * (1.0 - overcast);
    return mix(rgb, ambient, extinction) + beam * scattering * (0.068 + 2.05 * phase);
}

#ifdef MATERIAL_BIND_GROUP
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

    // Subtle crisp solar disc + soft Mie aureole aligned with the baked Poly Haven sun direction
    // so the sky sun blends organically into the optical lens glare without harsh circular clipping.
    let sun_tint = mix(vec3<f32>(1.0, 0.68, 0.34), vec3<f32>(1.0, 0.96, 0.86), smoothstep(0.08, 0.48, lighting.y));
    let sun_clear = (1.0 - overcast * 0.96) * smoothstep(0.15, 0.55, day);
    let aureole = pow(sun, 420.0) * 0.32 + pow(sun, 52.0) * (0.045 + 0.075 * dusk);
    day_sky += sun_tint * (3.2 * smoothstep(0.99982, 0.99996, sun) + aureole) * sun_clear;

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

    // Above the horizon shorten the path through the low layer. Leave the
    // zenith, stars and high clouds clear.
    let horizon = 1.0 - smoothstep(0.0, 0.43, d.y);
    if horizon > 0.0 {
        let path = 240.0 + 5600.0 * exp(-max(d.y, 0.0) * 27.0);
        let air = valley_air(col, view.world_position, d, path, in.position.xy,
                             lighting, sky_state.xyz, clouds_tex, linear_sampler, clouds_tex, false);
        col = mix(col, air, horizon);
    }
    return vec4<f32>(col, 1.0);
}
#endif
