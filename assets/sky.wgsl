#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::{view, globals}

@group(#{MATERIAL_BIND_GROUP}) @binding(106) var clouds: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var cloud_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var<uniform> sky_state: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> lighting: vec4<f32>;

@group(#{MATERIAL_BIND_GROUP}) @binding(109) var transmittance: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(110) var air_sampler: sampler;

fn air(mu: f32, altitude_km: f32) -> vec3<f32> {
    let q = sqrt(clamp(vec2(mu, altitude_km * 0.01),vec2(0.0),vec2(1.0)));
    return textureSampleLevel(transmittance, air_sampler, (q*vec2(127.0,31.0)+0.5)/vec2(128.0,32.0),0.0).rgb;
}

fn h(p: vec2<f32>) -> f32 {
    let a = fract(p.xyx * vec3(0.1031, 0.103, 0.0973));
    let b = a + dot(a, a.yzx + 33.33);
    return fract((b.x + b.y) * b.z);
}

// Henyey-Greenstein phase for forward Mie scattering (sun aureole & cloud silver-lining).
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
    let dusk = (1.0 - smoothstep(0.10, 0.52, lighting.y)) * day;

    // Analytic Rayleigh-style atmospheric scattering: deeper ozone blue at zenith,
    // optical-depth thickening near horizon, warm sunset scatter, soft twilight belt.
    let optical = exp(-pow(up, 0.62) * 3.1);
    let rayleigh_zenith = vec3(0.095, 0.28, 0.64);
    let rayleigh_horizon = vec3(0.46, 0.60, 0.74);
    let sunset_horizon = vec3(0.76, 0.40, 0.22);
    let anti_sun = smoothstep(-0.1, 0.85, -cos_sun) * dusk;
    let twilight_belt = mix(vec3(1.0), vec3(0.64, 0.56, 0.76), anti_sun * 0.55);

    var day_sky = mix(rayleigh_zenith, rayleigh_horizon, optical);
    day_sky = mix(day_sky, mix(day_sky, sunset_horizon, 0.72), dusk * pow(1.0 - up, 2.2));
    let altitude = max(view.world_position.y,0.0)*0.001;
    let scattered = (vec3(1.0)-air(up,altitude)) * air(sun_dir.y,altitude+3.0);
    let phase = 0.75*(1.0+cos_sun*cos_sun);
    day_sky = mix(day_sky, scattered * phase * 2.8, 0.34) * twilight_belt;

    // Mie forward scattering halo + crisp solar disc.
    let mie = mie_phase(cos_sun, 0.78);
    let sun_tint = mix(vec3(1.0, 0.62, 0.30), vec3(1.0, 0.91, 0.74), smoothstep(0.08, 0.48, lighting.y));
    day_sky += sun_tint * air(sun_dir.y,altitude) * (mie * 0.14 * (0.65 + 0.85 * dusk) + 0.38 * pow(sun, 240.0) + 8.5 * smoothstep(0.99986, 0.99996, sun));

    // Project the same 105 m cloud layer used by ground shadows.
    let p = (view.world_position.xz + d.xz * (105.0 - view.world_position.y) / max(up,0.065)) / 512.0 - sky_state.xy;
    let cover = sky_state.z;
    let billow = textureSampleLevel(clouds, cloud_sampler, p*3.17, 0.0).r;
    let wisps = textureSampleLevel(clouds, cloud_sampler, p*9.31+billow*0.066, 0.0).r;
    let density_raw = textureSampleLevel(clouds, cloud_sampler, p+0.019*(billow-0.5), 0.0).r
        + 0.27*(billow-0.5)+0.16*(wisps-0.5);
    let cloud_mask = smoothstep(1.0 - cover - 0.07, 1.0 - cover + 0.095, density_raw)
        * smoothstep(0.012, 0.26, up);

    // Sample a second point slightly toward the sun for self-shadowing (lit tops, cool bases).
    let sun_step = sun_dir.xz * 0.018;
    let lit_raw = textureSampleLevel(clouds, cloud_sampler, p + sun_step, 0.0).r;
    let self_shade = clamp(1.0 - (lit_raw - density_raw) * 2.6, 0.25, 1.0);
    let silver = pow(sun, 5.0) * (1.0 - cloud_mask * 0.45) * 0.42;
    let cloud_base = mix(vec3(0.40, 0.48, 0.60), vec3(0.56, 0.42, 0.42), dusk * 0.65);
    let cloud_lit = mix(vec3(1.16, 1.12, 1.06), vec3(1.25, 0.78, 0.46), dusk * 0.82);
    let cloud_col = mix(cloud_base, cloud_lit, self_shade * 0.78 + 0.22 * smoothstep(0.0, 0.5, up))
        + sun_tint * silver;
    day_sky = mix(day_sky, cloud_col, cloud_mask * 0.90);

    // Night sky: moonlit indigo with soft airglow horizon, high stars, and moon disc.
    var night_sky = mix(vec3(0.006, 0.018, 0.052), vec3(0.018, 0.036, 0.082), optical);
    let star_cell = floor(d.xz / max(up + 0.18, 0.18) * 185.0);
    let star_rand = h(star_cell);
    let twinkle = 0.75 + 0.25 * sin(globals.time * (1.2 + star_rand * 2.0) + star_rand * 40.0);
    let stars = step(0.9965, star_rand) * smoothstep(0.10, 0.45, up) * (1.0 - cloud_mask) * twinkle;
    night_sky += vec3(0.75, 0.84, 1.0) * stars * 0.55;
    night_sky = mix(night_sky, vec3(0.012, 0.024, 0.054), cloud_mask * 0.75);
    night_sky += vec3(0.68, 0.78, 0.98) * (mie_phase(cos_sun, 0.82) * 0.05 + 0.85 * smoothstep(0.99955, 0.99988, sun));

    var col = mix(night_sky, day_sky, day);

    // Horizon haze band matched verbatim to ridge.wgsl, soil.wgsl, foliage.wgsl, and water.wgsl.
    let fog_day = vec3(0.40, 0.53, 0.66);
    let fog_night = vec3(0.006, 0.014, 0.036);
    var fog_col = mix(fog_night, fog_day, day);
    fog_col = mix(fog_col, fog_col * vec3(1.18, 0.92, 0.72) + vec3(0.05, 0.015, 0.0), dusk);
    let band = 1.0 - smoothstep(-0.02, 0.20, d.y);
    col = mix(col, fog_col, band * 0.94);
    return vec4(col, 1.0);
}
