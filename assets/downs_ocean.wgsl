// Southern Island Ocean (BlueprintBin Jerlov Optics, `owenyuwono/poseidon` MIT)
// + Coastal Granite Boulders (`#ifdef COAST_ROCK`) sharing one crash-free WGSL shader.
//
// Ocean physics:
//   - Exact dielectric Fresnel F(max(c, 1e-4), 1.0 / 1.34) (n = 1.34)
//   - Jerlov 1C / 3C diffusion extinction:
//       mu_clear  = vec3(0.4289, 0.1538, 0.2130)
//       mu_turbid = vec3(0.4704, 0.2000, 0.3519)
//   - Multi-directional offshore Gerstner swells + refracted shoreward shoaling surf trains
//   - Backlit translucent turquoise crest subsurface scattering:
//       cosIn = saturate(-dot(N, S)), Tin = 1 - F(cosIn, 1/1.34), HG(g = 0.62),
//       glow = exp(-mu * d) * sunColor * 0.75 * s / (1 + s)
//       composited into mix(body + glow, reflection, F) BEFORE Fresnel!
//   - Multi-band lacy trailing shoreline foam, offshore wind whitecaps & boulder foam collars
//   - Full time-of-day (day / sunset / dusk / night / dawn), weather & `valley_air` horizon fog.

#import "downs_sky.wgsl"::{cloud_plane, valley_air}
#import "downs_mountains.wgsl"::{mountain_height, coastal_shore_z}
#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> lighting: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> sky_state: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> focus: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var clouds_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var linear_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var sky_radiance: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var<uniform> weather_info: vec4<f32>; // x=wetness, y=rain, z=overcast, w=twilight
#ifdef COAST_ROCK
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var rock_tex: texture_2d<f32>;
#else
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var<uniform> rock_collars: array<vec4<f32>, 16>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var surf_state: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var<uniform> surf_map: vec4<f32>;

fn local_surf(xz: vec2<f32>) -> vec4<f32> {
    let uv = (xz - surf_map.xy) * surf_map.z;
    let edge = 0.5 - max(abs(uv.x - 0.5), abs(uv.y - 0.5));
    if edge <= 0.0 || surf_map.w <= 0.0 { return vec4<f32>(0.0); }
    let data = textureSampleLevel(surf_state, linear_sampler, uv, 0.0);
    let field = (255.0 * data.rgb - vec3<f32>(128.0)) / vec3<f32>(400.0, 200.0, 200.0);
    return vec4<f32>(field, data.a) * smoothstep(0.0, 0.06, edge);
}
#endif

const PI: f32 = 3.14159265359;
const WATER_ETA: f32 = 1.0 / 1.34;
const MU_CLEAR: vec3<f32> = vec3<f32>(0.4289, 0.1538, 0.2130);
const MU_TURBID: vec3<f32> = vec3<f32>(0.4704, 0.2000, 0.3519);

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(127.1, 311.7));
    let d = dot(q, q + 34.345);
    return fract(d * (q.x + q.y));
}

fn snoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y) * 2.0 - 1.0;
}

// Quintic value noise + exact analytic gradient (zero facet creases on specular water)
fn swell(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = 30.0 * f * f * (f - 1.0) * (f - 1.0);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    let lo = mix(a, b, u.x);
    let hi = mix(c, d, u.x);
    return vec3<f32>(mix(lo, hi, u.y), du.x * mix(b - a, d - c, u.y), du.y * (hi - lo));
}

fn eval_sky(dir: vec3<f32>, sun_dir: vec3<f32>, day: f32, dusk: f32, overcast: f32) -> vec3<f32> {
    let az = atan2(dir.z, dir.x);
    let el = asin(clamp(dir.y, 0.0, 1.0));
    let v_half = clamp((511.5 - el * 325.94932) / 1024.0, 0.001, 0.499);
    let u_day = fract((az + 0.68) * 0.159154943 + 0.5949707);
    let u_dusk = fract((az + 0.864) * 0.159154943 + 0.6130371);
    let c_day = textureSampleLevel(sky_radiance, linear_sampler, vec2<f32>(u_day, v_half), 0.0).rgb;
    let c_dusk = textureSampleLevel(sky_radiance, linear_sampler, vec2<f32>(u_dusk, v_half + 0.5), 0.0).rgb;
    var day_col = mix(c_day, c_dusk, dusk);
    if overcast > 0.001 {
        let ov = mix(vec3<f32>(0.42, 0.46, 0.51), vec3<f32>(0.50, 0.42, 0.39), dusk * 0.75);
        day_col = mix(day_col, ov, overcast * 0.82);
    }
    let moon_glow = pow(max(dot(dir, sun_dir), 0.0), 42.0) * vec3<f32>(0.36, 0.46, 0.68);
    let night_col = mix(vec3<f32>(0.018, 0.032, 0.070), vec3<f32>(0.044, 0.068, 0.125), exp(-max(dir.y, 0.0) * 3.0))
        + moon_glow * (1.0 - 0.65 * overcast);
    return mix(night_col, day_col, day);
}

fn sky_irradiance(n: vec3<f32>, dusk: f32) -> vec3<f32> {
    let day_ir = vec3<f32>(0.209424, 0.260891, 0.367083)
        + vec3<f32>(0.067170, 0.088842, 0.120590) * n.x
        + vec3<f32>(0.211683, 0.262582, 0.372720) * n.y
        + vec3<f32>(-0.059156, -0.080388, -0.113399) * n.z;
    let dusk_ir = vec3<f32>(0.309567, 0.311636, 0.320766)
        + vec3<f32>(0.064866, 0.052850, 0.036904) * n.x
        + vec3<f32>(0.255104, 0.272551, 0.301435) * n.y
        + vec3<f32>(-0.126480, -0.096465, -0.059008) * n.z;
    return max(mix(day_ir, dusk_ir, dusk), vec3<f32>(0.02));
}

// Exact dielectric Fresnel F(max(c, 1e-4), eta) for air -> water (eta = 1.0 / 1.34).
fn fresnel_dielectric(cos_i_in: f32, eta: f32) -> f32 {
    let c = max(cos_i_in, 1e-4);
    let sin2_t = eta * eta * max(0.0, 1.0 - c * c);
    if sin2_t >= 1.0 {
        return 1.0;
    }
    let cos_t = sqrt(max(1.0 - sin2_t, 0.0));
    let r_par = (c - eta * cos_t) / max(c + eta * cos_t, 1e-5);
    let r_perp = (eta * c - cos_t) / max(eta * c + cos_t, 1e-5);
    return clamp(0.5 * (r_par * r_par + r_perp * r_perp), 0.0, 1.0);
}

#ifdef COAST_ROCK
// === WEATHERED COASTAL GRANITE BOULDERS & INTERTIDAL OUTCROPS ===
@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let m = mesh_functions::get_world_from_local(v.instance_index);
    let p = mesh_functions::mesh_position_local_to_world(m, vec4<f32>(v.position, 1.0)).xyz;
    let c0 = m[0].xyz;
    let c1 = m[1].xyz;
    let c2 = m[2].xyz;
    let n = normalize(
        c0 * (v.normal.x / max(dot(c0, c0), 1e-6))
      + c1 * (v.normal.y / max(dot(c1, c1), 1e-6))
      + c2 * (v.normal.z / max(dot(c2, c2), 1e-6))
    );
    out.world_position = vec4<f32>(p, 1.0);
    out.position = position_world_to_clip(p);
    out.world_normal = n;
    out.uv = v.uv;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let to_eye = view.world_position - p;
    let dist = length(to_eye);
    let V = to_eye / max(dist, 0.001);
    let sun_dir = normalize(lighting.xyz);
    let day = clamp(lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, lighting.y)) * day;
    let overcast = weather_info.z;
    let rain_wet = weather_info.x;
    let t = focus.y;

    var N = normalize(in.world_normal);

    // Triplanar weathered granite texture lookup (zero UV stretching on organic boulders)
    let w_abs = abs(N);
    let w_tri = pow(w_abs, vec3<f32>(3.0));
    let w_sum = max(w_tri.x + w_tri.y + w_tri.z, 0.001);
    let bw = w_tri / w_sum;
    let tx = textureSample(rock_tex, linear_sampler, p.zy * 0.28).rgb;
    let ty = textureSample(rock_tex, linear_sampler, p.xz * 0.28).rgb;
    let tz = textureSample(rock_tex, linear_sampler, p.xy * 0.28).rgb;
    let rock_raw = tx * bw.x + ty * bw.y + tz * bw.z;

    // Fine granite grain normal perturbation
    let micro_h = dot(rock_raw, vec3<f32>(0.33, 0.45, 0.22));
    let near_bump = 1.0 - smoothstep(18.0, 65.0, dist);
    N = normalize(N + vec3<f32>(-dpdx(micro_h), 0.0, -dpdy(micro_h)) * (4.2 * near_bump));

    // Cool-warm coastal weathered granite palette with salt-bleached sun-baked tops
    let macro_n = snoise(p.xz * 0.22 + vec2<f32>(p.y * 0.35, -p.y * 0.25));
    let granite_base = mix(vec3<f32>(0.15, 0.155, 0.162), vec3<f32>(0.34, 0.325, 0.305), clamp(micro_h * 1.45 + 0.18 * macro_n, 0.0, 1.0));
    let salt_bleach = smoothstep(0.95, 2.4, p.y) * smoothstep(0.35, 0.85, N.y);
    var albedo = mix(granite_base, granite_base * vec3<f32>(1.18, 1.16, 1.12), salt_bleach * 0.42);

    // Dark glossy wet tide-line staining (higher on wave-facing south face!)
    let wave_face = smoothstep(-0.2, 0.8, N.z);
    let splash_h = 0.78 + 0.36 * wave_face + 0.18 * snoise(p.xz * 0.42 + vec2<f32>(0.0, t * 0.08));
    let tide_wet = 1.0 - smoothstep(splash_h - 0.38, splash_h + 0.14, p.y);
    // Subtle dark intertidal kelp/moss biofilm right in the splash crevice band
    let algae = smoothstep(-0.15, 0.18, p.y) * (1.0 - smoothstep(0.28, 0.72, p.y))
        * smoothstep(0.05, 0.55, snoise(p.xz * 1.35 + vec2<f32>(p.y * 2.4, 3.1)));
    albedo = mix(albedo, vec3<f32>(0.055, 0.088, 0.042), algae * 0.48);

    let wet_amt = clamp(max(tide_wet, rain_wet * 0.78), 0.0, 1.0);
    albedo *= mix(1.0, 0.38, tide_wet) * mix(1.0, 0.68, rain_wet * (1.0 - tide_wet * 0.7));

    let cd = textureSampleLevel(clouds_tex, linear_sampler, cloud_plane(p, sun_dir) - sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.40 * day * smoothstep(0.84 - sky_state.z, 1.12 - sky_state.z, cd);
    let sun_col = mix(vec3<f32>(0.30, 0.40, 0.60), mix(vec3<f32>(1.65, 1.48, 1.24), vec3<f32>(2.10, 0.96, 0.42), dusk), day);
    let ndl = max(dot(N, sun_dir), 0.0);
    let night_amb = vec3<f32>(0.058, 0.084, 0.140) * (0.65 + 0.35 * max(N.y, 0.0));
    let ambient = mix(night_amb, sky_irradiance(N, dusk), day);

    var color = albedo * (ambient + sun_col * csh * ndl);

    // Glossy wet-rock Fresnel reflection & wet sun specular highlight
    if wet_amt > 0.02 {
        let R = reflect(-V, N);
        let F = fresnel_dielectric(dot(N, V), WATER_ETA);
        let sky_refl = eval_sky(R, sun_dir, day, dusk, overcast);
        let H = normalize(sun_dir + V);
        let spec = pow(max(dot(N, H), 0.0), mix(36.0, 160.0, tide_wet)) * (0.55 + 0.85 * tide_wet) * csh * (1.0 - 0.60 * overcast);
        color = mix(color, sky_refl, clamp(F * wet_amt * 0.82, 0.0, 0.78)) + sun_col * spec * wet_amt;
    }

    // Animated frothy waterline surf collar hugging the boulder base
    let surge = 0.08 * sin(t * 1.45 - p.x * 0.05 + snoise(p.xz * 0.18) * 2.0);
    let collar_band = exp(-pow(abs(p.y - (0.06 + surge)) / 0.16, 2.0)) * (0.55 + 0.45 * wave_face);
    let froth_n = 0.5 + 0.5 * snoise(p.xz * 2.6 + vec2<f32>(0.0, t * 0.65));
    let rock_foam = clamp(collar_band * smoothstep(0.28, 0.74, froth_n) * 0.85, 0.0, 0.88);
    if rock_foam > 0.005 {
        let foam_col = mix(vec3<f32>(0.20, 0.28, 0.42), vec3<f32>(0.90, 0.94, 0.96), day)
            * (0.55 + 0.45 * csh * (0.4 + 0.6 * ndl));
        color = mix(color, foam_col, rock_foam);
    }

    return vec4<f32>(valley_air(color, view.world_position, -V, dist, in.position.xy,
        lighting, sky_state.xyz, clouds_tex, linear_sampler, clouds_tex, false), 1.0);
}
#else
// === ROLLING BREAKING TURQUOISE OCEAN SURF (JERLOV 1C/3C OPTICS) ===

fn coastal_shore_slope_x(x: f32) -> f32 {
    let eps = 2.0;
    return (coastal_shore_z(x + eps) - coastal_shore_z(x - eps)) / (2.0 * eps);
}

fn terrain_height(p: vec2<f32>) -> f32 {
    return mountain_height(p);
}

struct WaveSample {
    disp: vec3<f32>,
    slope: vec2<f32>,
    crest: f32,
    breaker: f32,
    swash_surge: f32,
}

// Evaluate coupled offshore Gerstner swells + refracted shoreward shoaling breaking surf trains.
fn eval_ocean_waves(xz: vec2<f32>, t: f32, depth: f32, dz: f32, wind_amp: f32, dist_fade: f32) -> WaveSample {
    var disp = vec3<f32>(0.0);
    var slope = vec2<f32>(0.0);

    let offshore_env = smoothstep(0.55, 5.2, depth) * dist_fade;
    let wind_scale = 0.82 + 0.36 * clamp(wind_amp, 0.0, 2.0);

    // 4 multi-directional offshore Gerstner swells (predominantly shoreward -Z with natural cross-swell)
    let dirs = array<vec2<f32>, 4>(
        normalize(vec2<f32>(-0.14, -0.99)),
        normalize(vec2<f32>(0.36, -0.93)),
        normalize(vec2<f32>(-0.48, -0.88)),
        normalize(vec2<f32>(0.68, -0.73)),
    );
    let ks = array<f32, 4>(0.135, 0.205, 0.33, 0.54);
    let amps = array<f32, 4>(0.42, 0.27, 0.15, 0.08);
    let speeds = array<f32, 4>(1.28, 1.56, 1.92, 2.35);
    let steep = array<f32, 4>(0.48, 0.44, 0.38, 0.32);

    var swell_crest = 0.0;
    if offshore_env > 0.002 {
        for (var i: i32 = 0; i < 4; i = i + 1) {
            let d = dirs[i];
            let k = ks[i];
            let a = amps[i] * offshore_env * wind_scale;
            let ph = dot(d, xz) * k - t * speeds[i];
            let s = sin(ph);
            let c = cos(ph);
            let q = steep[i] / max(k * a * 4.0, 0.25);
            disp.x += d.x * (q * a * c);
            disp.z += d.y * (q * a * c);
            disp.y += a * s;
            let wa = k * a;
            slope += d * (wa * c);
            swell_crest += max(s, 0.0) * (amps[i] * 0.95);
        }
    }

    // Refracted shoreward shoaling surf trains curving parallel to the crescent cove shoreline!
    let shore_sx = coastal_shore_slope_x(xz.x);
    let shore_sea_n = normalize(vec2<f32>(-shore_sx, 1.0)); // points seaward
    let shore_warp = snoise(xz * 0.016 + vec2<f32>(2.4, -3.7)) * 4.2
                   + snoise(xz * 0.042 + vec2<f32>(-5.1, 1.9)) * 1.4;
    let dz_w = dz + shore_warp;

    // Shoaling envelope: ramps up as depth enters 5.5 -> 0.55 m, then eases into thin swash at shoreline.
    let shoal_env = smoothstep(0.06, 0.85, depth) * (1.0 - smoothstep(4.2, 10.5, depth)) * dist_fade;
    let surf_zone = smoothstep(-6.0, 4.0, dz) * (1.0 - smoothstep(95.0, 185.0, dz));

    // Primary & secondary shoreward surf trains (speed & wavelength compress naturally as water shoals!)
    let compress = 1.0 + 0.52 * (1.0 - smoothstep(0.3, 4.8, depth));
    let ph1 = dz_w * 0.245 * compress + t * 1.48;
    let ph2 = dz_w * 0.375 * compress + t * 1.92 + 1.85;

    let s1 = 0.5 + 0.5 * sin(ph1);
    let s2 = 0.5 + 0.5 * sin(ph2);
    // Asymmetric trochoidal sharpening as waves steepen to break
    let sharp1 = pow(s1, 2.25);
    let sharp2 = pow(s2, 2.05);
    let dsharp1 = 2.25 * pow(max(s1, 0.001), 1.25) * 0.5 * cos(ph1) * 0.245 * compress;
    let dsharp2 = 2.05 * pow(max(s2, 0.001), 1.05) * 0.5 * cos(ph2) * 0.375 * compress;

    let surf_h = (sharp1 * 0.66 + sharp2 * 0.28) * shoal_env * surf_zone;
    let surf_dh = (dsharp1 * 0.66 + dsharp2 * 0.28) * shoal_env * surf_zone;

    // Pitch breaking crests shoreward (-shore_sea_n) for sculpted curling surf silhouette
    let pitch = (sharp1 * 0.92 + sharp2 * 0.35) * shoal_env * surf_zone;
    disp.y += surf_h;
    disp.x -= shore_sea_n.x * pitch;
    disp.z -= shore_sea_n.y * pitch;
    slope += shore_sea_n * surf_dh;

    // Gentle swash sheet lift right at the wet beach edge so waves glide cleanly over wet sand
    let swash_ph = t * 1.15 - xz.x * 0.022 + snoise(xz * 0.024) * 2.1;
    let swash_surge = 0.5 + 0.5 * sin(swash_ph);
    let swash_mask = smoothstep(-16.0, -1.0, dz) * (1.0 - smoothstep(4.0, 18.0, dz));
    disp.y += (0.045 + 0.095 * swash_surge) * swash_mask * dist_fade;

    let crest_surf = clamp((sharp1 * 0.85 + sharp2 * 0.38) * shoal_env * surf_zone, 0.0, 1.0);
    let crest_total = clamp(max(crest_surf, swell_crest * offshore_env * 0.72), 0.0, 1.0);

    // Breaking intensity peaks in shallow surf zone (depth 0.35..2.3 m) right on sharp wave lips
    let break_depth_band = smoothstep(0.18, 0.62, depth) * (1.0 - smoothstep(1.65, 3.35, depth));
    let breaker = clamp(smoothstep(0.42, 0.88, sharp1 * 0.82 + sharp2 * 0.32) * break_depth_band * surf_zone, 0.0, 1.0);

    var out: WaveSample;
    out.disp = disp;
    out.slope = slope;
    out.crest = crest_total;
    out.breaker = breaker;
    out.swash_surge = swash_surge;
    return out;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let ux = v.position.x; // [-1, 1]
    let uz = v.position.z; // [-1, 1]

    // Concentrated resolution around the camera, reaching 6.6 km in every direction.
    let world_x = focus.x + ux * (42.0 + 6558.0 * pow(abs(ux), 5.0));
    // Symmetric coverage keeps continuous water beyond the south cove and outer island edges.
    let world_z = focus.z + uz * (42.0 + 6558.0 * pow(abs(uz), 5.0));

    let base_xz = vec2<f32>(world_x, world_z);
    // Leave a guard band before both fragment cutoffs. Vertices deep inland
    // still project to the plane, so no stretched triangles cross the inlet.
    if world_z < 200.0 && dot(base_xz,base_xz) < 4600.0 * 4600.0 {
        out.world_position = vec4<f32>(world_x, 0.0, world_z, 1.0);
        out.position = position_world_to_clip(out.world_position.xyz);
        out.world_normal = vec3<f32>(0.0);
        out.uv = vec2<f32>(2.0, -180.0);
        return out;
    }
    let bed_y = terrain_height(base_xz);
    let water_depth = max(-bed_y, 0.0);
    let shore_z = coastal_shore_z(world_x);
    let dz = world_z - shore_z;

    let cam_dist = length(base_xz - view.world_position.xz);
    let dist_fade = 1.0 - smoothstep(1400.0, 4200.0, cam_dist);
    let w = eval_ocean_waves(base_xz, focus.y, water_depth, dz, sky_state.w, dist_fade);

    // Slightly lift thin shoreline swash sheet above the beach face to prevent Z-fighting on wet sand
    let swash_lift = select(0.0, 0.028 * (1.0 - smoothstep(0.0, 0.45, bed_y)), bed_y >= -0.05 && bed_y < 0.45 && dz > -16.0);
    let world_pos = vec3<f32>(base_xz.x, local_surf(base_xz).x + w.disp.y * (0.27 + 0.73 * smoothstep(8.0, 30.0, cam_dist)) + swash_lift, base_xz.y);

    out.world_position = vec4<f32>(world_pos, 1.0);
    out.position = position_world_to_clip(world_pos);
    // Pass analytic wave slope (x, z) and crest height (y) via world_normal; bed_y & dz via uv
    out.world_normal = vec3<f32>(w.slope.x, w.crest, w.slope.y);
    out.uv = vec2<f32>(bed_y, dz);
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // Intersect the viewing ray with the local mean surface for stable near-field
    // shading. Fade to displaced coordinates before the grazing singularity.
    let ray = in.world_position.xyz - view.world_position;
    let proj = view.world_position - ray * (view.world_position.y / min(ray.y, -0.001));
    let weight = smoothstep(0.10, 0.32, -normalize(ray).y) * smoothstep(0.15, 0.8, view.world_position.y);
    let world_p = mix(in.world_position.xyz, proj, weight);
    let p = world_p.xz;
    let bed_y = in.uv.x;
    let dz = p.y - coastal_shore_z(p.x);
    let water_depth = max(-bed_y, 0.0);

    // Discard cleanly far inland on dry high ground (zero wasted shading behind the dunes)
    if (p.y < 282.0 && length(p) < 5200.0) || bed_y > 0.55 {
        discard;
    }

    let to_eye = view.world_position - world_p;
    let dist = length(to_eye);
    let V = to_eye / max(dist, 0.001);
    let t = focus.y;
    let footprint = dist / (max(view.viewport.w, 1.0) * max(abs(V.y), 0.08));

    let sun_dir = normalize(lighting.xyz);
    let day = clamp(lighting.w, 0.0, 1.0);
    let dusk = (1.0 - smoothstep(0.08, 0.36, lighting.y)) * day;
    let rain_i = weather_info.y;
    let overcast = weather_info.z;

    // Re-evaluate high-resolution surf & swell wave metrics per fragment for crisp non-faceted crests
    let dist_fade = 1.0 - smoothstep(1400.0, 4200.0, dist);
    let wave = eval_ocean_waves(p, t, water_depth, dz, sky_state.w, dist_fade);

    // Multi-octave animated capillary wind ripples (footprint-filtered for silk-smooth far ocean!)
    let turn1 = mat2x2<f32>(vec2<f32>(0.80, 0.60), vec2<f32>(-0.60, 0.80));
    let turn2 = mat2x2<f32>(vec2<f32>(0.52, -0.85), vec2<f32>(0.85, 0.52));
    let wind_speed = 0.85 + 0.45 * clamp(sky_state.w, 0.0, 2.0);
    let mid_fade = 1.0 - smoothstep(0.18, 1.65, footprint);
    let fine_fade = (1.0 - smoothstep(0.025, 0.24, footprint)) * smoothstep(0.015, 0.14, abs(V.y));

    let w_a = swell(turn1 * p * vec2<f32>(0.34, 0.56) + vec2<f32>(0.22, 0.78) * t * wind_speed);
    let w_b = swell(turn2 * p * vec2<f32>(0.62, 0.84) + vec2<f32>(-0.46, 0.92) * t * wind_speed);
    let response = local_surf(p);
    var slope = wave.slope + response.yz
        + (transpose(turn1) * w_a.yz * 0.085 + transpose(turn2) * w_b.yz * 0.062) * (0.28 + 0.72 * mid_fade);

    var rip_h = w_a.x * 0.55 + w_b.x * 0.45;
    if fine_fade > 0.01 {
        let r1 = swell(p * vec2<f32>(2.1, 2.8) + vec2<f32>(0.35, 1.55) * t * wind_speed);
        let r2 = swell(turn1 * p * vec2<f32>(4.6, 5.8) - vec2<f32>(0.85, 1.95) * t * wind_speed);
        slope += (r1.yz * 0.055 + transpose(turn1) * r2.yz * 0.038) * fine_fade;
        rip_h = rip_h * 0.45 + r1.x * 0.35 + r2.x * 0.20;
    }

    // Raindrop micro-chop when raining
    if rain_i > 0.08 && fine_fade > 0.02 {
        let rr = swell(p * 6.5 + vec2<f32>(sin(t * 7.3), cos(t * 6.1)) * 2.5);
        slope += rr.yz * (0.045 * rain_i * fine_fade);
    }

    // Soft slope compression to prevent grazing normal artifacts
    let slen = length(slope);
    if slen > 0.001 {
        slope *= 1.0 / (1.0 + slen * 0.48);
    }
    let N = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));

    let cd = textureSampleLevel(clouds_tex, linear_sampler, cloud_plane(world_p, sun_dir) - sky_state.xy, 0.0).r;
    let csh = 1.0 - 0.36 * day * smoothstep(0.84 - sky_state.z, 1.12 - sky_state.z, cd);
    let sun_col = mix(
        vec3<f32>(0.30, 0.42, 0.66),
        mix(vec3<f32>(1.72, 1.54, 1.28), vec3<f32>(2.25, 0.98, 0.42), dusk),
        day,
    );

    // === 1. EXACT DIELECTRIC FRESNEL (n = 1.34) ===
    let ndv = clamp(dot(N, V), 0.0, 1.0);
    let F = fresnel_dielectric(ndv, WATER_ETA);

    // === 2. JERLOV 1C / 3C DIFFUSION EXTINCTION ===
    let depth_t = smoothstep(0.8, 7.8, water_depth);
    let mu = mix(MU_TURBID, MU_CLEAR, depth_t);

    // Optical path length through the water column down to the sandy seabed
    let cos_refr = sqrt(max(1.0 - (1.0 - ndv * ndv) * (WATER_ETA * WATER_ETA), 0.12));
    let path_len = water_depth / cos_refr;
    let transmittance = exp(-mu * path_len);

    // Deep Jerlov navy-teal oceanic volume scatter transitioning to luminous emerald-turquoise shoals
    let sky_amb = mix(vec3<f32>(0.028, 0.048, 0.088), sky_irradiance(vec3<f32>(0.0, 1.0, 0.0), dusk), day);
    let light_energy = sky_amb * 0.72 + sun_col * (0.28 + 0.52 * max(sun_dir.y, 0.08)) * csh;
    let deep_scatter = vec3<f32>(0.009, 0.056, 0.098);
    let shoal_scatter = vec3<f32>(0.028, 0.175, 0.188);
    let volume_albedo = mix(shoal_scatter, deep_scatter, depth_t);
    // Warm sunlit shallow turquoise tint over submerged golden beach sand
    let shallow_sand_bounce = vec3<f32>(0.24, 0.30, 0.22) * transmittance * (1.0 - depth_t);
    let body = (volume_albedo + shallow_sand_bounce * 0.45) * light_energy;

    // === 3. BACKLIT TRANSLUCENT TURQUOISE CREST SUBSURFACE SCATTERING (`owenyuwono/poseidon`) ===
    let cos_in = saturate(-dot(N, sun_dir));
    let t_in = 1.0 - fresnel_dielectric(cos_in, WATER_ETA);
    let g = 0.62;
    let cos_th = dot(-V, sun_dir);
    let hg = (1.0 - g * g) / max(4.0 * PI * pow(max(1.0 + g * g - 2.0 * g * cos_th, 0.06), 1.5), 0.001);
    let shoal_boost = smoothstep(0.18, 1.15, water_depth) * (1.0 - smoothstep(4.5, 10.5, water_depth));
    let crest_thin = clamp(wave.crest * (0.55 + 0.85 * shoal_boost), 0.0, 1.0);
    // Effective optical thickness through thin curling wave crest (~0.45 m at lip, ~4.2 m in trough)
    let d_sss = mix(4.2, 0.44, crest_thin);
    // Backlit transmission through wave face + top-entering sunlight scattering out thin shoaling wave lip
    let t_top = 1.0 - fresnel_dielectric(max(sun_dir.y, 1e-4), WATER_ETA);
    let s_back = t_in * (0.45 + 3.2 * hg) * crest_thin;
    let s_lip = t_top * max(sun_dir.y, 0.08) * 1.15 * crest_thin * (0.35 + 0.95 * shoal_boost);
    let s = (s_back + s_lip) * (0.35 + 0.65 * day) * csh * (1.0 - 0.55 * overcast);
    let glow = exp(-mu * d_sss) * sun_col * 0.75 * (s / (1.0 + s));

    // === 4. SKY & SUN REFLECTION ===
    let R = reflect(-V, N);
    let refl_dir = vec3<f32>(R.x, max(R.y, 0.005), R.z);
    var reflection = eval_sky(refl_dir, sun_dir, day, dusk, overcast);
    // Subtle natural island-shadow dampening when reflected ray faces north toward hills
    let land_refl = smoothstep(0.05, -0.55, R.z) * (1.0 - smoothstep(0.02, 0.24, R.y)) * (1.0 - smoothstep(40.0, 260.0, dz));
    let island_tint = mix(vec3<f32>(0.015, 0.028, 0.036), vec3<f32>(0.085, 0.135, 0.075), day);
    reflection = mix(reflection, island_tint, land_refl * 0.48);

    // Crisp sun / moon specular glitter ribbon across swells & ripples
    let align = max(dot(R, sun_dir), 0.0);
    let spec_sharp = mix(mix(220.0, 480.0, day), 68.0, clamp(footprint * 2.8, 0.0, 1.0));
    let glint_vis = (1.0 - 0.72 * overcast) * csh;
    let sun_glint = sun_col * (pow(align, spec_sharp) * 1.85 + pow(align, 42.0) * (0.065 + 0.11 * dusk)) * glint_vis;

    // Composite glow into body BEFORE Fresnel (exact Poseidon physical order!)
    var water_col = mix(body + glow, reflection, F) + sun_glint;

    // === 5. MULTI-BAND LACY FOAM: BREAKING CRESTS, TRAILING SWASH, OFFSHORE WHITECAPS & ROCK COLLARS ===
    let lace_a = 0.5 + 0.5 * snoise(p * 0.95 + vec2<f32>(0.18, 0.65) * t);
    let lace_b = 0.5 + 0.5 * snoise(turn1 * p * 2.45 - vec2<f32>(0.42, 0.88) * t);
    let lace_c = 0.5 + 0.5 * snoise(turn2 * p * 6.2 + vec2<f32>(0.25, -0.55) * t);
    // Cellular webbed foam pattern (lacy open holes + crisp white aerated filaments)
    let web_raw = lace_a * 0.42 + lace_b * 0.36 + lace_c * 0.22;
    let lace_filaments = smoothstep(0.46, 0.76, web_raw + 0.18 * (rip_h - 0.5));
    let thick_froth = smoothstep(0.30, 0.68, web_raw + 0.25 * wave.crest);

    // (a) Breaking wave crests foaming bright white in the shoaling surf zone
    let crest_foam = smoothstep(0.12, 0.72, wave.breaker + wave.crest * 0.25 * smoothstep(2.8, 0.7, water_depth))
        * thick_froth * 0.94;

    // (b) Multi-band concentric shore-parallel lacy surf & trailing swash bands curving around the cove!
    let shore_warp_f = snoise(p * 0.022 + vec2<f32>(2.4, -3.7)) * 3.8 + snoise(p * 0.075) * 1.3;
    let dz_s = dz + shore_warp_f;
    let swash_reach = -2.2 - 5.2 * wave.swash_surge;
    // Band 1: delicate scalloped inner swash tongue right on the wet sand edge
    let band_swash = exp(-pow(abs(dz_s - swash_reach) / 2.6, 2.0)) * smoothstep(swash_reach - 3.5, swash_reach + 0.6, dz_s);
    // Band 2: foaming bore washing across shallow water (dz ~ 5..18 m)
    let bore_pos = 10.5 - 5.5 * fract(t * 0.19 + 0.15);
    let band_bore = 0.32 * exp(-pow(abs(dz_s - bore_pos) / 4.2, 2.0)) * smoothstep(-1.0, 2.5, dz_s);
    // Band 3: outer trailing breaker lace behind the primary breaking wave (dz ~ 20..42 m)
    let outer_pos = 31.0 - 11.0 * fract(t * 0.19 + 0.62);
    let band_outer = 0.38 * exp(-pow(abs(dz_s - outer_pos) / 6.2, 2.0)) * smoothstep(8.0, 16.0, dz_s);
    // Trailing aerated lacy sheet left behind retreating surf
    let trail_sheet = smoothstep(-2.0, 6.0, dz_s) * (1.0 - smoothstep(14.0, 38.0, dz_s))
        * smoothstep(0.56, 0.82, lace_a * 0.55 + lace_b * 0.45) * 0.42;

    let shore_foam = clamp(
        band_swash * smoothstep(0.32, 0.72, web_raw + 0.15) * 0.92
      + band_bore * (0.28 + 0.72 * lace_filaments) * 0.76
      + band_outer * lace_filaments * 0.62
      + trail_sheet,
        0.0,
        0.92,
    );

    // (c) Deep offshore wind-blown whitecaps & Langmuir wind-streak foam lines
    let deep_mask = smoothstep(3.5, 9.0, water_depth);
    let streak_uv = vec2<f32>(p.x * 0.095 + snoise(p * 0.025) * 1.8, p.y * 0.018 + t * 0.06);
    let wind_streaks = smoothstep(0.58, 0.86, 0.5 + 0.5 * snoise(streak_uv))
        * smoothstep(0.45, 0.78, lace_b) * deep_mask * (0.14 + 0.24 * clamp(sky_state.w, 0.0, 1.5))
        * (1.0 - smoothstep(220.0, 1200.0, dist));
    let offshore_caps = smoothstep(0.52, 0.85, wave.crest) * thick_froth * deep_mask * 0.42
        * (1.0 - smoothstep(320.0, 1600.0, dist));

    // (d) Frothy white surf collars around western coastal granite boulders
    var rock_foam = 0.0;
    if dz < 58.0 && p.x > -210.0 && p.x < 175.0 {
        for (var i: i32 = 0; i < 16; i = i + 1) {
            let b = rock_collars[i];
            if b.z <= 0.01 {
                continue;
            }
            let d_r = length(p - b.xy) - b.z;
            if d_r > -0.6 && d_r < 4.5 {
                let ring = exp(-pow(max(d_r, 0.0) / (0.85 + 0.28 * b.z), 2.0));
                let pulse = 0.65 + 0.35 * sin(t * 1.8 - d_r * 2.4 + b.x * 0.13);
                rock_foam = max(rock_foam, ring * pulse * smoothstep(0.28, 0.74, web_raw + 0.22) * b.w);
            }
        }
    }

    let coverage = clamp(max(max(max(crest_foam * 0.76, shore_foam * 0.68), max(wind_streaks, offshore_caps)), rock_foam), 0.0, 0.96);

    // Thin films transmit the colour below. Reserve white for dense, broken crests.
    // Use compression along the refracted wave direction to locate active foam.
    let compression = max(0.0, -dot(wave.slope, normalize(vec2<f32>(-coastal_shore_slope_x(p.x), 1.0))));
    let background_foam = coverage * smoothstep(0.38, 0.84, web_raw + 0.15 * wave.breaker)
        * (0.4 + 0.6 * smoothstep(0.025, 0.17, compression));
    var foam = max(background_foam, response.w * smoothstep(0.20, 0.68, web_raw));
    // Intertidal whitewater/foam.wgsl sprite profile, sampled on the advected
    // surface instead of a particle pass. See docs/third-party/Intertidal-LICENSE.txt.
    let film = p * 16.0 + vec2<f32>(lace_b, web_raw) * 1.7;
    let bubble_footprint = max(length(dpdx(film)), length(dpdy(film)));
    if foam > 0.01 && bubble_footprint < 0.65 {
        let seed = floor(film);
        let jitter = vec2<f32>(hash21(seed), hash21(seed + 47.0)) - 0.5;
        let uv = (fract(film) - 0.5 - jitter * 0.34) * 3.1;
        let r2 = dot(uv, uv);
        let falloff = max(0.0, 1.0 - r2);
        let core = sqrt(max(0.0, 1.0 - r2 * 3.4));
        let bubble = 0.58 * falloff * falloff + 0.42 * core;
        foam = min(1.0, foam * (1.0 + (bubble - 0.09) * (1.0 - smoothstep(0.15, 0.65, bubble_footprint))));
    }
    let foam_day = mix(vec3<f32>(0.90, 0.94, 0.96), vec3<f32>(0.98, 0.82, 0.68), dusk * 0.68);
    let foam_night = vec3<f32>(0.16, 0.24, 0.38);
    let foam_ndl = 0.48 + 0.52 * max(dot(N, sun_dir), 0.0);
    let foam_col = mix(foam_night, foam_day, day) * (0.58 + 0.42 * csh * foam_ndl) * (1.0 - 0.18 * overcast);

    water_col = mix(water_col, foam_col, foam);

    // === 6. ALPHA & TRANSPARENT SEABED HANDOFF ===
    // Crystal-clear shallow turquoise edge letting real golden sand seabed shine through,
    // feathering smoothly to zero on dry sand (except lacy swash foam) and opaque offshore!
    let t_avg = dot(transmittance, vec3<f32>(0.25, 0.45, 0.30));
    let shore_feather = smoothstep(-0.04, 0.10, water_depth);
    let far_opaque = smoothstep(140.0, 480.0, dist);
    let water_alpha = clamp((1.0 - (1.0 - F) * t_avg * (1.0 - far_opaque)) * shore_feather, 0.0, 1.0);
    // Allow lacy swash foam tongue to glide cleanly across wet sand up to bed_y <= 0.36 m
    let swash_alpha = min(foam, shore_foam) * (1.0 - smoothstep(0.02, 0.38, bed_y));
    let alpha = clamp(max(max(water_alpha, foam * shore_feather), swash_alpha), 0.0, 1.0);
    if alpha < 0.004 {
        discard;
    }

    // === 7. FULL ATMOSPHERIC PERSPECTIVE & HORIZON BLEND (`downs_sky.wgsl::valley_air`) ===
    let fog_path = dist + 6800.0 * smoothstep(4000.0, 6200.0, dist);
    let final_rgb = valley_air(
        water_col,
        view.world_position,
        -V,
        fog_path,
        in.position.xy,
        lighting,
        sky_state.xyz,
        clouds_tex,
        linear_sampler,
        clouds_tex,
        false,
    );

    return vec4<f32>(final_rgb, alpha * max(smoothstep(282.0, 322.0, p.y), smoothstep(5200.0, 5300.0, length(p))));
}
#endif
